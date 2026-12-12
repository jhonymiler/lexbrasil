// SEO do site estático. As telas vivem atrás de "#/", que buscadores não indexam: por isso cada norma ganha uma página
// HTML própria em /normas/<slug>/, com título, ementa, trecho do texto vigente e dados estruturados (schema.org Legislation).
// Também grava sitemap.xml e robots.txt e completa o index.html com canonical, Open Graph e JSON-LD.
// Uso, depois do vite build de produção: node scripts/seo.mjs [dist]. SITE_URL (ex.: https://lexbrasil-six.vercel.app) dá as
// URLs absolutas exigidas por canonical, sitemap e Open Graph; sem ela, só as páginas e o robots.txt são gerados.
// GOOGLE_SITE_VERIFICATION (opcional) grava a meta de verificação do Google Search Console.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const EXCERPT = 1500
const CSS = 'body{margin:0;background:#f3f5f8;color:#182239;font:16px/1.6 system-ui,-apple-system,"Segoe UI",sans-serif}main{max-width:760px;margin:0 auto;padding:32px 20px 48px}nav{font-size:14px;color:#657084}a{color:#344ba7}h1{font:600 30px/1.2 Georgia,serif;margin:12px 0}dl{display:grid;grid-template-columns:max-content 1fr;gap:4px 14px;font-size:14px}dt{color:#657084}.text{background:#fff;border:1px solid #e0e4eb;border-radius:8px;padding:16px 20px;white-space:pre-line}.cta{display:inline-block;margin:18px 0;padding:10px 16px;border-radius:6px;background:#344ba7;color:#fff;text-decoration:none;font-weight:600}footer{font-size:13px;color:#657084;margin-top:28px}'

export const escape = (text) => String(text ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c])

/** "urn:lex:br:federal:decreto.lei:1937-11-13;2131" → "decreto-lei-2131-1937". */
export function slugOf(norm) {
  const urn = /^urn:lex:br:federal:([^:]+):(\d{4})[^;]*;(.+)$/.exec(norm.canonical_key)
  const raw = urn ? `${urn[1]}-${urn[3]}-${urn[2]}` : norm.id
  return raw
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
}

/** Slugs únicos e estáveis: em colisão, o seguinte ganha o começo do id. */
export function slugs(index) {
  const taken = new Set()
  const out = new Map()
  for (const norm of index) {
    let slug = slugOf(norm)
    if (taken.has(slug)) slug = `${slug}-${norm.id.replace(/^nm_/, '').slice(0, 6)}`
    taken.add(slug)
    out.set(norm.id, slug)
  }
  return out
}

const describe = (norm) => {
  const text = norm.summary?.trim() || `${norm.title}: norma federal vigente.`
  return text.length > 160 ? `${text.slice(0, 157).trimEnd()}…` : text
}

/**
 * Estatísticas nas páginas de norma, para quem já aceitou no site (mesma chave e mesmos carregadores de src/analytics.ts).
 * Estas páginas não têm aviso de privacidade próprio, então quem nunca aceitou não é medido aqui.
 */
export function analyticsScript(id) {
  return `(function () {
  try { if (localStorage.getItem('lexbrasil.analytics.v1') !== 'granted') return } catch (e) { return }
  var id = ${JSON.stringify(id)}, layer = (window.dataLayer = window.dataLayer || []), script = document.createElement('script')
  script.async = true
  if (id.indexOf('GTM-') === 0) {
    layer.push({ 'gtm.start': Date.now(), event: 'gtm.js' })
    layer.push({ event: 'lexbrasil_page_view', page_title: document.title, page_location: location.href })
    script.src = 'https://www.googletagmanager.com/gtm.js?id=' + encodeURIComponent(id)
  } else {
    window.gtag = function () { layer.push(arguments) }
    window.gtag('js', new Date())
    window.gtag('config', id, { allow_google_signals: false, allow_ad_personalization_signals: false })
    script.src = 'https://www.googletagmanager.com/gtag/js?id=' + encodeURIComponent(id)
  }
  document.head.appendChild(script)
})()
`
}

