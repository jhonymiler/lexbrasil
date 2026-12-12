# ADR-003 — Portão de prova Lean e axiomas permitidos

**Estado:** aceita · 09/12/2026 · T03

## Contexto
A spec 03 exige que `proof_verified` dependa de prova checada, e Q09/Q10 mostram duas falhas típicas: o Lean termina com código 0 numa prova com `sorry`, e uma prova válida de outro enunciado passaria se só o código de saída fosse olhado.

## Decisão
1. O enunciado Lean é compilado de forma determinística a partir da IR e da testemunha de contexto (`crates/analysis/src/lean.rs::artifact`), nunca escrito por LLM. A prova padrão é fixa: `simp_all` ou `omega`.
2. Antes de rodar o Lean, `audit_source` exige: enunciado idêntico ao compilado, um único `theorem`, nenhum comentário de bloco, arquivo terminando em `#print axioms compliance_impossible` e nenhuma palavra proibida (`sorry`, `admit`, `axiom`, `unsafe`, `native_decide`, `ofReduceBool`, `import`, `macro`, `set_option`, `@[` e outras). A comparação é por palavra inteira, para não recusar fatos como `imported_goods`.
3. O Lean roda no sandbox (`unshare -rn`, `prlimit --data`, ambiente limpo, timeout com kill do grupo) com `--json`. `judge` só aceita se não houver mensagem de erro, se o relatório de axiomas existir e trouxer apenas `propext`, `Classical.choice` e `Quot.sound`, e se o código de saída for 0.
4. O arquivo checado é endereçado por conteúdo (`storage/app/proofs/<sha256>.lean`), para que verificações concorrentes do mesmo achado não leiam o arquivo uma da outra.
5. Uma falha do sandbox, timeout ou saída fora do formato JSON rejeita a prova. Nunca conta como aprovação.

## Consequências
- Q09 e Q10 são testados com o Lean real (`tests/pipeline.rs`). A prova com `sorry` sai com código 0 e é rejeitada pelo `judge`; a prova válida com hipótese extra é aceita pelo Lean e rejeitada pela auditoria.
- `Classical.choice` é aceito porque `simp_all` pode usá-lo. Uma prova construtiva continua aceita.
- Pendente: `lean4checker` (reverificação do kernel) não foi integrado. Fica para T07.
