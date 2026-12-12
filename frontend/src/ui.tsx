import { type ReactNode, createContext, useCallback, useContext, useEffect, useState } from 'react'
import { href } from './router'

/** Atalhos para as páginas de exploração e de detalhe ligadas à tela atual. */
export function QuickLinks({ links }: { links: [label: string, path: string, query?: Record<string, string>][] }) {
  return (
    <nav className="quick-links" aria-label="Atalhos">
      {links.map(([label, path, query]) => (
        <a key={label} href={href(path, query)}>
          {label} →
        </a>
      ))}
    </nav>
  )
}

type State<T> = { status: 'loading' } | { status: 'error'; error: Error } | { status: 'ready'; data: T }

export function useAsync<T>(load: () => Promise<T>, key: string): [State<T>, () => void] {
  const [state, setState] = useState<State<T>>({ status: 'loading' })
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    let active = true
    setState({ status: 'loading' })
    load().then(
      (data) => active && setState({ status: 'ready', data }),
      (error: Error) => active && setState({ status: 'error', error }),
    )
    return () => {
      active = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `key` identifica o recurso; `load` muda a cada render.
  }, [key, attempt])
  return [state, useCallback(() => setAttempt((n) => n + 1), [])]
}

/** Carga, erro com nova tentativa e conteúdo; nunca mostra dado parcial como completo. */
export function Async<T>({ state, retry, children }: { state: State<T>; retry: () => void; children: (data: T) => ReactNode }) {
  if (state.status === 'loading') {
    return (
      <div role="status" aria-live="polite" className="p-empty">
        Carregando dados do snapshot…
      </div>
    )
  }
  if (state.status === 'error') {
    return (
      <div role="alert" className="p-banner">
        <b>Não foi possível carregar os dados do snapshot.</b>
        <p>{state.error.message}</p>
        <button type="button" className="secondary" onClick={retry} style={{ marginTop: 8 }}>
          Tentar novamente
        </button>
      </div>
    )
  }
  return <>{children(state.data)}</>
}

/** Carrega e renderiza: atalho para o par useAsync + Async. */
export function Load<T>({ load, id, children }: { load: () => Promise<T>; id: string; children: (data: T) => ReactNode }) {
  const [state, retry] = useAsync(load, id)
  return (
    <Async state={state} retry={retry}>
      {children}
    </Async>
  )
}

type Ui = { toast: (message: string) => void; modal: (title: string, body: ReactNode) => void; closeModal: () => void }
export const UiContext = createContext<Ui>({ toast: () => {}, modal: () => {}, closeModal: () => {} })
export const useUi = () => useContext(UiContext)

export function download(name: string, data: unknown) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function copyText(text: string, toast: (message: string) => void, done = 'Texto copiado.') {
  const fallback = () => {
    const area = document.createElement('textarea')
    area.value = text
    document.body.append(area)
    area.select()
    try {
      document.execCommand('copy')
      toast(done)
    } catch {
      toast('Selecione o texto para copiar.')
    }
    area.remove()
  }
  if (navigator.clipboard && isSecureContext) navigator.clipboard.writeText(text).then(() => toast(done), fallback)
  else fallback()
}

/** Preferência guardada só neste navegador (as mesmas chaves do template). */
export function useStored<T>(key: string, initial: T): [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      return (JSON.parse(localStorage.getItem(key) ?? 'null') as T) ?? initial
    } catch {
      return initial
    }
  })
  const save = useCallback(
    (next: T) => {
      setValue(next)
      try {
        localStorage.setItem(key, JSON.stringify(next))
      } catch {
        // Armazenamento indisponível: vale só nesta sessão.
      }
    },
    [key],
  )
  return [value, save]
}

/** Marca, sem HTML cru, os trechos de `text` que casam com `pattern`; `render` decide o elemento. */
export function highlight(text: string, pattern: RegExp | null, render: (match: string, index: number) => ReactNode): ReactNode[] {
  if (!pattern) return [text]
  const parts: ReactNode[] = []
  let last = 0
  let index = 0
  for (const match of text.matchAll(pattern)) {
    if (!match[0]) continue
    parts.push(text.slice(last, match.index))
    parts.push(render(match[0], index++))
    last = match.index + match[0].length
  }
  parts.push(text.slice(last))
  return parts
}

