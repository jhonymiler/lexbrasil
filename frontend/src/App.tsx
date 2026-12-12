import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { type Choice, analyticsEnabled, choose, pageView, storedChoice } from './analytics'
import { provisionName } from './provisions'
import { type Manifest, type Stats, loadManifest, loadOverview, loadStats } from './data'
import { count, formatDate, typePlural } from './format'
import { Ico, type IconName, Sprite } from './icons'
import { AtlasPage } from './pages/Atlas'
import { Dashboard } from './pages/Dashboard'
import { HistoryPage } from './pages/History'
import { HomePage } from './pages/Home'
import { LibraryPage } from './pages/Library'
import { RadarPage } from './pages/Radar'
import { Research } from './pages/Research'
import { SearchModal } from './pages/SearchModal'
import { StudyPage } from './pages/Study'
import { Conflicts, Formal, Methodology, NotFound, Proofs, Reports, SearchPage, Simulator, TimelinePage } from './pages/Subpages'
import { type Location, go, useLocation } from './router'
import { Async, Load, UiContext, useAsync } from './ui'

const PUBLIC = new Set(['home', 'library', 'atlas', 'study', 'history', 'radar'])

const nav: ([page: string, path: string, icon: IconName, label: string] | string)[] = [
  'PORTAL PÚBLICO',
  ['home', '/', 'home', 'Início'],
  ['library', '/norms', 'file', 'Biblioteca legislativa'],
  ['atlas', '/atlas', 'graph', 'Atlas do Direito'],
  ['study', '/study', 'layers', 'Estudos'],
  ['history', '/history', 'clock', 'História legislativa'],
  ['radar', '/radar', 'bell', 'Radar legislativo'],
  'OBSERVATÓRIO',
  ['overview', '/overview', 'bars', 'Painel de auditoria'],
  ['graph', '/graph', 'graph', 'Grafo de auditoria'],
  ['conflicts', '/findings', 'alert', 'Divergências'],
  ['investigation', '/investigation', 'search', 'Investigar textos'],
  ['formal', '/formal', 'sigma', 'Formalização'],
  ['proofs', '/proofs', 'scale', 'Provas (Lean)'],
  ['timeline', '/timeline', 'clock', 'Evolução do texto'],
  ['simulator', '/simulator', 'flask', 'Laboratório'],
  ['reports', '/reports', 'download', 'Relatórios'],
  ['methodology', '/methodology', 'list', 'Metodologia'],
]

const topnav: [page: string, path: string, label: string][] = [
  ['home', '/', 'Início'],
  ['library', '/norms', 'Legislação'],
  ['atlas', '/atlas', 'Atlas'],
  ['overview', '/overview', 'Observatório'],
  ['study', '/study', 'Estudos'],
]

const pageMeta: Record<string, [string, string]> = {
  overview: ['Consistência e integridade da legislação', 'Acervo coletado, alterações de texto e estado da análise formal da legislação federal vigente.'],
  graph: ['Grafo do ordenamento jurídico', 'Normas e as alterações de texto que uma fez na outra, segundo a fonte oficial.'],
  conflicts: ['Inconsistências legislativas', 'Possíveis divergências publicadas, o método que as encontrou e o estado de revisão.'],
  investigation: ['Investigação de dispositivos legais', 'Compare textos e rastreie as premissas de cada hipótese.'],
  formal: ['Formalização das normas', 'Da linguagem natural a modelos lógicos verificáveis.'],
  proofs: ['Provas formais', 'Demonstrações Lean 4 aceitas pelo portão de verificação do projeto.'],
  timeline: ['Evolução do texto legal', 'Novas redações registradas pela fonte, por ano e por dispositivo.'],
  simulator: ['Laboratório legislativo', 'Experimente um modelo simplificado de incompatibilidade normativa.'],
  reports: ['Relatórios e evidências', 'Baixe os dados deste snapshot para auditoria e reprodução.'],
  methodology: ['Metodologia', 'Fontes, escopo, estados lógicos e reprodução do snapshot.'],
  search: ['Pesquisa legislativa', 'Normas e dispositivos por BM25F e trigramas, fundidos por RRF.'],
  notfound: ['Página não encontrada', 'O endereço não existe neste site.'],
}

