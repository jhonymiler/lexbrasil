import { useState } from 'react'
import { type Finding, type Overview, type Stats, loadFinding, loadGraph, loadManifest, loadOverview, loadStats } from '../data'
import { typeShort, count, coverageText, findingType, formatDate, legalStatus, logicalStatus, methodLabel, modality, typePlural, publication, semanticStatus, sideRole, stage } from '../format'
import { Ico, type IconName } from '../icons'
import { provisionName } from '../provisions'
import { go } from '../router'
import { Load, QuickLinks, download, useUi } from '../ui'
import { GraphPanel } from './GraphPanel'
import { Research } from './Research'
import { ProofBlock, caseTitle, pairOf, statusClass, statusLabel } from './cases'

async function dashboardData() {
  const [manifest, overview, stats, graph] = await Promise.all([loadManifest(), loadOverview(), loadStats(), loadGraph()])
  // shortcut: carrega no máximo 50 dossiês para o grafo e o painel; paginar quando houver mais achados publicados.
  const findings = await Promise.all(overview.findings.slice(0, 50).map((finding) => loadFinding(finding.id)))
  return { manifest, overview, stats, graph, findings }
}

export function Dashboard({ graphOnly = false }: { graphOnly?: boolean }) {
  return <Load load={dashboardData} id="dashboard">{(data) => <Board {...data} graphOnly={graphOnly} />}</Load>
}

function Board({ overview, stats, graph, findings, manifest, graphOnly }: Awaited<ReturnType<typeof dashboardData>> & { graphOnly: boolean }) {
  const [currentId, setCurrentId] = useState(findings[0]?.id ?? null)
  const current = findings.find((finding) => finding.id === currentId) ?? null
  const formalization = manifest.coverage.find((item) => item.stage === 'formalization')
  const amended = graph.edges.reduce((sum, edge) => sum + edge.provisions, 0)
  const kpis: [IconName, string, string, string, string][] = [
    ['layers', 'Normas catalogadas', count.format(overview.counts.norms), `${count.format(overview.counts.norms_with_text ?? 0)} com texto estruturado`, '/norms'],
    ['sigma', 'Regras formalizadas', count.format(overview.counts.formal_rules), formalization ? coverageText(formalization) : 'sem cobertura declarada', '/formal'],
    ['alert', 'Possíveis divergências', count.format(overview.counts.findings), `${count.format(overview.findings.filter((finding) => finding.semantic_status !== 'reviewed').length)} não revisadas por pessoa`, '/findings'],
    ['shield', 'Provas verificadas (Lean)', count.format(overview.counts.verified), 'aceitas pelo portão de verificação', '/proofs'],
    ['graph', 'Relações mapeadas', count.format(graph.edges.length), `${count.format(amended)} dispositivos alterados por outra norma`, '/graph'],
  ]
  return (
    <>
      {!graphOnly && (
        <section className="kpis" id="kpis" aria-label="Indicadores">
          {kpis.map(([icon, label, value, note, path]) => (
            <article key={label} className="kpi" role="button" tabIndex={0} onClick={() => go(path)} onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), go(path))}>
              <div className="kpi-symbol">
                <Ico name={icon} />
              </div>
              <div>
                <div className="kpi-label">{label}</div>
                <div className="kpi-value">{value}</div>
                <div className="kpi-note">{note}</div>
              </div>
            </article>
          ))}
        </section>
      )}
      <section className="dashboard" id="dashboard">
        <div className="left-col">
          <GraphPanel graph={graph} findings={findings} current={current} onCase={setCurrentId} />
          <div className="lower">
            <Heatmap stats={stats} />
            <section className="panel">
              <div className="panel-head">
                <div className="panel-title">
                  <Ico name="bank" />
                  <div>
                    <h2>Alterações de texto por ano</h2>
                    <p>Novas redações de dispositivos registradas pela fonte</p>
                  </div>
                </div>
              </div>
              <QuickLinks links={[['Evolução do texto', '/timeline'], ['Radar legislativo', '/radar']]} />
              <div className="timeline" id="timelineChart">
                <ChangesChart stats={stats} />
              </div>
            </section>
          </div>
        </div>
        <CasePanel findings={findings} current={current} overview={overview} onCase={setCurrentId} />
      </section>
      <Research caseId={current?.id} />
    </>
  )
}

