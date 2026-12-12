import { useState } from 'react'
import { type Change, type NormDocument, loadNorm, loadStats } from '../data'
import { wordDiff } from '../diff'
import { formatDate, normasUrl, versionTypeText } from '../format'
import { go } from '../router'
import { versionsOf, provisionName } from '../provisions'
import { Load } from '../ui'
import { PortalHeading } from './Library'

export function HistoryPage({ norm, path }: { norm?: string; path?: string }) {
  return (
    <>
      <PortalHeading eyebrow="Evolução normativa" title="História legislativa" text="Compare as redações de um dispositivo e veja o que cada alteração mudou no texto.">
        <button type="button" className="p-btn" onClick={() => go('/norms')}>
          Biblioteca
        </button>
      </PortalHeading>
      <Load load={loadStats} id="stats">
        {(stats) => {
          const chosen = norm && path ? { norm_id: norm, path } : stats.most_amended[0]
          return (
            <div className="p-library">
              <div className="p-box">
                <h3>Dispositivos mais alterados</h3>
                <div className="p-list" style={{ maxHeight: 560, overflow: 'auto' }}>
                  {stats.most_amended.map((change: Change) => {
                    const active = chosen?.norm_id === change.norm_id && chosen.path === change.path
                    return (
                      <button key={change.norm_id + change.path} type="button" className={active ? 'active' : undefined} aria-current={active ? 'true' : undefined} onClick={() => go('/history', { n: change.norm_id, p: change.path })}>
                        <b>
                          {provisionName(change.path)} · {change.norm_title}
                        </b>
                        <small>
                          {change.versions} redações · {(change.context ?? []).at(-1) ?? change.path}
                        </small>
                      </button>
                    )
                  })}
                  {stats.most_amended.length === 0 && <div className="p-empty">Nenhum dispositivo com mais de uma redação neste snapshot.</div>}
                </div>
              </div>
              <div className="p-box">
                {chosen ? (
                  <Load load={() => loadNorm(chosen.norm_id)} id={chosen.norm_id}>
                    {(doc) => <Versions key={doc.norm.id + chosen.path} doc={doc} path={chosen.path} />}
                  </Load>
                ) : (
                  <div className="p-empty">Escolha um dispositivo.</div>
                )}
              </div>
            </div>
          )
        }}
      </Load>
    </>
  )
}

function Versions({ doc, path }: { doc: NormDocument; path: string }) {
  const provision = doc.provisions.find((item) => item.path === path)
  const versions = provision ? versionsOf(provision) : []
  const [selected, setSelected] = useState(versions.length - 1)
  const [compare, setCompare] = useState(versions.length > 1)
  if (!provision) return <div className="p-banner">O dispositivo {path} não está entre os vigentes desta norma.</div>

  const after = versions[selected]
  const before = versions[selected - 1]
  const pieces = before ? wordDiff(before.text, after.text) : []
  return (
    <>
      <h2>
        {doc.norm.title} · {provision.label}
      </h2>
      <p className="p-subtle">{(provision.source_locator.context ?? []).join(' › ')}</p>
      {versions.length < 2 && <div className="p-banner">A fonte não registra redações anteriores deste dispositivo.</div>}
      <div className="p-timeline">
        {versions.map((version, i) => (
          <button
            key={version.version_id}
            type="button"
            className={!compare && i === selected ? 'active' : undefined}
            aria-pressed={!compare && i === selected}
            onClick={() => {
              setSelected(i)
              setCompare(false)
            }}
          >
            {formatDate(version.validity.start)} · {versionTypeText(version.source_locator.type)}
            {version.source_locator.by?.name ? ` · ${version.source_locator.by.name}` : ''}
          </button>
        ))}
        {versions.length > 1 && (
          <button type="button" className={compare ? 'active' : undefined} aria-pressed={compare} onClick={() => (setCompare(true), setSelected(Math.max(1, selected)))}>
            Comparar redações
          </button>
        )}
      </div>
      {compare && before ? (
        <>
          <div className="p-compare">
            <article>
              <span className="p-chip">
                {formatDate(before.validity.start)} · {versionTypeText(before.source_locator.type)}
              </span>
              <p style={{ marginTop: 12, color: '#243048' }}>
                {pieces.map((piece, i) => (piece.kind === 'removed' ? <del key={i}>{piece.text}</del> : piece.kind === 'same' ? piece.text : null))}
              </p>
            </article>
            <article>
              <span className="p-chip">
                {formatDate(after.validity.start)} · {after.source_locator.by?.name ?? versionTypeText(after.source_locator.type)}
              </span>
              <p style={{ marginTop: 12, color: '#243048' }}>
                {pieces.map((piece, i) => (piece.kind === 'added' ? <ins key={i}>{piece.text}</ins> : piece.kind === 'same' ? piece.text : null))}
              </p>
            </article>
          </div>
          <div className="p-banner">
            <b>Alteração em evidência:</b> {after.source_locator.by?.name ?? 'norma alteradora não identificada pela fonte'}. Riscado: texto retirado; sublinhado em azul: texto
            incluído.
          </div>
          {selected > 1 && (
            <button type="button" className="p-btn" onClick={() => setSelected(selected - 1)}>
              ← Alteração anterior
            </button>
          )}{' '}
          {selected < versions.length - 1 && (
            <button type="button" className="p-btn" onClick={() => setSelected(selected + 1)}>
              Alteração seguinte →
            </button>
          )}
        </>
      ) : (
        <div className="p-article">{after.text}</div>
      )}
      <div className="p-filterrow">
        <button type="button" className="p-link" onClick={() => go(`/norms/${doc.norm.id}/p/${provision.path}`)}>
          Abrir na biblioteca
        </button>
        {doc.norm.urn && (
          <a href={normasUrl(doc.norm.urn)} target="_blank" rel="noopener noreferrer">
            Texto na fonte oficial ↗
          </a>
        )}
        {after.source_locator.by?.urn && (
          <a href={normasUrl(after.source_locator.by.urn.split(/[@!]/)[0])} target="_blank" rel="noopener noreferrer">
            Norma alteradora ↗
          </a>
        )}
      </div>
    </>
  )
}
