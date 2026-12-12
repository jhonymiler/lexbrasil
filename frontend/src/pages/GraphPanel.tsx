import { type PointerEvent as ReactPointerEvent, useEffect, useMemo, useRef, useState } from 'react'
import type { Finding, GraphData } from '../data'
import { count, typePlural, shortName, typeLabel } from '../format'
import { Ico } from '../icons'
import { go } from '../router'
import { download, useUi } from '../ui'

type Kind = 'member' | 'amend' | 'conflict'
type Node = { id: string; x: number; y: number; r: number; label: string; type: string; role: 'hub' | 'group' | 'norm'; external: boolean; provisions: number; title: string }
type Link = { a: string; b: string; kind: Kind; weight: number; caseId?: string }

// Centros dos grupos do template; o hub (Constituição) fica no meio.
const clusters = [
  [177, 66],
  [503, 73],
  [550, 194],
  [487, 294],
  [143, 255],
  [297, 315],
  [340, 42],
] as const

/** Layout determinístico (mesma semente do template): grupos por tipo de norma em filotaxia. */
/** Normas de um achado: as das regras formais ou, num candidato, as dos dois lados citados (ADR-009). */
const normsOf = (finding: Finding) => (finding.candidate ? finding.candidate.sides.map((side) => side.norm_id) : finding.rules.map((rule) => rule.provision.norm_id))

function layout(graph: GraphData, findings: Finding[]): { nodes: Node[]; links: Link[] } {
  let seed = 9182
  const rng = () => ((seed = (seed * 1664525 + 1013904223) >>> 0), seed / 4294967296)
  const nodes: Node[] = []
  const links: Link[] = []
  const hub = graph.nodes.find((node) => node.type === 'constituicao')
  if (hub) nodes.push({ id: hub.id, x: 334, y: 185, r: 54, label: 'Constituição Federal', type: hub.type, role: 'hub', external: false, provisions: hub.provisions, title: hub.title })

  const byType = new Map<string, typeof graph.nodes>()
  for (const node of graph.nodes) if (node !== hub) byType.set(node.type, [...(byType.get(node.type) ?? []), node])
  const types = [...byType.entries()].sort((a, b) => b[1].length - a[1].length).slice(0, clusters.length)
  types.forEach(([type, members], i) => {
    const [x, y] = clusters[i]
    const group = `group:${type}`
    nodes.push({ id: group, x, y, r: members.length > 20 ? 22 : 17, label: `${typePlural(type)} (${members.length})`, type, role: 'group', external: false, provisions: 0, title: typePlural(type) })
    if (hub) links.push({ a: hub.id, b: group, kind: 'member', weight: 1 })
    const spread = Math.min(10.5, 78 / Math.sqrt(members.length))
    ;[...members]
      .sort((a, b) => b.provisions - a.provisions)
      .forEach((member, j) => {
        const angle = j * 2.39996 + rng() * 0.35
        const distance = 26 + Math.sqrt(j + 1) * spread + rng() * 6
        nodes.push({
          id: member.id,
          x: x + Math.cos(angle) * distance,
          y: y + Math.sin(angle) * distance * 0.68,
          r: 2.5 + Math.min(5.5, Math.log10(1 + member.provisions) * 1.6),
          label: shortName(member.type, member.title, member.year),
          type,
          role: 'norm',
          external: member.external,
          provisions: member.provisions,
          title: member.title,
        })
        links.push({ a: group, b: member.id, kind: 'member', weight: 1 })
      })
  })
  const known = new Set(nodes.map((node) => node.id))
  for (const edge of graph.edges) if (known.has(edge.from) && known.has(edge.to)) links.push({ a: edge.from, b: edge.to, kind: 'amend', weight: edge.provisions })
  for (const finding of findings) {
    const norms = [...new Set(normsOf(finding))].filter((id) => known.has(id))
    if (norms.length >= 2) links.push({ a: norms[0], b: norms[1], kind: 'conflict', weight: 1, caseId: finding.id })
  }
  return { nodes, links }
}

const color: Record<Kind, string> = { member: '#8fb4de', amend: '#9283d9', conflict: '#cd4258' }

