# Especificação de produto

## Visão
LexBrasil é uma ferramenta pública de investigação formal do ordenamento brasileiro, capaz de coletar e versionar normas, representar seus efeitos e condições, encontrar incompatibilidades demonstráveis sob modelos explícitos, e publicar evidências auditáveis. Público: pesquisadores, desenvolvedores, juristas, legisladores e cidadãos. Idioma pt-BR.

## Escopo e etapas
- MVP: CF/1988 (texto original e consolidado quando disponíveis), ADCT, emendas constitucionais e de revisão, referências entre dispositivos, histórico e cobertura; análise de um subconjunto formalizável; fixtures separadas; casos reais somente após validação da origem e publicação responsável. O sistema pode publicar zero casos confirmados.
- V2: leis complementares, ordinárias, decretos-leis, MPs e decretos federais, tratados e atos relevantes; controle de vigência, jurisdição, decisões judiciais e conflitos com a Constituição; validação com casos conhecidos.
- V3: Estados, DF e Municípios por adaptadores e inventários individuais, análise preventiva de propostas, regras e ontologias mais ricas.
- Fora do MVP: editor colaborativo público, contas, pagamentos, autos processuais, parecer jurídico automático, execução remota de provas arbitrárias, cobertura de todos os precedentes, garantias de completude nacional.

## Requisitos funcionais
| ID | Requisito | Critério de aceitação |
|---|---|---|
| FR01 | Coleta rastreável | Dispositivo tem URL, versão, data de captura, hash e caminho hierárquico; falha gera diagnóstico, não dado vazio fictício. |
| FR02 | Histórico e vigência | Comparação de versões e filtro por data; regras com vigência desconhecida não são tratadas como vigentes sem ressalva. |
| FR03 | Formalização | IR tipada por dispositivo, com trecho de origem, condições, exceções e alternativa interpretativa; rejeição de JSON inválido. |
| FR04 | Grafo | Navegação por referências, alteração, revogação, dependência inferida e conflitos; cada aresta tem tipo e evidência. |
| FR05 | Detecção | SMT encontra conflitos diretos, cadeias de implicação e incompatibilidades temporais/numericamente expressáveis no fragmento suportado; distingue SAT, UNSAT e UNKNOWN. |
| FR06 | Prova | Lean verifica teorema correspondente às premissas e ao resultado; relatório de axiomas e hashes; falhas não aparecem como prova aprovada. |
| FR07 | Revisão | Registro separado de revisão semântica e situação jurídica, autor/versão, motivos e alterações; regra de publicação explícita. |
| FR08 | Painel | KPIs derivados de snapshot, grafo, distribuição, tabela de casos, estados de cobertura, filtros por área/data/tipo e ajuda metodológica. |
| FR09 | Exploração | Pesquisa por identificador, termos e dispositivo; página de norma com texto original, vigência, relações e resultados associados. |
| FR10 | Dossiê | Comparação de trechos, cenário, premissas, cadeia lógica, core SMT, prova Lean e limitações; exportação JSON/Markdown. |
| FR11 | Linha temporal | Diferenciar data de publicação, início de vigência, momento de detecção e revisão; não inferir data causal sem evidência. |
| FR12 | Publicação estática | Mesma base pública navegável sem backend no GitHub Pages e Vercel, inclusive deep links, busca e filtros. |
| FR13 | Simulador | MVP: sandbox local de exemplos estruturados e/ou regras introduzidas manualmente, sem executar código; V2: análise de proposta via processo privado. |
| FR14 | Atualização | Coleta incremental idempotente; alterações invalidam derivados dependentes; snapshot anterior continua válido para sua data. |
| FR15 | Metodologia | Página com fontes, versão da ontologia, fragmento lógico, cobertura, limites, procedimento de reprodução e changelog. |
| FR16 | Ramo do direito | Norma e dispositivo têm zero ou mais ramos (a "área" da FR08), cada um com origem (fonte, regra, inferido, revisado) e evidência; dispositivo herda da norma salvo exceção registrada; "sem ramo" é estado explícito. |

## Jornadas e critérios Given/When/Then
- Dado um visitante sem API, ao abrir o painel, então carrega manifesto e métricas ou apresenta erro recuperável, nunca números de preenchimento.
- Dado um caso com O(ato) e F(ato) sob contexto comum demonstrado, ao abrir o dossiê, então vê a hipótese de cumprimento, as normas, condições e eventuais exceções. Caso Lean verificado, aparece a evidência verificável e o estado da revisão jurídica separado.
- Dada uma regra vencida antes da entrada em vigor de outra, ao investigar data específica, então o mecanismo não a trata como conflito simultâneo.
- Dado um `unknown` do solver ou timeout, então o resultado permanece indeterminado e não entra em contagem de provas verificadas.
- Dado que uma prova usa `sorryAx`, então o build de publicação rejeita o estado `verified`.
- Dado um caso resolvido por regra de precedência explicitamente modelada e revisada, então a interface preserva o conflito bruto e mostra a resolução aplicada.
- Dado um usuário com teclado ou leitor de tela, então acessa as mesmas normas, arestas, casos e filtros por tabelas e formulários.

## Indicadores (definições)
Normas catalogadas = documentos únicos dentro de um inventário/escopo explícito; dispositivos extraídos = versões segmentadas; formalizados = unidades com IR válida, não número de artigos citados; verificados = casos distintos com execução Lean válida e compatível com snapshot; suspeitas = candidatos sem comprovação formal; cobertura = numerador/denominador no mesmo escopo, ou “denominador desconhecido”. Não misturar cobertura de coleta, formalização, análise e revisão. Distribuição por área conta casos distintos e indica sobreposição de categorias. Densidade por mil unidades formalizadas só onde o denominador é conhecido.