// Períodos de sete anos desde 1988; a última coluna vai até o ano corrente.
const periods: [string, number, number][] = [
  ['1988–94', 1988, 1994],
  ['1995–01', 1995, 2001],
  ['2002–08', 2002, 2008],
  ['2009–15', 2009, 2015],
  ['2016–22', 2016, 2022],
  ['2023–', 2023, 9999],
]

function Heatmap({ stats }: { stats: Stats }) {
  const { toast } = useUi()
  const [chosen, setChosen] = useState<string | null>(null)
  const rows = Object.entries(stats.inventory).sort((a, b) => sum(b[1]) - sum(a[1]))
  const value = (years: Record<string, number>, from: number, to: number) => Object.entries(years).reduce((total, [year, n]) => (+year >= from && +year <= to ? total + n : total), 0)
  const max = Math.max(1, ...rows.flatMap(([, years]) => periods.map(([, from, to]) => value(years, from, to))))
  const steps = [0.5, 0.2, 0.1, 0.05].map((share) => Math.max(1, Math.round(max * share)))
  const heat = (n: number) => (n >= steps[0] ? '#a72f48' : n >= steps[1] ? '#c94760' : n >= steps[2] ? '#e67a8d' : n >= steps[3] ? '#f2aeb9' : n > 0 ? '#f7d4da' : '#f0f1f4')
  return (
    <section className="panel">
      <div className="panel-head">
        <div className="panel-title">
          <Ico name="bars" />
          <div>
            <h2>Acervo por tipo e período</h2>
            <p>Normas vigentes catalogadas, pelo ano de assinatura · clique num quadrado para ver as normas</p>
          </div>
        </div>
      </div>
      <QuickLinks links={[['Abrir a Biblioteca', '/norms'], ['Atlas do Direito', '/atlas']]} />
      <div className="heat-wrap">
        <div id="heatmap" className="heat-grid">
          {rows.map(([type, years]) => (
            <Row key={type} label={typeShort[type] ?? typePlural(type)}>
              {periods.map(([label, from, to]) => {
                const n = value(years, from, to)
                const id = `${type}-${label}`
                return (
                  <button
                    key={id}
                    type="button"
                    className={`heat-cell${chosen === id ? ' active' : ''}`}
                    style={{ background: heat(n) }}
                    data-dark={n >= steps[1]}
                    title={`${typePlural(type)} · ${label}: ${n} normas`}
                    aria-label={`${typePlural(type)}, ${label}: ${n} normas`}
                    onClick={() => {
                      setChosen(id)
                      if (n) go('/norms', { type, from: String(from), to: to === 9999 ? undefined : String(to) })
                      else toast(`${typePlural(type)} · ${label}: nenhuma norma vigente catalogada.`)
                    }}
                  >
                    {n}
                  </button>
                )
              })}
            </Row>
          ))}
          <span />
          {periods.map(([label]) => (
            <span className="heat-axis" key={label}>
              {label}
            </span>
          ))}
        </div>
        <div className="heat-legend" id="heatLegend">
          {[
            [steps[0], `≥ ${steps[0]}`],
            [steps[1], `${steps[1]}+`],
            [steps[2], `${steps[2]}+`],
            [steps[3], `${steps[3]}+`],
            [1, '1+'],
            [0, '0'],
          ].map(([n, label]) => (
            <div key={label}>
              <i style={{ background: heat(n as number) }} />
              {label}
            </div>
          ))}
        </div>
      </div>
    </section>
  )
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <>
      <span className="heat-label">{label}</span>
      {children}
    </>
  )
}

const sum = (values: Record<string, number>) => Object.values(values).reduce((total, n) => total + n, 0)

