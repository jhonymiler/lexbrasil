// Snapshot estático (docs/specs/04-dados.md): lê só caminhos seguros sob o snapshot do manifesto. O inventário com
// os hashes (asset_index) fica fora do manifesto e é verificado no export e no build (ADR-008).

export type Mode = 'demo' | 'production'
export type Coverage = { stage: 'collection' | 'formalization' | 'analysis' | 'review'; completed: number; total: number | null; unit: string }
export type Asset = { path: string; sha256: string; bytes: number; media_type: string }
export type Manifest = {
  schema_version: string
  snapshot_id: string
  mode: Mode
  as_of: string
  generated_at: string
  scope: string
  coverage: Coverage[]
  tool_versions: Record<string, string>
  asset_index: Asset
  asset_count: number
}

/** Major do contrato de manifesto que este site lê. */
export const MANIFEST_MAJOR = 2

export type FindingSummary = {
  id: string
  title: string
  type: string
  logical_status: string
  semantic_status: string
  legal_status: string
  publication: string
  as_of: string
  norms: string[]
}

export type Source = { id: string; authority: string; base_url: string; adapter_version: string }

export type Overview = {
  mode: Mode
  as_of: string
  scope: string
  counts: {
    norms: number
    norms_with_text?: number
    not_in_force?: number
    provisions: number
    provision_versions?: number
    formal_rules: number
    findings: number
    verified: number
    by_logical_status: Record<string, number>
  }
  coverage: Coverage[]
  diagnostics_total?: number
  diagnostics: { url: string; status: number; message: string | null }[]
  sources?: Source[]
  findings: FindingSummary[]
}

export type NormSummary = {
  id: string
  canonical_key: string
  title: string
  type: string
  number: string | null
  jurisdiction: string
  synthetic: boolean
  versions: number
  provisions: number
  findings: number
  summary?: string | null
  signed_on?: string | null
  classes?: string[] | null
  keywords?: string[] | null
  alternate_names?: string[] | null
}

export type Bound = string
export type Validity = { start: Bound; end: Bound }
export type Note = { kind: string; text: string }

/** Localizador na fonte. Para normas.leg.br: id LexML da versão, tipo de versão, norma que alterou e contexto (títulos). */
export type SourceLocator = {
  lexml?: string
  node?: string
  type?: string
  by?: { name: string | null; urn: string | null } | null
  legal_force?: string | null
  context?: string[]
  changes?: string[]
  /** Texto de compilação monovigente (ADR-007): `ATMVA` (Senado) ou `ATMVACD` (Câmara). */
  compilation?: string
  url?: string
  updated_at?: string | null
} & Record<string, unknown>

export type ProvisionVersion = {
  version_id: string
  label: string
  text: string
  validity: Validity
  notes: Note[]
  source_locator: SourceLocator
}

export type Provision = ProvisionVersion & {
  path: string
  hash: string
  formal_rules: { rule_id: string; formal_rule_id: string; modality: string }[]
  findings: string[]
  history?: ProvisionVersion[]
}

export type NormMetadata = {
  signed_on?: string | null
  published_on?: string | null
  keywords?: string[]
  classes?: string[]
  alternate_names?: string[]
  same_as?: string[]
  amends?: string[]
  legal_force?: string | null
  validity_basis?: string
} | null

export type NormVersion = {
  id: string
  text_hash: string
  publication_date: string | null
  effect: Validity
  url: string
  fetched_at: string
  bytes_hash: string | null
  encoding: string | null
  current: boolean
}

export type NormDocument = {
  norm: { id: string; canonical_key: string; type: string; number: string | null; title: string; authority: string; jurisdiction: string; urn: string | null; synthetic: boolean; summary?: string | null }
  metadata?: NormMetadata
  versions: NormVersion[]
  current_version_id: string | null
  provisions: Provision[]
}

export type Premise = { name: string; role: string; source: string; smt: string; lean: string }
export type SmtRun = {
  script: string
  premises: Premise[]
  output: { verdict: { result: string; reason?: string }; core: string[]; values: Record<string, string> }
  sha256: string
}

export type FindingRule = {
  formal_rule_id: string
  role: string
  premise_name: string | null
  ir: { rule_id: string; modality: string; actor: string; action: string; object: string; interpretation: string; validity: Validity; uncertainty: string | null; alternatives: string[] } & Record<string, unknown>
  provision: { version_id: string; path: string; label: string; text: string; hash: string; norm_id: string; norm_title: string }
}

/** Dispositivo citado por um candidato (ADR-009), com o trecho exato e as posições no texto. */
export type CandidateSide = {
  provision_version_id: string
  norm_id: string
  norm_title: string
  path: string
  label: string | null
  role: string | null
  excerpt: string
  start: number | null
  end: number | null
}

/** Achado sem regras formais, publicado como não revisado (ADR-009). */
export type Candidate = {
  method: string
  description: string | null
  score: number | null
  sides: CandidateSide[]
  hypothesis: { summary?: string; reasoning?: string; conditions?: string[]; exceptions?: string[] } | null
  model: string | null
  challenge: { verdict: 'sustained' | 'refuted' | 'uncertain'; summary: string } | null
}