function resolve({ path, query }: Location, manifest: Manifest): [string, ReactNode] {
  const s = path.split('/').filter(Boolean).map(decodeURIComponent)
  switch (s[0]) {
    case undefined:
      return ['home', <HomePage manifest={manifest} />]
    case 'norms':
      return ['library', <LibraryPage id={s[1]} path={s[2] === 'p' ? s[3] : undefined} query={query} />]
    case 'atlas':
      return ['atlas', <AtlasPage id={s[1]} />]
    case 'study':
      return ['study', <StudyPage deck={query.get('deck') ?? undefined} />]
    case 'history':
      return ['history', <HistoryPage norm={query.get('n') ?? undefined} path={query.get('p') ?? undefined} />]
    case 'radar':
      return ['radar', <RadarPage />]
    case 'overview':
      return ['overview', <Dashboard />]
    case 'graph':
      return ['graph', <Dashboard graphOnly />]
    case 'findings':
      return s[1] ? ['investigation', <Research caseId={s[1]} />] : ['conflicts', <Conflicts query={query} />]
    case 'investigation':
      return ['investigation', <Research />]
    case 'formal':
      return ['formal', <Formal manifest={manifest} />]
    case 'proofs':
      return ['proofs', <Proofs />]
    case 'timeline':
      return ['timeline', <TimelinePage />]
    case 'simulator':
      return ['simulator', <Simulator />]
    case 'reports':
      return ['reports', <Reports manifest={manifest} />]
    case 'methodology':
      return ['methodology', <Methodology manifest={manifest} />]
    case 'search':
      return ['search', <SearchPage query={query.get('q') ?? ''} />]
  }
  return ['notfound', <NotFound path={path} />]
}

function BaseNormativa({ manifest, stats }: { manifest: Manifest; stats: Stats }) {
  const collection = manifest.coverage.find((item) => item.stage === 'collection')
  const percent = collection?.total ? (collection.completed / collection.total) * 100 : null
  const order = ['constituicao', 'ato.disposicoes.constitucionais.transitorias', 'emenda.constitucional', 'lei.complementar', 'lei']
  const rows = [...stats.types].sort((a, b) => (order.indexOf(a.type) + 99) % 99 - ((order.indexOf(b.type) + 99) % 99))
  return (
    <section className="base" aria-label="Base normativa">
      <label>Base normativa · {manifest.mode === 'demo' ? 'demonstração' : formatDate(manifest.as_of)}</label>
      {rows.map((row) => (
        <div className="base-row" key={row.type} title={`${count.format(row.norms)} normas vigentes catalogadas, ${count.format(row.with_text)} com texto estruturado`}>
          <span>
            {typePlural(row.type)}
            {row.norms > 1 && ` (${count.format(row.norms)})`}
          </span>
          {row.with_text === row.norms ? <Ico name="check" /> : <small style={{ fontSize: 10, color: '#acb6ca' }}>{count.format(row.with_text)} c/ texto</small>}
        </div>
      ))}
      {collection && (
        <div className="coverage">
          <div>
            <span>Cobertura da coleta</span>
            <b>{percent === null ? '—' : `${percent.toLocaleString('pt-BR', { maximumFractionDigits: 1 })}%`}</b>
          </div>
          <div className="bar" role="img" aria-label={`${collection.completed} de ${collection.total ?? '?'} ${collection.unit}`}>
            <span style={{ width: `${percent ?? 0}%` }} />
          </div>
        </div>
      )}
    </section>
  )
}

