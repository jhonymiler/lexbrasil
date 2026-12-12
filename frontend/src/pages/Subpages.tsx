import { type ReactNode, useEffect, useState } from 'react'
import { provisionName } from '../provisions'
import { type Finding, type FindingRule, type Manifest, assetPath, dataUrl, loadFinding, loadGraph, loadOverview, loadStats } from '../data'
import { count, coverageText, findingType, formatDate, legalStatus, modality, semanticStatus, stage } from '../format'
import { go, href, replaceQuery } from '../router'
import { type SearchHit, search, termPattern } from '../search'
import { Load, QuickLinks, download, highlight } from '../ui'
import { ChangesChart } from './Dashboard'
import { ProofBlock, caseTitle, statusClass, statusLabel } from './cases'
import { hitPath } from './SearchModal'

type Links = Parameters<typeof QuickLinks>[0]['links']

function Subpage({ title, text, actions, links, children }: { title: string; text: ReactNode; actions?: ReactNode; links?: Links; children: ReactNode }) {
  return (
    <section className="subpage panel active" id="subpage">
      <div className="sub-head">
        <div>
          <h2>{title}</h2>
          <p>{text}</p>
        </div>
        {actions}
      </div>
      {links && <QuickLinks links={links} />}
      {children}
    </section>
  )
}

// Candidatos não têm regras nem prova (ADR-009): carregar seus dossiês só gastaria centenas de requisições.
const formalFindings = async () => {
  const overview = await loadOverview()
  return Promise.all(overview.findings.filter((finding) => finding.logical_status !== 'candidate').map((finding) => loadFinding(finding.id)))
}