export type Finding = FindingSummary & {
  fingerprint: string
  scenario: Record<string, unknown> | null
  witness: Record<string, unknown> | null
  solver_chosen: string[]
  scope: Record<'normative' | 'background' | 'out_of_force' | 'assumed_in_force' | 'not_modelled', string[]>
  rules: FindingRule[]
  smt: { context?: SmtRun; compliance?: SmtRun }
  proof: null | {
    verdict: { result: 'verified'; axioms: string[] } | { result: 'rejected'; reason: string }
    statement_hash: string | null
    lean_version: string
    file: string | null
    evidence_sha256: string
  }
  reviews: unknown[]
  limitations: string[]
  candidate: Candidate | null
}

export class DataError extends Error {}

export const dataUrl = (path: string) => `${import.meta.env.BASE_URL}data/${path}`

async function fetchOk(path: string): Promise<Response> {
  // Um caminho de snapshot nunca muda de conteúdo; só o manifesto, que aponta o snapshot atual, é revalidado.
  const init: RequestInit = { cache: path === 'manifest.json' ? 'no-cache' : 'default' }
  const request = () => fetch(dataUrl(path), init)
  // Falha de rede passageira (troca de rede, servidor reiniciando) ganha uma segunda tentativa antes de virar erro na tela.
  const response = await request()
    .catch(() => new Promise((resolve) => setTimeout(resolve, 800)).then(request))
    .catch(() => {
      throw new DataError(`Sem resposta do servidor do site ao buscar ${path}. Verifique a conexão e tente novamente.`)
    })
  if (!response.ok) throw new DataError(`${path}: HTTP ${response.status}`)
  return response
}

let manifest: Promise<Manifest> | undefined

export function loadManifest(): Promise<Manifest> {
  manifest ??= fetchOk('manifest.json')
    .then((response) => response.json() as Promise<Manifest>)
    .then((current) => {
      if (Number.parseInt(current.schema_version, 10) !== MANIFEST_MAJOR) {
        throw new DataError(`manifesto ${current.schema_version} incompatível: este site lê a versão ${MANIFEST_MAJOR}.x`)
      }
      return current
    })
    .catch((error) => {
      manifest = undefined
      throw error
    })
  return manifest
}

// Mesma regra de `is_safe_asset_path` do export: segmentos restritos, sem `..`, URL ou codificação.
const SAFE_ASSET = /^(?:[A-Za-z0-9_-]{1,100}\/)*[A-Za-z0-9_-]{1,100}\.[A-Za-z0-9]+$/

/** Caminho de um ativo do snapshot; recusa caminho fora do padrão seguro. Ativo inexistente responde 404. */
export async function assetPath(relative: string): Promise<string> {
  const current = await loadManifest()
  if (!SAFE_ASSET.test(relative)) throw new DataError(`${relative}: caminho de ativo inválido`)
  return `snapshots/${current.snapshot_id}/${relative}`
}

export async function loadAsset<T>(relative: string): Promise<T> {
  return (await fetchOk(await assetPath(relative))).json() as Promise<T>
}

export async function loadText(relative: string): Promise<string> {
  return (await fetchOk(await assetPath(relative))).text()
}

const loaded = new Map<string, Promise<unknown>>()

/** Ativo JSON carregado uma vez por sessão; falha não fica em cache, para permitir nova tentativa. */
export function loadOnce<T>(relative: string): Promise<T> {
  let value = loaded.get(relative) as Promise<T> | undefined
  if (!value) {
    value = loadAsset<T>(relative)
    value.catch(() => loaded.delete(relative))
    loaded.set(relative, value)
  }
  return value
}

/** Documento da norma, mantido em memória: leitor, histórico e estudos reaproveitam o mesmo. */
export const loadNorm = (id: string) => loadOnce<NormDocument>(`norms/${id}.json`)
export const loadOverview = () => loadOnce<Overview>('overview.json')
export const loadIndex = () => loadOnce<NormSummary[]>('norms/index-all.json')
export const loadStats = () => loadOnce<Stats>('stats.json')
export const loadGraph = () => loadOnce<GraphData>('graph.json')
export const loadFinding = (id: string) => loadOnce<Finding>(`findings/${id}.json`)

/** Alteração de redação de um dispositivo, como registrada pela fonte. */
export type Change = {
  norm_id: string
  norm_title: string
  path: string
  label: string
  context: string[] | null
  date: string
  type: string | null
  by: string | null
  versions?: number
}

export type Stats = {
  types: { type: string; norms: number; with_text: number; provisions: number }[]
  inventory: Record<string, Record<string, number>>
  changes_by_year: Record<string, number>
  most_amended: Change[]
  recent_changes: Change[]
}

export type GraphNode = { id: string; title: string; type: string; year: string | null; provisions: number; classes?: string[] | null; external: boolean }
/** Aresta "from deu a redação de `provisions` dispositivos de to". */
export type GraphEdge = { from: string; to: string; provisions: number }
export type GraphData = { nodes: GraphNode[]; edges: GraphEdge[] }
