import { useEffect, useState } from 'react'

// Rotas em hash (#/norms/x?q=y): funcionam em qualquer hosting estático e base path, sem fallback do servidor.
export type Location = { path: string; query: URLSearchParams }

export function parseHash(hash: string): Location {
  const raw = hash.replace(/^#/, '') || '/'
  const [path, search = ''] = raw.split('?', 2)
  return { path: path.startsWith('/') ? path : `/${path}`, query: new URLSearchParams(search) }
}

export function href(path: string, query?: Record<string, string | undefined>): string {
  const search = new URLSearchParams(Object.entries(query ?? {}).filter((entry): entry is [string, string] => Boolean(entry[1])))
  const suffix = search.toString()
  return `#${path}${suffix ? `?${suffix}` : ''}`
}

export function useLocation(): Location {
  const [location, setLocation] = useState(() => parseHash(window.location.hash))
  useEffect(() => {
    const update = () => setLocation(parseHash(window.location.hash))
    window.addEventListener('hashchange', update)
    return () => window.removeEventListener('hashchange', update)
  }, [])
  return location
}

/** Atualiza filtros na URL sem criar entrada de histórico a cada tecla. */
export function replaceQuery(path: string, query: Record<string, string | undefined>) {
  window.history.replaceState(null, '', href(path, query))
  window.dispatchEvent(new HashChangeEvent('hashchange'))
}

/** Navega (cria entrada de histórico); equivalente ao `showPage` do template. */
export function go(path: string, query?: Record<string, string | undefined>) {
  window.location.hash = href(path, query).slice(1)
}
