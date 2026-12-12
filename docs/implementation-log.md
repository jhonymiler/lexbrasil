# Log de implementação

Cada entrada registra a tarefa, os requisitos atendidos, os comandos executados, os resultados observados e as limitações. Ambiente de referência: WSL2 Ubuntu 22.04.4, glibc 2.35, 12 CPUs, 15 GB de RAM.

## T00 — Spike Laravel Rust oficial (09/12/2026)
Requisitos: C06, C07. Decisões: ADR-001, ADR-002.

| Verificação | Comando | Resultado |
|---|---|---|
| Scaffold oficial | `git clone --depth 1 https://github.com/laravel/rust` | commit `fbfe533`, `laravel-rust = "0.3"` |
| Versão publicada | crates.io `laravel-rust` | 0.3.0 (08/12/2026), `rust-version` 1.99 |
| Rust | `rustc --version` | 1.100.1 (20ddd0171 2026-11-25) |
| Build | `cargo build --all-targets` | ok (`database-sqlite`, sem Inertia) |
| Chave | `cargo run -- key:generate` | `Application key set.` |
| SQLite + migrations | `cargo run -- migrate --force` | 3 migrations, incluindo o modelo da spec 04 |
| Handler + SQLite | `cargo test -p lexbrasil` | `GET /api/status` e `GET /api/version` passam com `refresh_database` em SQLite |
| Serviço + lote | `cargo run -- lexbrasil:doctor` | `database: ok`, `Z3 version 4.16.0`, `Lean (version 4.36.0 …)`, saída 0 |
| Z3 no exemplo da spec 03 | `z3 -in` com o script da spec | `unsat`, core `(ctx_x ctx_y ctx_no_exception rule_a rule_b)` |
| Lean no exemplo da spec 03 | `lean ok.lean` | `'syntheticConflict' does not depend on any axioms` |
| Lean com `sorry` | `lean bad.lean` | aviso `declaration uses 'sorry'` e `depends on axioms: [sorryAx]` |
| Sandbox | `unshare -rn … prlimit --data … lean -j1 --memory=2048 --json` | ok em 0,25 s; `curl` dentro do namespace falha (sem rede) |

Limitações:
- O primeiro `lean` após o boot levou cerca de 32 s por I/O frio do WSL. Com cache quente leva 0,26 s, então o timeout padrão de prova é 120 s.
- `RLIMIT_AS` derruba o Lean (`failed to create thread`); usa-se `RLIMIT_DATA`.
- O sistema de arquivos do sandbox não é somente leitura (pendência registrada no ADR-001).
- O Laravel Boost não foi instalado porque é exclusivo de PHP (ADR-001). As skills oficiais do scaffold estão em `.claude/skills/`.

## T01–T04 — Fatia vertical com fixtures sintéticos (09/12/2026)
Requisitos: FR01–FR03, FR05, FR06, FR08–FR10, FR12, FR14; C02–C04. Gates: Q01, Q03, Q04, Q08–Q12, Q14, Q15, Q17, Q18 (Q16 parcial). Decisões: ADR-003, ADR-004.

Entregue:
- Crates puros: `domain` (IR, vigência, estados), `ingest` (HTML com charset, notas e hierarquia), `analysis` (SMT em duas etapas, artefato e auditoria Lean), `export` (snapshot atômico endereçado por conteúdo).
- Ações e comandos Laravel Rust: `lexbrasil:collect|formalize|analyze|verify|export`, com wrappers em `scripts/` (`bootstrap`, `collect`, `formalize`, `analyze`, `verify`, `export`, `demo`, `build-site`, `test`).
- Contratos: `contracts/ir.schema.json` e `contracts/finding.schema.json`, validados contra a saída real do export.
- Site: `frontend/` (React 19, Vite 8, Tailwind 4, TypeScript 7) com visão geral, normas, norma, achados, dossiê e metodologia. Aviso fixo de demonstração.
- CI: `.github/workflows/test.yml` e `pages.yml`, com actions fixadas por SHA. `frontend/vercel.json`.

| Verificação | Comando | Resultado |
|---|---|---|
| Pipeline demo do zero | `rm storage/app/lexbrasil.sqlite && cargo run -- migrate && scripts/demo` | norma 1: 13 dispositivos; norma 2: 3; norma 9: 404 com diagnóstico; 6 regras aceitas, 1 rejeitada (injeção em art. 8 com campo `logical_status`); Q01 `smt_unsat` → `proof_verified` (axiomas: propext); Q03, Q05, Q06 `satisfiable_in_scope`; Q04 `context_infeasible`; snapshot demo com 13 ativos |
| Coleta repetida | segunda execução de `scripts/collect` | 0 versões novas de norma e de dispositivo |
| Produção com fixtures | `scripts/export --mode production` | erro "modo production recusa dados sintéticos", código 1, nada escrito |
| Rust completo | `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` | 49 testes passam: domain 21, ingest 6, analysis 8, export 4, aceitação 8 (`tests/pipeline.rs`), HTTP 2 |
| Q08 | `a_solver_timeout_is_unknown` (pombos 14→13, timeout 1 s) | Z3 real responde `unknown`, motivo `timeout` |
| Q09 | `a_sorry_proof_is_rejected_although_lean_exits_zero` | Lean real sai com 0; `judge` rejeita (sorry); o portão marca `proof_failed` |
| Q10 | `a_valid_proof_of_another_statement_is_rejected` | Lean aceita a prova com hipótese extra; a auditoria rejeita ("enunciado diferente") |
| Q11 | `repeated_ingestion_creates_no_duplicates`, `changed_text_creates_a_version_and_invalidates_its_rules` | sem duplicatas; texto alterado gera 1 versão de norma e 1 de dispositivo; `synthetic_b` sai das regras vigentes e Q01 é ignorado na análise |
| Q12 | `latin1_documents_keep_their_accents` e o 404 do pipeline | acentos de ISO-8859-1 preservados; fonte ausente fica como diagnóstico, sem conclusão |
| Contratos e integridade (Q14, Q17) | `npm test` (Vitest) | 12 testes: demo aceito, demo como produção recusado, hash adulterado, ativo ausente, dossiê sem `limitations`, manifesto ausente |
| Build de produção sem snapshot aprovado | `npm run build` | falha: "nenhum snapshot production aprovado" |
| E2E (Q15, Q16, Q18) | `BASE_PATH=/ npm run build:demo && npm run e2e`, depois o mesmo com `/lexbrasil/` | 12 de 12 em cada base (1440 e 390 px): nenhuma resposta ≥ 400, axe WCAG 2.1 AA sem violações, sem overflow horizontal, deep link com reload, filtro preservado ao voltar, erro com nova tentativa |
| Suíte completa | `scripts/test` | código 0 |
| Segredos no build | `grep -rE "APP_KEY\|base64:\|sk-…\|sqlite" frontend/dist` | nada encontrado; o site estático não usa API nem chave |