/** Linha do tempo do template, com as novas redações por ano (anos sem alteração entram com zero). */
export function ChangesChart({ stats, large = false }: { stats: Stats; large?: boolean }) {
  const { toast } = useUi()
  const years = Object.keys(stats.changes_by_year).map(Number)
  if (!years.length) return <p className="p-empty">Nenhuma alteração de texto registrada neste snapshot.</p>
  const first = Math.min(...years)
  const last = Math.max(...years)
  const series = Array.from({ length: last - first + 1 }, (_, i) => [first + i, stats.changes_by_year[String(first + i)] ?? 0] as const)
  const top = Math.max(...series.map(([, n]) => n))
  const ceiling = niceCeiling(top)
  const [W, H, left, right, upper, bottom] = [330, 180, 33, 310, 13, 145]
  const x = (i: number) => left + ((right - left) * i) / Math.max(1, series.length - 1)
  const y = (v: number) => bottom - (v / ceiling) * (bottom - upper)
  const points = series.map(([, n], i) => `${x(i)},${y(n)}`).join(' ')
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((share) => Math.round(ceiling * share))
  const labelEvery = Math.ceil(series.length / 5)
  const lastValue = series[series.length - 1][1]
  return (
    <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`Novas redações por ano de ${first} a ${last}; máximo de ${top} em ${series.find(([, n]) => n === top)?.[0]}`} style={large ? { height: 'auto' } : undefined}>
      <defs>
        <linearGradient id="chartFill" x1="0" y1="0" x2="0" y2="1">
          <stop stopColor="#8071d8" stopOpacity=".24" />
          <stop offset="1" stopColor="#8071d8" stopOpacity=".02" />
        </linearGradient>
      </defs>
      {ticks.map((v) => (
        <g key={v}>
          <line x1={left} x2={right} y1={y(v)} y2={y(v)} stroke="#e9edf3" />
          <text x={left - 7} y={y(v) + 3} fontSize="9" textAnchor="end" fill="#657084">
            {v}
          </text>
        </g>
      ))}
      <polygon points={`${left},${bottom} ${points} ${right},${bottom}`} fill="url(#chartFill)" />
      <polyline points={points} fill="none" stroke="#7666cc" strokeWidth="2" strokeLinejoin="round" />
      {series.map(([year, n], i) => (
        <circle key={year} cx={x(i)} cy={y(n)} r={series.length > 25 ? 2.6 : 3.7} fill="#8070d5" stroke="white" strokeWidth="1" style={{ cursor: 'pointer' }} onClick={() => toast(`${year}: ${n} novas redações registradas.`)}>
          <title>
            {year}: {n} novas redações
          </title>
        </circle>
      ))}
      {series.map(([year], i) =>
        i % labelEvery === 0 || i === series.length - 1 ? (
          <text key={year} x={x(i)} y={bottom + 16} fontSize="9" fill="#677286" textAnchor="middle">
            {year}
          </text>
        ) : null,
      )}
      <rect x={right - 16} y={y(lastValue) - 30} width="32" height="20" rx="4" fill="#fff" stroke="#d8d9ec" />
      <text x={right} y={y(lastValue) - 16} fontSize="11" fontWeight="650" fill="#3b3a68" textAnchor="middle">
        {lastValue}
      </text>
    </svg>
  )
}

function niceCeiling(value: number): number {
  if (value <= 0) return 1
  const power = 10 ** Math.floor(Math.log10(value))
  return [1, 2, 2.5, 5, 10].map((step) => step * power).find((candidate) => candidate >= value)!
}

type Tab = 'summary' | 'formal' | 'legal' | 'impact'

