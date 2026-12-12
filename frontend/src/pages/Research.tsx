import { type PointerEvent, type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { type Candidate, type Finding, type FindingSummary, type NormDocument, loadFinding, loadNorm, loadOverview, loadStats } from '../data'
import { challengeVerdict, logicalStatus, methodLabel, modality, normasUrl, sideRole } from '../format'
import { Ico } from '../icons'
import { groups, provisionName } from '../provisions'
import { go, href } from '../router'
import { type SearchHit, fold, search, tokens } from '../search'
import { Load, copyText, download, useStored, useUi } from '../ui'
import { ProofBlock, caseTitle, pairOf, statusClass, statusLabel } from './cases'

type Side = 'a' | 'b'
type Ref = { normId: string; path: string }
type Paragraph = { text: string; label?: string; key: boolean }
type DocView = { title: string; subtitle: string; heading: string; paragraphs: Paragraph[]; link?: string; source: string; reader: string }
type Evidence = { category: string; a: string; b: string; why: string }
type Model = {
  key: string
  title: string
  summary: string
  status?: string
  docs: Record<Side, DocView>
  items: Evidence[]
  /** Marca: devolve o índice da evidência para cada trecho do texto que deve ser destacado. */
  marks: (side: Side, text: string) => { start: number; end: number; evidence: number }[]
  steps: [string, string, string, string]
  finding: Finding | null
}

const STORE = 'lexbrasil.notes.v2'

export function Research({ caseId }: { caseId?: string }) {
  return (
    <Load load={() => Promise.all([loadOverview(), loadStats()])} id="research">
      {([overview, stats]) => {
        const fallback: [Ref, Ref] | null =
          stats.most_amended.length >= 2 ? [stats.most_amended[0], stats.most_amended[1]].map((change) => ({ normId: change.norm_id, path: change.path })) as [Ref, Ref] : null
        return <Station key={caseId ?? 'free'} caseId={caseId} findings={overview.findings} fallback={fallback} />
      }}
    </Load>
  )
}

function Station({ caseId, findings, fallback }: { caseId?: string; findings: FindingSummary[]; fallback: [Ref, Ref] | null }) {
  const [pair, setPair] = useState<[Ref, Ref] | null>(fallback)
  const id = caseId ?? null
  const load = async (): Promise<Model | null> => {
    if (id) return findingModel(await loadFinding(id))
    if (!pair) return null
    const [a, b] = await Promise.all([loadNorm(pair[0].normId), loadNorm(pair[1].normId)])
    return freeModel(a, pair[0].path, b, pair[1].path)
  }
  return (
    <section className="panel research" id="research" aria-label="Estação de investigação">
      <Load load={load} id={id ?? `${pair?.[0].normId}${pair?.[0].path}${pair?.[1].normId}${pair?.[1].path}`}>
        {(model) => <Workspace model={model} findings={findings} caseId={id} pair={pair} onPair={setPair} />}
      </Load>
    </section>
  )
}

function articleOf(doc: NormDocument, path: string): Paragraph[] {
  const group = groups(doc.provisions).find((item) => item.key === path.split('/')[0])
  return (group?.items ?? []).map((item) => ({ text: item.text, label: item.path === group?.head.path ? undefined : item.label, key: item.path === path }))
}

/** Candidato sem IR (ADR-009): os dispositivos citados, o trecho de cada um e, no passo 2, a hipótese e a contestação. */
async function candidateModel(finding: Finding, candidate: Candidate): Promise<Model> {
  const sides = [candidate.sides[0], candidate.sides[1] ?? candidate.sides[0]]
  const docs = await Promise.all(sides.map((side) => loadNorm(side.norm_id).catch(() => null)))
  const role = (index: number) => {
    const value = sides[index].role
    return value ? (sideRole[value] ?? value) : 'Dispositivo citado'
  }
  const view = (index: number): DocView => {
    const side = sides[index]
    const doc = docs[index]
    return {
      title: `${side.norm_title} · ${provisionName(side.path)}`,
      subtitle: role(index),
      heading: provisionName(side.path),
      paragraphs: doc ? articleOf(doc, side.path) : [{ text: side.excerpt, key: true }],
      link: doc?.norm.urn ? normasUrl(doc.norm.urn) : undefined,
      source: doc?.norm.synthetic ? 'Norma sintética de teste' : 'normas.leg.br',
      reader: `/norms/${side.norm_id}/p/${side.path}`,
    }
  }
  const items: Evidence[] = [
    { category: 'Trecho citado', a: sides[0].excerpt, b: sides[1].excerpt, why: 'Trecho exato de cada dispositivo que formou o par, conferido no texto armazenado.' },
    { category: 'Papel', a: role(0), b: role(1), why: methodLabel(candidate.method) + (candidate.score === null ? '.' : ` · semelhança ${candidate.score.toFixed(2).replace('.', ',')}.`) },
  ]
  if (candidate.hypothesis?.summary) {
    items.push({ category: 'Hipótese da IA', a: candidate.hypothesis.summary, b: (candidate.hypothesis.exceptions ?? []).join(' ') || '—', why: candidate.hypothesis.reasoning ?? 'Texto escrito por IA, não revisado.' })
  }
  if (candidate.challenge) {
    items.push({ category: 'Contestação da IA', a: challengeVerdict[candidate.challenge.verdict] ?? candidate.challenge.verdict, b: '—', why: candidate.challenge.summary })
  }
  return {
    key: finding.id,
    title: finding.title,
    summary: `Possível divergência não revisada por pessoa · ${methodLabel(candidate.method)}. Não é conclusão de conflito.`,
    status: finding.logical_status,
    docs: { a: view(0), b: view(1) },
    items,
    marks: (side, text) => {
      const excerpt = sides[side === 'a' ? 0 : 1].excerpt
      const at = excerpt ? text.indexOf(excerpt) : -1
      return at >= 0 ? [{ start: at, end: at + excerpt.length, evidence: 0 }] : []
    },
    steps: [methodLabel(candidate.method), `A: ${role(0)}`, `B: ${role(1)}`, candidate.challenge ? (challengeVerdict[candidate.challenge.verdict] ?? candidate.challenge.verdict) : 'Não revisado'],
    finding,
  }
}

async function findingModel(finding: Finding): Promise<Model> {
  if (finding.candidate) return candidateModel(finding, finding.candidate)
  const [a, b] = pairOf(finding)
  const rules = [a, b ?? a]
  const docs = await Promise.all(rules.map((rule) => loadNorm(rule.provision.norm_id).catch(() => null)))
  const view = (index: number): DocView => {
    const rule = rules[index]
    const doc = docs[index]
    return {
      title: `${rule.provision.norm_title} · ${rule.provision.label}`,
      subtitle: `${modality[rule.ir.modality] ?? rule.ir.modality} · regra ${rule.ir.rule_id}`,
      heading: rule.provision.label,
      paragraphs: doc ? articleOf(doc, rule.provision.path) : [{ text: rule.provision.text, key: true }],
      link: doc?.norm.urn ? normasUrl(doc.norm.urn) : undefined,
      source: doc?.norm.synthetic ? 'Norma sintética de teste' : 'normas.leg.br',
      reader: `/norms/${rule.provision.norm_id}/p/${rule.provision.path}`,
    }
  }
  const field = (name: 'actor' | 'action' | 'object', category: string): Evidence => {
    const [x, y] = [String(rules[0].ir[name] ?? '—'), String(rules[1].ir[name] ?? '—')]
    return { category, a: x, b: y, why: x === y ? 'Igual nas duas regras da IR: a sobreposição depende disso.' : 'Diferente na IR: as regras podem não incidir sobre o mesmo caso.' }
  }
  const spans = rules.map((rule) => String((rule.ir.source_span as { text?: string } | undefined)?.text ?? ''))
  const [ma, mb] = rules.map((rule) => modality[rule.ir.modality] ?? rule.ir.modality)
  const scenario = Object.entries(finding.scenario ?? {})
    .filter(([, value]) => value === true)
    .map(([fact]) => fact)
  return {
    key: finding.id,
    title: `${caseTitle(finding)} · ${finding.title.split(' — ').slice(1).join(' — ') || finding.title}`,
    summary: `${logicalStatus[finding.logical_status]?.help ?? ''}`,
    status: finding.logical_status,
    docs: { a: view(0), b: view(1) },
    items: [
      { category: 'Trecho formalizado', a: spans[0], b: spans[1], why: 'Texto que a representação formal (IR) de cada regra cobre, conferido no dispositivo.' },
      { category: 'Modalidade', a: ma, b: mb, why: ma === mb ? 'Mesma modalidade nas duas regras.' : `${ma} × ${mb} sobre condutas que podem coincidir.` },
      field('actor', 'Sujeito'),
      field('action', 'Ação'),
      field('object', 'Objeto'),
    ],
    marks: (side, text) => {
      const span = spans[side === 'a' ? 0 : 1]
      const at = span ? text.indexOf(span) : -1
      return at >= 0 ? [{ start: at, end: at + span.length, evidence: 0 }] : []
    },
    steps: [
      scenario.length ? `Cenário: ${scenario.join(', ')}` : 'Cenário do caso',
      `${ma}: ${rules[0].ir.action}`,
      `${mb}: ${rules[1].ir.action}`,
      statusLabel(finding.logical_status),
    ],
    finding,
  }
}

function freeModel(a: NormDocument, pathA: string, b: NormDocument, pathB: string): Model {
  const view = (doc: NormDocument, path: string): DocView => {
    const provision = doc.provisions.find((item) => item.path === path)
    return {
      title: `${doc.norm.title} · ${provisionName(path)}`,
      subtitle: (provision?.source_locator.context ?? []).at(-1) ?? 'Dispositivo vigente',
      heading: provisionName(path),
      paragraphs: articleOf(doc, path),
      link: doc.norm.urn ? normasUrl(doc.norm.urn) : undefined,
      source: doc.norm.synthetic ? 'Norma sintética de teste' : 'normas.leg.br',
      reader: `/norms/${doc.norm.id}/p/${path}`,
    }
  }
  const docs = { a: view(a, pathA), b: view(b, pathB) }
  const words = (side: Side) => new Set(tokens(docs[side].paragraphs.map((paragraph) => paragraph.text).join(' ')).filter((term) => term.length >= 5))
  const left = words('a')
  const shared = [...words('b')].filter((term) => left.has(term)).sort((x, y) => y.length - x.length).slice(0, 6)
  const index = new Map(shared.map((term, i) => [term, i]))
  // Rótulo com a grafia do texto (acentos), não a forma normalizada usada na comparação.
  const spelling = new Map<string, string>()
  for (const paragraph of docs.a.paragraphs) for (const word of paragraph.text.match(/[\p{L}\p{N}]+/gu) ?? []) if (!spelling.has(fold(word))) spelling.set(fold(word), word.toLowerCase())
  return {
    key: `free:${a.norm.id}${pathA}|${b.norm.id}${pathB}`,
    title: `${docs.a.heading} × ${docs.b.heading}`,
    summary: 'Comparação textual livre entre dois dispositivos vigentes. Não há formalização nem análise do solver nesta comparação.',
    docs,
    items: shared.map((term) => ({ category: spelling.get(term) ?? term, a: spelling.get(term) ?? term, b: spelling.get(term) ?? term, why: 'Termo (sem acentos) presente nos dois dispositivos.' })),
    marks: (_side, text) => {
      const found: { start: number; end: number; evidence: number }[] = []
      for (const match of text.matchAll(/[\p{L}\p{N}]+/gu)) {
        const evidence = index.get(fold(match[0]))
        if (evidence !== undefined) found.push({ start: match.index, end: match.index + match[0].length, evidence })
      }
      return found
    },
    steps: [`${shared.length} termo(s) em comum`, `Texto A: ${docs.a.heading}`, `Texto B: ${docs.b.heading}`, 'Comparação textual, sem análise formal'],
    finding: null,
  }
}

const initialPositions = () => [
  { x: 130, y: 110 },
  { x: 378, y: 55 },
  { x: 378, y: 165 },
  { x: 650, y: 110 },
]

function Workspace({ model, findings, caseId, pair, onPair }: { model: Model | null; findings: FindingSummary[]; caseId: string | null; pair: [Ref, Ref] | null; onPair: (pair: [Ref, Ref]) => void }) {
  const { toast, modal } = useUi()
  const [view, setView] = useState<'full' | 'focus' | 'plain'>('full')
  const [sync, setSync] = useState(true)
  const [linked, setLinked] = useState(true)
  const [evidence, setEvidence] = useState(model?.finding ? 0 : -1)
  const [step, setStep] = useState(0)
  const [positions, setPositions] = useState(initialPositions)
  const [expanded, setExpanded] = useState(false)
  const [unchecked, setUnchecked] = useState<Set<string>>(new Set())
  const [notes, setNotes] = useStored<Record<string, string>>(STORE, {})
  const [draft, setDraft] = useState(model ? (notes[model.key] ?? '') : '')
  const [noteStatus, setNoteStatus] = useState(model && notes[model.key] ? 'Anotação carregada' : 'Nenhuma anotação salva')
  const guard = useRef(false)
  const scrolls = { a: useRef<HTMLDivElement>(null), b: useRef<HTMLDivElement>(null) }

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setExpanded(false)
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [])

  const choose = (index: number, scroll = false) => {
    setEvidence(index)
    if (linked && index >= 0) setStep(index === 0 ? 0 : 1)
    if (!scroll) return
    for (const side of ['a', 'b'] as Side[]) {
      const box = scrolls[side].current
      const mark = box?.querySelector<HTMLElement>(`[data-evidence="${index}"]`)
      if (box && mark) {
        guard.current = true
        box.scrollTop += mark.getBoundingClientRect().top - box.getBoundingClientRect().top - 65
        requestAnimationFrame(() => (guard.current = false))
      }
    }
  }
  const chooseStep = (index: number) => {
    const next = Math.min(3, Math.max(0, index))
    if (linked && next < 3 && model?.items.length) choose(next === 0 ? 0 : Math.min(1, model.items.length - 1), true)
    setStep(next)
  }
  const onScroll = (side: Side) => {
    if (!sync || guard.current) return
    const from = scrolls[side].current
    const to = scrolls[side === 'a' ? 'b' : 'a'].current
    if (!from || !to) return
    guard.current = true
    to.scrollTop = (from.scrollTop / Math.max(1, from.scrollHeight - from.clientHeight)) * (to.scrollHeight - to.clientHeight)
    requestAnimationFrame(() => (guard.current = false))
  }

  const render = (side: Side, text: string): ReactNode[] => {
    if (!model || view === 'plain') return [text]
    const out: ReactNode[] = []
    let last = 0
    for (const mark of model.marks(side, text)) {
      out.push(text.slice(last, mark.start))
      out.push(
        <mark
          key={mark.start}
          role="button"
          tabIndex={0}
          data-evidence={mark.evidence}
          className={`evidence-mark${mark.evidence === evidence ? ' chosen' : ''}`}
          onClick={() => choose(mark.evidence, true)}
          onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), choose(mark.evidence, true))}
        >
          {text.slice(mark.start, mark.end)}
        </mark>,
      )
      last = mark.end
    }
    out.push(text.slice(last))
    return out
  }

  const doc = (side: Side) => {
    if (!model) return null
    const d = model.docs[side]
    const visible = d.paragraphs.filter((paragraph) => view !== 'focus' || paragraph.key || model.marks(side, paragraph.text).length)
    const plainText = d.paragraphs.map((paragraph) => `${paragraph.label ? `${paragraph.label} ` : ''}${paragraph.text}`).join('\n\n')
    return (
      <article className={`legal-doc ${side}`} key={side}>
        <div className="doc-head">
          <div>
            <strong>{d.title}</strong>
            <small>{d.subtitle}</small>
          </div>
          <div className="doc-tools">
            <a className="iconbtn" href={href(d.reader)} title="Abrir na Biblioteca" aria-label={`Abrir texto ${side.toUpperCase()} na Biblioteca`}>
              <Ico name="file" />
            </a>
            <button type="button" className="iconbtn" title="Copiar texto" aria-label={`Copiar texto ${side.toUpperCase()}`} onClick={() => copyText(plainText, toast)}>
              <Ico name="copy" />
            </button>
            <button
              type="button"
              className="iconbtn"
              title="Abrir texto completo"
              aria-label={`Abrir texto ${side.toUpperCase()} completo`}
              onClick={() =>
                modal(
                  d.title,
                  <>
                    <div className={`legal-doc ${side}`}>
                      <div className="doc-scroll" style={{ height: 'auto', maxHeight: '65vh' }}>
                        {d.paragraphs.map((paragraph, i) => (
                          <p key={i}>
                            {paragraph.label && <b>{paragraph.label} </b>}
                            {paragraph.text}
                          </p>
                        ))}
                      </div>
                    </div>
                    <p className="comparison-note">Fonte: {d.source}.</p>
                  </>,
                )
              }
            >
              <Ico name="expand" />
            </button>
          </div>
        </div>
        <div className="doc-scroll" id={`doc-${side}`} ref={scrolls[side]} tabIndex={0} onScroll={() => onScroll(side)}>
          <p className="doc-intro">{side === 'a' ? 'Dispositivo de referência A' : 'Dispositivo relacionado B'}</p>
          <h4>{d.heading}</h4>
          {visible.map((paragraph, i) => (
            <p key={i} className={paragraph.key || model.marks(side, paragraph.text).length ? undefined : 'context'}>
              {paragraph.label && <strong>{paragraph.label} </strong>}
              {render(side, paragraph.text)}
            </p>
          ))}
        </div>
        <div className="doc-footer">
          <span>
            Fonte:{' '}
            <b>
              {d.link ? (
                <a href={d.link} target="_blank" rel="noopener noreferrer">
                  {d.source} ↗
                </a>
              ) : (
                d.source
              )}
            </b>
          </span>
          <span>{model.items.length} evidências</span>
        </div>
      </article>
    )
  }

  const item = model?.items[evidence]
  const finding = model?.finding ?? null
  const run = finding ? (finding.smt.compliance ?? finding.smt.context) : undefined
  const core = new Set(run?.output.core ?? [])
  const removed = [...unchecked]
  const pointer = useLocalGraph(positions, setPositions, chooseStep)

  return (
    <div className={expanded ? 'panel research expanded' : undefined} style={expanded ? undefined : { display: 'contents' }}>
      <div className="research-head">
        <div>
          <div className="eyebrow">Laboratório de evidências{finding ? '' : ' · comparação livre'}</div>
          <h2>Estação de investigação</h2>
          <p>Explore os dispositivos, as premissas e os caminhos que sustentam cada hipótese.</p>
        </div>
        <div className="research-actions">
          <button
            type="button"
            className="secondary"
            id="researchExport"
            disabled={!model}
            onClick={() => model && download(`lexbrasil-investigacao-${model.key.replace(/[^\w-]+/g, '_')}.json`, { case: finding ?? pair, evidence: model.items, assumptions_removed: removed, notes: draft })}
          >
            Exportar investigação
          </button>
          <button type="button" className="secondary" id="researchExpand" aria-pressed={expanded} onClick={() => setExpanded(!expanded)}>
            {expanded ? 'Fechar expansão' : 'Expandir estação'}
          </button>
        </div>
      </div>
      <div className="research-toolbar">
        <div>
          <label htmlFor="researchCase">Caso selecionado</label>
          <select id="researchCase" value={caseId ?? ''} onChange={(event) => go(event.target.value ? `/findings/${event.target.value}` : '/investigation')}>
            <option value="">Comparação livre de dispositivos</option>
            {findings.map((summary) => (
              <option key={summary.id} value={summary.id}>
                {caseTitle(summary)} · {statusLabel(summary.logical_status)}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label htmlFor="researchView">Visualização dos textos</label>
          <select id="researchView" value={view} onChange={(event) => setView(event.target.value as typeof view)}>
            <option value="full">Contexto completo</option>
            <option value="focus">Somente trechos relevantes</option>
            <option value="plain">Texto sem destaques</option>
          </select>
        </div>
        <div className="research-toggles">
          <label>
            <input id="syncScroll" type="checkbox" checked={sync} onChange={(event) => setSync(event.target.checked)} /> Rolagem sincronizada
          </label>
          <label>
            <input id="linkHighlights" type="checkbox" checked={linked} onChange={(event) => setLinked(event.target.checked)} /> Vincular evidências
          </label>
        </div>
        <button
          type="button"
          className="secondary"
          id="researchReset"
          onClick={() => {
            setEvidence(-1)
            setStep(0)
            setPositions(initialPositions())
            setView('full')
            setUnchecked(new Set())
          }}
        >
          Limpar seleção
        </button>
      </div>
      {!caseId && pair && (
        <div className="research-toolbar">
          <Picker label="Dispositivo A" onPick={(ref) => onPair([ref, pair[1]])} />
          <Picker label="Dispositivo B" onPick={(ref) => onPair([pair[0], ref])} />
        </div>
      )}
      {!model ? (
        <div className="research-summary">
          <p>Não há dispositivos com histórico neste snapshot para iniciar uma comparação. Use a busca nos campos acima.</p>
        </div>
      ) : (
        <>
          <div id="researchSummary" className="research-summary">
            <div>
              <h3>{model.title}</h3>
              <p>{model.summary}</p>
              {model.finding?.candidate && (
                <ul className="limitations">
                  {model.finding.limitations.map((limitation) => (
                    <li key={limitation}>{limitation}</li>
                  ))}
                </ul>
              )}
            </div>
            {model.status ? <span className={statusClass(model.status)}>{statusLabel(model.status)}</span> : <span className="status mid">Sem análise formal</span>}
            {model.finding && model.finding.semantic_status !== 'reviewed' && (
              <span className="status mid" data-testid="unreviewed">
                Não revisado
              </span>
            )}
          </div>
          <div id="evidenceTabs" className="evidence-tabs">
            {model.items.map((entry, i) => (
              <button key={entry.category + i} type="button" data-evidence={i} className={i === evidence ? 'active' : undefined} aria-pressed={i === evidence} onClick={() => choose(i, true)}>
                <span>{i + 1}</span>
                {entry.category}
              </button>
            ))}
            {model.items.length === 0 && <p className="comparison-note">Nenhum termo significativo em comum entre os dois textos.</p>}
          </div>
          <div className="doc-compare" id="docCompare">
            {doc('a')}
            {doc('b')}
          </div>
          <div className="evidence-inspect" id="evidenceInspect" aria-live="polite">
            {item ? (
              <>
                <div>
                  <h4>Trecho A · {item.category}</h4>
                  <p>{item.a || '—'}</p>
                </div>
                <div>
                  <h4>Trecho B · {item.category}</h4>
                  <p>{item.b || '—'}</p>
                </div>
                <div className="detail">
                  <b>Por que importa:</b> {item.why}
                </div>
              </>
            ) : (
              <div className="detail" style={{ border: 0, padding: 0 }}>
                Selecione um trecho destacado ou uma categoria de evidência para examinar a relação.
              </div>
            )}
          </div>
          <div className="analysis-grid">
            <section className="analysis-panel">
              <div className="analysis-heading">
                <div>
                  <h3>Caminho da incompatibilidade</h3>
                  <p>Selecione ou arraste uma premissa para explorar suas conexões.</p>
                </div>
                <button type="button" className="secondary" id="localReset" onClick={() => (setPositions(initialPositions()), setStep(0))}>
                  Redefinir grafo
                </button>
              </div>
              <div id="localGraphWrap">
                <svg id="localGraph" viewBox="0 0 780 220" role="group" aria-label="Grafo de premissas interativo" {...pointer}>
                  <defs>
                    <marker id="logicArrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                      <path d="M0 0 L10 5 L0 10z" fill="#7888ab" />
                    </marker>
                  </defs>
                  {[
                    [0, 1],
                    [0, 2],
                    [1, 3],
                    [2, 3],
                  ].map(([i, j]) => {
                    const [a, b] = [positions[i], positions[j]]
                    const on = i === step || j === step
                    return (
                      <path
                        key={`${i}${j}`}
                        d={`M${a.x + 90} ${a.y} C${(a.x + b.x) / 2} ${a.y}, ${(a.x + b.x) / 2} ${b.y}, ${b.x - 90} ${b.y}`}
                        stroke={on ? '#465ba9' : '#aab6cc'}
                        strokeWidth={on ? 2.2 : 1.4}
                        fill="none"
                        markerEnd="url(#logicArrow)"
                      />
                    )
                  })}
                  {model.steps.map((label, i) => (
                    <LogicNode key={i} index={i} label={label} position={positions[i]} selected={step === i} onChoose={chooseStep} />
                  ))}
                </svg>
              </div>
              <div className="local-controls">
                <button type="button" id="localPrev" className="secondary" disabled={step === 0} onClick={() => chooseStep(step - 1)}>
                  ← Anterior
                </button>
                <span id="localStep" aria-live="polite">
                  {step + 1}/4 · {model.steps[step]}
                </span>
                <button type="button" id="localNext" className="secondary" disabled={step === 3} onClick={() => chooseStep(step + 1)}>
                  Próxima →
                </button>
              </div>
            </section>
            <section className="analysis-panel">
              <div className="analysis-heading">
                <div>
                  <h3>Teste de aplicabilidade</h3>
                  <p>Desmarque premissas para ver se a conclusão registrada ainda decorre delas.</p>
                </div>
              </div>
              <div id="assumptions">
                {run?.premises.map((premise) => (
                  <label className="assume" key={premise.name}>
                    <input
                      type="checkbox"
                      checked={!unchecked.has(premise.name)}
                      onChange={(event) => {
                        const next = new Set(unchecked)
                        if (event.target.checked) next.delete(premise.name)
                        else next.add(premise.name)
                        setUnchecked(next)
                      }}
                    />
                    <span>
                      {premise.lean}
                      <small>
                        {premise.role} · {premise.source}
                        {core.has(premise.name) ? ' · no núcleo UNSAT' : ''}
                      </small>
                    </span>
                  </label>
                )) ?? <p className="comparison-note">{finding ? 'Sem execução SMT registrada para este achado.' : 'Sem premissas formais: esta é uma comparação textual.'}</p>}
              </div>
              <Hypothesis finding={finding} removed={removed} core={core} />
            </section>
          </div>
          <div className="research-bottom">
            <section className="analysis-panel">
              <div className="analysis-heading">
                <div>
                  <h3>Demonstração formal</h3>
                  <p>Código Lean gerado da IR e aceito pelo portão, quando houver.</p>
                </div>
              </div>
              <div id="researchProof">
                {finding ? (
                  <ProofBlock finding={finding} />
                ) : (
                  <div className="proof">
                    <b>Prova formal</b>
                    <p>Comparação textual: não há formalização, solver nem prova.</p>
                  </div>
                )}
              </div>
            </section>
            <section className="analysis-panel">
              <div className="analysis-heading">
                <div>
                  <h3>Caderno de investigação</h3>
                  <p>Anotações locais, separadas dos dados de origem.</p>
                </div>
              </div>
              <textarea
                id="researchNotes"
                aria-label="Anotações da investigação"
                placeholder="Registre dúvidas, exceções ou interpretações alternativas..."
                value={draft}
                onChange={(event) => (setDraft(event.target.value), setNoteStatus('Alterações não salvas'))}
              />
              <div className="note-actions">
                <small id="noteStatus">{noteStatus}</small>
                <button type="button" className="secondary" id="saveNote" onClick={() => (setNotes({ ...notes, [model.key]: draft }), setNoteStatus('Anotação salva neste navegador'))}>
                  Salvar anotação
                </button>
              </div>
            </section>
          </div>
        </>
      )}
    </div>
  )
}

function Hypothesis({ finding, removed, core }: { finding: Finding | null; removed: string[]; core: Set<string> }) {
  if (!finding) {
    return (
      <div id="hypothesisResult" className="hypothesis-result neutral" aria-live="polite">
        <strong>Sem hipótese formal</strong>
        Divergências só existem depois de formalizadas em IR e analisadas pelo solver.
      </div>
    )
  }
  const result = statusLabel(finding.logical_status)
  if (!removed.length) {
    return (
      <div id="hypothesisResult" className={`hypothesis-result${finding.logical_status === 'proof_verified' || finding.logical_status === 'smt_unsat' ? '' : ' neutral'}`} aria-live="polite">
        <strong>{result}</strong>
        {logicalStatus[finding.logical_status]?.help}
        <br />
        <small>Resultado registrado do Z3{finding.proof?.verdict.result === 'verified' ? ' e prova Lean verificada' : ''}; desmarcar premissas aqui não executa o solver.</small>
      </div>
    )
  }
  const inCore = removed.filter((name) => core.has(name))
  return (
    <div id="hypothesisResult" className="hypothesis-result neutral" aria-live="polite">
      {core.size === 0 ? (
        <>
          <strong>Sem núcleo UNSAT registrado</strong>Não é possível dizer, sem nova execução do solver, se a conclusão se mantém sem {removed.join(', ')}.
        </>
      ) : inCore.length ? (
        <>
          <strong>Premissas insuficientes</strong>O núcleo UNSAT registrado usa {inCore.join(', ')}; sem essa premissa a conclusão deixa de decorrer do modelo.
        </>
      ) : (
        <>
          <strong>Conclusão mantida</strong>As premissas desmarcadas não fazem parte do núcleo UNSAT registrado.
        </>
      )}
    </div>
  )
}

function LogicNode({ index, label, position, selected, onChoose }: { index: number; label: string; position: { x: number; y: number }; selected: boolean; onChoose: (index: number) => void }) {
  const rows = ['']
  for (const word of label.split(' ')) {
    if ((rows.at(-1) + ' ' + word).length > 26 && rows.length < 2) rows.push(word)
    else rows[rows.length - 1] += (rows.at(-1) ? ' ' : '') + word
  }
  const end = index === 3
  return (
    <g className="logic-node" tabIndex={0} role="button" data-step={index} onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), onChoose(index))}>
      {/* title, não aria-label: o nome acessível precisa conter o texto visível (WCAG 2.5.3) e o rótulo pode estar truncado. */}
      <title>{`${['Contexto', 'Premissa A', 'Premissa B', 'Conclusão'][index]}: ${label}`}</title>
      <rect x={position.x - 90} y={position.y - 27} width="180" height="54" rx="6" fill={end ? '#fbf0f3' : selected ? '#e8edf9' : '#fff'} stroke={end ? '#bc6076' : selected ? '#4e66b1' : '#b9c6dc'} strokeWidth={selected ? 2 : 1.1} />
      <text x={position.x} y={position.y - 9} textAnchor="middle" fontSize="9" fontWeight="700" fill={end ? '#a34057' : '#6b7996'}>
        {['CONTEXTO', 'PREMISSA A', 'PREMISSA B', 'CONCLUSÃO'][index]}
      </text>
      {rows.map((line, j) => (
        <text key={j} x={position.x} y={position.y + 7 + j * 13} textAnchor="middle" fontSize="11" fontWeight="600" fill={end ? '#943b51' : '#2c3d62'}>
          {line.length > 30 ? `${line.slice(0, 29)}…` : line}
        </text>
      ))}
    </g>
  )
}