Defeitos encontrados e corrigidos nesta entrega, todos cobertos por teste de regressão:
- A auditoria Lean recusava a própria linha `#print axioms` (casava `axiom` como substring). Agora compara palavra inteira e exclui a linha final obrigatória.
- O Lean recebia caminho relativo (`./storage/...`) com cwd em `proofs/` e falhava; o motivo aparecia como "relatório ausente". Agora usa caminho absoluto e inclui o stderr no motivo da rejeição.
- O índice de normas contava o mesmo achado uma vez por dispositivo (11 em vez de 5).
- O validador de snapshot ignorava o diretório passado quando faltava `--mode`.
- Blocos de código com rolagem não eram alcançáveis por teclado (axe `scrollable-region-focusable`).

Limitações e pendências:
- Os workflows de CI e de Pages foram escritos e validados como YAML, mas não rodaram no GitHub: ainda não há repositório remoto. O deploy na Vercel e no Pages não foi executado e não há URL.
- T02 cobre só HTML de fixture. XML/LexML e coleta pela rede ficam para T05.
- `lean4checker` não foi integrado, e o sistema de arquivos do sandbox não é somente leitura.
- Q16 parcial: testado a 390 e 1440 px. Faltam 768 e 1920 px, zoom de 200% e teste manual com leitor de tela. As fontes Inter e JetBrains Mono não estão empacotadas (usa-se fallback do sistema), e os ícones lucide não foram usados.
- Não existe fluxo de revisão: `reviews` é sempre vazio e todo achado aparece como "Rascunho, não revisado" (T08).
- O snapshot demo não é reprodutível byte a byte, porque inclui datas de captura (ADR-004).
- O CI depende de `sysctl kernel.apparmor_restrict_unprivileged_userns=0` para o `unshare` funcionar no Ubuntu 24.04. Não foi testado em runner real.

## 09/12/2026 — T05 (parcial): corpus federal vigente, busca estática e portal

Requisitos: FR01, FR02, FR09, FR14, FR16 (parcial); C03, C06, C08.

Entregue:
- `crates/ingest`: `senado.rs` (inventário `dadosabertos.senado.leg.br`, URN construída com fallback para o detalhe) e `normas.rs` (JSON-LD LexML de normas.leg.br, CC BY 4.0). O parser lê versões, vigência, notas de alteração, renumeração por rótulo e textos de alteração (`alt`).
- `lexbrasil:collect --scope federal` (`scripts/collect-federal`) grava num banco próprio (`storage/app/lexbrasil-federal.sqlite`), separado dos fixtures. Pausa de 1,2 s por host e retentativa apenas para conexão, 429 e 5xx. `--reparse` reprocessa capturas sem rede.
- Só normas vigentes: norma marcada `NotInForce` na fonte não é gravada (fica o diagnóstico na captura), e o texto atual inclui só dispositivos em vigor. Redações anteriores ficam no histórico.
- Busca estática: BM25F com postings em 512 buckets (FNV-1a) e documentos em blocos de 1.000, com trigramas nos nomes das normas, fundidos por RRF (k = 60). O tokenizador e o hash são idênticos em Rust e TypeScript, conferidos por `contracts/search-vectors.json`.
- Portal no layout do template: início com busca, biblioteca com filtros, página da norma, página do dispositivo (texto, histórico com diff por palavra, relações) e metodologia com fontes e escopo.

Estado da coleta neste registro (ainda em andamento; números do banco, não estimativas): 1.393 normas vigentes catalogadas (CF, ADCT, 142 EC, 172 LCP, 1.077 leis), 232 com texto estruturado, 13.591 dispositivos vigentes, 14.985 versões de dispositivo e 84 normas descartadas por estarem fora de vigência na fonte. Leis antigas costumam ter só metadados em normas.leg.br.

Limitações: o Planalto recusa a conexão TLS e não foi contornado. Decretos-leis e leis anteriores a 1988 ainda vigentes (CP, CPP, CLT, CTN, LINDB) não foram coletados. Sem revisão de amostra. A classificação por ramo do direito (FR16) não foi feita.

## 09/12/2026 — ADR-005 (proposta): investigação de divergências por agentes de IA

Requisitos: FR03 e FR07 (parcial), spec 02 (provider intercambiável, JSON estrito, cache, limite de custo), spec 03 (tipos de candidato), C02, C03, C07, C08 e C09. Origem: `docs/Ideia.md`.