function CasePanel({ findings, current, overview, onCase }: { findings: Finding[]; current: Finding | null; overview: Overview; onCase: (id: string) => void }) {
  const [tab, setTab] = useState<Tab>('summary')
  if (!current) {
    return (
      <section className="panel conflict" id="conflictPanel">
        <div className="panel-head">
          <div className="panel-title">
            <Ico name="scale" />
            <div>
              <h2 id="caseTitle">Nenhuma divergência publicada</h2>
            </div>
          </div>
        </div>
        <div className="conflict-body" id="caseBody">
          <div>
            <h3>O que já foi feito neste snapshot</h3>
            <p>Possíveis divergências, encontradas por comparação de texto, por agentes de IA ou pelo solver, aparecem aqui com o método, as limitações e o estado de revisão.</p>
          </div>
          <div className="proof-chain">
            {overview.coverage.map((item) => (
              <div key={item.stage}>
                <b>{stage[item.stage]}:</b> {coverageText(item)}
              </div>
            ))}
          </div>
          <button type="button" className="case-open" onClick={() => go('/investigation')}>
            <Ico name="search" /> Comparar textos de dispositivos <span>→</span>
          </button>
          <button type="button" className="secondary" onClick={() => go('/methodology')}>
            Ler a metodologia
          </button>
        </div>
      </section>
    )
  }
  const [a, b] = pairOf(current)
  const verified = current.logical_status === 'proof_verified'
  return (
    <section className="panel conflict" id="conflictPanel">
      <div className="panel-head">
        <div className="panel-title">
          <Ico name="scale" />
          <div>
            <h2 id="caseTitle">Divergência {caseTitle(current)}</h2>
          </div>
        </div>
        <div className="panel-actions">
          {findings.length > 1 && (
            <select aria-label="Divergência exibida" value={current.id} onChange={(event) => onCase(event.target.value)}>
              {findings.map((finding) => (
                <option key={finding.id} value={finding.id}>
                  {caseTitle(finding)}
                </option>
              ))}
            </select>
          )}
          <span className={statusClass(current.logical_status)} id="severity">
            {statusLabel(current.logical_status)}
          </span>
          <button type="button" className="iconbtn" id="caseExport" title="Exportar caso" aria-label="Exportar caso" onClick={() => download(`${current.id}.json`, current)}>
            <Ico name="dots" />
          </button>
        </div>
      </div>
      <div className="tabs" id="tabs" role="tablist" aria-label="Detalhes da divergência">
        {(
          [
            ['summary', 'Resumo'],
            ['formal', 'Demonstração formal'],
            ['legal', 'Contexto jurídico'],
            ['impact', 'Impacto'],
          ] as [Tab, string][]
        ).map(([value, label]) => (
          <button key={value} type="button" role="tab" aria-selected={tab === value} className={tab === value ? 'active' : undefined} onClick={() => setTab(value)}>
            {label}
          </button>
        ))}
      </div>
      <div className="conflict-body" id="caseBody" role="tabpanel">
        {tab === 'summary' && (
          <>
            <div>
              <h3>{current.title}</h3>
              <p>
                {findingType[current.type] ?? current.type} · {logicalStatus[current.logical_status]?.help}
              </p>
            </div>
            <div className="norm-pair">
              {(current.candidate
                ? current.candidate.sides.slice(0, 2).map((side, i) => (
                    <button key={`${side.provision_version_id}${i}`} type="button" className={`norm-box${i ? ' other' : ''}`} onClick={() => go(`/findings/${current.id}`)}>
                      <Ico name="file" />
                      <strong>{side.norm_title}</strong>
                      <small>
                        {provisionName(side.path)}
                        {side.role ? ` · ${sideRole[side.role] ?? side.role}` : ''}
                      </small>
                      <p>{side.excerpt}</p>
                    </button>
                  ))
                : [a, b].map((rule, i) =>
                rule ? (
                  <button key={rule.formal_rule_id} type="button" className={`norm-box${i ? ' other' : ''}`} onClick={() => go(`/findings/${current.id}`)}>
                    <Ico name="file" />
                    <strong>{rule.provision.norm_title}</strong>
                    <small>
                      {rule.provision.label} · {modality[rule.ir.modality] ?? rule.ir.modality}
                    </small>
                    <p>{rule.provision.text.length > 180 ? `${rule.provision.text.slice(0, 178)}…` : rule.provision.text}</p>
                  </button>
                ) : (
                  <div key="none" className="norm-box other">
                    <small>Sem segundo dispositivo</small>
                  </div>
                ),
              )).flatMap((box, i) => (i === 0 ? [box, <Ico key="swap" name="swap" />] : [box]))}
            </div>
            <button type="button" className="case-open" id="openResearch" onClick={() => go(`/findings/${current.id}`)}>
              <Ico name="search" /> Comparar textos e investigar <span>→</span>
            </button>
            <div className="conclusion">
              <h4>Conclusão da análise</h4>
              <div className="conclusion-row">
                <div>
                  <Ico name="alert" />
                  <span>{logicalStatus[current.logical_status]?.help ?? current.logical_status}</span>
                </div>
                <div>
                  <Ico name="shield" />
                  <span>
                    {verified ? 'Prova Lean' : current.candidate ? 'Sem modelo lógico' : 'Modelo lógico'}
                    <br />
                    {verified ? 'Verificada' : current.candidate ? 'Não formalizado' : 'Não verificado'}
                  </span>
                </div>
              </div>
            </div>
            <ProofBlock finding={current} />
          </>
        )}
        {tab === 'formal' && (
          <>
            <div>
              <h3>Cadeia de raciocínio</h3>
              <p>Premissas enviadas ao solver, na forma usada pela prova.</p>
            </div>
            <div className="proof-chain">
              {(current.smt.compliance ?? current.smt.context)?.premises.map((premise, i) => (
                <div key={premise.name}>
                  <b>{i + 1}.</b> {premise.lean} <small style={{ color: 'var(--muted)' }}>({premise.role} · {premise.source})</small>
                </div>
              )) ?? <div>Sem execução SMT registrada.</div>}
              <div>
                <b>⊢</b> {statusLabel(current.logical_status)}
              </div>
            </div>
            <ProofBlock finding={current} />
          </>
        )}
        {tab === 'legal' && (
          <>
            <div>
              <h3>Contexto e precedência</h3>
              <p>A avaliação jurídica é distinta da consistência lógica.</p>
            </div>
            <div className="meta-list">
              <div>
                <b>Situação jurídica</b>
                <br />
                {legalStatus[current.legal_status] ?? current.legal_status}
              </div>
              <div>
                <b>Revisão semântica</b>
                <br />
                {semanticStatus[current.semantic_status] ?? current.semantic_status}
              </div>
              <div>
                <b>Vigência dos dispositivos</b>
                <br />
                {a ? [a, b].filter(Boolean).map((rule) => `${rule!.provision.label}: desde ${formatDate(rule!.ir.validity.start)}`).join(' · ') : 'Não modelada: o par não foi formalizado.'}
              </div>
              {current.limitations.map((limitation) => (
                <div key={limitation}>{limitation}</div>
              ))}
            </div>
          </>
        )}
        {tab === 'impact' && (
          <>
            <div>
              <h3>Cenário analisado</h3>
              <p>Fatos assumidos pelo solver; o impacto concreto depende da revisão jurídica.</p>
            </div>
            <div className="meta-list">
              {Object.entries(current.scenario ?? {}).map(([fact, value]) => (
                <div key={fact}>
                  <b>{fact}:</b> {String(value)}
                </div>
              ))}
              {current.candidate && (
                <div>
                  <b>Método:</b> {methodLabel(current.candidate.method)}
                </div>
              )}
              <div>
                <b>Publicação:</b> {publication[current.publication] ?? current.publication}
              </div>
              <div>
                <b>Referência:</b> {formatDate(current.as_of)}
              </div>
              <div>
                <b>Próxima etapa:</b>{' '}
                {current.semantic_status === 'reviewed'
                  ? 'Avaliação jurídica.'
                  : current.candidate
                    ? 'Leitura humana dos dois dispositivos; se a divergência se sustentar, formalizar em IR.'
                    : 'Revisar a formalização (IR) com jurista.'}
              </div>
            </div>
          </>
        )}
      </div>
    </section>
  )
}