export function GraphPanel({ graph, findings, current, onCase }: { graph: GraphData; findings: Finding[]; current: Finding | null; onCase: (id: string) => void }) {
  const { toast } = useUi()
  const base = useMemo(() => layout(graph, findings), [graph, findings])
  const [moved, setMoved] = useState<Record<string, { x: number; y: number }>>({})
  const nodes = useMemo(() => base.nodes.map((node) => ({ ...node, ...moved[node.id] })), [base, moved])
  const byId = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes])
  const [filter, setFilter] = useState('all')
  const [view, setView] = useState({ zoom: 1, x: 0, y: 0 })
  const [showMembers, setShowMembers] = useState(true)
  const [selected, setSelected] = useState<string | null>(null)
  const [query, setQuery] = useState('')
  const [focus, setFocus] = useState(false)
  const [dragMode, setDragMode] = useState(false)
  const [pathMode, setPathMode] = useState(false)
  const [expanded, setExpanded] = useState(false)
  const svg = useRef<SVGSVGElement>(null)
  const pan = useRef<{ x: number; y: number; px: number; py: number; moved: boolean } | null>(null)
  const nodeDrag = useRef<{ id: string; x: number; y: number; ox: number; oy: number; moved: boolean } | null>(null)

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setExpanded(false)
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [])
  useEffect(() => {
    const element = svg.current
    if (!element) return
    const onWheel = (event: WheelEvent) => {
      event.preventDefault()
      setView((v) => ({ ...v, zoom: Math.max(0.6, Math.min(4, v.zoom * (event.deltaY < 0 ? 1.1 : 1 / 1.1))) }))
    }
    element.addEventListener('wheel', onWheel, { passive: false })
    return () => element.removeEventListener('wheel', onWheel)
  }, [])

  const conflictIds = useMemo(() => new Set(base.links.filter((link) => link.kind === 'conflict').flatMap((link) => [link.a, link.b])), [base])
  const caseNorms = useMemo(() => new Set(current ? normsOf(current) : []), [current])
  const visible = (node: Node) =>
    filter === 'all' || node.role === 'hub' || (filter === 'conflicts' ? node.role === 'group' || conflictIds.has(node.id) : node.type === filter)

  // Caminho do caso: normas do achado e a trilha até o hub pelos grupos.
  const path = useMemo(() => {
    const ids = new Set<string>()
    for (const id of caseNorms) {
      const node = byId.get(id)
      if (!node) continue
      ids.add(id)
      ids.add(`group:${node.type}`)
    }
    const hub = nodes.find((node) => node.role === 'hub')
    if (hub && ids.size) ids.add(hub.id)
    return ids
  }, [caseNorms, byId, nodes])

  const near = useMemo(() => {
    const set = new Set<string>(selected ? [selected] : [])
    for (const link of base.links) {
      if (link.a === selected) set.add(link.b)
      if (link.b === selected) set.add(link.a)
    }
    return set
  }, [base, selected])

  const q = query.trim().toLowerCase()
  const matches = (node: Node) =>
    (!q || node.label.toLowerCase().includes(q) || node.title.toLowerCase().includes(q)) && (!focus || !selected || near.has(node.id)) && (!pathMode || path.has(node.id))
  const active = new Set(nodes.filter((node) => visible(node) && matches(node)).map((node) => node.id))
  const selectedNode = selected ? byId.get(selected) : undefined
  const transform = `translate(${view.x} ${view.y}) translate(370 180) scale(${view.zoom}) translate(-370 -180)`

  const scale = () => (svg.current ? Math.min(svg.current.clientWidth / 800, svg.current.clientHeight / 360) || 1 : 1)
  const onPointerDown = (event: ReactPointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return
    const target = (event.target as Element).closest<SVGGElement>('[data-node-id]')
    if (dragMode && target) {
      const node = byId.get(target.dataset.nodeId!)!
      nodeDrag.current = { id: node.id, x: event.clientX, y: event.clientY, ox: node.x, oy: node.y, moved: false }
      svg.current?.setPointerCapture(event.pointerId)
      return
    }
    pan.current = { x: event.clientX, y: event.clientY, px: view.x, py: view.y, moved: false }
  }
  const onPointerMove = (event: ReactPointerEvent<SVGSVGElement>) => {
    const drag = nodeDrag.current
    if (drag) {
      const factor = scale() * view.zoom
      const dx = (event.clientX - drag.x) / factor
      const dy = (event.clientY - drag.y) / factor
      if (Math.hypot(dx, dy) > 3) drag.moved = true
      if (drag.moved) setMoved((all) => ({ ...all, [drag.id]: { x: Math.min(760, Math.max(40, drag.ox + dx)), y: Math.min(330, Math.max(25, drag.oy + dy)) } }))
      return
    }
    const p = pan.current
    if (!p) return
    const dx = event.clientX - p.x
    const dy = event.clientY - p.y
    if (Math.hypot(dx, dy) > 4) p.moved = true
    if (p.moved) setView((v) => ({ ...v, x: p.px + dx / scale(), y: p.py + dy / scale() }))
  }
  const onPointerUp = () => {
    nodeDrag.current = null
    // O clique que encerra um arraste não seleciona nó.
    setTimeout(() => (pan.current = null), 0)
  }
  const choose = (node: Node) => {
    if (pan.current?.moved) return
    setSelected(node.id)
    const linked = findings.find((finding) => normsOf(finding).includes(node.id))
    if (linked) onCase(linked.id)
  }

  const amendIn = selectedNode ? base.links.filter((link) => link.kind === 'amend' && link.b === selectedNode.id) : []
  const amendOut = selectedNode ? base.links.filter((link) => link.kind === 'amend' && link.a === selectedNode.id) : []

  return (
    <section className={`panel graph-panel${expanded ? ' expanded' : ''}`} id="graphPanel">
      <div className="panel-head">
        <div className="panel-title">
          <Ico name="graph" />
          <div>
            <h2>Grafo do ordenamento</h2>
            <p>Normas vigentes por tipo e as alterações de texto entre elas</p>
          </div>
        </div>
        <div className="panel-actions">
          <select id="graphFilter" aria-label="Filtrar grafo" value={filter} onChange={(event) => (setFilter(event.target.value), setView({ zoom: 1, x: 0, y: 0 }))}>
            <option value="all">Visão: Tipos</option>
            <option value="conflicts">Somente divergências</option>
            {[...new Set(nodes.filter((node) => node.role === 'group').map((node) => node.type))].map((type) => (
              <option key={type} value={type}>
                {typePlural(type)}
              </option>
            ))}
          </select>
          <button type="button" className="iconbtn" id="graphReset" title="Centralizar" aria-label="Centralizar" onClick={() => (setView({ zoom: 1, x: 0, y: 0 }), setSelected(null))}>
            <Ico name="target" />
          </button>
          <button type="button" className="iconbtn" id="graphExport" title="Exportar dados do grafo" aria-label="Exportar dados do grafo" onClick={() => download('lexbrasil-grafo.json', graph)}>
            <Ico name="download" />
          </button>
          <button type="button" className="iconbtn" id="graphExpand" title="Expandir grafo" aria-label="Expandir grafo" aria-pressed={expanded} onClick={() => setExpanded(!expanded)}>
            <Ico name="expand" />
          </button>
        </div>
      </div>
      <div className="graph-area" id="graphArea">
        <svg
          ref={svg}
          id="graph"
          viewBox="0 0 800 360"
          role="group"
          aria-label="Rede de normas vigentes. Selecione uma norma para ver suas alterações."
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
        >
          <defs>
            <radialGradient id="hub">
              <stop stopColor="#9185ec" />
              <stop offset="1" stopColor="#5546bc" />
            </radialGradient>
          </defs>
          <g id="graphViewport" transform={transform}>
            {base.links.map((link, i) => {
              const a = byId.get(link.a)!
              const b = byId.get(link.b)!
              if (!visible(a) || !visible(b) || (!showMembers && link.kind === 'member') || (filter === 'conflicts' && link.kind === 'member')) return null
              const on = active.has(a.id) && active.has(b.id)
              const d = link.kind === 'member' ? `M${a.x} ${a.y} L${b.x} ${b.y}` : `M${a.x} ${a.y} Q${(a.x + b.x) / 2 + 25} ${(a.y + b.y) / 2 - 36} ${b.x} ${b.y}`
              return (
                <path
                  key={i}
                  d={d}
                  stroke={color[link.kind]}
                  strokeWidth={link.kind === 'conflict' ? 3 : link.kind === 'amend' ? Math.min(3, 0.8 + Math.log10(1 + link.weight)) : 0.7}
                  opacity={on ? (link.kind === 'member' ? 0.5 : 0.85) : 0.06}
                  fill="none"
                  style={link.caseId ? { cursor: 'pointer', pointerEvents: 'stroke' } : undefined}
                  onClick={link.caseId ? () => onCase(link.caseId!) : undefined}
                >
                  {link.caseId && <title>Divergência {link.caseId}</title>}
                  {link.kind === 'amend' && <title>{`${a.label} alterou ${link.weight} dispositivo(s) de ${b.label}`}</title>}
                </path>
              )
            })}
            {[...nodes]
              .sort((a, b) => a.r - b.r)
              .filter(visible)
              .map((node) => {
                const major = node.role !== 'norm'
                const conflict = conflictIds.has(node.id)
                const fill = node.role === 'hub' ? 'url(#hub)' : conflict ? '#d9566d' : node.external ? '#c3cad8' : node.type === 'emenda.constitucional' ? '#8a78dd' : major ? '#6099de' : '#9abce7'
                const width = node.label.length * 6.1 + 13
                return (
                  <g
                    key={node.id}
                    data-node-id={node.id}
                    className={`node${node.id === selected ? ' selected' : ''}${active.has(node.id) ? '' : ' dim'}`}
                    tabIndex={major || node.provisions > 200 ? 0 : -1}
                    role="button"
                    aria-label={node.role === 'norm' ? `${node.title}, ${node.provisions} dispositivos` : node.label}
                    aria-pressed={node.id === selected}
                    onClick={() => choose(node)}
                    onKeyDown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), choose(node))}
                  >
                    <circle cx={node.x} cy={node.y} r={node.r + (conflict ? 2 : 0)} fill={fill} stroke={pathMode && path.has(node.id) ? '#a73552' : major ? '#bdd7f1' : '#fff'} strokeWidth={major ? 1.5 : 0.65} />
                    {conflict && <circle cx={node.x} cy={node.y} r="2" fill="#fff" />}
                    <title>{node.role === 'norm' ? `${node.title} · ${typeLabel(node.type)}` : node.label}</title>
                    {node.role === 'hub' && (
                      <>
                        <path d={`M${node.x - 9} ${node.y - 29}h12l7 7v15h-19z M${node.x + 3} ${node.y - 29}v7h7 M${node.x - 5} ${node.y - 18}h10 M${node.x - 5} ${node.y - 14}h10`} stroke="#fff" fill="none" strokeWidth="1.4" />
                        <text x={node.x} y={node.y + 8} fontSize="13" fontWeight="650" fill="#fff" textAnchor="middle">
                          Constituição
                        </text>
                        <text x={node.x} y={node.y + 23} fontSize="13" fontWeight="650" fill="#fff" textAnchor="middle">
                          Federal
                        </text>
                      </>
                    )}
                    {node.role === 'group' && (
                      <>
                        <rect x={node.x + node.r - 3} y={node.y - 10} width={width} height="21" rx="5" fill="#fff" stroke="#dce3ee" strokeWidth=".8" />
                        <text x={node.x + node.r + 3} y={node.y + 4} fontSize="11" fontWeight="600" fill="#25334b">
                          {node.label}
                        </text>
                      </>
                    )}
                    {node.role === 'norm' && caseNorms.has(node.id) && active.has(node.id) && (
                      <text x={node.x + 9} y={node.y - 7} fontSize="10" fontWeight="700" fill="#a2344d">
                        {node.label}
                      </text>
                    )}
                  </g>
                )
              })}
          </g>
        </svg>
        <div className="graph-controls">
          <button type="button" className="iconbtn" id="zoomIn" title="Aproximar" aria-label="Aproximar" onClick={() => setView((v) => ({ ...v, zoom: Math.min(4, v.zoom * 1.2) }))}>
            <Ico name="plus" />
          </button>
          <button type="button" className="iconbtn" id="zoomOut" title="Afastar" aria-label="Afastar" onClick={() => setView((v) => ({ ...v, zoom: Math.max(0.6, v.zoom / 1.2) }))}>
            <Ico name="minus" />
          </button>
          <button type="button" className="iconbtn" id="center" title="Centralizar" aria-label="Centralizar visão" onClick={() => setView({ zoom: 1, x: 0, y: 0 })}>
            <Ico name="target" />
          </button>
          <button
            type="button"
            className="iconbtn"
            id="edges"
            title="Mostrar ou ocultar ligações de grupo"
            aria-label="Mostrar ou ocultar ligações de grupo"
            aria-pressed={showMembers}
            onClick={() => (setShowMembers(!showMembers), toast(showMembers ? 'Ligações de grupo ocultadas.' : 'Ligações de grupo exibidas.'))}
          >
            <Ico name="layers" />
          </button>
        </div>
        <div className={`node-info${selectedNode ? ' show' : ''}`} id="nodeInfo" aria-live="polite">
          {selectedNode && (
            <>
              <b>{selectedNode.role === 'norm' ? selectedNode.title : selectedNode.label}</b>
              {selectedNode.role === 'norm'
                ? `${typeLabel(selectedNode.type)} · ${count.format(selectedNode.provisions)} dispositivos · alterada por ${amendIn.length} norma(s), alterou ${amendOut.length}`
                : 'Grupo de normas vigentes do mesmo tipo'}
              {selectedNode.role !== 'group' && !selectedNode.external && (
                <>
                  <button type="button" onClick={() => go(`/norms/${selectedNode.id}`)}>
                    Abrir na biblioteca →
                  </button>
                  <button type="button" onClick={() => go(`/atlas/${selectedNode.id}`)}>
                    Ver no atlas →
                  </button>
                </>
              )}
            </>
          )}
        </div>
        <div className="legend">
          <div>
            <i style={{ background: '#6556cf' }} />
            Constituição / Emenda
          </div>
          <div>
            <i style={{ background: '#5b8ed5' }} />
            Lei / grupo de normas
          </div>
          <div>
            <i style={{ background: '#c3cad8' }} />
            Fora do acervo coletado
          </div>
          <div>
            <i className="edge" style={{ background: '#a5bbdf' }} />
            Pertence ao grupo
          </div>
          <div>
            <i className="edge" style={{ background: '#8e80d7' }} />
            Alteração de texto
          </div>
          <div>
            <i className="edge" style={{ background: '#cc4157' }} />
            Possível divergência
          </div>
        </div>
        <span className="graph-hint">Arraste o fundo para navegar · clique nos nós</span>
      </div>
      <div className="graph-extra">
        <input type="search" id="graphSearch" placeholder="Localizar norma…" aria-label="Localizar norma no grafo" value={query} onChange={(event) => setQuery(event.target.value)} />
        <label>
          <input type="checkbox" id="graphFocus" checked={focus} onChange={(event) => setFocus(event.target.checked)} /> Vizinhança
        </label>
        <label>
          <input type="checkbox" id="graphDrag" checked={dragMode} onChange={(event) => setDragMode(event.target.checked)} /> Mover nós
        </label>
        <button
          type="button"
          className="secondary"
          id="graphPath"
          aria-pressed={pathMode}
          onClick={() => {
            if (!current) return toast('Nenhuma divergência publicada para traçar o caminho.')
            setPathMode(!pathMode)
            setFilter('all')
            setFocus(false)
            setQuery('')
          }}
        >
          {pathMode ? 'Mostrar todos' : 'Caminho do caso'}
        </button>
        <span id="graphCount">
          {active.size} em foco / {nodes.length} nós
        </span>
      </div>
    </section>
  )
}
