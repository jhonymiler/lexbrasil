// Busca estática (sem servidor): BM25F com peso por campo + trigramas, fundidos por RRF (k = 60).
// - Normas: índice em memória a partir de norms/index-all.json (título, apelidos, palavras-chave, classes, ementa).
// - Dispositivos: postings BM25F pré-calculados pelo exportador Rust, em buckets por hash do termo; só os buckets
//   dos termos da consulta são baixados. Tokenizador e hash idênticos ao Rust (contracts/search-vectors.json).
import { type NormSummary, loadAsset, loadIndex } from './data'

const STOPWORDS = new Set(
  'a o as os um uma uns umas de da do das dos em na no nas nos por pela pelo pelas pelos para com sem sob sobre que e ou se ao aos ate entre como mais menos seu sua seus suas este esta estes estas esse essa esses essas isto isso aquele aquela ele ela eles elas ser sera sao foi ha nao ja tambem quando onde qual quais cujo cuja'.split(' '),
)

export function fold(text: string): string {
  return text.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '')
}

const ACCENTS: Record<string, string> = { a: '[aáàâãä]', e: '[eéèêë]', i: '[iíìîï]', o: '[oóòôõö]', u: '[uúùûü]', c: '[cç]' }

/** Regex de destaque para os termos da consulta: tokens são dobrados (sem acento), o texto exibido não. */
export function termPattern(query: string): RegExp | null {
  const terms = tokens(query).filter((term) => term.length > 2)
  if (!terms.length) return null
  return new RegExp(`(${terms.map((term) => [...term].map((char) => ACCENTS[char] ?? char).join('')).join('|')})`, 'gi')
}

export function tokens(text: string): string[] {
  return fold(text)
    .replace(/(?<=\d)\.(?=\d)/g, '')
    .split(/[^a-z0-9]+/)
    .filter((term) => term && (term.length > 1 || /^\d+$/.test(term)) && !STOPWORDS.has(term))
}

export function bucket(term: string, buckets = 512): number {
  let hash = 0x811c9dc5
  for (const byte of new TextEncoder().encode(term)) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0
  return hash % buckets
}

export function trigrams(text: string): Set<string> {
  const padded = ` ${fold(text).replace(/[^a-z0-9]+/g, ' ').trim()} `
  const grams = new Set<string>()
  for (let i = 0; i + 3 <= padded.length; i++) grams.add(padded.slice(i, i + 3))
  return grams
}

/** Reciprocal Rank Fusion: cada lista contribui 1 / (k + posição). */
export function rrf<T>(lists: { key: (item: T) => string; items: T[] }[], k = 60): { item: T; score: number }[] {
  const fused = new Map<string, { item: T; score: number }>()
  for (const list of lists) {
    list.items.forEach((item, rank) => {
      const key = list.key(item)
      const entry = fused.get(key) ?? { item, score: 0 }
      entry.score += 1 / (k + rank + 1)
      fused.set(key, entry)
    })
  }
  return [...fused.values()].sort((a, b) => b.score - a.score)
}

type Field = { text: string; weight: number }

/** BM25F simplificado: frequência e comprimento ponderados pelo peso do campo. */
export class Bm25 {
  private postings = new Map<string, [number, number][]>()
  private lengths: number[] = []
  private average = 0

  constructor(documents: Field[][], private k1 = 1.2, private b = 0.75) {
    documents.forEach((fields, doc) => {
      const frequencies = new Map<string, number>()
      let length = 0
      for (const field of fields) {
        for (const term of tokens(field.text)) {
          frequencies.set(term, (frequencies.get(term) ?? 0) + field.weight)
          length += field.weight
        }
      }
      this.lengths.push(length)
      for (const [term, frequency] of frequencies) {
        const list = this.postings.get(term) ?? []
        list.push([doc, frequency])
        this.postings.set(term, list)
      }
    })
    this.average = this.lengths.reduce((sum, n) => sum + n, 0) / Math.max(1, this.lengths.length)
  }

  search(query: string, limit = 50): { doc: number; score: number }[] {
    const scores = new Map<number, number>()
    for (const term of new Set(tokens(query))) {
      const list = this.postings.get(term)
      if (!list) continue
      const idf = idfOf(this.lengths.length, list.length)
      for (const [doc, frequency] of list) {
        scores.set(doc, (scores.get(doc) ?? 0) + bm25(idf, frequency, this.lengths[doc], this.average, this.k1, this.b))
      }
    }
    return top(scores, limit)
  }
}

function idfOf(documents: number, df: number): number {
  return Math.log(1 + (documents - df + 0.5) / (df + 0.5))
}

function bm25(idf: number, frequency: number, length: number, average: number, k1: number, b: number): number {
  return (idf * frequency * (k1 + 1)) / (frequency + k1 * (1 - b + (b * length) / Math.max(1, average)))
}

function top(scores: Map<number, number>, limit: number): { doc: number; score: number }[] {
  return [...scores.entries()]
    .map(([doc, score]) => ({ doc, score }))
    .sort((a, b) => b.score - a.score || a.doc - b.doc)
    .slice(0, limit)
}

