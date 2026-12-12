import { useState } from 'react'
import { type GraphData, type NormSummary, loadGraph, loadIndex } from '../data'
import { count, shortName, typeLabel } from '../format'
import { Ico } from '../icons'
import { go } from '../router'
import { Load } from '../ui'
import { AtlasSvg, type View } from './AtlasSvg'
import { PortalHeading } from './Library'

type Direction = 'all' | 'in' | 'out'

export function AtlasPage({ id }: { id?: string }) {
  return (
    <>
      <PortalHeading eyebrow="Exploração" title="Atlas do Direito brasileiro" text="Navegue pelas normas e pelas alterações de texto que uma fez na outra, segundo a fonte oficial.">
        <button type="button" className="p-btn primary" onClick={() => go('/graph')}>
          <Ico name="graph" />
          Grafo de auditoria
        </button>
      </PortalHeading>
      <Load load={() => Promise.all([loadGraph(), loadIndex()])} id="atlas">
        {([graph, index]) => <Atlas key={id} graph={graph} index={index} id={id} />}
      </Load>
    </>
  )
}

function Atlas({ graph, index, id }: { graph: GraphData; index: NormSummary[]; id?: string }) {
  const [direction, setDirection] = useState<Direction>('all')
  const [view, setView] = useState<View>({ z: 1, x: 0, y: 0 })
  const nodes = new Map(graph.nodes.map((node) => [node.id, node]))
  const center = nodes.get(id ?? '') ?? graph.nodes.find((node) => node.type === 'constituicao') ?? graph.nodes[0]
  if (!center) return <div className="p-empty">O grafo deste snapshot está vazio.</div>

  const summary = index.find((norm) => norm.id === center.id)
  const name = (nodeId: string) => {
    const node = nodes.get(nodeId)
    return node ? shortName(node.type, node.title, node.year) : nodeId
  }
  const related = graph.edges
    .filter((edge) => (direction !== 'out' && edge.to === center.id) || (direction !== 'in' && edge.from === center.id))
    .map((edge) => ({ edge, other: edge.to === center.id ? edge.from : edge.to, incoming: edge.to === center.id }))
    .sort((a, b) => b.edge.provisions - a.edge.provisions)
  const recenter = (nodeId: string) => go(`/atlas/${encodeURIComponent(nodeId)}`)
  const options = [...graph.nodes].filter((node) => !node.external).sort((a, b) => b.provisions - a.provisions)

  return (
    <div className="p-mainrow">
      <div className="p-box">
        <div className="p-cardtop">
          <h3>Mapa de alterações</h3>
          <select className="p-field" style={{ width: 'auto' }} id="atlasFilter" aria-label="Relações exibidas" value={direction} onChange={(event) => setDirection(event.target.value as Direction)}>
            <option value="all">Todas as relações</option>
            <option value="in">Só quem alterou esta norma</option>
            <option value="out">Só normas que esta alterou</option>
          </select>
        </div>
        <div className="p-filterrow">
          <button type="button" className="p-btn" aria-label="Afastar" onClick={() => setView({ ...view, z: Math.max(0.55, view.z * 0.83) })}>
            −
          </button>
          <button type="button" className="p-btn" aria-label="Aproximar" onClick={() => setView({ ...view, z: Math.min(3, view.z * 1.2) })}>
            +
          </button>
          <button type="button" className="p-btn" onClick={() => setView({ z: 1, x: 0, y: 0 })}>
            Centralizar
          </button>
          <select className="p-field" id="atlasSelect" aria-label="Norma no centro" value={center.id} onChange={(event) => recenter(event.target.value)}>
            {options.map((node) => (
              <option key={node.id} value={node.id}>
                {shortName(node.type, node.title, node.year)} · {node.provisions ? `${count.format(node.provisions)} dispositivos` : 'sem texto'}
              </option>
            ))}
          </select>
        </div>
        <AtlasSvg
          center={{ title: shortName(center.type, center.title, center.year), subtitle: typeLabel(center.type) }}
          view={view}
          onView={setView}
          items={related.map(({ edge, other, incoming }) => ({
            key: other,
            title: name(other),
            subtitle: incoming ? `alterou ${edge.provisions} dispositivo(s)` : `teve ${edge.provisions} alterado(s)`,
            strong: incoming,
            label: `${name(other)}: ${incoming ? 'alterou' : 'teve alterados'} ${edge.provisions} dispositivo(s)`,
            onSelect: () => recenter(other),
          }))}
        />
        <p className="p-subtle" style={{ marginTop: 10 }}>
          Linha contínua: norma que deu redação a dispositivos da norma central. Tracejada: norma cujo texto a central alterou. Mostra até oito relações, as de mais dispositivos;
          a lista ao lado traz todas. Arraste o fundo e use a roda do mouse para ampliar.
        </p>
      </div>
      <div className="p-box">
        <div className="p-eyebrow">Norma selecionada</div>
        <h2>{center.title}</h2>
        <p style={{ margin: '9px 0' }}>
          {typeLabel(center.type)}
          {center.year && ` · ${center.year}`} · {center.provisions ? `${count.format(center.provisions)} dispositivos vigentes` : 'sem texto estruturado'}
          {center.external && ' · fora do acervo coletado'}
        </p>
        {summary?.summary && (
          <div className="p-article" style={{ fontSize: 16 }}>
            {summary.summary}
          </div>
        )}
        {!center.external && (
          <button type="button" className="p-btn primary" onClick={() => go(`/norms/${center.id}`)}>
            Ler norma
          </button>
        )}
        {(summary?.keywords?.length ?? 0) > 0 && (
          <>
            <div className="p-section-title">
              <h3>Assuntos</h3>
            </div>
            <div className="p-chips">
              {summary!.keywords!.slice(0, 12).map((keyword) => (
                <span className="p-chip" key={keyword}>
                  {keyword}
                </span>
              ))}
            </div>
          </>
        )}
        <div className="p-section-title">
          <h3>Relacionadas ({related.length})</h3>
        </div>
        <div className="p-list" style={{ maxHeight: 360, overflow: 'auto' }}>
          {related.map(({ edge, other, incoming }) => (
            <button key={`${other}${incoming}`} type="button" onClick={() => recenter(other)}>
              <b>{nodes.get(other)?.title ?? other}</b>
              <small>{incoming ? `Alterou ${edge.provisions} dispositivo(s) desta norma` : `Esta norma alterou ${edge.provisions} dispositivo(s) dela`}</small>
            </button>
          ))}
          {related.length === 0 && <div className="p-empty">Nenhuma alteração registrada pela fonte envolvendo esta norma.</div>}
        </div>
      </div>
    </div>
  )
}
