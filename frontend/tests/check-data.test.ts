import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { checkSnapshot } from '../scripts/check-data.mjs'

const demo = new URL('../demo/data', import.meta.url).pathname
const copies: string[] = []

type Asset = { path: string; sha256: string }

function copy(): { dir: string; index: Asset; assets: Asset[] } {
  const dir = mkdtempSync(join(tmpdir(), 'lexbrasil-data-'))
  copies.push(dir)
  cpSync(demo, dir, { recursive: true })
  const index: Asset = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8')).asset_index
  return { dir, index, assets: JSON.parse(readFileSync(join(dir, index.path), 'utf8')) }
}

afterEach(() => copies.splice(0).forEach((dir) => rmSync(dir, { recursive: true, force: true })))

// Each case copies and rehashes the whole demo snapshot (~530 files with the search buckets).
describe('checkSnapshot', { timeout: 30_000 }, () => {
  it('accepts the committed demo snapshot in demo mode', () => {
    expect(checkSnapshot(demo, 'demo')).toEqual([])
  })

  it('refuses a demo snapshot promoted to production (Q14)', () => {
    expect(checkSnapshot(demo, 'production')).toContain('snapshot em modo "demo", build exige "production"')
  })

  it('refuses a tampered asset (Q17)', () => {
    const { dir, assets } = copy()
    const asset = assets[0]
    writeFileSync(join(dir, asset.path), readFileSync(join(dir, asset.path), 'utf8').replace(/fd_/, 'fx_'))
    expect(checkSnapshot(dir, 'demo')).toContain(`${asset.path}: sha256 divergente`)
  })

  it('refuses a missing asset (Q17)', () => {
    const { dir, assets } = copy()
    const asset = assets.find((item) => item.path.endsWith('overview.json'))!
    rmSync(join(dir, asset.path))
    expect(checkSnapshot(dir, 'demo')).toContain(`${asset.path}: ausente`)
  })

  it('refuses a tampered inventory (Q17)', () => {
    const { dir, index, assets } = copy()
    writeFileSync(join(dir, index.path), JSON.stringify(assets.slice(1)))
    expect(checkSnapshot(dir, 'demo')).toContain(`${index.path}: sha256 divergente`)
  })

  it('refuses a dossier that breaks the contract', () => {
    const { dir, assets } = copy()
    const path = join(dir, assets.find((item) => /findings\/fd_/.test(item.path))!.path)
    const finding = JSON.parse(readFileSync(path, 'utf8'))
    delete finding.limitations
    writeFileSync(path, JSON.stringify(finding))
    expect(checkSnapshot(dir, 'demo').some((error: string) => error.includes("must have required property 'limitations'"))).toBe(true)
  })

  it('reports a missing manifest as no approved snapshot', () => {
    expect(checkSnapshot(join(tmpdir(), 'lexbrasil-none'), 'production')[0]).toContain('nenhum snapshot production aprovado')
  })
})
