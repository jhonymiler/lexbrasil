import { loadIndex, loadStats } from '../data'
import { provisionName } from '../provisions'
import { formatDate, typePlural } from '../format'
import { go } from '../router'
import { Load, useStored } from '../ui'
import { PortalHeading } from './Library'

export function RadarPage() {
  const [watched, setWatched] = useStored<string[]>('lexpublic:watched', ['constituicao'])
  return (
    <>
      <PortalHeading eyebrow="Acompanhamento" title="Radar legislativo" text="Acompanhe as alterações de texto mais recentes nos tipos de norma que escolher. Atualizado a cada snapshot publicado.">
        <button type="button" className="p-btn" onClick={() => go('/')}>
          Início
        </button>
      </PortalHeading>
      <Load load={() => Promise.all([loadStats(), loadIndex()])} id="radar">
        {([stats, index]) => {
          const types = new Map(index.map((norm) => [norm.id, norm.type]))
          const topics = stats.types.filter((type) => type.with_text > 0).map((type) => type.type)
          const shown = stats.recent_changes.filter((change) => watched.includes(types.get(change.norm_id) ?? ''))
          const latest = stats.recent_changes[0]
          return (
            <div className="p-mainrow">
              <div className="p-box">
                <div className="p-cardtop">
                  <h2>Minha seleção</h2>
                  <span className="p-chip">{watched.filter((type) => topics.includes(type)).length} tipos</span>
                </div>
                <p style={{ marginTop: 10 }}>Escolha os tipos de norma que deseja acompanhar.</p>
                <div className="p-watch">
                  {topics.map((topic) => (
                    <label className="p-btn" key={topic}>
                      <input
                        type="checkbox"
                        checked={watched.includes(topic)}
                        onChange={(event) => setWatched(event.target.checked ? [...new Set([...watched, topic])] : watched.filter((item) => item !== topic))}
                      />{' '}
                      {typePlural(topic)}
                    </label>
                  ))}
                </div>
                <div className="p-banner">Preferências gravadas apenas neste navegador. Nenhuma notificação ou serviço externo é executado.</div>
                <h3>Alterações recentes na seleção</h3>
                <div className="p-list">
                  {shown.map((change) => (
                    <button key={change.norm_id + change.path + change.date} type="button" onClick={() => go('/history', { n: change.norm_id, p: change.path })}>
                      <b>
                        {formatDate(change.date)} · {provisionName(change.path)} · {change.norm_title}
                      </b>
                      <small>{change.by ?? 'norma alteradora não identificada pela fonte'}</small>
                    </button>
                  ))}
                  {shown.length === 0 && <div className="p-empty">Nenhuma das {stats.recent_changes.length} alterações mais recentes coletadas está nos tipos escolhidos.</div>}
                </div>
              </div>
              <div className="p-box">
                <div className="p-eyebrow">Última alteração coletada</div>
                {latest ? (
                  <>
                    <h2>{latest.by ?? 'Alteração sem norma identificada'}</h2>
                    <div className="p-case">
                      <div>
                        <span className="p-chip">
                          {formatDate(latest.date)} · {latest.norm_title}
                        </span>
                        <b style={{ display: 'block', marginTop: 8 }}>{provisionName(latest.path)}</b>
                        <small>{(latest.context ?? []).join(' › ')}</small>
                      </div>
                      <button type="button" className="p-btn" onClick={() => go('/history', { n: latest.norm_id, p: latest.path })}>
                        Comparar
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="p-empty">Nenhuma alteração registrada neste snapshot.</div>
                )}
                <p className="p-subtle">
                  O radar reflete o último snapshot coletado de normas.leg.br pelo pipeline Laravel Rust; datas são as de vigência publicadas pela fonte.
                </p>
              </div>
            </div>
          )
        }}
      </Load>
    </>
  )
}
