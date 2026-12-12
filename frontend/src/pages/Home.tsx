import { type Manifest, loadOverview, loadStats } from '../data'
import { provisionName } from '../provisions'
import { count, coverageText, formatDate, logicalStatus } from '../format'
import { Ico, type IconName } from '../icons'
import { go } from '../router'
import { Load } from '../ui'

const modules: [path: string, icon: IconName, title: string, text: string][] = [
  ['/norms', 'file', 'Biblioteca legislativa', 'Consulte dispositivos vigentes, pesquise por conceitos e leia o texto com o contexto do título e do capítulo.'],
  ['/atlas', 'graph', 'Atlas do Direito', 'Explore as normas e as alterações de texto que uma fez na outra.'],
  ['/findings', 'alert', 'Observatório de divergências', 'Acompanhe hipóteses de conflito, evidências e provas formais.'],
  ['/study', 'layers', 'LexBrasil Estudos', 'Revise artigos da Constituição com cartões e questões montadas a partir do texto oficial.'],
  ['/history', 'clock', 'História legislativa', 'Compare redações e veja o que mudou ao longo do tempo.'],
  ['/radar', 'bell', 'Radar legislativo', 'Acompanhe as alterações mais recentes nos tipos de norma que escolher.'],
  ['/simulator', 'flask', 'Laboratório legislativo', 'Simule hipóteses de incompatibilidade normativa num modelo simplificado.'],
]

const suggestions = ['Constituição', 'Art. 5º', 'Administração pública', 'Direitos fundamentais']