/** Arrastar premissas no grafo local; clique sem arraste escolhe a etapa (como no template). */
function useLocalGraph(positions: { x: number; y: number }[], setPositions: (next: { x: number; y: number }[]) => void, onChoose: (index: number) => void) {
  const drag = useRef<{ i: number; x: number; y: number; ox: number; oy: number; moved: boolean } | null>(null)
  const latest = useRef(positions)
  latest.current = positions
  return useMemo(
    () => ({
      onPointerDown: (event: PointerEvent<SVGSVGElement>) => {
        const node = (event.target as Element).closest<SVGGElement>('[data-step]')
        if (!node) return
        event.preventDefault()
        const i = Number(node.dataset.step)
        drag.current = { i, x: event.clientX, y: event.clientY, ox: latest.current[i].x, oy: latest.current[i].y, moved: false }
        event.currentTarget.setPointerCapture(event.pointerId)
      },
      onPointerMove: (event: PointerEvent<SVGSVGElement>) => {
        const d = drag.current
        if (!d) return
        const scale = event.currentTarget.getBoundingClientRect().width / 780 || 1
        const dx = (event.clientX - d.x) / scale
        const dy = (event.clientY - d.y) / scale
        if (Math.hypot(dx, dy) > 4) d.moved = true
        if (d.moved) setPositions(latest.current.map((p, j) => (j === d.i ? { x: Math.min(690, Math.max(90, d.ox + dx)), y: Math.min(193, Math.max(27, d.oy + dy)) } : p)))
      },
      onPointerUp: () => {
        const d = drag.current
        drag.current = null
        if (d && !d.moved) onChoose(d.i)
      },
      onPointerCancel: () => (drag.current = null),
    }),
    [setPositions, onChoose],
  )
}