export type SearchHit =
  | { kind: 'norm'; norm: NormSummary; score: number }
  | { kind: 'provision'; normId: string; path: string; label: string; normTitle: string; snippet: string; score: number }

type NormIndex = { norms: NormSummary[]; bm25: Bm25; grams: Map<string, number[]> }
let normIndex: Promise<NormIndex> | undefined

export function loadNormIndex(): Promise<NormIndex> {
  normIndex ??= loadIndex().then((norms) => {
    const names = (norm: NormSummary) => [norm.title, ...(norm.alternate_names ?? [])].join(' ')
    const bm25 = new Bm25(
      norms.map((norm) => [
        { text: names(norm), weight: 3 },
        { text: (norm.keywords ?? []).join(' '), weight: 2 },
        { text: (norm.classes ?? []).join(' '), weight: 1 },
        { text: norm.summary ?? '', weight: 1 },
      ]),
    )
    const grams = new Map<string, number[]>()
    norms.forEach((norm, doc) => {
      for (const gram of trigrams(names(norm))) grams.set(gram, [...(grams.get(gram) ?? []), doc])
    })
    return { norms, bm25, grams }
  })
  normIndex.catch(() => (normIndex = undefined))
  return normIndex
}

/** Semelhança por trigramas (tolerante a erro de digitação) nos nomes das normas. */
function trigramSearch(index: NormIndex, query: string, limit = 50): { doc: number; score: number }[] {
  const grams = trigrams(query)
  const shared = new Map<number, number>()
  for (const gram of grams) for (const doc of index.grams.get(gram) ?? []) shared.set(doc, (shared.get(doc) ?? 0) + 1)
  const scores = new Map<number, number>()
  for (const [doc, count] of shared) {
    const score = count / grams.size
    if (score >= 0.5) scores.set(doc, score)
  }
  return top(scores, limit)
}

type IndexMeta = { buckets: number; doc_shard: number; documents: number; average_length: number; k1: number; b: number }
type DocRow = [normId: string, path: string, label: string, normTitle: string, snippet: string]

let meta: Promise<IndexMeta> | undefined
const bucketCache = new Map<number, Promise<Record<string, number[]>>>()
const shardCache = new Map<number, Promise<DocRow[]>>()

function cached<T>(cache: Map<number, Promise<T>>, key: number, load: () => Promise<T>): Promise<T> {
  let value = cache.get(key)
  if (!value) {
    value = load()
    value.catch(() => cache.delete(key))
    cache.set(key, value)
  }
  return value
}

async function provisionSearch(query: string, limit = 50): Promise<SearchHit[]> {
  meta ??= loadAsset<IndexMeta>('search/meta.json')
  meta.catch(() => (meta = undefined))
  const index = await meta
  if (index.documents === 0) return []

  const terms = [...new Set(tokens(query))]
  const lists = await Promise.all(
    terms.map(async (term) => {
      const id = bucket(term, index.buckets)
      const postings = await cached(bucketCache, id, () => loadAsset(`search/p/${String(id).padStart(3, '0')}.json`))
      return postings[term] ?? []
    }),
  )
  const scores = new Map<number, number>()
  for (const list of lists) {
    const idf = idfOf(index.documents, list.length / 3)
    for (let i = 0; i < list.length; i += 3) {
      const [doc, frequency, length] = [list[i], list[i + 1], list[i + 2]]
      scores.set(doc, (scores.get(doc) ?? 0) + bm25(idf, frequency, length, index.average_length, index.k1, index.b))
    }
  }
  const best = top(scores, limit)
  const shards = await Promise.all(
    [...new Set(best.map((hit) => Math.floor(hit.doc / index.doc_shard)))].map(
      async (shard) => [shard, await cached(shardCache, shard, () => loadAsset<DocRow[]>(`search/d/${shard}.json`))] as const,
    ),
  )
  const rows = new Map(shards)
  return best.map(({ doc, score }) => {
    const [normId, path, label, normTitle, snippet] = rows.get(Math.floor(doc / index.doc_shard))![doc % index.doc_shard]
    return { kind: 'provision', normId, path, label, normTitle, snippet, score }
  })
}

/** Normas por BM25F e por trigramas, dispositivos por BM25F; as três listas fundidas por RRF. */
export async function search(query: string, limit = 40): Promise<SearchHit[]> {
  if (!tokens(query).length && trigrams(query).size < 2) return []
  const [index, provisions] = await Promise.all([loadNormIndex(), provisionSearch(query)])
  const normHit = ({ doc, score }: { doc: number; score: number }): SearchHit => ({ kind: 'norm', norm: index.norms[doc], score })
  const key = (hit: SearchHit) => (hit.kind === 'norm' ? `n:${hit.norm.id}` : `p:${hit.normId}:${hit.path}`)
  return rrf<SearchHit>([
    { key, items: index.bm25.search(query).map(normHit) },
    { key, items: trigramSearch(index, query).map(normHit) },
    { key, items: provisions },
  ])
    .slice(0, limit)
    .map(({ item }) => item)
}
