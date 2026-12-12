// Valida um snapshot antes do build (Q14, Q17): schemas de contracts/, hashes e tamanhos, caminhos sob o
// snapshot, cobertura coerente e modo esperado. Uso: node scripts/check-data.mjs <dir> [--mode demo|production]
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import Ajv2020 from 'ajv/dist/2020.js'
import addFormats from 'ajv-formats'

const contracts = fileURLToPath(new URL('../../contracts/', import.meta.url))
const schema = (name) => JSON.parse(readFileSync(join(contracts, name), 'utf8'))

export function checkSnapshot(dir, expectedMode) {
  const errors = []
  const manifestPath = join(dir, 'manifest.json')
  if (!existsSync(manifestPath)) return [`${manifestPath} ausente: nenhum snapshot ${expectedMode ?? ''} aprovado`]

  const ajv = new Ajv2020({ allErrors: true, strict: false })
  addFormats(ajv)
  ajv.addSchema(schema('ir.schema.json'), 'ir.schema.json')
  ajv.addSchema(schema('manifest.schema.json'), 'manifest.schema.json')
  const validManifest = ajv.getSchema('manifest.schema.json')
  const validIndex = ajv.compile({ $ref: 'manifest.schema.json#/$defs/asset_index' })
  const validFinding = ajv.compile(schema('finding.schema.json'))
  const report = (where, validate) => validate.errors?.forEach((e) => errors.push(`${where}${e.instancePath} ${e.message}`))

  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
  if (!validManifest(manifest)) report('manifest.json', validManifest)
  if (expectedMode && manifest.mode !== expectedMode) {
    errors.push(`snapshot em modo "${manifest.mode}", build exige "${expectedMode}"`)
  }

  const prefix = `snapshots/${manifest.snapshot_id}/`
  const read = (asset) => {
    const file = join(dir, asset.path)
    if (!existsSync(file)) {
      errors.push(`${asset.path}: ausente`)
      return null
    }
    const bytes = readFileSync(file)
    if (bytes.length !== asset.bytes) errors.push(`${asset.path}: ${bytes.length} bytes, manifesto diz ${asset.bytes}`)
    if (createHash('sha256').update(bytes).digest('hex') !== asset.sha256) errors.push(`${asset.path}: sha256 divergente`)
    return bytes
  }

  const index = manifest.asset_index ? read(manifest.asset_index) : null
  if (manifest.asset_index && manifest.asset_index.path !== `${prefix}assets.json`) errors.push(`${manifest.asset_index.path}: inventário fora de ${prefix}`)
  const assets = index ? JSON.parse(index) : []
  if (index && !validIndex(assets)) report(manifest.asset_index.path, validIndex)
  if (index && assets.length !== manifest.asset_count) errors.push(`inventário com ${assets.length} arquivos, manifesto diz ${manifest.asset_count}`)
  const listed = new Set(assets.map((asset) => asset.path))

  const seen = new Set()
  for (const asset of assets) {
    if (!asset.path.startsWith(prefix)) errors.push(`${asset.path}: fora de ${prefix}`)
    if (seen.has(asset.path)) errors.push(`${asset.path}: duplicado`)
    seen.add(asset.path)
    const bytes = read(asset)
    if (!bytes) continue
    if (/\/findings\/fd_[a-f0-9]+\.json$/.test(asset.path)) {
      const finding = JSON.parse(bytes)
      if (!validFinding(finding)) report(asset.path, validFinding)
      if (finding.proof?.file && !listed.has(prefix + finding.proof.file)) {
        errors.push(`${asset.path}: prova ${finding.proof.file} não está no inventário`)
      }
    }
  }
  for (const required of ['overview.json', 'norms/index-all.json', 'findings/index-all.json', 'search/meta.json']) {
    if (!seen.has(prefix + required)) errors.push(`${prefix + required}: ausente do inventário`)
  }
  for (const stage of manifest.coverage ?? []) {
    if (stage.total !== null && stage.completed > stage.total) errors.push(`cobertura ${stage.stage}: ${stage.completed} > ${stage.total}`)
  }
  return errors
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2)
  const modeAt = args.indexOf('--mode')
  const mode = modeAt >= 0 ? args[modeAt + 1] : undefined
  const dir = resolve(args.find((arg, i) => !arg.startsWith('--') && (modeAt < 0 || i !== modeAt + 1)) ?? 'public/data')
  const errors = checkSnapshot(dir, mode)
  if (errors.length) {
    console.error(`snapshot inválido em ${dir}:\n- ${errors.join('\n- ')}`)
    process.exit(1)
  }
  console.log(`snapshot válido: ${dir}`)
}
