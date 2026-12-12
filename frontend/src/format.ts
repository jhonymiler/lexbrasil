import type { Bound, Coverage } from './data'

type Tone = 'verified' | 'conflict' | 'candidate' | 'unknown' | 'primary' | 'constitution'

export const logicalStatus: Record<string, { label: string; tone: Tone; help: string }> = {
  candidate: { label: 'Candidato', tone: 'unknown', help: 'Ainda não analisado pelo solver.' },
  context_infeasible: { label: 'Contexto impossível', tone: 'unknown', help: 'As premissas de fato não podem ocorrer juntas; não há conflito a examinar.' },
  satisfiable_in_scope: { label: 'Satisfatível no escopo', tone: 'primary', help: 'Existe forma de cumprir todas as regras no contexto analisado.' },
  smt_unsat: { label: 'UNSAT no SMT, sem prova', tone: 'candidate', help: 'O solver não achou forma de cumprir; falta a prova Lean.' },
  proof_failed: { label: 'Prova rejeitada', tone: 'conflict', help: 'A prova Lean não passou no portão de verificação.' },
  proof_verified: { label: 'Prova Lean verificada', tone: 'verified', help: 'Impossibilidade de cumprimento provada sob as premissas formais declaradas.' },
  unknown: { label: 'Indeterminado', tone: 'unknown', help: 'Tempo esgotado ou resposta desconhecida do solver.' },
}

export const semanticStatus: Record<string, string> = {
  draft: 'Não revisado',
  reviewed: 'Revisado',
  disputed: 'Contestado',
  rejected: 'Rejeitado',
}

export const legalStatus: Record<string, string> = {
  not_assessed: 'Não avaliado',
  possible_resolution: 'Resolução possível',
  resolved_by_precedence: 'Resolvido por precedência',
  disputed: 'Controvertido',
  judicial_decision_linked: 'Decisão judicial vinculada',
}

export const publication: Record<string, string> = {
  private: 'Privado',
  public_conditional: 'Público condicional',
  public_reviewed: 'Público revisado',
  withdrawn: 'Retirado',
}

export const findingType: Record<string, string> = {
  direct: 'Direto',
  chained: 'Encadeado',
  temporal: 'Temporal',
  numeric: 'Numérico',
  circular_dependency: 'Dependência circular',
  competence: 'Competência',
  gap_candidate: 'Lacuna candidata',
  principle_tension: 'Tensão de princípios',
}

/** Papel de cada dispositivo num candidato do passo 1. */
export const sideRole: Record<string, string> = {
  obligation: 'Obrigação',
  permission: 'Permissão',
  prohibition: 'Proibição',
  deadline: 'Prazo',
  competence: 'Competência',
}

export const methodLabel = (method: string) =>
  method.startsWith('lexical-candidates')
    ? 'Semelhança de texto, sem IA'
    : method.startsWith('ai-investigation')
      ? 'Investigação por IA com contestador'
      : method

export const challengeVerdict: Record<string, string> = {
  sustained: 'Mantida pelo contestador (IA)',
  refuted: 'Refutada pelo contestador (IA)',
  uncertain: 'Incerta para o contestador (IA)',
}

export const modality: Record<string, string> = {
  obligation: 'Obrigação',
  prohibition: 'Proibição',
  weak_permission: 'Permissão fraca',
  strong_permission: 'Permissão forte',
  constitutive: 'Constitutiva',
  unsupported: 'Não suportada',
}

export const stage: Record<Coverage['stage'], string> = {
  collection: 'Coleta',
  formalization: 'Formalização',
  analysis: 'Análise',
  review: 'Revisão',
}

/** Nunca inventa porcentagem: sem denominador conhecido, diz isso (Q18). */
export function coverageText(coverage: Coverage): string {
  const n = new Intl.NumberFormat('pt-BR')
  if (coverage.total === null) return `${n.format(coverage.completed)} ${coverage.unit} · denominador desconhecido`
  if (coverage.total === 0) return `0 de 0 ${coverage.unit}`
  const percent = Math.floor((coverage.completed / coverage.total) * 100)
  return `${n.format(coverage.completed)} de ${n.format(coverage.total)} ${coverage.unit} (${percent}%)`
}

export function boundText(bound: Bound): string {
  if (bound === 'open') return 'em aberto'
  if (bound === 'unknown') return 'desconhecida'
  return formatDate(bound)
}

export function formatDate(iso: string): string {
  const [year, month, day] = iso.slice(0, 10).split('-')
  return day && month && year ? `${day}/${month}/${year}` : iso
}

/** Busca sem acentos e sem caixa, sem alterar o texto legal exibido. */
export function normalize(text: string): string {
  return text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()
}

