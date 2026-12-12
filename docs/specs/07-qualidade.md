# 07 — Qualidade, validação científica e aceite

## Estratégia
Testes unitários Rust para parser, AST, vigência, identidade, canonicalização e geração de código; property tests para idempotência, ordem dos conjuntos, intervalos e invariantes do modelo; integração offline com fixtures HTML/XML/JSON e processos Z3/Lean; contrato frontend/snapshot; E2E com browser em root e subpath. Testes de fontes online separados, sem tornar falhas externas falsos positivos. Sem execução de código de terceiros em CI privilegiado.

## Matriz mínima de regressão
| ID | Caso | Resultado exigido |
|---|---|---|
| Q01 | Obrigação e proibição, contexto factível | UNSAT de cumprimento, prova Lean quando implementada |
| Q02 | Cadeia A -> B -> C + proibição de C | Incompatibilidade com cadeia e origem de cada premissa |
| Q03 | Exceção aplicável | Sem conflito direto no contexto |
| Q04 | Condições factuais mutuamente exclusivas | context_infeasible, não conflito |
| Q05 | Intervalos de vigência disjuntos | Sem conflito simultâneo |
| Q06 | Permissão fraca versus proibição | Não concluir conflito automaticamente |
| Q07 | Prazo A antes de B e B antes de A, ambos exigidos | UNSAT se contexto factível |
| Q08 | Solver timeout/unknown | unknown, nunca verificado |
| Q09 | Lean com sorryAx ou axioma externo | Rejeitado, mesmo com exit code zero |
| Q10 | Prova correta de outro enunciado | Rejeitada por incompatibilidade de IR/contexto |
| Q11 | Ingestão repetida e alteração | Sem duplicação; versão nova, derivados afetados e histórico |
| Q12 | Fonte fora do ar/encoding/HTML malicioso | Diagnóstico; nenhuma conclusão fabricada; texto escapado |
| Q13 | Precedência revisada | Conflito bruto preservado e resolução separada |
| Q14 | Snapshot demo promovido a production | Build falha |
| Q15 | Links e busca em `/` e `/lexbrasil/` | Navegação sem backend/404 |
| Q16 | Mobile, teclado, leitor de tela, 200% | Tabelas equivalentes, contraste e foco verificáveis |
| Q17 | Hash divergente ou ativo ausente | Exportação/publicação falha |
| Q18 | Zero achados e cobertura desconhecida | UI honesta, sem porcentagens inventadas |

## Corpus de referência real
Selecionar amostra documentada de dispositivos constitucionais/ADCT/emendas e, em V2, decisões de controle de constitucionalidade com fonte primária e escopo. Rotular: conflito formalizável, tensão interpretativa, resolvido, sem conflito no contexto, indeterminado. Anotação independente por revisores quando disponíveis; divergências explícitas. Não usar decisão judicial como automaticamente equivalente a inconsistência lógica. Separar treino/prompt tuning de avaliação, por família de normas. Medir precision/recall/F1 apenas contra gold set definido, cobertura, taxa de abstinência, campos de IR incorretos, falsos positivos por categoria, taxa de prova verificada e tempo/custo. Sem estimativas nacionais extrapoladas de pequenas amostras. Se não houver revisores humanos, declarar avaliação preliminar e não inventar gold set jurídico.

## Metas iniciais (a medir, não resultados)
Todos Q01–Q18 aplicáveis passam; 100% de achados públicos com links, hashes e estado coerente; zero falso `proof_verified` nos testes negativos; zero chaves no build. Alvo de UX: shell e overview < 2 s em cenário local de referência (registrar equipamento/rede); payload inicial de dados < 500 KB comprimido; grafo de até 2.000 nós visíveis com interação aceitável, testar dispositivo de referência e reduzir dinamicamente; Lighthouse acessibilidade >= 90 como indicador auxiliar, não substitui WCAG. Orçamento LLM padrão zero até configurar provider; limites por execução explícitos. Se meta não atingir, medir e registrar exceção/ADR e correção.

## Gate de release
Tarefas com evidência, matriz de requisitos rastreável, dependências pinadas, relatório do corpus e escopo, metodologia pública, snapshot validado, CI verde, screenshots e teste manual, rollback demonstrado. Não exigir achado real para release MVP: resultado zero é aceitável. Publicação sem revisão jurídica só como hipótese condicional com critérios editoriais satisfeitos.