function Shell({ manifest }: { manifest: Manifest }) {
  const location = useLocation()
  const [page, element] = resolve(location, manifest)
  const isPublic = PUBLIC.has(page)
  const demo = manifest.mode === 'demo'
  const [menu, setMenu] = useState(false)
  const [toastText, setToastText] = useState<string | null>(null)
  const [dialog, setDialog] = useState<{ title: string; body: ReactNode } | null>(null)
  const dialogRef = useRef<HTMLDialogElement>(null)
  const timer = useRef<number>(undefined)
  const [findingsCount, setFindingsCount] = useState(0)
  const [privacy, setPrivacy] = useState<Choice | null>(storedChoice)
  const decide = (choice: Choice) => {
    setPrivacy(choice)
    choose(choice)
    if (choice === 'granted') pageView(location.path, document.title)
  }

  const toast = useCallback((message: string) => {
    setToastText(message)
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => setToastText(null), 2700)
  }, [])
  const modal = useCallback((title: string, body: ReactNode) => setDialog({ title, body }), [])
  const closeModal = useCallback(() => dialogRef.current?.close(), [])
  const ui = useMemo(() => ({ toast, modal, closeModal }), [toast, modal, closeModal])

  useEffect(() => {
    if (dialog && !dialogRef.current?.open) dialogRef.current?.showModal()
  }, [dialog])

  useEffect(() => {
    loadOverview().then((overview) => setFindingsCount(overview.counts.findings), () => {})
  }, [])

  useEffect(() => {
    document.body.classList.toggle('public-mode', isPublic)
    document.body.classList.toggle('research-only', page === 'investigation')
  }, [isPublic, page])

  // Cada navegação: fecha o menu, volta ao topo e leva o foco ao título (leitores de tela e teclado).
  useEffect(() => {
    setMenu(false)
    window.scrollTo(0, 0)
    const frame = requestAnimationFrame(() => {
      const heading = document.querySelector<HTMLElement>('.main h1')
      if (heading) {
        heading.tabIndex = -1
        heading.focus({ preventScroll: true })
      }
      document.title = location.path !== '/' && heading?.textContent ? `${heading.textContent} · LexBrasil` : 'LexBrasil — legislação federal vigente, com fonte e histórico'
      pageView(location.path, document.title)
    })
    return () => cancelAnimationFrame(frame)
  }, [location.path])

  const openSearch = useCallback(() => modal('Pesquisa no LexBrasil', <SearchModal />), [modal])
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        openSearch()
      }
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [openSearch])

  const [title, description] = pageMeta[page] ?? ['', '']

  return (
    <UiContext.Provider value={ui}>
      <Sprite />
      <a
        href="#content"
        className="skip-link"
        onClick={(event) => {
          event.preventDefault()
          document.getElementById('content')?.focus()
        }}
      >
        Pular para o conteúdo
      </a>
      <aside className={`sidebar${menu ? ' open' : ''}`} id="sidebar">
        <div className="brand">
          <Ico name="bank" />
          <div>
            <strong>LexBrasil</strong>
            <small>Inteligência Legislativa</small>
          </div>
        </div>
        <nav className="nav" id="nav" aria-label="Principal">
          {nav.map((item) =>
            typeof item === 'string' ? (
              <div className="p-navsep" key={item}>
                {item}
              </div>
            ) : (
              <button key={item[0]} type="button" className={page === item[0] ? 'active' : undefined} aria-current={page === item[0] ? 'page' : undefined} onClick={() => go(item[1])}>
                <Ico name={item[2]} />
                {item[3]}
                {item[0] === 'conflicts' && findingsCount > 0 && <span className="count">{findingsCount}</span>}
              </button>
            ),
          )}
        </nav>
        <Load load={loadStats} id="stats">
          {(stats) => <BaseNormativa manifest={manifest} stats={stats} />}
        </Load>
        <div className="side-photo" />
        <div className="side-footer">
          LexBrasil · Projeto independente
          <br />
          {demo ? 'Ambiente demonstrativo' : 'Dados oficiais abertos'}
        </div>
      </aside>
      <div className={`mobile-overlay${menu ? ' show' : ''}`} id="overlay" onClick={() => setMenu(false)} />
      <main className="main">
        <header className="top">
          <button type="button" className="iconbtn mobile-menu" id="menu" aria-label="Abrir menu" onClick={() => setMenu(true)}>
            <Ico name="menu" />
          </button>
          <nav className="topnav" aria-label="Seções">
            {topnav.map(([key, path, label]) => {
              const active = key === page || (key === 'overview' && !PUBLIC.has(page) && page !== 'notfound')
              return (
                <button key={key} type="button" className={active ? 'active' : undefined} aria-current={active ? 'page' : undefined} onClick={() => go(path)}>
                  {label}
                </button>
              )
            })}
          </nav>
          <div className="tools">
            <button type="button" className="search-trigger" id="searchOpen" onClick={openSearch}>
              <Ico name="search" />
              <span>Buscar lei, artigo, tema, número...</span>
              <kbd className="kbd">Ctrl K</kbd>
            </button>
            <button type="button" className="iconbtn" id="notifications" title="Notificações" aria-label="Notificações" onClick={() => modal('Notificações', <Notifications />)}>
              <Ico name="bell" />
            </button>
            <button type="button" className="iconbtn" id="about" title="Sobre o projeto" aria-label="Sobre o projeto" onClick={() => modal('Sobre o LexBrasil', <About manifest={manifest} />)}>
              <Ico name="user" />
            </button>
          </div>
        </header>
        {!isPublic && (
          <section className="hero">
            <div className="eyebrow">Auditoria do ordenamento jurídico brasileiro</div>
            <h1 id="pageTitle">{title}</h1>
            <p id="pageDesc">
              {description} <span className="demo">{demo ? 'DADOS SINTÉTICOS' : `DADOS OFICIAIS · ${formatDate(manifest.as_of)}`}</span>
            </p>
          </section>
        )}
        <div className="content" id="content" tabIndex={-1}>
          {demo && (
            <div role="note" data-testid="demo-banner" className="p-banner">
              <b>DEMONSTRAÇÃO</b> — dados sintéticos de teste. Nada aqui é legislação brasileira nem resultado sobre normas reais.
            </div>
          )}
          {isPublic ? <section className="portal">{element}</section> : element}
          <p className="footer-note">
            Snapshot {manifest.snapshot_id} · referência {formatDate(manifest.as_of)} · {manifest.scope}. Textos legais: normas.leg.br (CC BY 4.0) e Senado Federal — Dados Abertos.
            Possíveis divergências não revisadas por pessoa vêm marcadas e não são conclusão de conflito. Não constitui parecer jurídico.
            {analyticsEnabled && (
              <>
                {' '}
                <button type="button" className="p-link" onClick={() => setPrivacy(null)}>
                  Privacidade
                </button>
              </>
            )}
          </p>
        </div>
      </main>
      {analyticsEnabled && privacy === null && (
        <section className="consent" aria-label="Privacidade">
          <p>
            O LexBrasil usa o Google Analytics para contar visitas e saber quais páginas são úteis. Nada é enviado ao Google sem a sua permissão, e você pode mudar de ideia em
            “Privacidade”, no rodapé.
          </p>
          <div>
            <button type="button" className="primary" onClick={() => decide('granted')}>
              Aceitar estatísticas
            </button>
            <button type="button" className="secondary" onClick={() => decide('denied')}>
              Recusar
            </button>
          </div>
        </section>
      )}
      <dialog className="modal" id="modal" ref={dialogRef} aria-labelledby="modalTitle" onClose={() => setDialog(null)} onClick={(event) => event.target === dialogRef.current && closeModal()}>
        {dialog && (
          <div className="modal-inner">
            <div className="modal-head">
              <h2 id="modalTitle">{dialog.title}</h2>
              <button type="button" className="iconbtn" id="closeModal" aria-label="Fechar" onClick={closeModal}>
                <Ico name="x" />
              </button>
            </div>
            <div id="modalBody">{dialog.body}</div>
          </div>
        )}
      </dialog>
      <div className={`toast${toastText ? ' show' : ''}`} id="toast" role="status">
        {toastText}
      </div>
    </UiContext.Provider>
  )
}