Entregue:
- `src/services/ai_gateway.rs` + `src/config/ai.rs`: cliente OpenAI-compatível com laço de ferramentas, configurado só por `LEXBRASIL_AI_*` (padrão: gateway local do Claude Code em `127.0.0.1:8787`; OpenRouter pela troca de variáveis). Toda requisição leva as ferramentas do LexBrasil.
- `src/actions/investigate.rs` + `lexbrasil:investigate` (`scripts/investigate`): seleciona vizinhos BM25 da semente (fora do próprio artigo) e roda o investigador e o contestador (`prompts/*.md`) com `search_legislation`, `read_provision` e `provision_history`. Confere as citações, grava findings `candidate`/`private` com transcrições em `evidence` e registra `analysis_runs` com cache por hash.
- `crates/analysis/src/investigation.rs`: contrato JSON estrito (`deny_unknown_fields`) e `locate`, que recalcula offsets em caracteres e tolera só diferenças de espaço, aspas e travessões.
- Metodologia pública descreve o método e diz que hipóteses de IA não são publicadas sem revisão.

| Verificação | Comando | Resultado |
|---|---|---|
| Contrato e conferência de citações | `cargo test -p lexbrasil-analysis investigation` | 3 testes: offsets através de espaços e aspas; trecho inventado, emendado com "..." ou curto demais rejeitado; JSON com campo extra rejeitado |
| BM25 em memória | `cargo test -p lexbrasil-export in_memory` | termo raro compartilhado ordena primeiro |
| Aceitação com provedor falso | `cargo test --test investigate` | 3 requisições, todas com 3 ferramentas; resultado da ferramenta volta ao modelo; hipótese com citação inventada descartada; finding `candidate`/`private` com offsets corretos; citação inválida do contestador fica visível; 2 evidências; segunda execução vem do cache sem nova requisição |
| Execução real | `scripts/investigate --seed 'urn:lex:br:federal:constituicao:1988-10-05;1988#art:7/inc:XIII' --sample 1` (modelo `sonnet` no gateway local) | 2 sementes, 15 chamadas, 50.805 tokens informados pelo gateway. Semente CF art. 7º, XIII: 2 hipóteses (EC 141: 40 h semanais × transição de 42 h; limite de 8 h diárias × ampliação por acordo coletivo), ambas refutadas pelo contestador como regra transitória/exceção expressa. Semente aleatória (LC 220, art. 13, § 4º, I): nenhuma hipótese. Offsets das citações conferidos à mão contra o texto armazenado |

Limitações: sem conjunto anotado de conflitos reais, não há medida de precisão ou recall e nada é publicado como taxa de acerto. Custo em moeda não é registrado (só tokens informados). Não há nova tentativa quando o JSON sai fora do contrato: a semente fica `failed` com o erro. Embeddings, grafo de remissões, Durable Workflows e Langfuse ficaram de fora (ADR-005). Sem fluxo de revisão, nenhuma hipótese chega ao site.

## 09/12/2026 — Interface no template HTML do usuário (ADR-006, proposta)

Requisitos: FR04, FR08–FR13 e FR15 (parcial), spec 05 (rotas, estados, acessibilidade), C08. A troca de bibliotecas da spec 05 está registrada como conflito em ADR-006.

Entregue:
- `frontend/src/template.css`, CSS literal do template, com fotos em `src/assets/`. Ajustes de contraste AA, skip link e movimento reduzido ficam em `src/extra.css`. Tailwind foi removido.
- Casca do template em `App.tsx`: lateral com base normativa real, topo, hero, Ctrl+K, notificações, modal e toast. São 16 telas em hash routes: início, biblioteca e leitor, atlas, estudos, história, radar, painel, grafo, divergências, estação de investigação, formalização, provas, evolução, laboratório, relatórios e metodologia, além de busca e 404.
- `src/actions/export.rs` gera `stats.json` (inventário por tipo e ano, alterações por ano, mais alterados, mudanças recentes) e `graph.json` (normas e alteradoras, com arestas de `source_locator.by.urn`).
- A busca destaca os termos sem depender de acento (`termPattern`): a consulta é dobrada e o texto legal é exibido sem alteração.

| Verificação | Comando | Resultado |
|---|---|---|
| Suíte completa | `./scripts/test` | exit 0: fmt, clippy, testes Rust, `check:data`, typecheck, vitest 24/24 e e2e 16/16 em `/` e em `/lexbrasil/` (desktop 1440 e 390px) |
| Acessibilidade | e2e com axe WCAG 2.1 AA em 12 telas, mais a estação e o leitor | sem violações depois dos ajustes de contraste, dos `title` no grafo local e das tabelas roláveis com foco |
| Produção | `npm run build` e capturas das 17 rotas | sem erro de página, console ou HTTP ≥ 400 |

Limitações: ver ADR-006. Sem tabela equivalente ao grafo. O heatmap é de inventário, não de achados. Muitas leis antigas só têm metadados na fonte, então o leitor mostra o estado "sem texto". O modo demo continua com aviso fixo.

## 09/12/2026 — Texto das normas sem texto estruturado: compilação monovigente (ADR-007)

Requisitos: FR01, FR02 e FR14, spec 01 (pipeline, fontes, separação entre original e consolidado), C01, C03.

Contexto: só 78 das 5.462 leis vigentes catalogadas tinham texto no normas.leg.br. Os livros pedidos pelo usuário (Edições Técnicas do Senado e Edições Câmara) estão atrás de desafio anti-robô ou WAF, que não foram contornados. A compilação monovigente linkada no detalhe do Senado é oficial e está acessível (SOURCES.md).