export function normPage({ norm, slug, excerpt, urn, site, base, asOf, analytics = false }) {
  const url = site ? `${site}${base}normas/${slug}/` : null
  const reader = `${base}#/norms/${norm.id}`
  // Só a URN confirmada pela fonte (a do documento) vira link: a chave canônica pode ser palpite sem página no normas.leg.br.
  const source = urn ? `https://normas.leg.br/?urn=${urn}` : null
  const title = `${norm.title} — texto vigente | LexBrasil`
  const data = {
    '@context': 'https://schema.org',
    '@type': 'Legislation',
    name: norm.title,
    legislationIdentifier: norm.canonical_key,
    legislationJurisdiction: 'BR',
    legislationLegalForce: 'InForce',
    inLanguage: 'pt-BR',
    ...(norm.signed_on && { legislationDate: norm.signed_on }),
    ...(norm.summary && { description: norm.summary }),
    ...(norm.alternate_names?.length && { alternateName: norm.alternate_names }),
    ...(norm.keywords?.length && { keywords: norm.keywords.join(', ') }),
    ...(url && { url }),
    ...(source && { isBasedOn: source }),
  }
  return `<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)}</title>
<meta name="description" content="${escape(describe(norm))}">
${url ? `<link rel="canonical" href="${escape(url)}">\n<meta property="og:url" content="${escape(url)}">\n<meta property="og:image" content="${escape(`${site}${base}og.png`)}">\n` : ''}<meta property="og:type" content="article">
<meta property="og:site_name" content="LexBrasil">
<meta property="og:locale" content="pt_BR">
<meta property="og:title" content="${escape(norm.title)}">
<meta property="og:description" content="${escape(describe(norm))}">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#171e32">
<script type="application/ld+json">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>
<link rel="stylesheet" href="${base}normas/estilo.css">
${analytics ? `<script src="${base}normas/estatisticas.js" defer></script>\n` : ''}</head>
<body>
<main>
<nav><a href="${base}">LexBrasil</a> › <a href="${base}#/norms">Biblioteca legislativa</a></nav>
<h1>${escape(norm.title)}</h1>
${norm.summary ? `<p>${escape(norm.summary)}</p>\n` : ''}<dl>
${norm.signed_on ? `<dt>Assinatura</dt><dd>${escape(norm.signed_on.split('-').reverse().join('/'))}</dd>\n` : ''}<dt>Identificador</dt><dd>${escape(norm.canonical_key)}</dd>
<dt>Dispositivos com texto</dt><dd>${norm.provisions ? norm.provisions.toLocaleString('pt-BR') : 'a fonte publica só os metadados'}</dd>
</dl>
<a class="cta" href="${escape(reader)}">Ler o texto vigente, com histórico de redações</a>
${excerpt ? `<h2>Início do texto vigente</h2>\n<div class="text">${escape(excerpt)}</div>\n<p><a href="${escape(reader)}">Continuar lendo no LexBrasil</a></p>\n` : ''}<footer>${source ? `Fonte oficial: <a href="${escape(source)}" rel="nofollow">normas.leg.br</a> (CC BY 4.0). ` : ''}Texto de referência em ${escape(asOf)}. Não constitui parecer jurídico.</footer>
</main>
</body>
</html>
`
}