export function matches(query: string, ...fields: (string | null | undefined)[]): boolean {
  const terms = normalize(query).split(/\s+/).filter(Boolean)
  const haystack = normalize(fields.filter(Boolean).join(' '))
  return terms.every((term) => haystack.includes(term))
}

/** Tipo de norma pelo segmento da URN LexML (ou o tipo do fixture). */
export const normType: Record<string, string> = {
  constituicao: 'Constituição',
  'ato.disposicoes.constitucionais.transitorias': 'ADCT',
  'emenda.constitucional': 'Emenda Constitucional',
  'emenda.constitucional.revisao': 'Emenda Constitucional de Revisão',
  'lei.complementar': 'Lei Complementar',
  lei: 'Lei Ordinária',
  'decreto.lei': 'Decreto-Lei',
  'medida.provisoria': 'Medida Provisória',
  decreto: 'Decreto',
  'decreto.legislativo': 'Decreto Legislativo',
  norma_sintetica: 'Norma sintética',
}

export const versionType: Record<string, string> = {
  Original_Version: 'Texto original',
  Text_Change_Version: 'Nova redação',
  Insertion_Version: 'Inclusão',
  Insertion_By_Moviment_Version: 'Inclusão por reposicionamento',
  Renumbering_Version: 'Renumeração',
  Court_Decision_Version: 'Decisão judicial',
  Text_Rectification_Version: 'Retificação',
  Text_Indirect_Change_Version: 'Alteração indireta',
  Text_Restoration_Version: 'Texto restabelecido',
  Reinsertion_Version: 'Reinclusão',
  Applicability_Suppression_Version: 'Aplicabilidade suprimida',
}

export function versionTypeText(type: string | undefined): string {
  if (!type) return 'Versão'
  return type
    .split(',')
    .map((token) => versionType[token.trim()] ?? token.trim())
    .join(' · ')
}

/** Link público de uma URN LexML no normas.leg.br. */
export function normasUrl(urn: string): string {
  return `https://normas.leg.br/?urn=${urn}`
}

export const count = new Intl.NumberFormat('pt-BR')

export const normTypePlural: Record<string, string> = {
  constituicao: 'Constituição Federal',
  'ato.disposicoes.constitucionais.transitorias': 'ADCT',
  'emenda.constitucional': 'Emendas Constitucionais',
  'emenda.constitucional.revisao': 'Emendas de Revisão',
  'lei.complementar': 'Leis Complementares',
  lei: 'Leis Ordinárias',
  'decreto.lei': 'Decretos-Leis',
  'medida.provisoria': 'Medidas Provisórias',
  decreto: 'Decretos',
  'decreto.legislativo': 'Decretos Legislativos',
  norma_sintetica: 'Normas sintéticas',
}

/** Rótulo do tipo; decisões do STF que deram redação a dispositivos chegam como `acordao;adi` etc. */
export const typeLabel = (type: string) => normType[type] ?? (type.startsWith('acordao') ? `Decisão do STF (${type.split(';')[1]?.toUpperCase() ?? ''})` : type)
export const typePlural = (type: string) => normTypePlural[type] ?? (type.startsWith('acordao') ? `Decisões do STF (${type.split(';')[1]?.toUpperCase() ?? ''})` : type)

export const typeShort: Record<string, string> = {
  constituicao: 'Constituição',
  'ato.disposicoes.constitucionais.transitorias': 'ADCT',
  'emenda.constitucional': 'Emendas',
  'lei.complementar': 'Leis compl.',
  lei: 'Leis',
  norma_sintetica: 'Sintéticas',
}

const abbreviation: Record<string, string> = {
  'emenda.constitucional': 'EC',
  'emenda.constitucional.revisao': 'ECR',
  'lei.complementar': 'LC',
  lei: 'Lei',
  'decreto.lei': 'DL',
  'medida.provisoria': 'MP',
  decreto: 'Decreto',
}

/** Nome curto para rótulos de grafo e listas: "EC 19/1998", "Lei 8.069/1990", "CF", "ADCT". */
export function shortName(type: string, title: string, year?: string | null): string {
  if (type === 'constituicao') return 'CF'
  if (type === 'ato.disposicoes.constitucionais.transitorias') return 'ADCT'
  const number = title.match(/nº\s*([\d.]+(?:-[A-Z])?)/i)?.[1]
  const prefix = abbreviation[type]
  if (!prefix || !number) return title.length > 28 ? `${title.slice(0, 26)}…` : title
  return year ? `${prefix} ${number}/${year}` : `${prefix} ${number}`
}
