import { type PointerEvent, useEffect, useRef } from 'react'

export type AtlasItem = { key: string; title: string; subtitle: string; strong: boolean; label: string; onSelect: () => void }
export type View = { z: number; x: number; y: number }

// Posições do template (quatro cantos) e mais quatro, para até oito vizinhos sem sobreposição.
const positions = [
  [145, 76],
  [615, 76],
  [145, 286],
  [615, 286],
  [145, 181],
  [615, 181],
  [380, 40],
  [380, 322],
] as const
const cx = 380
const cy = 180
const cut = (text: string, size = 33) => (text.length > size ? `${text.slice(0, size - 2)}…` : text)

/** Mapa temático do template: um dispositivo ou norma no centro e até oito relações reais ao redor. */
export function AtlasSvg({
  center,
  items,
  mini = false,
  view,
  onView,
}: {
  center: { title: string; subtitle: string }
  items: AtlasItem[]
  mini?: boolean
  view?: View
  onView?: (view: View) => void
}) {
  const drag = useRef<{ x: number; y: number; ax: number; ay: number } | null>(null)
  const svg = useRef<SVGSVGElement>(null)
  const id = mini ? 'm' : ''
  const transform = view ? `translate(${view.x} ${view.y}) translate(${cx} ${cy}) scale(${view.z}) translate(${-cx} ${-cy})` : undefined

  const pointer = {
    onPointerDown: (event: PointerEvent<SVGSVGElement>) => {
      if (!view || (event.target as Element).closest('[role=button]')) return
      drag.current = { x: event.clientX, y: event.clientY, ax: view.x, ay: view.y }
      svg.current?.setPointerCapture(event.pointerId)
    },
    onPointerMove: (event: PointerEvent<SVGSVGElement>) => {
      if (!drag.current || !view || !onView || !svg.current) return
      onView({
        ...view,
        x: drag.current.ax + ((event.clientX - drag.current.x) * 760) / svg.current.clientWidth,
        y: drag.current.ay + ((event.clientY - drag.current.y) * 360) / svg.current.clientHeight,
      })
    },
    onPointerUp: () => (drag.current = null),
    onPointerCancel: () => (drag.current = null),
  }

  // Roda do mouse amplia o mapa sem rolar a página: exige ouvinte não passivo.
  const latest = useRef({ view, onView })
  latest.current = { view, onView }
  useEffect(() => {
    const element = svg.current
    if (!element || !view) return
    const onWheel = (event: WheelEvent) => {
      const { view: current, onView: update } = latest.current
      if (!current || !update) return
      event.preventDefault()
      update({ ...current, z: Math.max(0.55, Math.min(3, current.z * (event.deltaY < 0 ? 1.12 : 0.89))) })
    }
    element.addEventListener('wheel', onWheel, { passive: false })
    return () => element.removeEventListener('wheel', onWheel)
  }, [Boolean(view)])

  return (
    <svg ref={svg} id={mini ? 'miniAtlas' : 'publicAtlas'} className="p-graph" viewBox="0 0 760 360" xmlns="http://www.w3.org/2000/svg" role="group" aria-label="Mapa de relações" {...pointer}>
      <defs>
        <pattern id={`atlasdots${id}`} width="16" height="16" patternUnits="userSpaceOnUse">
          <circle cx="2" cy="2" r=".8" fill="#d8e0eb" />
        </pattern>
      </defs>
      <rect width="760" height="360" fill={`url(#atlasdots${id})`} />
      <g id={mini ? 'miniView' : 'atlasView'} transform={transform}>
        {items.slice(0, positions.length).map((item, i) => {
          const [a, b] = positions[i]
          return (
            <path
              key={`l${item.key}`}
              d={`M${cx} ${cy} Q${(a + cx) / 2} ${cy} ${a} ${b}`}
              fill="none"
              stroke={item.strong ? '#607bad' : '#d0d8e6'}
              strokeWidth={item.strong ? 2 : 1}
              strokeDasharray={item.strong ? undefined : '5 6'}
            />
          )
        })}
        {items.slice(0, positions.length).map((item, i) => {
          const [a, b] = positions[i]
          return (
            <g
              key={item.key}
              role="button"
              tabIndex={0}
              aria-label={item.label}
              onClick={item.onSelect}
              onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), item.onSelect())}
            >
              <rect x={a - 102} y={b - 27} width="204" height="54" rx="7" fill="#fff" stroke={item.strong ? '#8197bf' : '#cbd4e3'} />
              <text x={a} y={b - 3} textAnchor="middle" fontSize="13" fontWeight="700" fill="#243e6b">
                {cut(item.title, 28)}
              </text>
              <text x={a} y={b + 14} textAnchor="middle" fontSize="10" fill="#54647d">
                {cut(item.subtitle)}
              </text>
            </g>
          )
        })}
        <g>
          <rect x={cx - 105} y={cy - 38} width="210" height="76" rx="9" fill="#293f70" />
          <text x={cx} y={cy - 7} fill="white" fontSize="15" fontWeight="700" textAnchor="middle">
            {cut(center.title, 26)}
          </text>
          <text x={cx} y={cy + 15} fill="#e0e9fa" fontSize="11" textAnchor="middle">
            {cut(center.subtitle)}
          </text>
        </g>
      </g>
    </svg>
  )
}