Entregue:
- `crates/ingest`: `compiled_text` e `compiled_url` (`senado.rs`), e `parse_compiled` (`html.rs`), que recorta a compilação na página do Senado. O parser HTML passou a reconhecer:
  - notas no formato da Câmara;
  - linhas "Pena – …" e textos de alteração entre aspas como continuação do dispositivo;
  - alíneas sem inciso;
  - o fim do texto no "Brasília, …".

  Dispositivos só com "(VETADO)" ou "(Revogado)" ficam fora do texto vigente.
- `lexbrasil:collect --scope federal --compiled [--limit N] [--refresh]`: preenche as normas sem texto vigente. normas.leg.br prevalece. Captura só de metadados não cria mais versão vazia (`persist_norm`).
- Leitor e metodologia indicam a compilação, a data de atualização e o aviso de que ela não substitui o DOU.

| Verificação | Comando | Resultado |
|---|---|---|
| Parser com amostra real (CDC, Câmara) | `cargo test -p lexbrasil-ingest` | 15 testes. CDC: 432 dispositivos, notas separadas, "Pena" anexada ao art. 63, alíneas do art. 79, parágrafo único, art. 117 com texto de alteração, arts. 108 e 109 vetados fora. 44 marcas de veto excluídas, mesmo número de "(VETADO…)" na fonte |
| Aceitação com HTTP falso | `cargo test --test compiled` | norma só com metadados recebe 432 dispositivos com locator da compilação. Uma nova captura só de metadados não esconde o texto. Segunda execução não visita nada. 2 requisições |
| Suíte Rust | `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| Execução real | `scripts/collect-federal --compiled --limit 5` | LC 62/1989: 31 dispositivos (ATMVACD, 30/09/2021). 4 normas sem compilação na fonte |

Limitações:
- Não há data de início das redações compiladas (validade `unknown`→`open`).
- Normas sem compilação continuam só com metadados.
- `--reparse` não relê compilações (use `--compiled --refresh`).
- Sem revisão de amostra contra o DOU.
- Os headings (Título/Capítulo) da compilação ainda não entram no contexto do dispositivo.

## 10/12/2026 — T07, passo 1 do cruzamento: candidatos tipados sem LLM (ADR-005 aceita)

Requisitos: FR04 e FR05 (descoberta de candidatos, parcial); spec 03, seção Descoberta, passo 1; ADR-005, item 9; C02, C08 e C09 (candidato é hipótese privada, nunca conflito afirmado). Origem: `docs/Ideia.md`, agora com um quadro de situação no topo.

Docs:
- ADR-005 passou a aceita.
- A spec 03 ganhou a ordem dos quatro passos e as regras do passo 1.
- A spec 02 passou a dizer que a formalização é sob demanda.
- O PLAN teve o fluxo invertido.
- A T07 ficou com os quatro passos.

Entregue:
- `crates/analysis/src/candidates.rs` (puro): três detectores por regex.
  - Modalidade: obrigação, permissão, proibição. Itens enumerados herdam a modalidade do cabeçalho.
  - Prazos: em algarismos ou por extenso, por exemplo "cento e oitenta dias".
  - Competência: "Compete ao …".
  - A nota de cada par é a similaridade TF-IDF por cosseno, sem as palavras do próprio papel, números e unidades.
  - Índice invertido com acumulador denso.
  - Regras de exclusão listadas na spec 03.
- `src/actions/candidates.rs` + `lexbrasil:analyze --scope federal` (`scripts/analyze-federal`).
  - Grava cada par como finding `candidate`/`draft`/`not_assessed`/`private`, com trechos, offsets em caracteres e cabeçalho usado.
  - Registra `analysis_runs` com os contadores.
  - Normas da mais antiga para a mais nova.
  - Um par existente não é regravado (C08).

| Verificação | Comando | Resultado |
|---|---|---|
| Detectores | `cargo test -p lexbrasil-analysis candidates` | 6 testes, todos passam: obrigação × proibição; cabeçalho herdado; texto de alteração fora; prazos por extenso e dias úteis como outra unidade; competência herdada; cópias, "esta Lei", listas paralelas, subárvore alteradora, dois prazos na mesma oração, rotina institucional, competência não exclusiva e possessivo fora |
| Aceitação | `cargo test --test candidates` | Normas sintéticas: par art. 1º × art. 2º (deve × não deve divulgar); todos privados; trechos batem com o texto pelos offsets; contadores no `analysis_runs`; 2ª execução grava 0 |
| Suíte | `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings` | 74 testes, clippy limpo. Uma rodada sob carga teve `a_valid_proof_of_another_statement_is_rejected` (Lean) falhando; o teste passou em 3 rodadas seguintes. É instabilidade de tempo do sandbox, sem relação com esta mudança. |
| Execução real | `scripts/analyze-federal` (banco federal, ~3 min em debug) | Ver as tabelas abaixo |

Execução real da v7: 193 mil dispositivos vigentes lidos; ficaram fora 13.882 textos de alteração, 12.409 cópias e as leis orçamentárias anuais; restaram 165.885 analisados.

Lados detectados:

| Obrigação | Permissão | Proibição | Prazo | Competência |
|---|---|---|---|---|
| 14.211 | 17.889 | 4.452 | 3.003 | 3.521 |

Pares acima de 0,5 e gravados:

| Tipo | Gerados | Gravados |
|---|---|---|
| Diretos | 466 | 200 |
| Prazos | 134 | 115 |
| Competência | 93 | 32 |
| **Total** | | **347** (todos privados) |

As versões v1 a v6 foram lidas à mão e apagadas. Eram pares privados recém-gerados, sem revisão, e cada uma revelou um ruído corrigido na versão seguinte:
- cópias entre normas e LDOs repetidas;
- "regulamentará esta Lei";
- orações mistas;
- subárvore do artigo alterador;
- rotina institucional;
- competência não exclusiva.

Exemplos que merecem leitura (não são conflitos afirmados):
- Lei 12.815/2013, art. 35 ("pode ceder trabalhador portuário avulso, em caráter permanente") × Lei 9.719/1998, art. 3º, § 2º ("É vedado … ceder … em caráter permanente").
- Lei 14.204/2021, art. 3º, § 2º × arts. 3º-A e 3º-B (CCE "poderão" × "não poderão ser transformados").
- CF, art. 21, V × art. 84, IX (decretar estado de sítio).

Limitações:
- O par CF art. 102, I, d × art. 105, I, c (habeas corpus), que a investigação por IA marcou como incerto, não aparece. A alínea c é uma oração longa, e a similaridade lexical fica abaixo de 0,5. É um limite de recall do método lexical.
- Sem conjunto anotado, não há precisão nem recall medidos.
- O limiar 0,5 e os limites por tipo foram escolhidos lendo a saída.
- Textos inseridos por leis alteradoras continuam guardados como dispositivos da alteradora: é defeito de ingestão, que o detector só contorna.
- Os headings (Título/Capítulo) ainda não entram no contexto.

Coleta, no mesmo dia: o passo compilado terminou com "normas consultadas 5470: 916 com texto compilado, 4553 sem compilação na fonte, 1 falhas".

## 10/12/2026 — Coleta: MPs reeditadas, URN desconhecida e passo compilado sem refazer consultas

Resultado das coletas da madrugada (`storage/logs/collect-federal-2.log` e `-3.log`, ambas com saída 0):
- LEI/LCP de 1824 a 1987: inventário de 9.045 normas; 8.389 gravadas, 75 já coletadas, 512 fora de vigência e 69 falhas. As 8.389 gravadas não têm texto estruturado na fonte.
- DEL e MPV: inventário de 19.884 normas; 14.974 gravadas, 528 fora de vigência e 4.365 falhas. 14.323 das gravadas não têm texto estruturado.

Causa das falhas. 4.436 das 4.437 capturas com "JSON-LD sem legislationIdentifier" eram o normas.leg.br respondendo 200 com apenas `{"urn": …}`, isto é, URN desconhecida. Os casos:
- MPs reeditadas antes da EC 32/2001 (4.356): o inventário traz `<reedicao>`, que `urn_for` ignorava. Exemplo: a MP 2.200-2 (ICP-Brasil) era buscada como `;2200`, mas a fonte usa `;2200-2`.
- Normas com letra (DEL 1938–1969: 9; LEI 1891–2024: 71).

Como o código lia o 200 como sucesso, o fallback pelo detalhe do Senado, que traz a URN certa, nunca rodava. A captura de `{}` da Lei 14.059/2020 é outra resposta e continua como falha.

Correções:
- `urn_for` acrescenta `-{reedicao}`; o teste é `keeps_the_reissue_of_a_provisional_measure_in_its_urn`.
- `is_unknown_urn` trata o `{"urn": …}` como não encontrado e aciona o detalhe do Senado; o teste é `tells_an_unknown_urn_from_a_document`.
- A captura da URN chutada recebe o diagnóstico "URN não encontrada no normas.leg.br", que `collected` ignora. As 4.436 capturas antigas receberam esse diagnóstico por `UPDATE` no banco federal, para que a recoleta as tente de novo.
- O passo compilado agora lê do disco o detalhe do Senado já guardado e só consulta a rede para norma nunca verificada ou com `--refresh`. Antes, cada rodada refazia as cerca de 4.500 consultas sem compilação. O teste é `a_detail_without_compilation_is_read_from_disk_on_the_next_pass`.

Verificação:
- Amostra real com `scripts/collect-federal --types MPV --from 2001 --to 2001 --limit 6`: 6 gravadas, 0 falhas. As MPs reeditadas também não têm texto estruturado na fonte, então o texto delas depende do passo compilado.
- `cargo test --workspace`: 77 testes passando. `cargo clippy --all-targets -- -D warnings`: limpo.

Recoleta (`storage/logs/collect-federal-4.log`, todas com saída 0):
- MPV de 1988 a 2026: 4.328 gravadas, 20 fora de vigência, 2 falhas.
- DEL de 1937 a 1988: 9 gravadas.
- LEI de 1824 a 2026: 95 gravadas, 2 falhas.

Restam 4 normas que nem o normas.leg.br nem o detalhe do Senado resolvem: MP 1.198/2023, MP 1.254/2024, Lei 14.950/2024 e Lei 14.847/2024. A elas soma-se a Lei 14.059/2020, que recebeu `{}`. Ficam registradas como falhas.

Depois disso, 31.711 normas não têm texto vigente. O passo compilado está rodando sobre elas (`storage/logs/compiled-2.log`).

## 11/12/2026 — Passo compilado sobre o corpus ampliado e artigos fora do padrão

Rodadas de `scripts/collect-federal --compiled`, logs `storage/logs/compiled-2.log` a `-6.log`, todas com saída 0:
- Rodada 2, sobre 31.711 normas sem texto: 1.146 ganharam texto compilado, 30.030 não têm compilação na fonte e houve 535 falhas. Delas, 517 foram DNS ("Temporary failure in name resolution").
- Rodada 3: os detalhes já guardados foram lidos do disco e só as falhas foram à rede. Nenhuma das 517 tem compilação. Ficaram 18 falhas, todas "compilação sem dispositivos reconhecidos".
- Rodadas 4 a 6: o parser HTML passou a aceitar três formas antigas de artigo. Cada uma tem caso no teste `joins_an_article_heading_to_the_caput_below_it`:
  - "Artigo 2º" sozinho num bloco, com o caput no bloco seguinte (Decreto-Lei 891/1938: 143 dispositivos);
  - "Artigo único" (Lei 781/1949), que vira `art:unico`, o caminho que o normas.leg.br já usa;
  - "Art 1º" sem ponto (Lei 5.520/1968: 7; Lei 5.539/1968: 58; Lei 3.855/1960: 5).
  Antes de afrouxar a expressão, contei nas 2.081 compilações já guardadas os blocos não classificados que começam por "Art": nenhum era "Art N" sem ponto. Assim, nenhum texto já ingerido muda de estrutura.
- Restam 13 falhas: 12 decretos-leis de 1969 a 1976 e a Lei 9.007/1995. Para elas o Senado serve `application/pdf` com 0 bytes, ou seja, a fonte não tem o texto.

MPs reeditadas: das 4.334 coletadas, 19 têm texto vigente. São as últimas reedições de agosto e setembro de 2001, mantidas pela EC 32/2001: 2.200-2, 2.158-35, 2.228-1 e outras. As 4.315 restantes ficam só com metadados e não entram na busca por dispositivo nem no cruzamento.

`cargo test --workspace`: 78 testes passando. clippy: limpo.

## 11/12/2026 — T13 (parcial): snapshot de produção do corpus completo, contrato de manifesto v2

Requisitos tratados:
- spec 07, payload inicial de dados abaixo de 500 KB comprimido;
- spec 04, referências de ativos no manifesto, recusa de major incompatível, caminhos validados;
- Q14 e Q17.

Decisão registrada no ADR-008.

O primeiro export do corpus completo (`storage/logs/` e saída do comando, 21 min) publicou 36.624 arquivos e 515 MB. O manifesto v1 listava todos os arquivos: 8,8 MB brutos e 2,1 MB com gzip, quatro vezes o limite da spec 07 só nele.

Contrato `2.0.0`:
- O manifesto aponta, com hash, para o inventário `snapshots/{id}/assets.json`.
- `check_assets` e `check-data.mjs` conferem o inventário, a contagem e cada arquivo. Testes novos: `divergent_hash_or_missing_asset_is_reported` (agora também com inventário adulterado e `assets.json` reservado) e "refuses a tampered inventory (Q17)".
- O id do snapshot inclui a versão do contrato.
- No navegador, `assetPath` aceita só o padrão de caminho seguro do export, e o site recusa manifesto de major diferente de 2.

Leitor HTML: o Decreto-Lei 891/1938 numera o primeiro artigo em romano ("Artigo I" sozinho num bloco). O artigo 1 e seus 17 incisos sumiam sem diagnóstico, porque blocos anteriores ao primeiro dispositivo não são relatados. Uma varredura das 2.068 compilações guardadas achou só esse caso. O cabeçalho romano agora vira o número arábico (`arabic`, que recusa numeral malformado). A norma tem 164 dispositivos.

Para reler a norma usei `--compiled --refresh --limit 871` (`compiled-7.log` e `-8.log`). A primeira tentativa, com `--limit 869`, parou duas normas antes porque contei com o `editorial_kind` errado. As cerca de 870 consultas ao Senado foram repetidas, com a mesma pausa de 1,2 s.

Snapshot final `prod-a384b654d7a57626`:
- 36.626 arquivos, 514 MB.
- 35.823 normas, das quais 5.264 com texto; 282.108 dispositivos.

| Arquivo | Bruto | gzip -9 |
|---|---|---|
| `manifest.json` | 1.096 B | 542 B |
| `overview.json` | 486 KB | 61 KB |
| `assets.json` (fora do carregamento inicial) | 7,3 MB | 2,1 MB |
| `norms/index-all.json` (busca, Radar, Atlas, Estudos) | 28,4 MB | 5,1 MB |

Verificação:

| Etapa | Comando | Resultado |
|---|---|---|
| Snapshot de produção | `node scripts/check-data.mjs public/data --mode production` | válido |
| Build e fumaça de produção em `/` e `/lexbrasil/` | `BASE_PATH=… npm run build`, `scripts/serve.mjs` e um script Playwright avulso, fora do repositório | 6 de 6 em cada base, sem resposta ≥ 400 nem erro de página: início, CF, DEL 891/1938, MP 2.200-2, DEL 3.462/1941 (só metadados) e busca "consumidor". O início baixa 476 KB brutos de dados, cerca de 62 KB com gzip. |
| Suíte completa | `./scripts/test` | exit 0: fmt, clippy, testes Rust, `check:data` demo, typecheck, 25 testes vitest, e2e demo 16 de 16 em `/` e em `/lexbrasil/` |

Limitações:
- A fumaça de produção é avulsa. A suíte e2e versionada cobre só o snapshot demo.
- `norms/index-all.json` ainda não está particionado como a spec 04 pede.
- Os 514 MB ainda não foram confrontados com os limites de Vercel e GitHub Pages (spec 06).
- O snapshot de produção não tem achados públicos: os 347 candidatos do passo 1 são privados.

## 2026-12-11 — Possíveis divergências publicadas como não revisadas (ADR-009)

Pedido: mostrar no site os candidatos e as hipóteses da IA mesmo sem revisão humana, marcados como "ainda não revisado". A spec 03 só publicava achado revisado. A mudança está registrada no ADR-009.

Requisitos: spec 03 (estados e regra de publicação, emendada), spec 04 (contrato `finding.schema.json`), spec 07 (rótulos e limitações visíveis), ADR-005 item 6 (emendado).

Mudança:
- Candidatos lexicais (`find_candidates`) e hipóteses checadas da IA (`investigate`) nascem `public_conditional` e ficam `draft`.
- O export inclui no dossiê o campo `candidate`: método, os dois dispositivos com trecho e offsets, a hipótese da IA e a contestação. Também gera limitações próprias: "não revisada por pessoa", "sem representação formal" e uma nota do método.
- O export ordena os achados pela força da evidência: prova, depois solver, depois candidatos. Entre candidatos, primeiro hipóteses não refutadas, depois pares lexicais por pontuação, por último hipóteses refutadas. Antes a ordem era pelo id, e os 3 candidatos demo tiravam Q01 do início.
- No site, a lista, o painel, a página do achado e o início mostram "Não revisado" e as limitações. A página do achado mostra os dois dispositivos com o trecho marcado.
- `scripts/demo` publica 3 candidatos sintéticos (`--scope fixture-candidates`).
- Banco federal: os 350 achados existentes (347 lexicais e 3 da IA) passaram de `private` para `public_conditional` com um `UPDATE` restrito a `logical_status='candidate' AND semantic_status='draft'`. Há cópia do banco anterior fora do repositório.

Verificação:

| Etapa | Comando | Resultado |
|---|---|---|
| Lint | `cargo clippy --all-targets -- -D warnings` | sem avisos |
| Snapshot demo | `scripts/export --mode demo --as-of 2026-12-09 --prune` | `demo-5f0268c8d1214e73`, 531 arquivos |
| Suíte completa | `./scripts/test` | exit 0: testes Rust (inclui `synthetic_norms_yield_published_unreviewed_candidates` e `investigation_keeps_checked_citations_as_unreviewed_candidates`), 25 testes vitest, e2e 18 de 18 em `/` e em `/lexbrasil/`. O e2e novo abre um candidato e confere "Não revisado", os dois trechos e as limitações. |
| Snapshot de produção | `DATABASE_URL=…federal… scripts/export --mode production --prune` e `node scripts/check-data.mjs public/data --mode production` | `prod-1b017f5b5bc7123e`, 36.974 arquivos, válido. 350 achados públicos, todos `draft`. `overview.json` tem 670 KB brutos e 78 KB com gzip, dentro do limite de 500 KB da spec 07. |
| Build e fumaça de produção em `/` e `/lexbrasil/` | `BASE_PATH=… npm run build`, `scripts/serve.mjs` e o script Playwright avulso | 10 de 10 em cada base, sem resposta ≥ 400 nem erro de página. Às 6 páginas anteriores somam-se: a lista de divergências, a hipótese incerta da IA (HC), um par lexical e uma hipótese refutada. |

Limitações:
- Nenhum dos 350 achados federais foi lido por pessoa. Duas das 3 hipóteses da IA foram refutadas pelo contestador da própria IA e aparecem no fim da lista.
- Os candidatos lexicais vêm do passo 1 sobre o corpus de 10/12. Ele não foi reexecutado depois que cerca de 1.149 normas ganharam texto.

## 2026-12-11 — Páginas revistas para as possíveis divergências

Pedido: atualizar as outras páginas, que ainda descreviam um site sem achados públicos.

Textos que deixaram de ser verdade e foram corrigidos:
- Rodapé, "Sobre", subtítulo de Divergências e estado vazio do início e do painel diziam que só entra divergência formalizada e que hipóteses de IA ficam privadas.
- O indicador do painel virou "Possíveis divergências" e mostra quantas não foram revisadas por pessoa.
- Para candidatos, o painel mostrava "Modelo lógico / Não verificado" e mandava "revisar a formalização (IR)", e a vigência ficava em branco. Agora mostra "Sem modelo lógico / Não formalizado", o método, "não modelada" e como próxima etapa a leitura humana.
- Biblioteca: "N possível(is) divergência(s)" por norma. Relatórios: total e não revisados.
- Metodologia ganhou o bloco "Triagem de possíveis divergências (sem IA)", que descreve o `lexical-candidates-v7` a partir do código: orações classificadas por palavras modais, de prazo ou de competência; cosseno TF-IDF; as três buscas; a exclusão das leis orçamentárias e das tarefas de rotina. Também ganhou os comandos do acervo federal. O texto sobre IA deixou de dizer "privadas".

Defeitos encontrados ao rever:
- `caseTitle` corta o título no " — " dos casos formais. Candidatos não têm esse separador, então a descrição inteira virava o cabeçalho do painel e o ID da lista. Agora o rótulo do candidato é o começo do id (teste `caseTitle (ADR-009)` em `tests/format.test.ts`).
- Formalização e Provas baixavam o dossiê de todo achado publicado, o que daria 350 requisições em produção. Agora só baixam os achados que não são candidatos, porque candidato não tem regra nem prova.
- O grafo só ligava normas por regras formais. Agora liga também os dois lados de um candidato, e a legenda diz "Possível divergência".

Verificação:

| Etapa | Comando | Resultado |
|---|---|---|
| Suíte completa | `./scripts/test` | exit 0: Rust, 26 testes vitest, e2e 18 de 18 em `/` e em `/lexbrasil/`. O e2e da metodologia confere o bloco de triagem. |
| Fumaça de produção | build com `BASE_PATH` `/` e `/lexbrasil/`, `scripts/serve.mjs` e o script Playwright avulso | 14 de 14 em cada base. Às 10 páginas anteriores somam-se painel, metodologia, formalização e provas, estas duas carregando só os 655 KB do resumo. |
| Inspeção visual | captura do painel e da lista em 1440 × 1000 | cabeçalho do caso numa linha. A lista mostra id curto, tipo, "Candidato" e "Não revisado". |

## 2026-12-11 — Revisão do site, SEO, estatísticas de acesso e README

Pedidos: tirar do texto do site as referências a documentos do repositório; criar atalhos entre as páginas e corrigir falhas de carregamento; revisar o site, fazer SEO e medir acessos pelo Google; escrever o README com capturas.

Mudanças:
- O texto do site não cita mais ADR, spec, tarefa nem "passo N". O e2e falha se um candidato ou a metodologia voltarem a citar.
- Atalhos (`QuickLinks`) nas subpáginas, no mapa de calor e no gráfico de alterações. A pesquisa ganhou "Abrir na Biblioteca".
- `fetchOk` tenta de novo uma vez, depois de 800 ms, quando a rede falha. Só o `manifest.json` é revalidado: um caminho de snapshot nunca muda de conteúdo.
- SEO:
  - `scripts/seo.mjs` roda depois do `vite build` e gera uma página estática por norma em `/normas/<slug>/`. A rota com `#` não é indexável. Cada página tem canonical, JSON-LD `Legislation` e um trecho de 1.500 caracteres do texto.
  - O script também gera `sitemap.xml` e `robots.txt`, com o `Sitemap` só quando há `SITE_URL`.
  - No `index.html` entram as tags `Dataset`, `og:*` e a verificação do Search Console.
  - `public/og.png` tem 1200 × 630.
