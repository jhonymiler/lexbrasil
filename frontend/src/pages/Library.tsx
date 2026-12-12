import { type ReactNode, useEffect, useMemo, useState } from 'react'
import { type NormDocument, type NormSummary, type Provision, loadIndex, loadNorm } from '../data'
import { boundText, count, formatDate, matches, modality, normasUrl, typeLabel, versionTypeText } from '../format'
import { Ico } from '../icons'
import { type Group, amenders, depth, groups, internalReferences, versionsOf } from '../provisions'
import { go } from '../router'
import { termPattern } from '../search'
import { Load, copyText, useStored, useUi } from '../ui'
import { AtlasSvg } from './AtlasSvg'

const LIMIT = 80

export function PortalHeading({ eyebrow, title, text, children }: { eyebrow: string; title: string; text: ReactNode; children?: ReactNode }) {
  return (
    <div className="p-heading">
      <div>
        <div className="p-eyebrow">{eyebrow}</div>
        <h1>{title}</h1>
        <p>{text}</p>
      </div>
      {children}
    </div>
  )
}

export const bookmarkKey = (normId: string, path: string) => `${normId}|${path}`

export function LibraryPage({ id, path, query }: { id?: string; path?: string; query: URLSearchParams }) {
  const [text, setText] = useState(query.get('q') ?? '')
  const [type, setType] = useState(query.get('type') ?? 'Todas')
  const [saved, setSaved] = useState(false)
  const range: [string, string] | null = query.get('from') ? [query.get('from')!, query.get('to') ?? '9999'] : null

  return (
    <>
      <PortalHeading eyebrow="Biblioteca pública" title="Biblioteca legislativa" text="Encontre normas e artigos vigentes, explore remissões e consulte o texto oficial.">
        <button type="button" className="p-btn" onClick={() => go('/')}>
          Início
        </button>
      </PortalHeading>
      <Load load={loadIndex} id="index">
        {(index) => {
          const fallback = index.find((norm) => norm.type === 'constituicao') ?? index.find((norm) => norm.provisions > 0) ?? index[0]
          const normId = id ?? fallback?.id
          return (
            <div className="p-library">
              <section className="p-box p-compact" aria-label="Normas">
                <h3>Normas</h3>
                <div className="p-filterrow">
                  <input className="p-field" id="libQuery" value={text} onChange={(event) => setText(event.target.value)} placeholder="Filtrar por nome, número ou assunto" aria-label="Filtrar biblioteca" />
                </div>
                <select id="libArea" className="p-field" aria-label="Tipo de norma" value={type} onChange={(event) => setType(event.target.value)}>
                  <option>Todas</option>
                  {[...new Set(index.map((norm) => norm.type))].map((kind) => (
                    <option key={kind} value={kind}>
                      {typeLabel(kind)}
                    </option>
                  ))}
                </select>
                {range && (
                  <p className="p-subtle" style={{ marginTop: 8 }}>
                    Assinadas de {range[0]} a {range[1] === '9999' ? 'hoje' : range[1]}.{' '}
                    <button type="button" className="p-link" onClick={() => go('/norms')}>
                      Limpar período
                    </button>
                  </p>
                )}
                <div style={{ marginTop: 8 }}>
                  <button type="button" className={`p-btn${saved ? ' selected' : ''}`} aria-pressed={saved} onClick={() => setSaved(!saved)}>
                    {saved ? 'Mostrar todas' : 'Meus salvos'}
                  </button>
                </div>
                <div id="libraryList">{saved ? <SavedList /> : <NormList index={index} text={text} type={type} range={range} selected={normId} />}</div>
              </section>
              <section className="p-box p-reader" id="lawReader" aria-label="Leitor">
                {normId ? (
                  <Load load={() => loadNorm(normId)} id={normId}>
                    {(doc) => <Reader key={doc.norm.id} doc={doc} path={path} query={query.get('h') ?? ''} />}
                  </Load>
                ) : (
                  <div className="p-empty">O acervo deste snapshot está vazio.</div>
                )}
              </section>
            </div>
          )
        }}
      </Load>
    </>
  )
}