function Notifications() {
  return (
    <Load load={loadStats} id="stats">
      {(stats) => (
        <>
          <p>
            <b>Últimas alterações coletadas</b>
          </p>
          <div className="search-results">
            {stats.recent_changes.slice(0, 6).map((change) => (
              <button key={`${change.norm_id}${change.path}${change.date}`} type="button" onClick={() => go('/history', { n: change.norm_id, p: change.path })}>
                <b>
                  {provisionName(change.path)} · {change.norm_title}
                </b>
                <small>
                  {formatDate(change.date)} · {change.by ?? 'alteração sem norma identificada'}
                </small>
              </button>
            ))}
          </div>
          <p className="comparison-note">Atualizadas a cada snapshot publicado. Não há serviço de notificação: nada é enviado a você.</p>
        </>
      )}
    </Load>
  )
}

function About({ manifest }: { manifest: Manifest }) {
  return (
    <>
      <p>
        <b>LexBrasil — Inteligência Legislativa</b>
      </p>
      <p>
        Projeto independente que coleta a legislação federal vigente com fonte e hash, formaliza dispositivos e procura impossibilidades de cumprimento
        simultâneo com Z3, com prova em Lean 4 quando o solver conclui que não há como cumprir. Também aponta possíveis divergências por comparação de texto e
        por agentes de IA, publicadas como não revisadas até a leitura humana.
      </p>
      <p>
        Snapshot <code>{manifest.snapshot_id}</code>, referência {formatDate(manifest.as_of)}. {manifest.mode === 'demo' ? 'Modo demonstração: dados sintéticos.' : 'Dados oficiais abertos.'} Não
        constitui parecer jurídico.
      </p>
      <button type="button" className="secondary" onClick={() => go('/methodology')}>
        Ler a metodologia
      </button>
    </>
  )
}

export function App() {
  const [state, retry] = useAsync(loadManifest, 'manifest')
  return (
    <Async state={state} retry={retry}>
      {(manifest) => <Shell manifest={manifest} />}
    </Async>
  )
}