- Estatísticas de acesso: GA4 em `src/analytics.ts`, opcional por `VITE_GA_ID`.
  - Só carrega depois do aceite no aviso de privacidade (LGPD), sem sinais de anúncio.
  - Recusar apaga os cookies `_ga`. O page_view usa o caminho depois do `#`.
- Celular: o atalho de busca não quebra mais a barra em 320 px.
- O teste `a_solver_timeout_is_unknown` passou a aceitar os dois caminhos de tempo esgotado: o limite do Z3 e o limite de processo do sandbox. Os dois dão `Unknown`.
- `frontend/vercel.json` ganhou CSP (o próprio site e o Google Analytics), cabeçalhos de segurança e cache imutável para `/data/snapshots/*` e `/assets/*`.
- README reescrito com alertas, Mermaid, `<details>`, notas de rodapé e capturas de 3200 × 2000 em `docs/images/`.

Verificação:

| Etapa | Comando | Resultado |
|---|---|---|
| Suíte completa | `PORT=4174 ./scripts/test` | exit 0: Rust, 30 testes vitest (4 de SEO), e2e 18 de 18 em `/` e em `/lexbrasil/`. |
| Snapshot de produção | `scripts/export --mode production --prune` e `check-data` | `prod-a6d6badc99c3a7f0`, válido, sem "ADR-" nos dossiês. |
| Build de produção | `npm run build` com `SITE_URL` | 35.823 páginas de norma (cerca de 2,9 KB cada), `sitemap.xml` e `robots.txt`. |
| Leitor de normas | varredura Playwright de 200 normas | 0 falhas. O caso negativo (norma inexistente) é detectado. |
| Estatísticas | build com ID de teste e Playwright | Na primeira visita, 0 pedidos ao Google. Depois de aceitar, o gtag carrega. Depois de recusar, nenhum pedido novo. |

