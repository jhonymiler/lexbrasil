import { useMemo, useState } from 'react'
import { type NormDocument, loadIndex, loadNorm } from '../data'
import { go } from '../router'
import { groups } from '../provisions'
import { Load, useStored } from '../ui'
import { PortalHeading, bookmarkKey } from './Library'

const ALL = 'Todos os artigos'

/** Norma de estudo: a Constituição; sem ela (modo demo), a norma com mais dispositivos. */
async function studyNorm(): Promise<NormDocument> {
  const index = await loadIndex()
  const norm = index.find((item) => item.type === 'constituicao') ?? [...index].sort((a, b) => b.provisions - a.provisions)[0]
  if (!norm?.provisions) throw new Error('nenhuma norma com texto neste snapshot')
  return loadNorm(norm.id)
}

export function StudyPage({ deck }: { deck?: string }) {
  return (
    <>
      <PortalHeading eyebrow="Aprendizagem" title="LexBrasil Estudos" text="Revise artigos com cartões e questões montados a partir do texto oficial vigente.">
        <button type="button" className="p-btn" onClick={() => go('/norms')}>
          Consultar legislação
        </button>
      </PortalHeading>
      <Load load={studyNorm} id="study">
        {(doc) => <Study key={deck} doc={doc} deck={deck} />}
      </Load>
    </>
  )
}

function Study({ doc, deck }: { doc: NormDocument; deck?: string }) {
  const all = useMemo(() => groups(doc.provisions).filter((group) => group.head.path.startsWith('art:')), [doc])
  const decks = useMemo(() => [...new Set(all.map((group) => group.head.source_locator.context?.[0]).filter((name): name is string => Boolean(name)))], [all])
  const current = deck && decks.includes(deck) ? deck : (decks[0] ?? ALL)
  const cards = all.filter((group) => current === ALL || group.head.source_locator.context?.[0] === current)
  const [index, setIndex] = useState(0)
  const [back, setBack] = useState(false)
  const [answer, setAnswer] = useState<number | null>(null)
  const [done, setDone] = useStored<string[]>('lexpublic:study', [])
  const card = cards[Math.min(index, cards.length - 1)]
  if (!card) return <div className="p-empty">Não há artigos neste conjunto.</div>

  const key = bookmarkKey(doc.norm.id, card.key)
  const reviewed = cards.filter((item) => done.includes(bookmarkKey(doc.norm.id, item.key))).length
  const move = (to: number) => {
    setIndex((to + cards.length) % cards.length)
    setBack(false)
    setAnswer(null)
  }
  // Questão: qual artigo tem esta redação? Alternativas reais do mesmo conjunto, posição da correta varia com o cartão.
  const others = [cards[(index + 1) % cards.length], cards[(index + cards.length - 1) % cards.length]].filter((item) => item !== card)
  const options = [...new Set([card, ...others])]
  const correct = index % options.length
  ;[options[0], options[correct]] = [options[correct], options[0]]
  const excerpt = card.head.text.length > 240 ? `${card.head.text.slice(0, 238)}…` : card.head.text

  return (
    <div className="p-mainrow">
      <div className="p-box">
        <div className="p-cardtop">
          <h3>Cartões de revisão</h3>
          <span className="p-chip">
            {index + 1} / {cards.length}
          </span>
        </div>
        <select className="p-field" aria-label="Conjunto de estudo" style={{ marginTop: 10 }} value={current} onChange={(event) => go('/study', { deck: event.target.value })}>
          {(decks.length ? decks : [ALL]).map((name) => (
            <option key={name}>{name}</option>
          ))}
        </select>
        <div className="p-progress" role="progressbar" aria-label="Revisados" aria-valuemin={0} aria-valuemax={cards.length} aria-valuenow={reviewed}>
          <span style={{ width: `${(reviewed / cards.length) * 100}%` }} />
        </div>
        <p className="p-subtle">
          {reviewed} de {cards.length} revisados · armazenamento local
        </p>
        <div className="p-study" style={{ margin: '15px 0' }} aria-live="polite">
          <span className="p-eyebrow">
            {doc.norm.title} · {card.head.label}
          </span>
          <h3>{back ? card.head.label : 'O que estabelece este artigo?'}</h3>
          <p>{back ? card.head.text : 'Tente lembrar antes de revelar o texto oficial.'}</p>
          <button type="button" className="p-btn primary" onClick={() => setBack(!back)}>
            {back ? 'Ocultar resposta' : 'Revelar resposta'}
          </button>
        </div>
        <div className="p-filterrow">
          <button type="button" className="p-btn" onClick={() => move(index - 1)}>
            ← Anterior
          </button>
          <button type="button" className="p-btn" aria-pressed={done.includes(key)} onClick={() => setDone(done.includes(key) ? done.filter((item) => item !== key) : [...done, key])}>
            {done.includes(key) ? '✓ Revisado' : 'Marcar revisado'}
          </button>
          <button type="button" className="p-btn" onClick={() => move(index + 1)}>
            Próximo →
          </button>
        </div>
        <button type="button" className="p-btn" onClick={() => go(`/norms/${doc.norm.id}/p/${card.key}`)}>
          Abrir texto legal
        </button>
      </div>
      <div className="p-box">
        <div className="p-eyebrow">Questão de fixação</div>
        <h2>Qual artigo tem esta redação?</h2>
        <p className="p-article" style={{ fontSize: 15, padding: '10px 0' }}>
          “{excerpt}”
        </p>
        <div className="p-list">
          {options.map((option, i) => (
            <button key={option.key} type="button" className={answer === i ? 'active' : undefined} aria-pressed={answer === i} onClick={() => setAnswer(i)}>
              {String.fromCharCode(65 + i)}. {option.head.label}
            </button>
          ))}
        </div>
        {answer !== null && (
          <div className="p-banner" role="status">
            <b>{options[answer] === card ? 'Resposta correta.' : `Resposta incorreta: é o ${card.head.label}.`}</b>
            <p>{(card.head.source_locator.context ?? []).join(' › ')}</p>
          </div>
        )}
        <div className="p-section-title">
          <h3>Trilha de estudo</h3>
        </div>
        <div className="p-list" style={{ maxHeight: 320, overflow: 'auto' }}>
          {cards.map((item, i) => (
            <button key={item.key} type="button" className={item === card ? 'active' : undefined} onClick={() => move(i)}>
              <b>
                {done.includes(bookmarkKey(doc.norm.id, item.key)) ? '✓ ' : ''}
                {item.head.label}
              </b>
              <small>{item.head.text.slice(0, 90)}…</small>
            </button>
          ))}
        </div>
      </div>
    </div>
  )
}
