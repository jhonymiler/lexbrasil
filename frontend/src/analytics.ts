// Google Analytics 4, opcional e só com consentimento (LGPD). Sem VITE_GA_ID no build, nada do Google é carregado e o
// aviso de privacidade nem aparece; com ele, o script só entra depois que o visitante aceita.
// O ID pode ser do GA4 (G-…, via gtag.js) ou de um contêiner do Tag Manager (GTM-…, via gtm.js); no contêiner, cada tela
// vira o evento `lexbrasil_page_view` no dataLayer, e a tag do GA4 configurada no Tag Manager é que o envia.
const id = (import.meta.env.VITE_GA_ID as string | undefined)?.trim() || null
const container = id?.startsWith('GTM-') ?? false
const KEY = 'lexbrasil.analytics.v1'

export type Choice = 'granted' | 'denied'

declare global {
  interface Window {
    dataLayer?: unknown[]
    gtag?: (...args: unknown[]) => void
  }
}

export const analyticsEnabled = id !== null

export function storedChoice(): Choice | null {
  try {
    const value = localStorage.getItem(KEY)
    return value === 'granted' || value === 'denied' ? value : null
  } catch {
    return null
  }
}

let loaded = false

function load() {
  if (loaded || !id) return
  loaded = true
  window.dataLayer = window.dataLayer ?? []
  const script = document.createElement('script')
  script.async = true
  if (container) {
    window.dataLayer.push({ 'gtm.start': Date.now(), event: 'gtm.js' })
    script.src = `https://www.googletagmanager.com/gtm.js?id=${encodeURIComponent(id)}`
  } else {
    // O gtag.js lê o objeto `arguments`, não um array: por isso a função clássica.
    window.gtag = function gtag() {
      window.dataLayer!.push(arguments)
    }
    window.gtag('js', new Date())
    window.gtag('config', id, { send_page_view: false, allow_google_signals: false, allow_ad_personalization_signals: false })
    script.src = `https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(id)}`
  }
  document.head.append(script)
}

/** Grava a escolha; ao aceitar, carrega o Analytics. Ao recusar depois de ter aceitado, apaga os cookies _ga e recarrega. */
export function choose(choice: Choice) {
  try {
    localStorage.setItem(KEY, choice)
  } catch {
    // Sem armazenamento local a escolha vale só para esta visita.
  }
  if (choice === 'granted') return load()
  if (!loaded) return
  for (const cookie of document.cookie.split(';')) {
    const name = cookie.split('=')[0].trim()
    if (!name.startsWith('_ga')) continue
    document.cookie = `${name}=; Max-Age=0; path=/`
    document.cookie = `${name}=; Max-Age=0; path=/; domain=${location.hostname}`
  }
  location.reload()
}

if (storedChoice() === 'granted') load()

/** Página vista: as telas ficam atrás de "#/", então o caminho da tela vira o caminho da página. */
export function pageView(path: string, title: string) {
  if (!loaded) return
  const page = { page_title: title, page_location: `${location.origin}${import.meta.env.BASE_URL}${path.replace(/^\//, '')}` }
  if (container) window.dataLayer?.push({ event: 'lexbrasil_page_view', ...page })
  else window.gtag?.('event', 'page_view', page)
}