Limitações:
- O `seo.mjs` não é idempotente: rodá-lo duas vezes sobre o mesmo `dist` duplica as tags do `index.html`. O `npm run build` sempre parte de um `dist` novo.
- `a_valid_proof_of_another_statement_is_rejected` falhou uma vez com a máquina carregada e passa isolado. A causa não foi encontrada.
- O código ainda não tem licença definida.

## 2026-12-11 — Publicação: repositório público e Vercel

- Repositório público `jhonymiler/lexbrasil`, com commits no e-mail noreply do GitHub. Ficam fora pelo `.gitignore`: `.env`, `storage/app` (o banco federal de 460 MB e o binário do coletor de 100 MB), `target`, `node_modules` e `dist`. Uma busca por padrões de chave e de e-mail pessoal nos arquivos versionados e em `frontend/public/data` não achou nada.
- Vercel: projeto `lexbrasil` com diretório raiz `frontend`, Node 22.x e deploy pela integração com o GitHub. O deploy pela CLI não serve, porque no plano Hobby o upload tem limite de 100 MB e só `public/data` tem 516 MB. O build é o de `frontend/vercel.json`: `npm ci` e `npm run build`, que roda check-data, tsc, vite e seo.mjs.
- Produção: https://lexbrasil-six.vercel.app. O endereço `lexbrasil.vercel.app` já pertencia a outra conta. `SITE_URL` está definido no ambiente de produção da Vercel, e o README aponta para esse endereço.
- Estatísticas: `VITE_GA_ID=GTM-PKZV7DNH`, um contêiner do Tag Manager, definido na produção da Vercel.
  - O `analytics.ts` passou a aceitar também `GTM-…`. Nesse caso carrega o `gtm.js` (o carregamento documentado do Tag Manager), sempre depois do aceite, e cada tela vira o evento `lexbrasil_page_view` com o caminho real.
  - As páginas de norma ganharam `normas/estatisticas.js`, que carrega a tag só para quem já aceitou no site.
  - Teste em `seo.test.ts`: o script gerado é executado com e sem consentimento.
  - Checagem no navegador, com contêiner de teste: 0 pedidos antes do aceite; depois, só o `gtm.js`, mais um evento para a tela de entrada e um por tela seguinte; depois de recusar, nenhum pedido novo.