function Picker({ label, onPick }: { label: string; onPick: (ref: Ref) => void }) {
  const [query, setQuery] = useState('')
  const [hits, setHits] = useState<SearchHit[]>([])
  useEffect(() => {
    if (!query.trim()) return setHits([])
    let active = true
    const timer = setTimeout(() => search(query, 8).then((result) => active && setHits(result.filter((hit) => hit.kind === 'provision')), () => {}), 200)
    return () => {
      active = false
      clearTimeout(timer)
    }
  }, [query])
  const id = `pick-${label.replace(/\W+/g, '')}`
  return (
    <div style={{ flex: '1 1 260px', position: 'relative' }}>
      <label htmlFor={id}>{label}</label>
      <input id={id} type="search" className="p-field" placeholder="Buscar dispositivo (ex.: art. 37 administração)" value={query} onChange={(event) => setQuery(event.target.value)} />
      {hits.length > 0 && (
        <div className="search-results" style={{ position: 'absolute', zIndex: 3, left: 0, right: 0, background: '#fff', border: '1px solid var(--line)', borderRadius: 6, maxHeight: 260 }}>
          {hits.map((hit) =>
            hit.kind === 'provision' ? (
              <button
                key={hit.normId + hit.path}
                type="button"
                onClick={() => {
                  onPick({ normId: hit.normId, path: hit.path })
                  setQuery('')
                }}
              >
                <b>
                  {hit.label} · {hit.normTitle}
                </b>
                <small>{hit.snippet}</small>
              </button>
            ) : null,
          )}
        </div>
      )}
    </div>
  )
}
