import { describe, expect, it } from 'vitest'
import { boundText, coverageText, matches, normalize } from '../src/format'
import { href, parseHash } from '../src/router'
import { type FindingSummary } from '../src/data'
import { caseTitle } from '../src/pages/cases'

describe('coverageText (Q18)', () => {
  it('never invents a percentage without a known denominator', () => {
    const text = coverageText({ stage: 'collection', completed: 3, total: null, unit: 'documentos' })
    expect(text).toBe('3 documentos · denominador desconhecido')
    expect(text).not.toContain('%')
  })

  it('handles zero totals and rounds down', () => {
    expect(coverageText({ stage: 'analysis', completed: 0, total: 0, unit: 'candidatos' })).toBe('0 de 0 candidatos')
    expect(coverageText({ stage: 'formalization', completed: 6, total: 16, unit: 'dispositivos' })).toBe('6 de 16 dispositivos (37%)')
  })
})

describe('search normalization', () => {
  it('ignores accents and case without changing the source text', () => {
    const text = 'Os relatórios anteriores permanecem VÁLIDOS'
    expect(normalize(text)).toBe('os relatorios anteriores permanecem validos')
    expect(matches('relatorios validos', text)).toBe(true)
    expect(matches('relatórios revogados', text)).toBe(false)
  })
})

describe('validity bounds', () => {
  it('labels open and unknown bounds', () => {
    expect(boundText('open')).toBe('em aberto')
    expect(boundText('unknown')).toBe('desconhecida')
    expect(boundText('2020-01-02')).toBe('02/01/2020')
  })
})

describe('hash router', () => {
  it('parses paths and query from the hash', () => {
    const location = parseHash('#/norms/nm_1?p=art:1')
    expect(location.path).toBe('/norms/nm_1')
    expect(location.query.get('p')).toBe('art:1')
    expect(parseHash('').path).toBe('/')
  })

  it('omits empty query values', () => {
    expect(href('/findings', { q: '', status: 'proof_verified' })).toBe('#/findings?status=proof_verified')
    expect(href('/findings', {})).toBe('#/findings')
  })
})

describe('caseTitle (ADR-009)', () => {
  const summary = (id: string, title: string, type: string) =>
    ({ id, title, type, logical_status: 'candidate', semantic_status: 'draft', legal_status: 'not_assessed', as_of: null, norms: [] }) as unknown as FindingSummary

  it('keeps the code of a formal case and shortens a candidate to the start of its id', () => {
    expect(caseTitle(summary('fd_1', 'Q01 — Prazo de recurso', 'direct'))).toBe('Q01')
    expect(caseTitle(summary('fd_e951108cee6bdf96a08e', 'Quando o paciente do habeas corpus é Ministro de Estado…', 'competence'))).toBe('e95110')
  })
})