export function sitemap(urls, lastmod) {
  const items = urls.map((url) => `<url><loc>${escape(url)}</loc><lastmod>${lastmod}</lastmod></url>`).join('\n')
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${items}\n</urlset>\n`
}

/** Tags do index.html que dependem do endereço público do site. */
export function homeTags({ site, base, manifest, verification }) {
  const home = site ? `${site}${base}` : null
  const graph = [
    { '@type': 'WebSite', name: 'LexBrasil', inLanguage: 'pt-BR', ...(home && { url: home }) },
    {
      '@type': 'Dataset',
      name: 'LexBrasil — legislação federal brasileira vigente',
      description: 'Normas federais vigentes com texto por dispositivo, histórico de redações, fonte e hash de cada captura, e possíveis divergências entre normas com método e limitações.',
      inLanguage: 'pt-BR',
      license: 'https://creativecommons.org/licenses/by/4.0/',
      isAccessibleForFree: true,
      temporalCoverage: `../${manifest.as_of}`,
      spatialCoverage: 'Brasil',
      ...(home && { url: home, distribution: [{ '@type': 'DataDownload', encodingFormat: 'application/json', contentUrl: `${home}data/manifest.json` }] }),
    },
  ]
  return [
    verification && `<meta name="google-site-verification" content="${escape(verification)}">`,
    home && `<link rel="canonical" href="${escape(home)}">`,
    home && `<meta property="og:url" content="${escape(home)}">`,
    home && `<meta property="og:image" content="${escape(`${home}og.png`)}">`,
    `<script type="application/ld+json">${JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replace(/</g, '\\u003c')}</script>`,
  ]
    .filter(Boolean)
    .join('\n    ')
}

function excerptOf(document) {
  let text = ''
  for (const provision of document.provisions ?? []) {
    if (text.length >= EXCERPT) break
    text += `${provision.label ? `${provision.label} ` : ''}${provision.text}\n`
  }
  return text.length > EXCERPT ? `${text.slice(0, EXCERPT).trimEnd()}…` : text.trim()
}

function main() {
  const dist = resolve(process.argv[2] ?? 'dist')
  const base = process.env.BASE_PATH ?? '/'
  const site = process.env.SITE_URL?.replace(/\/+$/, '') || null
  const tag = process.env.VITE_GA_ID?.trim() || null
  const manifest = JSON.parse(readFileSync(join(dist, 'data/manifest.json'), 'utf8'))
  if (manifest.mode !== 'production') return console.log('seo: snapshot de demonstração, nada a indexar')
  const folder = join(dist, 'data/snapshots', manifest.snapshot_id, 'norms')
  const index = JSON.parse(readFileSync(join(folder, 'index-all.json'), 'utf8')).filter((norm) => !norm.synthetic)
  const names = slugs(index)
  for (const norm of index) {
    const slug = names.get(norm.id)
    const document = JSON.parse(readFileSync(join(folder, `${norm.id}.json`), 'utf8'))
    mkdirSync(join(dist, 'normas', slug), { recursive: true })
    writeFileSync(join(dist, 'normas', slug, 'index.html'), normPage({ norm, slug, excerpt: excerptOf(document), urn: document.norm?.urn, site, base, asOf: manifest.as_of, analytics: tag !== null }))
  }
  writeFileSync(join(dist, 'normas', 'estilo.css'), CSS)
  if (tag) writeFileSync(join(dist, 'normas', 'estatisticas.js'), analyticsScript(tag))
  writeFileSync(join(dist, 'robots.txt'), `User-agent: *\nAllow: /\n${site ? `Sitemap: ${site}${base}sitemap.xml\n` : ''}`)
  if (site) writeFileSync(join(dist, 'sitemap.xml'), sitemap([`${site}${base}`, ...index.map((norm) => `${site}${base}normas/${names.get(norm.id)}/`)], manifest.as_of))
  const html = join(dist, 'index.html')
  const tags = homeTags({ site, base, manifest, verification: process.env.GOOGLE_SITE_VERIFICATION })
  writeFileSync(html, readFileSync(html, 'utf8').replace('</head>', `    ${tags}\n  </head>`))
  console.log(`seo: ${index.length} páginas de normas${site ? `, sitemap.xml para ${site}${base}` : ' (sem SITE_URL: sem sitemap nem canonical)'}`)
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main()
