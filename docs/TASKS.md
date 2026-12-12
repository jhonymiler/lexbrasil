# Backlog executável — Spec-Driven Development

Cada tarefa começa com teste/contrato, termina com execução e log. `FR` remete a SPEC.md; `Q` remete à spec de qualidade. Não marque caixas sem evidência. A ordem é por dependência, não estimativa de tempo.

## Fase A — fundação e fatia vertical
- [x] T00 — Spike Laravel Rust oficial: scaffold, versões/lockfiles, compilar, handler, serviço, SQLite e execução batch real; verificar toolchains Z3/Lean, Node/Vite; registrar comandos e ADRs. Gate: smoke test local e nenhum framework substituto. (C06) Evidência: implementation-log, T00.
- [ ] T01 — Estrutura do workspace, wrappers, modelos Rust, migrations e adapters; CI Rust/frontend; fixtures isoladas; contratos de manifesto e tipos da IR. Gate: Q11/Q14/Q17. (FR01/03/12) **Parcial:** gates Q11/Q14/Q17 passam localmente; CI escrito e nunca executado no GitHub.
- [ ] T02 — Implementar ingestão fixture HTML/XML, identidade, caminhos, vigência e proveniência; persistir objetos por hash. Gate: Q11/Q12. (FR01/02/14) **Parcial:** HTML de fixture pronto, com Q11/Q12 passando; XML/LexML fica para T05.
- [x] T03 — Definir ontologia e compilador determinístico IR -> SMT/Lean para exemplo sintético; validar contexto e cumprimento separadamente; proof gate com print axioms. Gate: Q01/Q03/Q04/Q08/Q09/Q10. (FR03/05/06) Evidência: `tests/pipeline.rs` com Z3 e Lean reais (implementation-log, T01–T04); `lean4checker` pendente (ADR-003).
- [ ] T04 — Export fixture (demo) e UI estática mínima: overview, norma, caso, links e revisão; build root/subpath. Gate: Q14–Q18; nenhum dado real inventado. (FR08–10/12) **Parcial:** Q14, Q15, Q17 e Q18 passam; Q16 parcial (sem 768/1920 px, zoom 200% e leitor de tela).

## Fase B — corpus constitucional e análise
- [ ] T05 — Adapters Planalto/Senado/LexML, inventário CF, ADCT e emendas; reconciliar textos e histórico; relatório de cobertura. Gate: fonte e hash em todo dispositivo publicado, revisão de amostra. (FR01/02/14) **Parcial:** inventário do Senado + JSON-LD LexML de normas.leg.br para CF, ADCT, EMC, LCP e LEI (1988→), só normas vigentes, banco federal separado, busca estática; Planalto recusa conexão (não contornado); normas sem texto no normas.leg.br recebem a compilação monovigente do Senado/Câmara (ADR-007); revisão de amostra pendente.
- [ ] T06 — Provider LLM e cache/orçamento/JSON estrito; revisão da IR, exceções, alternativas e auditoria; não exigir chave para fixture. Gate: testes de prompt injection e erro de schema. (FR03/07) **Parcial (ADR-005):** gateway OpenAI-compatível intercambiável, agentes investigador/contestador com ferramentas somente leitura, JSON estrito, citações conferidas, cache por hash e limite de turnos (`tests/investigate.rs`); formalização da IR por LLM ainda pendente.
- [ ] T07 — Grafo e índices de candidatos, tempo, cadeia de implicações, core SMT e prova Lean; estados separados; incluir teste de prazo e permissão. Gate: Q01–Q10/Q13, escopo e limites explícitos. (FR04–07) Ordem (ADR-005, spec 03 Descoberta):
  1. candidatos tipados sem LLM no corpus vigente;
  2. investigador e contestador nos mais bem ranqueados;
  3. IR só das hipóteses mantidas;
  4. Z3/Lean e revisão.

  **Parcial:** passo 1 entregue (`scripts/analyze-federal`, método `lexical-candidates-v7`). Os passos 2 a 4 ainda não usam esses candidatos.
- [ ] T08 — Revisão/publicação e regressão científica; corpus anotado (se disponível), critérios editoriais e fontes. Gate: provas reproduzíveis; sem publicação de hipóteses sem proveniência. (FR07/10/15)

## Fase C — produto e publicação
- [ ] T09 — Design system editorial, layout responsivo, overview, indicadores calculados e legendas; testes visuais. (FR08)
- [ ] T10 — Grafo interativo e mapa de calor em SVG do template (ADR-006), busca, filtros e detalhes de norma. (FR04/08/09) **Parcial:** grafo de normas e alteradoras, heatmap de inventário, busca e leitor; faltam tabela equivalente ao grafo, níveis do grafo e heatmap de achados.
- [ ] T11 — Dossiê, árvore de prova, comparador de textos, histórico, timeline, catálogo de Lean e download. (FR10/11)
- [ ] T12 — Simulador local estruturado, metodologia, estados vazios, cobertura e acessibilidade. Gate: Q16/Q18. (FR13/15)
- [ ] T13 — Snapshot production aprovado, integridade/rollback, testes de payload, GitHub Actions, configuração Vercel; testar os dois targets quando contas disponíveis. Gate: Q14–Q17 e checklist release. (FR12/14) **Parcial:** snapshot de produção do corpus federal com manifesto v2 (ADR-008), validado e com fumaça nas duas bases; faltam teste de payload versionado, índice de normas particionado, checagem de limites de hospedagem e CI/deploy.

## Fase D — expansão depois do MVP
- [ ] T14 — Legislação federal por famílias; jurisprudência selecionada e fonte primária; benchmark contra casos anotados; vigência/competência revisadas.
- [ ] T15 — Adaptadores estaduais, DF e municipais; inventários e cobertura individual; sem afirmar cobertura nacional completa.
- [ ] T16 — Propostas legislativas, semântica deôntica mais rica, precedência defeasible, análise incremental avançada; avaliar necessidade de servidor Laravel Rust permanente.

## Definition of Done por tarefa
Código revisado, testes executados com resultado registrado, requisitos e decisões atualizados, nenhum segredo, dados sintéticos identificados, limitações reportadas e não mascaradas. PR pequeno, sem dependências novas sem justificativa. Se T00 falhar, registrar bloqueio e proposta compatível antes de alterar stack.