function NormList({ index, text, type, range, selected }: { index: NormSummary[]; text: string; type: string; range: [string, string] | null; selected?: string }) {
  const rows = useMemo(() => {
    const year = (norm: NormSummary) => (norm.signed_on ?? norm.canonical_key.split(':')[5] ?? '').slice(0, 4)
    return index
      .filter((norm) => type === 'Todas' || norm.type === type)
      .filter((norm) => !range || (year(norm) >= range[0] && year(norm) <= range[1]))
      .filter((norm) => !text.trim() || matches(text, norm.title, norm.number, norm.summary, ...(norm.alternate_names ?? []), ...(norm.keywords ?? [])))
      .sort((a, b) => Number(b.provisions > 0) - Number(a.provisions > 0))
  }, [index, text, type, range])
  return (
    <>
      <div className="p-subtle" style={{ marginTop: 10 }}>
        {count.format(rows.length)} norma(s){rows.length > LIMIT && ` · mostrando ${LIMIT}`}
      </div>
      <div className="p-list" style={{ maxHeight: 640, overflow: 'auto' }}>
        {rows.slice(0, LIMIT).map((norm) => (
          <button key={norm.id} type="button" className={norm.id === selected ? 'active' : undefined} aria-current={norm.id === selected ? 'true' : undefined} onClick={() => go(`/norms/${norm.id}`)}>
            <b>{norm.title}</b>
            <small>
              {typeLabel(norm.type)} · {norm.provisions ? `${count.format(norm.provisions)} dispositivos` : 'só metadados na fonte'}
              {norm.findings > 0 && ` · ${norm.findings} possível(is) divergência(s)`}
            </small>
          </button>
        ))}
        {rows.length === 0 && <div className="p-empty">Nenhuma norma com esses filtros.</div>}
      </div>
    </>
  )
}

function SavedList() {
  const [bookmarks] = useStored<string[]>('lexpublic:bookmarks', [])
  const valid = bookmarks.filter((key) => key.includes('|'))
  return (
    <>
      <div className="p-subtle" style={{ marginTop: 10 }}>
        {valid.length} dispositivo(s) salvo(s) neste navegador
      </div>
      <div className="p-list">
        {valid.map((key) => {
          const [normId, path] = key.split('|')
          return (
            <button key={key} type="button" onClick={() => go(`/norms/${normId}/p/${path}`)}>
              <b>{path.replaceAll(':', ' ').replaceAll('/', ' › ')}</b>
              <small>{normId}</small>
            </button>
          )
        })}
        {valid.length === 0 && <div className="p-empty">Nenhum dispositivo salvo. Use “Salvar” no leitor.</div>}
      </div>
    </>
  )
}

type Tab = 'text' | 'relations' | 'study' | 'history' | 'logic'
const tabs: [Tab, string][] = [
  ['text', 'Texto e fonte'],
  ['relations', 'Relações'],
  ['study', 'Estudar'],
  ['history', 'Histórico'],
  ['logic', 'Lógica'],
]

