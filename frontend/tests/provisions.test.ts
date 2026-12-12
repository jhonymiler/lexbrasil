import { describe, expect, it } from 'vitest'
import { internalReferences, provisionName } from '../src/provisions'
import { termPattern } from '../src/search'

describe('internalReferences', () => {
  it('links articles of the same norm and skips references to other norms', () => {
    const text = 'observado o art. 39, § 4º, o art. 103-B desta Constituição, os arts. 3º e 150 da Lei nº 8.112 e o artigo 7o.'
    expect(internalReferences(text).map((ref) => ref.path)).toEqual(['art:39', 'art:103-B', 'art:7'])
  })

  it('returns offsets that cut the reference out of the text', () => {
    const text = 'nos termos do art. 37 desta Constituição'
    const [ref] = internalReferences(text)
    expect(text.slice(ref.start, ref.end)).toBe('art. 37')
  })
})

describe('provisionName', () => {
  it('names nested paths the way the text cites them', () => {
    expect(provisionName('art:103-B/par:4/inc:I')).toBe('Art. 103-B, § 4º, I')
    expect(provisionName('art:5/par:unico')).toBe('Art. 5º, parágrafo único')
    expect(provisionName('art:37/inc:XVI/ali:a')).toBe('Art. 37, XVI, a)')
  })
})

describe('termPattern', () => {
  it('destaca termos acentuados a partir da consulta dobrada', () => {
    const pattern = termPattern('relatorios Ação')!
    expect('Os relatórios e a ação'.match(pattern)).toEqual(['relatórios', 'ação'])
    expect(termPattern('de')).toBeNull()
  })
})
