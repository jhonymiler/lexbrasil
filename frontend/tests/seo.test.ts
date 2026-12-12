import { runInNewContext } from 'node:vm'
import { describe, expect, it } from 'vitest'
import { analyticsScript, escape, homeTags, normPage, sitemap, slugOf, slugs } from '../scripts/seo.mjs'

const norm = {
  id: 'nm_3ba92caf72ff5e04b44d',
  canonical_key: 'urn:lex:br:federal:decreto.lei:1938-11-25;891',
  title: 'Decreto-Lei nº 891, de 25 de novembro de 1938',
  summary: 'Aprova a Lei de Fiscalização de Entorpecentes.',
  signed_on: '1938-11-25',
  provisions: 164,
  alternate_names: ['DEL-891-1938-11-25'],
  keywords: [],
}

describe('seo: páginas indexáveis por norma', () => {
  it('gives every norm a readable, unique slug', () => {
    expect(slugOf(norm)).toBe('decreto-lei-891-1938')
    const twins = [
      { ...norm, id: 'nm_aaaaaa111111' },
      { ...norm, id: 'nm_bbbbbb222222' },
    ]
    expect([...slugs(twins).values()]).toEqual(['decreto-lei-891-1938', 'decreto-lei-891-1938-bbbbbb'])
  })

  it('writes title, structured data, canonical and the reader link, escaping the source text', () => {
    const html = normPage({ norm, slug: 'decreto-lei-891-1938', excerpt: 'Art. 1º São consideradas <entorpecentes>…', urn: norm.canonical_key, site: 'https://lexbrasil.vercel.app', base: '/', asOf: '2026-12-11' })
    expect(html).toContain('<title>Decreto-Lei nº 891, de 25 de novembro de 1938 — texto vigente | LexBrasil</title>')
    expect(html).toContain('<link rel="canonical" href="https://lexbrasil.vercel.app/normas/decreto-lei-891-1938/">')
    expect(html).toContain('href="/#/norms/nm_3ba92caf72ff5e04b44d"')
    expect(html).toContain('&lt;entorpecentes&gt;')
    const data = JSON.parse(/<script type="application\/ld\+json">(.*)<\/script>/.exec(html)![1])
    expect(data).toMatchObject({ '@type': 'Legislation', legislationIdentifier: norm.canonical_key, legislationDate: '1938-11-25', legislationLegalForce: 'InForce' })
  })

  it('omits absolute URLs and the official link when they are unknown', () => {
    const html = normPage({ norm, slug: 's', excerpt: '', urn: null, site: null, base: '/lexbrasil/', asOf: '2026-12-11' })
    expect(html).not.toContain('canonical')
    expect(html).not.toContain('normas.leg.br/?urn')
    expect(html).toContain('href="/lexbrasil/#/norms/nm_3ba92caf72ff5e04b44d"')
  })

  it('loads the Google tag on norm pages only after the visitor accepted on the site', () => {
    const run = (id: string, choice: string | null) => {
      const appended: { src: string }[] = []
      const page = {
        localStorage: { getItem: () => choice },
        document: { title: 'DEL 891', createElement: () => ({ src: '' }), head: { appendChild: (script: { src: string }) => appended.push(script) } },
        location: { href: 'https://x.dev/normas/decreto-lei-891-1938/' },
      } as Record<string, unknown>
      page.window = page
      runInNewContext(analyticsScript(id), page)
      return { src: appended.map((script) => script.src), layer: page.dataLayer as Record<string, unknown>[] | undefined }
    }
    expect(run('GTM-PKZV7DNH', null)).toEqual({ src: [], layer: undefined })
    expect(run('GTM-PKZV7DNH', 'denied').src).toEqual([])
    const container = run('GTM-PKZV7DNH', 'granted')
    expect(container.src).toEqual(['https://www.googletagmanager.com/gtm.js?id=GTM-PKZV7DNH'])
    expect(container.layer?.[1]).toEqual({ event: 'lexbrasil_page_view', page_title: 'DEL 891', page_location: 'https://x.dev/normas/decreto-lei-891-1938/' })
    expect(run('G-TESTE12345', 'granted').src).toEqual(['https://www.googletagmanager.com/gtag/js?id=G-TESTE12345'])
    expect(normPage({ norm, slug: 's', excerpt: '', urn: null, site: null, base: '/lexbrasil/', asOf: '2026-12-11', analytics: true })).toContain('<script src="/lexbrasil/normas/estatisticas.js" defer></script>')
    expect(normPage({ norm, slug: 's', excerpt: '', urn: null, site: null, base: '/', asOf: '2026-12-11' })).not.toContain('estatisticas.js')
  })

  it('builds a sitemap and home tags only from escaped values', () => {
    expect(sitemap(['https://x.dev/?a=1&b=2'], '2026-12-11')).toContain('<loc>https://x.dev/?a=1&amp;b=2</loc>')
    const tags = homeTags({ site: 'https://x.dev', base: '/', manifest: { as_of: '2026-12-11' }, verification: 'abc"' })
    expect(tags).toContain('content="abc&quot;"')
    expect(tags).toContain('"@type":"Dataset"')
    expect(escape('<script>')).toBe('&lt;script&gt;')
  })
})
