import { useEffect, useState } from 'react'
import { type FindingSummary, loadOverview } from '../data'
import { matches, typeLabel } from '../format'
import { go } from '../router'
import { type SearchHit, search } from '../search'
import { useUi } from '../ui'

export function hitPath(hit: SearchHit): string {
  return hit.kind === 'norm' ? `/norms/${hit.norm.id}` : `/norms/${hit.normId}/p/${hit.path}`
}

/** Busca unificada do template: legislação (BM25F + trigramas, RRF) e divergências publicadas. */
export function SearchModal() {
  const { closeModal } = useUi()
  const [query, setQuery] = useState('')
  const [hits, setHits] = useState<SearchHit[] | null>(null)
  const [findings, setFindings] = useState<FindingSummary[]>([])
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    loadOverview().then((overview) => setFindings(overview.findings), () => {})
  }, [])

  useEffect(() => {
    if (!query.trim()) {
      setHits(null)
      return
    }
    let active = true
    const timer = setTimeout(() => {
      search(query, 12).then(
        (result) => active && (setHits(result), setError(null)),
        (failure: Error) => active && setError(failure.message),
      )
    }, 180)
    return () => {
      active = false
      clearTimeout(timer)
    }
  }, [query])

  const open = (path: string, params?: Record<string, string>) => {
    closeModal()
    go(path, params)
  }
  const cases = query.trim() ? findings.filter((finding) => matches(query, finding.title, finding.id)) : findings.slice(0, 3)

  return (
    <>
      <input
        id="searchInput"
        autoFocus
        aria-label="Buscar lei, artigo, conceito ou caso"
        placeholder="Lei, artigo, conceito ou caso..."
        autoComplete="off"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => event.key === 'Enter' && query.trim() && open('/search', { q: query.trim() })}
      />
      <div id="searchResults" className="search-results" aria-live="polite">
        <p className="p-subtle" style={{ marginTop: 8 }}>
          Normas e dispositivos vigentes
        </p>
        {error && <p role="alert">{error}</p>}
        {hits === null ? (
          <p className="p-subtle">Digite para pesquisar. Enter abre todos os resultados.</p>
        ) : hits.length === 0 ? (
          <p>Nenhum dispositivo encontrado.</p>
        ) : (
          hits.map((hit) => (
            <button key={hitPath(hit)} type="button" onClick={() => open(hitPath(hit))}>
              <b>{hit.kind === 'norm' ? hit.norm.title : `${hit.label} · ${hit.normTitle}`}</b>
              <small>{hit.kind === 'norm' ? `${typeLabel(hit.norm.type)} · ${hit.norm.provisions ? `${hit.norm.provisions} dispositivos` : 'sem texto estruturado'}` : hit.snippet}</small>
            </button>
          ))
        )}
        <p className="p-subtle" style={{ marginTop: 10 }}>
          Divergências publicadas
        </p>
        {cases.length ? (
          cases.map((finding) => (
            <button key={finding.id} type="button" onClick={() => open(`/findings/${finding.id}`)}>
              <b>{finding.title}</b>
              <small>{finding.id}</small>
            </button>
          ))
        ) : (
          <p>Nenhuma divergência publicada{query.trim() ? ' com esses termos' : ' neste snapshot'}.</p>
        )}
      </div>
    </>
  )
}
