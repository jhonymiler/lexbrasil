import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { Bm25, bucket, rrf, tokens, trigrams } from '../src/search'

const vectors: { text: string; tokens: string[]; buckets: number[] }[] = JSON.parse(
  readFileSync(new URL('../../contracts/search-vectors.json', import.meta.url), 'utf8'),
)

describe('tokenizer and bucket hash', () => {
  it.each(vectors)('match the Rust exporter for "$text"', (vector) => {
    expect(tokens(vector.text)).toEqual(vector.tokens)
    expect(vector.tokens.map((term) => bucket(term))).toEqual(vector.buckets)
  })
})

describe('BM25F', () => {
  it('ranks by weighted field and ignores accents', () => {
    const index = new Bm25([
      [{ text: 'Código de Defesa do Consumidor', weight: 3 }, { text: 'proteção', weight: 1 }],
      [{ text: 'Lei de Licitações', weight: 3 }, { text: 'consumidor final de obras', weight: 1 }],
    ])
    expect(index.search('codigo consumidor').map((hit) => hit.doc)).toEqual([0, 1])
  })
})

describe('RRF', () => {
  it('rewards items present in several lists', () => {
    const key = (item: string) => item
    const fused = rrf([
      { key, items: ['a', 'b', 'c'] },
      { key, items: ['c', 'b'] },
    ])
    // c: 1/63 + 1/61 beats b: 2/62.
    expect(fused.map((entry) => entry.item)).toEqual(['c', 'b', 'a'])
  })
})

describe('trigrams', () => {
  it('fold accents and pad words', () => {
    expect(trigrams('Ação')).toEqual(new Set([' ac', 'aca', 'cao', 'ao ']))
  })
})