export function HomePage({ manifest }: { manifest: Manifest }) {
  const formalization = manifest.coverage.find((item) => item.stage === 'formalization')
  return (
    <>
      <section className="p-hero">
        <div>
          <div className="p-eyebrow">Conhecimento jurídico aberto · Projeto independente</div>
          <h1>
            O Direito brasileiro,
            <br />
            conectado.
          </h1>
          <p>Consulte, estude e investigue a legislação federal vigente. Explore as relações entre normas e acompanhe o trabalho de verificação de sua consistência lógica.</p>
          <form
            id="portalSearch"
            className="p-search"
            role="search"
            onSubmit={(event) => {
              event.preventDefault()
              const q = new FormData(event.currentTarget).get('q')?.toString().trim()
              if (q) go('/search', { q })
            }}
          >
            <Ico name="search" />
            <input name="q" placeholder="Busque por lei, artigo, assunto ou conceito…" aria-label="Buscar legislação" />
            <button className="p-btn primary" type="submit">
              Pesquisar
            </button>
          </form>
          <div className="p-tags">
            {suggestions.map((q) => (
              <button key={q} type="button" onClick={() => go('/search', { q })}>
                {q}
              </button>
            ))}
          </div>
        </div>
      </section>
      <Load load={() => Promise.all([loadOverview(), loadStats()])} id="home">
        {([overview, stats]) => (
          <>
            <div className="p-banner">
              <b>{overview.mode === 'demo' ? 'Demonstração:' : 'Dados oficiais:'}</b> {count.format(overview.counts.norms)} normas federais vigentes catalogadas,{' '}
              {count.format(overview.counts.norms_with_text ?? 0)} com texto estruturado e {count.format(overview.counts.provisions)} dispositivos em vigor, referência{' '}
              {formatDate(overview.as_of)}. Possíveis divergências publicadas: {count.format(overview.counts.findings)}, das quais{' '}
              {count.format(overview.findings.filter((finding) => finding.semantic_status !== 'reviewed').length)} ainda não revisadas por pessoa.
            </div>
            <div className="p-mainrow">
              <section className="p-box">
                <div className="p-cardtop">
                  <div>
                    <div className="p-eyebrow">Missão central</div>
                    <h2>Observatório de divergências</h2>
                    <p style={{ marginTop: 5 }}>Investigue hipóteses e compare os dispositivos que as originaram.</p>
                  </div>
                  <Ico name="alert" />
                </div>
                {overview.findings.length ? (
                  overview.findings.slice(0, 3).map((finding) => (
                    <div className="p-case" key={finding.id}>
                      <div>
                        <span className="p-chip red">{logicalStatus[finding.logical_status]?.label ?? finding.logical_status}</span>
                        <div style={{ marginTop: 7, fontWeight: 600 }}>{finding.title}</div>
                        <small>
                          {finding.id} · referência {formatDate(finding.as_of)}
                        </small>
                      </div>
                      <button type="button" className="p-btn" onClick={() => go(`/findings/${finding.id}`)}>
                        Investigar →
                      </button>
                    </div>
                  ))
                ) : (
                  <div className="p-empty">
                    Nenhuma divergência publicada neste snapshot. {formalization && `Formalização: ${coverageText(formalization)}.`}
                  </div>
                )}
                <div style={{ marginTop: 12, display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                  <button type="button" className="p-btn primary" onClick={() => go('/overview')}>
                    <Ico name="graph" />
                    Abrir painel de auditoria
                  </button>
                  <button type="button" className="p-btn" onClick={() => go('/findings')}>
                    Todos os casos
                  </button>
                </div>
              </section>
              <section className="p-box">
                <div className="p-eyebrow">Biblioteca pública</div>
                <h2>Dispositivos mais alterados</h2>
                <p style={{ marginTop: 7 }}>Onde o texto mais mudou desde a promulgação, segundo as redações registradas pela fonte.</p>
                <div className="p-list">
                  {stats.most_amended.slice(0, 4).map((change) => (
                    <button key={change.norm_id + change.path} type="button" onClick={() => go(`/norms/${change.norm_id}/p/${change.path}`)}>
                      <b>
                        {provisionName(change.path)} · {change.norm_title}
                      </b>
                      <small>
                        {change.versions} redações · última em {formatDate(change.date)}
                      </small>
                    </button>
                  ))}
                </div>
                <div style={{ marginTop: 12 }}>
                  <button type="button" className="p-btn primary" onClick={() => go('/norms')}>
                    Consultar biblioteca
                  </button>
                </div>
              </section>
            </div>
            <div className="p-section-title">
              <h2>Explore o LexBrasil</h2>
              <span className="p-subtle">{modules.length} ambientes conectados</span>
            </div>
            <div className="p-grid">
              {modules.map(([path, icon, title, text]) => (
                <button key={path} type="button" className="p-box p-module" onClick={() => go(path)}>
                  <Ico name={icon} />
                  <h3>{title}</h3>
                  <p>{text}</p>
                  <span className="p-go">Explorar →</span>
                </button>
              ))}
            </div>
            <div className="p-section-title">
              <h2>Transparência e metodologia</h2>
              <button type="button" className="p-link" onClick={() => go('/methodology')}>
                Como os números são produzidos →
              </button>
            </div>
            <div className="p-grid">
              <div className="p-box">
                <div className="p-stat">{count.format(overview.counts.provisions)}</div>
                <h3>Dispositivos vigentes com texto</h3>
                <p>
                  De {count.format(overview.counts.norms_with_text ?? 0)} normas com texto estruturado na fonte, com {count.format(overview.counts.provision_versions ?? 0)} redações
                  registradas.
                </p>
              </div>
              <div className="p-box">
                <div className="p-stat">{count.format(overview.counts.findings)}</div>
                <h3>Possíveis divergências</h3>
                <p>Publicadas com método, limitações e estado de revisão; as não revisadas por pessoa vêm marcadas.</p>
              </div>
              <div className="p-box">
                <div className="p-stat">{count.format(overview.counts.verified)}</div>
                <h3>Provas Lean verificadas</h3>
                <p>Aceitas pelo portão de verificação: enunciado compilado da IR e só os axiomas padrão.</p>
              </div>
            </div>
          </>
        )}
      </Load>
    </>
  )
}
