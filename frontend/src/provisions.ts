// Leitura de dispositivos: agrupamento por artigo, remissões internas e versões em ordem.
import type { Provision, ProvisionVersion } from './data'

export type Group = { key: string; head: Provision; items: Provision[] }

export const groupKey = (path: string) => path.split('/')[0]
export const depth = (path: string) => path.split('/').length - 1

/** Artigo (ou outro item de topo) com seus incisos, parágrafos e alíneas, na ordem da norma. */
export function groups(provisions: Provision[]): Group[] {
  const byKey = new Map<string, Group>()
  for (const provision of provisions) {
    const key = groupKey(provision.path)
    const group = byKey.get(key)
    if (group) group.items.push(provision)
    else byKey.set(key, { key, head: provision, items: [provision] })
  }
  return [...byKey.values()]
}

// "art. 37", "arts. 5º", "artigo 103-B"; remissões seguidas de "da Lei", "do Decreto" etc. apontam para outra norma.
// shortcut: em listas ("arts. 5º e 6º") só o primeiro número vira link; os demais ficam como texto.
const reference = /\bart(?:igo)?s?\.?\s*(\d+)(?:\s*[º°]|o\b)?(?:-([A-Z])\b)?/gi
const external = /^[\s,]*(?:e\s+\d+\S*\s*)?d[aoe]s?\s+(?:Lei|Decreto|Constitui|C[óo]digo|Emenda|Ato|Medida|Regimento|Resolu)/i

/** Caminho interno (`art:37`, `art:103-B`) de cada remissão a artigo da mesma norma. */
export function internalReferences(text: string): { start: number; end: number; path: string }[] {
  const found: { start: number; end: number; path: string }[] = []
  for (const match of text.matchAll(reference)) {
    const end = match.index + match[0].length
    if (external.test(text.slice(end, end + 40))) continue
    found.push({ start: match.index, end, path: `art:${match[1]}${match[2] ? `-${match[2].toUpperCase()}` : ''}` })
  }
  return found
}

/** Redações de um dispositivo da mais antiga para a atual. */
export function versionsOf(provision: Provision): ProvisionVersion[] {
  const all = [...(provision.history ?? []), provision]
  return all.sort((a, b) => a.validity.start.localeCompare(b.validity.start))
}

/** Normas que deram redação a algum item do grupo, com quantos itens cada uma alterou. */
export function amenders(items: Provision[]): { name: string; urn: string | null; count: number }[] {
  const byName = new Map<string, { name: string; urn: string | null; count: number }>()
  for (const provision of items) {
    const seen = new Set<string>()
    for (const version of versionsOf(provision)) {
      const by = version.source_locator.by
      if (!by?.name || seen.has(by.name)) continue
      seen.add(by.name)
      const entry = byName.get(by.name) ?? { name: by.name, urn: by.urn?.split(/[@!]/)[0] ?? null, count: 0 }
      entry.count++
      byName.set(by.name, entry)
    }
  }
  return [...byName.values()].sort((a, b) => b.count - a.count)
}

const ordinal = (n: string) => (/^\d+$/.test(n) && Number(n) < 10 ? `${n}º` : n)

/** Nome legível de um caminho: `art:103-B/par:4/inc:I` → "Art. 103-B, § 4º, I". */
export function provisionName(path: string): string {
  return path
    .split('/')
    .map((segment) => {
      const [kind, id = ''] = segment.split(':')
      if (kind === 'art') return `Art. ${ordinal(id)}`
      if (kind === 'par') return id === 'unico' ? 'parágrafo único' : `§ ${ordinal(id)}`
      if (kind === 'ali') return `${id})`
      if (kind === 'inc' || kind === 'ite') return id
      return segment
    })
    .join(', ')
}
