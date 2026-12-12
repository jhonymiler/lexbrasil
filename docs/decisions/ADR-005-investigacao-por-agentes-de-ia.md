# ADR-005 — Investigação de divergências por agentes de IA antes da formalização

**Estado:** aceita · proposta em 09/12/2026, aceita em 10/12/2026, quando o usuário pediu para incorporar `docs/Ideia.md` às specs · T06/T07 · origem: `docs/Ideia.md`

## Contexto
O PLAN prevê formalizar dispositivos em IR e só então procurar candidatos com Z3/Lean. Com o corpus federal real (milhares de dispositivos vigentes), formalizar tudo antes de saber onde há algo a investigar é caro. A maior parte do esforço iria para dispositivos sem nenhuma divergência. `docs/Ideia.md` propõe inverter a ordem: a IA investiga e a verificação formal valida as descobertas selecionadas.

Nada na CONSTITUTION impede isso. C02, C03 e C09 já tratam resultado sem prova nem revisão como hipótese. A spec 02 já exige provider intercambiável, entradas tratadas como dados, JSON estrito, cache por hash e limite de custo. A mudança é de solução técnica (PLAN), não de requisito.

## Decisão
1. **Gateway próprio, sem SDK de terceiros.** `src/services/ai_gateway.rs` fala o protocolo OpenAI de chat completions com tool calling pelo cliente HTTP do Laravel Rust. Base URL, chave, modelo, timeout e limite de turnos vêm de `LEXBRASIL_AI_*`. O padrão é o gateway local do Claude Code (`http://127.0.0.1:8787/v1`). Para trocar por OpenRouter ou outro provedor compatível, basta mudar variáveis. Os ports comunitários (`laravel-ai`, Rig) não foram adotados por serem imaturos e porque o protocolo cabe em cerca de 100 linhas.
2. **Ferramentas somente leitura, sempre enviadas.** Os agentes só alcançam os dispositivos vigentes da base, por três ferramentas: `search_legislation` (BM25), `read_provision` (artigo com subordinados) e `provision_history`. Toda requisição leva essas ferramentas, porque o gateway local roda as ferramentas nativas do Claude Code (disco, shell) quando a requisição não traz nenhuma. Um teste garante isso.
3. **Candidatos sem cruzamento total.** Para cada dispositivo-semente, os vizinhos lexicais (BM25 sobre o texto, fora do próprio artigo) formam o ponto de partida. O agente amplia a busca com as ferramentas. Embeddings, grafo de remissões e amostragem exploratória além do `--sample` ficam para depois e são medidos antes de entrar.
4. **Dois agentes.** O investigador propõe hipóteses em JSON estrito (`type` da spec 03, citações literais por `provision_version_id`). O contestador tenta derrubar cada hipótese (exceção, hierarquia, especialidade, norma posterior, escopo, leitura equivocada). Concordância entre agentes não é prova.
5. **O backend confere as citações.** Cada trecho citado precisa existir no texto vigente armazenado. Os offsets são recalculados pelo backend, nunca aceitos do modelo. Hipótese com citação inexistente é descartada, e o descarte fica registrado. Citação inválida do contestador fica visível no dossiê, sem ser apagada.
6. **Resultado é hipótese não revisada.** O finding nasce `candidate` / `draft` / `not_assessed`, com `requires_human_review`. Nascia `private`; desde o ADR-009 nasce `public_conditional` e é publicado marcado como não revisado. Um achado existente não é reescrito por uma nova execução, que só acrescenta evidência (C08).
7. **Rastreabilidade e custo (spec 02, C07).** Cada semente é um `analysis_runs` com modelo, provedor (host), hash dos prompts, limites e contadores (chamadas, tokens informados pelo provedor). As transcrições completas ficam em `storage/app/ai/` por hash e são referenciadas em `evidence`. A mesma pergunta (modelo, prompts, semente e candidatos) não é paga duas vezes. Os prompts ficam versionados em `prompts/*.md`.
8. **Comando em vez de Durable Workflow, por ora.** `lexbrasil:investigate` (`scripts/investigate`) processa sementes em sequência. Cada semente é independente e gravada ao terminar, e o cache faz a retomada. Durable Workflows exigiriam worker de fila e cinco tabelas novas sem ganho medido. A troca fica para quando houver investigação em várias etapas longas.
9. **Ordem do cruzamento (spec 03, Descoberta).** São quatro passos:
   1. Candidatos tipados gerados sem LLM sobre todo o corpus vigente (`lexbrasil:analyze --scope federal`).
   2. Investigador e contestador só nos candidatos mais bem ranqueados.
   3. Formalização em IR só das hipóteses que o contestador manteve.
   4. Z3 e Lean, e revisão humana antes de publicar.

   A amostra aleatória (`--sample`) continua como exploração fora dos agrupamentos conhecidos.

## Consequências
- Z3 e Lean continuam como estão. Uma hipótese mantida pelo contestador e revisada pode seguir para formalização (IR → SMT → Lean), que é o único caminho para `smt_unsat` ou `proof_verified`.
- Custo real em moeda não é registrado: o gateway local não informa custo, e tokens não equivalem a preço. Com provedor pago, use `LEXBRASIL_AI_MAX_TURNS` e `--sample` pequenos.
- O benchmark A–D de `Ideia.md` (lexical, LLM, LLM + grafo, multiagentes + formal) exige um conjunto anotado de conflitos reais com fonte. Esse conjunto não existe ainda e não pode ser inventado. Sem ele, não se publica taxa de acerto (spec 02).
- Sem revisão humana nenhuma hipótese aparece no site de produção. Falta o fluxo de revisão (T08).

## Trabalhos relacionados (pesquisa de 10/12/2026)
- **CLASH** ([arXiv 2611.36774](https://arxiv.org/abs/2611.36774)): contradições em políticas de uma agência federal americana e de uma universidade, em dois estágios.
  1. Candidatos por embeddings de orações enriquecidas com contexto gerado por LLM, mais reranking por uma "cláusula contraditória hipotética" (HyDE).
  2. Verificação de cada par com ±5 orações do documento de origem.

  O contexto elevou o recall@20 de 74% para 98%, e a verificação com contexto reduziu os falsos positivos de 29 para 5. São números dos autores, em parte com contradições injetadas.
  
  Já usamos a mesma ordem. O que falta adotar no passo 2: dar ao investigador as orações vizinhas e os cabeçalhos de cada lado do par.
- **STARA** (Stanford RegLab, [ICAIL 2025](https://dl.acm.org/doi/10.1145/3769126.3769219)), usado pelo estado de Nova York: segmenta os códigos em dispositivos com contexto da árvore, filtra por regex e classifica cada dispositivo com LLM. É o mesmo desenho do passo 1. Falta-nos o contexto de Título/Capítulo.
- **Código tributário americano (IRC §121)** ([arXiv 2511.11954](https://arxiv.org/abs/2511.11954)): o LLM ajuda a formalizar em Prolog, e o raciocinador determinístico achou a inconsistência que o LLM sozinho encontrou em 1 de 3 estratégias. Isso apoia o passo 3 (IR → Z3/Lean) para as hipóteses mantidas.

## Como reverter
Remover `lexbrasil:investigate`, `src/actions/investigate.rs`, `src/services/ai_gateway.rs` e os prompts. Os findings com `scenario.method = "ai-investigation-v1"` podem ser marcados `withdrawn`. Nenhuma tabela nova foi criada.