function Reader({ doc, path, query }: { doc: NormDocument; path?: string; query: string }) {
  const { toast } = useUi()
  const [tab, setTab] = useState<Tab>('text')
  const [marked, setMarked] = useState(true)
  const [bookmarks, setBookmarks] = useStored<string[]>('lexpublic:bookmarks', [])
  const all = useMemo(() => groups(doc.provisions), [doc])
  const known = useMemo(() => new Set(all.map((group) => group.key)), [all])
  const position = Math.max(0, path ? all.findIndex((group) => group.key === path.split('/')[0]) : 0)
  const group: Group | undefined = all[position]
  const selected = group?.items.find((item) => item.path === path) ?? group?.head

  useEffect(() => {
    if (path) document.getElementById(`p-${path}`)?.scrollIntoView({ block: 'nearest' })
  }, [path])

  if (!group || !selected) return <NoText doc={doc} />

  const key = bookmarkKey(doc.norm.id, selected.path)
  const saved = bookmarks.includes(key)
  const open = (target: string) => go(`/norms/${doc.norm.id}/p/${target}`)
  const queryPattern = marked ? termPattern(query) : null

  const render = (text: string): ReactNode[] => {
    const refs = marked ? internalReferences(text).filter((ref) => known.has(ref.path) && ref.path !== group.key) : []
    const out: ReactNode[] = []
    let last = 0
    const plain = (piece: string, at: number) => {
      if (!queryPattern) return out.push(piece)
      let cursor = 0
      for (const match of piece.matchAll(queryPattern)) {
        out.push(piece.slice(cursor, match.index))
        out.push(<mark key={`t${at}-${match.index}`}>{match[0]}</mark>)
        cursor = match.index + match[0].length
      }
      out.push(piece.slice(cursor))
    }
    for (const ref of refs) {
      plain(text.slice(last, ref.start), last)
      out.push(
        <mark
          key={`r${ref.start}`}
          tabIndex={0}
          role="button"
          title={`Ir para ${ref.path.replace('art:', 'art. ')}`}
          onClick={() => open(ref.path)}
          onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), open(ref.path))}
        >
          {text.slice(ref.start, ref.end)}
        </mark>,
      )
      last = ref.end
    }
    plain(text.slice(last), last)
    return out
  }

  const citation = `${group.items.map((item) => `${item.label} ${item.text}`).join('\n')}\n\n${doc.norm.title} (fonte: normas.leg.br)`

  return (
    <>
      <div className="p-cardtop">
        <div className="p-chips">
          <span className="p-chip">{typeLabel(doc.norm.type)}</span>
          {(selected.source_locator.context ?? []).slice(0, 1).map((heading) => (
            <span className="p-chip" key={heading}>
              {heading}
            </span>
          ))}
        </div>
        <button
          type="button"
          className="p-btn"
          aria-pressed={saved}
          onClick={() => {
            setBookmarks(saved ? bookmarks.filter((item) => item !== key) : [...bookmarks, key])
            toast(saved ? 'Removido dos salvos.' : 'Salvo neste navegador.')
          }}
        >
          <Ico name="file" />
          {saved ? '✓ Salvo' : 'Salvar'}
        </button>
      </div>
      <h2>
        {group.head.label} — {doc.norm.title}
      </h2>
      <p className="p-subtle">{(selected.source_locator.context ?? []).join(' › ') || 'Texto da fonte oficial'}</p>
      <div className="p-filterrow" style={{ justifyContent: 'flex-end', alignItems: 'center' }}>
        <button type="button" className="p-btn" disabled={position === 0} onClick={() => open(all[position - 1].key)}>
          ← Anterior
        </button>
        <select className="p-field" aria-label="Artigo" value={group.key} onChange={(event) => open(event.target.value)} style={{ maxWidth: 180 }}>
          {all.map((item) => (
            <option key={item.key} value={item.key}>
              {item.head.label}
            </option>
          ))}
        </select>
        <button type="button" className="p-btn" disabled={position === all.length - 1} onClick={() => open(all[position + 1].key)}>
          Próximo →
        </button>
        <button type="button" className="p-btn" onClick={() => setMarked(!marked)}>
          {marked ? 'Ocultar destaques' : 'Destacar remissões'}
        </button>
        <button type="button" className="p-btn" onClick={() => copyText(citation, toast, 'Trecho copiado.')}>
          Copiar trecho
        </button>
      </div>
      <div className="p-article">
        {group.items.map((item) => (
          <p
            key={item.path}
            id={`p-${item.path}`}
            className={[depth(item.path) ? 'item' : '', item.path === path ? 'selected' : ''].join(' ').trim() || undefined}
            style={{ paddingLeft: depth(item.path) * 16 || undefined }}
          >
            {depth(item.path) > 0 && <span className="label">{item.label}</span>}
            {render(item.text)}
          </p>
        ))}
      </div>
      <div className="p-tabs" role="tablist" aria-label="Sobre este artigo">
        {tabs.map(([value, label]) => (
          <button key={value} type="button" role="tab" id={`tab-${value}`} aria-selected={tab === value} aria-controls="lawTab" className={tab === value ? 'active' : undefined} onClick={() => setTab(value)}>
            {label}
          </button>
        ))}
      </div>
      <div role="tabpanel" id="lawTab" aria-labelledby={`tab-${tab}`}>
        {tab === 'text' && <TextTab doc={doc} provision={selected} />}
        {tab === 'relations' && <RelationsTab doc={doc} group={group} all={all} known={known} open={open} />}
        {tab === 'study' && <StudyTab doc={doc} group={group} />}
        {tab === 'history' && <HistoryTab doc={doc} provision={selected} />}
        {tab === 'logic' && <LogicTab group={group} />}
      </div>
    </>
  )
}