export function Conflicts({ query }: { query: URLSearchParams }) {
  const status = query.get('status') ?? ''
  return (
    <Load load={loadOverview} id="overview">
      {(overview) => {
        const rows = overview.findings.filter((finding) => !status || finding.logical_status === status)
        const statuses = [...new Set(overview.findings.map((finding) => finding.logical_status))]
        return (
          <Subpage
            title="Casos de investigação"
            links={[
              ['Painel de auditoria', '/overview'],
              ['Investigar textos', '/investigation'],
              ['Como as divergências são encontradas', '/methodology'],
            ]}
            text={`${rows.length} possível(is) divergência(s), ${rows.filter((finding) => finding.semantic_status !== 'reviewed').length} não revisada(s) por pessoa${overview.mode === 'demo' ? ' · fixtures sintéticos' : ''}`}
            actions={
              <select className="filter" id="caseFilter" aria-label="Estado lógico" value={status} onChange={(event) => replaceQuery('/findings', { status: event.target.value || undefined })}>
                <option value="">Todos</option>
                {statuses.map((value) => (
                  <option key={value} value={value}>
                    {statusLabel(value)}
                  </option>
                ))}
              </select>
            }
          >
            <div className="table-wrap" tabIndex={0}>
              <table>
                <thead>
                  <tr>
                    <th>ID</th>
                    <th>Descrição</th>
                    <th>Tipo</th>
                    <th>Estado lógico</th>
                    <th>Revisão</th>
                    <th>Situação jurídica</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((finding) => (
                    <tr key={finding.id} data-case={finding.id} onClick={() => go(`/findings/${finding.id}`)}>
                      <td>
                        <b>{caseTitle(finding)}</b>
                      </td>
                      <td>
                        <a href={href(`/findings/${finding.id}`)} onClick={(event) => event.stopPropagation()}>
                          {finding.title}
                        </a>
                      </td>
                      <td>{findingType[finding.type] ?? finding.type}</td>
                      <td>
                        <span className={statusClass(finding.logical_status)}>{statusLabel(finding.logical_status)}</span>
                      </td>
                      <td>{semanticStatus[finding.semantic_status] ?? finding.semantic_status}</td>
                      <td>{legalStatus[finding.legal_status] ?? finding.legal_status}</td>
                    </tr>
                  ))}
                  {rows.length === 0 && (
                    <tr>
                      <td colSpan={6}>
                        {overview.findings.length ? 'Nenhuma divergência nesse estado.' : 'Nenhuma divergência publicada neste snapshot.'}
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </Subpage>
        )
      }}
    </Load>
  )
}

export function Formal({ manifest }: { manifest: Manifest }) {
  const formalization = manifest.coverage.find((item) => item.stage === 'formalization')
  return (
    <Load load={formalFindings} id="findings">
      {(findings) => {
        const rules = [...new Map(findings.flatMap((finding) => finding.rules).map((rule): [string, FindingRule] => [rule.formal_rule_id, rule])).values()]
        return (
          <Subpage
            title="Fila de formalização"
            links={[
              ['Possíveis divergências', '/findings'],
              ['Biblioteca legislativa', '/norms'],
              ['Provas (Lean)', '/proofs'],
              ['Metodologia', '/methodology'],
            ]}
            text={`Representação intermediária (IR ${manifest.tool_versions.ir ?? '—'}) · ${formalization ? coverageText(formalization) : 'cobertura não declarada'}`}>
            <div className="table-wrap" tabIndex={0}>
              <table>
                <thead>
                  <tr>
                    <th>Dispositivo</th>
                    <th>Modalidade</th>
                    <th>Sujeito / ação / objeto</th>
                    <th>Interpretação</th>
                  </tr>
                </thead>
                <tbody>
                  {rules.map((rule) => (
                    <tr key={rule.formal_rule_id}>
                      <td>
                        {rule.provision.norm_title} · {rule.provision.label}
                      </td>
                      <td>{modality[rule.ir.modality] ?? rule.ir.modality}</td>
                      <td>
                        {rule.ir.actor} · {rule.ir.action} · {rule.ir.object}
                      </td>
                      <td>{rule.ir.interpretation}</td>
                    </tr>
                  ))}
                  {rules.length === 0 && (
                    <tr>
                      <td colSpan={4}>Nenhuma regra formal publicada neste snapshot. A formalização dos dispositivos vigentes ainda não começou.</td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
            {rules[0] && (
              <div className="sub-body">
                <b>Contrato JSON de uma regra (IR real deste snapshot)</b>
                <div className="codebox">
                  <pre tabIndex={0}>{JSON.stringify(rules[0].ir, null, 2)}</pre>
                </div>
              </div>
            )}
          </Subpage>
        )
      }}
    </Load>
  )
}

export function Proofs() {
  return (
    <Load load={formalFindings} id="findings">
      {(findings) => {
        const proven = findings.filter((finding) => finding.proof?.verdict.result === 'verified')
        return (
          <Subpage
            title="Biblioteca de demonstrações"
            links={[
              ['Possíveis divergências', '/findings'],
              ['Formalização', '/formal'],
              ['Metodologia', '/methodology'],
            ]}
            text="Provas Lean 4 geradas da IR e aceitas pelo portão: enunciado compilado, sem tokens proibidos e só axiomas padrão.">
            <div className="sub-body meta-list">
              {proven.map((finding: Finding) => (
                <div key={finding.id}>
                  <b>
                    {caseTitle(finding)} · {finding.title}
                  </b>
                  <ProofBlock finding={finding} />
                  <button type="button" className="secondary" style={{ marginTop: 8 }} onClick={() => go(`/findings/${finding.id}`)}>
                    Abrir investigação
                  </button>
                </div>
              ))}
              {proven.length === 0 && <div>Nenhuma prova Lean verificada neste snapshot.</div>}
            </div>
          </Subpage>
        )
      }}
    </Load>
  )
}

export function TimelinePage() {
  return (
    <Load load={loadStats} id="stats">
      {(stats) => (
        <Subpage
          title="Evolução histórica"
          links={[
            ['História legislativa', '/history'],
            ['Radar legislativo', '/radar'],
            ['Biblioteca legislativa', '/norms'],
          ]}
          text="Novas redações por ano, segundo as datas de vigência publicadas pela fonte, e as alterações mais recentes.">
          <div className="sub-body">
            <div style={{ maxWidth: 700, margin: 'auto' }}>
              <ChangesChart stats={stats} large />
            </div>
            <div className="table-wrap" tabIndex={0}>
              <table>
                <thead>
                  <tr>
                    <th>Data</th>
                    <th>Dispositivo</th>
                    <th>Norma</th>
                    <th>Alterado por</th>
                  </tr>
                </thead>
                <tbody>
                  {stats.recent_changes.map((change) => (
                    <tr key={change.norm_id + change.path + change.date} data-case={change.path} tabIndex={0} onClick={() => go('/history', { n: change.norm_id, p: change.path })} onKeyDown={(event) => event.key === 'Enter' && go('/history', { n: change.norm_id, p: change.path })}>
                      <td>{formatDate(change.date)}</td>
                      <td>{provisionName(change.path)}</td>
                      <td>{change.norm_title}</td>
                      <td>{change.by ?? '—'}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </Subpage>
      )}
    </Load>
  )
}

/** Laboratório do template: modelo local de duas modalidades; não usa IA, Z3 nem Lean. */
export function Simulator() {
  const [action, setAction] = useState('divulgar informação X')
  const [a, setA] = useState('O')
  const [b, setB] = useState('F')
  const [overlap, setOverlap] = useState(true)
  const [result, setResult] = useState('Aguardando simulação.')
  const run = () => {
    const x = action.trim() || 'ação'
    if (!overlap) return setResult('Sem sobreposição de contexto nesta hipótese.')
    if ((a === 'O' && b === 'F') || (a === 'F' && b === 'O'))
      return setResult(`Incompatibilidade no modelo simplificado: obrigar e proibir “${x}” simultaneamente. Revisar exceções e precedência. Nenhuma prova formal executada.`)
    setResult(`Nenhuma incompatibilidade direta de obrigação/proibição detectada para “${x}”. Permissões e exceções exigem semântica adicional.`)
  }
  return (
    <Subpage
      title="Simulação de regras"
      links={[
        ['Formalização', '/formal'],
        ['Possíveis divergências', '/findings'],
        ['Metodologia', '/methodology'],
      ]}
      text="Teste local de duas modalidades sobre a mesma ação; não utiliza IA, Z3 ou Lean.">
      <div className="sub-body">
        <label htmlFor="simAction">Ação</label>
        <input id="simAction" value={action} onChange={(event) => setAction(event.target.value)} />
        <label htmlFor="simA">Norma A</label>
        <select id="simA" className="filter" value={a} onChange={(event) => setA(event.target.value)}>
          <option value="O">Obrigação</option>
          <option value="F">Proibição</option>
          <option value="P">Permissão</option>
        </select>
        <label htmlFor="simB">Norma B</label>
        <select id="simB" className="filter" value={b} onChange={(event) => setB(event.target.value)}>
          <option value="F">Proibição</option>
          <option value="O">Obrigação</option>
          <option value="P">Permissão</option>
        </select>
        <label>
          <input type="checkbox" id="simOverlap" checked={overlap} onChange={(event) => setOverlap(event.target.checked)} style={{ width: 'auto' }} /> As regras se aplicam ao mesmo sujeito, período e contexto.
        </label>
        <button type="button" className="primary" id="simRun" onClick={run}>
          Simular incompatibilidade
        </button>
        <div className="result" id="simResult" aria-live="polite">
          {result}
        </div>
      </div>
    </Subpage>
  )
}

export function Reports({ manifest }: { manifest: Manifest }) {
  const [dossier, setDossier] = useState<string | null>(null)
  useEffect(() => {
    assetPath('findings/index-all.json').then((path) => setDossier(dataUrl(path)), () => setDossier(null))
  }, [])
  return (
    <Load load={() => Promise.all([loadOverview(), loadGraph(), loadStats()])} id="reports">
      {([overview, graph, stats]) => (
        <Subpage
          title="Exportação de dados"
          links={[
            ['Possíveis divergências', '/findings'],
            ['Painel de auditoria', '/overview'],
            ['Metodologia', '/methodology'],
          ]}
          text={`Snapshot ${manifest.snapshot_id} · ${manifest.asset_count} arquivos com hash SHA-256 no inventário do snapshot`}>
          <div className="sub-body meta-list">
            <div>
              <b>Possíveis divergências</b>
              <p>
                Resumo de {count.format(overview.findings.length)} achado(s), {count.format(overview.findings.filter((finding) => finding.semantic_status !== 'reviewed').length)} não
                revisado(s) por pessoa, com estados separados.
              </p>
              <button type="button" className="primary" id="reportCases" onClick={() => download('lexbrasil-casos.json', overview.findings)}>
                Exportar casos
              </button>
              {dossier && (
                <>
                  {' '}
                  <a href={dossier} download>
                    Arquivo do snapshot ↓
                  </a>
                </>
              )}
            </div>
            <div>
              <b>Rede de normas</b>
              <p>
                {count.format(graph.nodes.length)} normas e {count.format(graph.edges.length)} relações de alteração.
              </p>
              <button type="button" className="secondary" id="reportGraph" onClick={() => download('lexbrasil-grafo.json', graph)}>
                Exportar grafo
              </button>
            </div>
            <div>
              <b>Estatísticas do acervo</b>
              <p>Inventário por tipo e ano, alterações por ano, dispositivos mais e mais recentemente alterados.</p>
              <button type="button" className="secondary" onClick={() => download('lexbrasil-estatisticas.json', stats)}>
                Exportar estatísticas
              </button>
            </div>
            <div>
              <b>Manifesto do snapshot</b>
              <p>Versões das ferramentas, cobertura e o hash de cada arquivo publicado.</p>
              <button type="button" className="secondary" onClick={() => download('manifest.json', manifest)}>
                Exportar manifesto
              </button>
            </div>
          </div>
          <div className="sub-head">
            <div>
              <h2>Diagnósticos da coleta</h2>
              <p>
                {count.format(overview.diagnostics_total ?? overview.diagnostics.length)} capturas com falha ou aviso
                {(overview.diagnostics_total ?? 0) > overview.diagnostics.length && ` · mostrando ${overview.diagnostics.length}`}
              </p>
            </div>
          </div>
          <div className="table-wrap" tabIndex={0}>
            <table>
              <thead>
                <tr>
                  <th>Endereço</th>
                  <th>HTTP</th>
                  <th>Mensagem</th>
                </tr>
              </thead>
              <tbody>
                {overview.diagnostics.map((item) => (
                  <tr key={item.url}>
                    <td style={{ wordBreak: 'break-all' }}>{item.url}</td>
                    <td>HTTP {item.status}</td>
                    <td>{item.message ?? '—'}</td>
                  </tr>
                ))}
                {overview.diagnostics.length === 0 && (
                  <tr>
                    <td colSpan={3}>Nenhuma falha de coleta registrada.</td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </Subpage>
      )}
    </Load>
  )
}

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div>
      <b>{title}</b>
      {children}
    </div>
  )
}

export function Methodology({ manifest }: { manifest: Manifest }) {
  return (
    <Subpage
      title="Como o LexBrasil trabalha"
      links={[
        ['Possíveis divergências', '/findings'],
        ['Biblioteca legislativa', '/norms'],
        ['Relatórios e dados', '/reports'],
      ]}
      text={`Snapshot ${manifest.snapshot_id}, gerado em ${formatDate(manifest.generated_at)}, referência ${formatDate(manifest.as_of)}.`}>
      <div className="sub-body meta-list">
        <Block title="O que o LexBrasil faz">
          <p>
            Coleta textos normativos com fonte e hash, formaliza dispositivos numa representação intermediária (IR) validada, procura impossibilidades de cumprimento simultâneo
            com o solver Z3 e, quando o solver conclui que não há como cumprir, gera uma prova em Lean 4 a partir da própria IR, sem texto escrito por modelo de linguagem.
          </p>
          <p>
            Antes da formalização, uma triagem aponta pares de dispositivos que merecem leitura. Esses pares e as hipóteses de agentes de IA são publicados como possíveis
            divergências não revisadas, com o método e as limitações de cada um.
          </p>
        </Block>
        <Block title="Triagem de possíveis divergências (sem IA)">
          <ul>
            <li>Cada dispositivo vigente é dividido em orações, e cada oração é classificada por palavras de obrigação, permissão, proibição, prazo ou competência.</li>
            <li>
              Três buscas comparam orações de vocabulário parecido (cosseno TF-IDF) em dispositivos diferentes: obrigação ou permissão contra proibição (tipo Direto), prazos
              diferentes na mesma unidade (Numérico) e competência privativa ou exclusiva atribuída a órgãos diferentes (Competência).
            </li>
            <li>
              Leis orçamentárias (LDO, LOA e PPA) ficam fora, porque cada uma vale só para o seu exercício. Uma tarefa repetida quase igual em muitos órgãos conta como rotina
              institucional, não como sobreposição.
            </li>
            <li>Um par é um convite à leitura, não um conflito: o site mostra a similaridade e o trecho de cada lado, e nenhum par passou por solver ou prova.</li>
          </ul>
        </Block>
        <Block title="Fontes, licenças e escopo">
          <Load load={loadOverview} id="overview">
            {(overview) => (
              <>
                <ul>
                  {(overview.sources ?? []).map((source) => (
                    <li key={source.id}>
                      {source.authority} — <code style={{ wordBreak: 'break-all' }}>{source.base_url}</code> (adaptador {source.adapter_version})
                    </li>
                  ))}
                </ul>
                {overview.mode === 'production' && (
                  <p>
                    Textos e metadados de normas.leg.br são publicados sob a licença Creative Commons Atribuição 4.0 (CC BY 4.0), atribuídos ao Congresso Nacional; o inventário
                    vem dos Dados Abertos do Senado Federal, de uso livre com citação da fonte. {count.format(overview.counts.not_in_force ?? 0)} normas do inventário estão
                    marcadas na fonte como fora de vigência e não entram no acervo.
                  </p>
                )}
              </>
            )}
          </Load>
          <ul>
            <li>Acervo: apenas normas federais vigentes. O texto atual mostra só dispositivos em vigor; redações anteriores aparecem no histórico.</li>
            <li>Datas de vigência das redações seguem as datas publicadas pela fonte. Vacatio legis e efeitos de decisões judiciais não são modelados; decisões aparecem como notas.</li>
            <li>
              Quando normas.leg.br publica só metadados, o texto vem da compilação monovigente (só a redação em vigor) que o Senado disponibiliza, feita pelo Senado ou pela
              Câmara dos Deputados. O leitor indica a compilação e a data de atualização; a compilação não substitui o Diário Oficial e não informa desde quando cada redação vale.
            </li>
            <li>Normas sem texto em nenhuma dessas fontes aparecem com ementa e classificação, sem texto, e isso é indicado no leitor.</li>
            <li>Busca: BM25F com peso por campo e trigramas nos nomes das normas, fundidos por Reciprocal Rank Fusion (k = 60), calculada no navegador.</li>
            <li>Grafo e atlas: uma aresta significa que a fonte atribui a redação de dispositivos de uma norma a outra (campo “alterado por”).</li>
          </ul>
        </Block>
        <Block title="Investigação por agentes de IA">
          <ul>
            <li>Hipóteses de divergência podem ser levantadas por um agente investigador e atacadas por um agente contestador, que só leem dispositivos vigentes da base.</li>
            <li>Cada trecho citado é conferido no texto oficial armazenado; hipótese com citação inexistente é descartada e o descarte fica registrado.</li>
            <li>Concordância entre agentes não é prova. As hipóteses são publicadas como não revisadas, junto com a contestação, e nunca aparecem como prova Lean verificada.</li>
          </ul>
        </Block>
        <Block title="Fragmento analisado">
          <ul>
            <li>Obrigação: a conduta deve ocorrer quando as condições valem e nenhuma exceção se aplica.</li>
            <li>Proibição: a conduta não pode ocorrer nessas mesmas circunstâncias.</li>
            <li>Constitutiva: estabelece uma consequência de fato usada como premissa de fundo.</li>
            <li>Permissões e regras não suportadas não impõem restrição neste fragmento e aparecem como não modeladas.</li>
            <li>Vigência fechada à esquerda e aberta à direita; vigência desconhecida é assumida e declarada como limitação.</li>
          </ul>
        </Block>
        <Block title="Estados">
          <p>
            Estado lógico, revisão semântica e situação jurídica são independentes. “Prova Lean verificada” só existe com contexto factível, resposta UNSAT no cumprimento e prova
            aceita pelo portão (enunciado igual ao compilado da IR, sem tokens proibidos, código de saída zero e apenas os axiomas propext, Classical.choice e Quot.sound). Uma prova
            não certifica a tradução jurídica nem a constitucionalidade. “Não revisado” indica que nenhuma pessoa conferiu a divergência; ela é publicada assim mesmo, com
            suas limitações, para que possa ser lida e contestada.
          </p>
        </Block>
        <Block title="Cobertura deste snapshot">
          <ul>
            {manifest.coverage.map((item) => (
              <li key={item.stage}>
                {stage[item.stage]}: {coverageText(item)}
              </li>
            ))}
          </ul>
        </Block>
        <Block title="Versões e reprodução">
          <ul>
            {Object.entries(manifest.tool_versions).map(([tool, version]) => (
              <li key={tool}>
                {tool}: <code>{version}</code>
              </li>
            ))}
          </ul>
          <div className="codebox">
            <pre tabIndex={0}>
              {`scripts/bootstrap
scripts/demo        # coleta, formalização, análise, prova e export dos fixtures
scripts/build-site --demo

# acervo federal, num banco local próprio (storage/app/lexbrasil-federal.sqlite)
scripts/collect-federal              # inventário do Senado e textos de normas.leg.br
scripts/collect-federal --compiled   # compilações do Senado para normas sem texto estruturado
scripts/analyze-federal              # triagem de possíveis divergências, sem IA
DATABASE_URL="sqlite://storage/app/lexbrasil-federal.sqlite?mode=rwc" scripts/export --mode production --prune
scripts/build-site`}
            </pre>
          </div>
        </Block>
      </div>
    </Subpage>
  )
}

export function SearchPage({ query }: { query: string }) {
  const [hits, setHits] = useState<SearchHit[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let active = true
    setHits(null)
    search(query).then(
      (result) => active && setHits(result),
      (failure: Error) => active && setError(failure.message),
    )
    return () => {
      active = false
    }
  }, [query])
  const pattern = termPattern(query)
  return (
    <Subpage
      title={query ? `Resultados para “${query}”` : 'Pesquisa legislativa'}
      text={hits ? `${hits.length} resultado(s) · normas e dispositivos vigentes` : 'Pesquisando…'}
      actions={
        <form
          role="search"
          onSubmit={(event) => {
            event.preventDefault()
            const q = new FormData(event.currentTarget).get('q')?.toString().trim()
            if (q) go('/search', { q })
          }}
        >
          <input className="p-field" name="q" key={query} defaultValue={query} aria-label="Buscar na legislação" placeholder="Lei, artigo, conceito…" />
        </form>
      }
    >
      <div className="sub-body">
        {error && <p role="alert">{error}</p>}
        <ul className="search-results" style={{ listStyle: 'none', padding: 0, maxHeight: 'none' }}>
          {hits?.map((hit) => (
            <li key={hitPath(hit)} style={{ padding: 11, borderBottom: '1px solid var(--line)' }}>
              <a href={href(hitPath(hit), hit.kind === 'provision' ? { h: query } : undefined)}>
                <b>{hit.kind === 'norm' ? hit.norm.title : `${hit.label} · ${hit.normTitle}`}</b>
              </a>
              <small>
                {highlight(hit.kind === 'norm' ? (hit.norm.summary ?? `${hit.norm.provisions} dispositivos`) : hit.snippet, pattern, (match, i) => (
                  <mark key={i}>{match}</mark>
                ))}
              </small>
            </li>
          ))}
          {hits?.length === 0 && <li>Nenhum resultado. Tente outro termo ou o número da norma.</li>}
        </ul>
      </div>
    </Subpage>
  )
}

export function NotFound({ path }: { path: string }) {
  return (
    <Subpage title="Endereço inexistente" text={`#${path}`}>
      <div className="sub-body">
        <p>
          O endereço não existe neste site.{' '}
          <button type="button" className="p-link" onClick={() => go('/')}>
            Voltar ao início
          </button>
        </p>
      </div>
    </Subpage>
  )
}
