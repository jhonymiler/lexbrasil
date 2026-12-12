// Peças compartilhadas pelas telas de divergência: prova Lean, par de dispositivos e rótulos de estado.
import { useEffect, useState } from 'react'
import { type Finding, type FindingRule, type FindingSummary, loadText } from '../data'
import { logicalStatus } from '../format'
import { Ico } from '../icons'
import { copyText, highlight, useUi } from '../ui'

/** Os dois dispositivos em tensão: regras normativas primeiro, depois as de fundo. */
export function pairOf(finding: Finding): [FindingRule, FindingRule | undefined] {
  const rules = [...finding.rules].sort((a, b) => Number(b.role === 'normative') - Number(a.role === 'normative'))
  return [rules[0], rules.find((rule) => rule.provision.version_id !== rules[0]?.provision.version_id)]
}

/** Vermelho quando o solver ou a prova sustentam a impossibilidade; âmbar nos demais estados. */
export const statusClass = (status: string) => `status${status === 'proof_verified' || status === 'smt_unsat' ? '' : ' mid'}`
export const statusLabel = (status: string) => logicalStatus[status]?.label ?? status
/** Rótulo curto: o código antes de " — " nos casos formais; candidatos têm só a descrição, então o começo do id. */
export const caseTitle = (finding: FindingSummary) => (finding.title.includes(' — ') ? finding.title.split(' — ')[0] : finding.id.replace(/^fd_/, '').slice(0, 6))

const keywords = /\b(theorem|lemma|def|by|exact|intro|apply|simp|omega|have|show|fun|let|axiom|variable|example)\b/g

export function useLean(finding: Finding | null): string | null {
  const [code, setCode] = useState<string | null>(null)
  const file = finding?.proof?.file
  useEffect(() => {
    setCode(null)
    if (file) loadText(file).then(setCode, () => setCode(null))
  }, [file])
  return code
}

/** Bloco de prova do template: código Lean numerado, cópia e o veredito do portão. */
export function ProofBlock({ finding }: { finding: Finding }) {
  const { toast } = useUi()
  const code = useLean(finding)
  const proof = finding.proof
  if (!proof || proof.verdict.result !== 'verified') {
    return (
      <div className="proof">
        <b>Prova formal</b>
        <p>
          {proof
            ? `Prova rejeitada pelo portão: ${proof.verdict.result === 'rejected' ? proof.verdict.reason : ''}`
            : finding.candidate
              ? 'Possível divergência sem representação formal: não passou por solver nem por prova.'
              : 'Não há prova Lean para este achado: o solver não concluiu impossibilidade de cumprimento.'}
        </p>
      </div>
    )
  }
  return (
    <details className="proof" open>
      <summary>Prova formal (Lean 4)</summary>
      <div className="codebox">
        {code && (
          <button type="button" className="iconbtn copy" title="Copiar código" aria-label="Copiar código" onClick={() => copyText(code, toast, 'Código copiado.')}>
            <Ico name="copy" />
          </button>
        )}
        <pre tabIndex={0} aria-label="Código Lean (somente leitura)">
          {code === null
            ? 'Carregando código…'
            : code.split('\n').map((line, i) => (
                <span key={i}>
                  <span className="line-num">{i + 1}</span>
                  {highlight(line, keywords, (word, j) => <b key={j}>{word}</b>)}
                  {'\n'}
                </span>
              ))}
        </pre>
      </div>
      <div className="proof-note">
        <Ico name="shield" /> Verificada pelo portão · axiomas: {proof.verdict.axioms.join(', ') || 'nenhum'} · {proof.lean_version.split(',')[0]}
      </div>
    </details>
  )
}