function NoText({ doc }: { doc: NormDocument }) {
  return (
    <>
      <div className="p-cardtop">
        <div className="p-chips">
          <span className="p-chip">{typeLabel(doc.norm.type)}</span>
          {doc.metadata?.signed_on && <span className="p-chip">Assinada em {formatDate(doc.metadata.signed_on)}</span>}
        </div>
      </div>
      <h2>{doc.norm.title}</h2>
      <p className="p-subtle">As fontes consultadas (normas.leg.br e compilações do Senado e da Câmara) publicam só os metadados desta norma; o texto não está disponível nelas.</p>
      {doc.norm.summary && <div className="p-article" style={{ fontSize: 16 }}>{doc.norm.summary}</div>}
      <div className="p-chips">
        {[...(doc.metadata?.classes ?? []), ...(doc.metadata?.keywords ?? [])].slice(0, 12).map((keyword) => (
          <span className="p-chip" key={keyword}>
            {keyword}
          </span>
        ))}
      </div>
      {doc.norm.urn && (
        <div style={{ marginTop: 14 }}>
          <a href={normasUrl(doc.norm.urn)} target="_blank" rel="noopener noreferrer">
            Abrir na fonte oficial ↗
          </a>
        </div>
      )}
    </>
  )
}

function TextTab({ doc, provision }: { doc: NormDocument; provision: Provision }) {
  const source = provision.source_locator
  if (source.compilation)
    return (
      <>
        <p>
          Texto vigente segundo a compilação monovigente {source.compilation === 'ATMVA' ? 'do Senado Federal' : 'da Câmara dos Deputados'}
          {source.updated_at ? `, atualizada em ${formatDate(source.updated_at)}` : ''}. A fonte não informa desde quando vale esta redação.
          {provision.notes.map((note) => ` ${note.text}.`)}
        </p>
        <p className="p-subtle" style={{ marginTop: 8 }}>
          Compilação não substitui o texto publicado no Diário Oficial da União · hash <code title={provision.hash}>{provision.hash.slice(0, 12)}…</code>
        </p>
        {source.url && (
          <div style={{ marginTop: 12 }}>
            <a href={source.url} target="_blank" rel="noopener noreferrer">
              Abrir compilação na fonte ↗
            </a>
          </div>
        )}
      </>
    )
  return (
    <>
      <p>
        Redação vigente desde {boundText(provision.validity.start)} ({versionTypeText(provision.source_locator.type).toLowerCase()}).
        {provision.notes.map((note) => ` ${note.text}.`)}
      </p>
      <p className="p-subtle" style={{ marginTop: 8 }}>
        Identificador LexML: <code>{provision.source_locator.lexml ?? '—'}</code> · hash <code title={provision.hash}>{provision.hash.slice(0, 12)}…</code>
      </p>
      {doc.norm.urn && (
        <div style={{ marginTop: 12 }}>
          <a href={normasUrl(doc.norm.urn)} target="_blank" rel="noopener noreferrer">
            Abrir texto oficial ↗
          </a>
        </div>
      )}
    </>
  )
}

function RelationsTab({ doc, group, all, known, open }: { doc: NormDocument; group: Group; all: Group[]; known: Set<string>; open: (path: string) => void }) {
  const position = all.indexOf(group)
  const refs = [...new Set(group.items.flatMap((item) => internalReferences(item.text).map((ref) => ref.path)))].filter((path) => known.has(path) && path !== group.key)
  const label = (path: string) => all.find((item) => item.key === path)?.head.label ?? path
  const changes = amenders(group.items)
  const items = [
    ...changes.slice(0, 4).map((change) => ({
      key: `by${change.name}`,
      title: change.name.replace(/ de \d{2}\/\d{2}\/\d{4}$/, ''),
      subtitle: `deu redação a ${change.count} item(ns)`,
      strong: true,
      label: `${change.name}: deu redação a ${change.count} item(ns) deste artigo`,
      onSelect: () => go('/search', { q: change.name.replace(/ de \d{2}\/\d{2}\/\d{4}$/, '') }),
    })),
    ...refs.slice(0, 3).map((path) => ({ key: path, title: label(path), subtitle: 'citado no texto', strong: true, label: `${label(path)}, citado no texto`, onSelect: () => open(path) })),
    ...[all[position - 1], all[position + 1]].filter(Boolean).map((item) => ({
      key: `n${item.key}`,
      title: item.head.label,
      subtitle: position > all.indexOf(item) ? 'artigo anterior' : 'artigo seguinte',
      strong: false,
      label: `${item.head.label}, ${position > all.indexOf(item) ? 'artigo anterior' : 'artigo seguinte'}`,
      onSelect: () => open(item.key),
    })),
  ]
  return (
    <>
      <p>Relações extraídas do próprio texto e da fonte: normas que deram a redação, artigos citados e vizinhos. Linha contínua: relação registrada; tracejada: proximidade.</p>
      <AtlasSvg mini center={{ title: group.head.label, subtitle: doc.norm.title }} items={items} />
      <div className="p-filterrow">
        <button type="button" className="p-btn primary" onClick={() => go(`/atlas/${doc.norm.id}`)}>
          Abrir atlas da norma
        </button>
      </div>
    </>
  )
}

function StudyTab({ doc, group }: { doc: NormDocument; group: Group }) {
  const context = group.head.source_locator.context ?? []
  const counts = { inc: 0, par: 0, ali: 0 }
  for (const item of group.items) {
    const kind = item.path.split('/').at(-1)?.split(':')[0]
    if (kind === 'inc' || kind === 'par' || kind === 'ali') counts[kind]++
  }
  return (
    <>
      <h3>Estrutura do artigo</h3>
      <p style={{ margin: '10px 0' }}>
        {group.head.label} tem {counts.inc} inciso(s), {counts.par} parágrafo(s) e {counts.ali} alínea(s) vigentes. O LexBrasil não gera resumos do texto legal: estude pela redação
        oficial acima.
      </p>
      <div className="p-chips">
        {context.map((heading) => (
          <span className="p-chip" key={heading}>
            {heading}
          </span>
        ))}
      </div>
      <div style={{ marginTop: 15 }}>
        {doc.norm.type === 'constituicao' && context[0] ? (
          <button type="button" className="p-btn primary" onClick={() => go('/study', { deck: context[0] })}>
            Estudar este título
          </button>
        ) : (
          <p className="p-subtle">Os cartões de estudo cobrem os títulos da Constituição Federal.</p>
        )}
      </div>
    </>
  )
}

function HistoryTab({ doc, provision }: { doc: NormDocument; provision: Provision }) {
  const versions = versionsOf(provision)
  return (
    <>
      {versions.length > 1 ? (
        <div className="p-timeline">
          {versions.map((version) => (
            <button key={version.version_id} type="button" onClick={() => go('/history', { n: doc.norm.id, p: provision.path })}>
              {formatDate(version.validity.start)} · {versionTypeText(version.source_locator.type)}
              {version.source_locator.by?.name && ` · ${version.source_locator.by.name}`}
            </button>
          ))}
        </div>
      ) : (
        <p>Nenhuma redação anterior registrada pela fonte para {provision.label}.</p>
      )}
      <div style={{ marginTop: 15 }}>
        <button type="button" className="p-btn" onClick={() => go('/history', { n: doc.norm.id, p: provision.path })}>
          Abrir história legislativa
        </button>
      </div>
    </>
  )
}

function LogicTab({ group }: { group: Group }) {
  const rules = group.items.flatMap((item) => item.formal_rules.map((rule) => ({ ...rule, label: item.label })))
  const findings = [...new Set(group.items.flatMap((item) => item.findings))]
  if (!rules.length) {
    return (
      <>
        <div className="p-note">
          <b>Formalização não realizada</b>
          <p>Este dispositivo ainda não foi submetido à pipeline de formalização (IR, Z3 e Lean). A ausência de uma prova não significa ausência de divergências.</p>
        </div>
        <div style={{ marginTop: 12 }}>
          <button type="button" className="p-btn" onClick={() => go('/methodology')}>
            Como funciona a análise formal
          </button>
        </div>
      </>
    )
  }
  return (
    <>
      <div className="p-list">
        {rules.map((rule) => (
          <div className="p-note" key={rule.formal_rule_id}>
            <b>
              {rule.label} · {modality[rule.modality] ?? rule.modality}
            </b>
            <p>Regra {rule.rule_id}</p>
          </div>
        ))}
      </div>
      {findings.length > 0 && (
        <div className="p-filterrow">
          {findings.map((finding) => (
            <button key={finding} type="button" className="p-btn primary" onClick={() => go(`/findings/${finding}`)}>
              Investigar {finding}
            </button>
          ))}
        </div>
      )}
    </>
  )
}
