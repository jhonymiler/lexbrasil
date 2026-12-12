# ADR-009 — Candidatos publicados sem revisão, marcados como não revisados

**Estado:** aceita · 11/12/2026 · T07/T08 · decisão do usuário

## Contexto
Até aqui, candidatos e hipóteses nasciam `private`, e o export de produção publicava apenas `public_conditional` e `public_reviewed` (ADR-005, item 6). A spec 03 dizia: "Restringir publicação a dossiês com proveniência completa e revisão editorial." Como ninguém tinha revisado nada, o site publicado mostrava zero achados.

Em 11/12/2026 o usuário decidiu: "mesmo sem revisão humana pode ser mostrado e só marcar como ainda não revisado".

Material disponível na data, todo sem revisão:
- 347 pares do passo 1 (`lexical-candidates-v7`): obrigação ou permissão × proibição, prazos diferentes, competência exclusiva em órgãos diferentes;
- 3 hipóteses do passo 2 (`ai-investigation-v1`): duas refutadas pelo contestador e uma incerta.

## Decisão
1. Os resultados dos passos 1 e 2 nascem `public_conditional`, com estado lógico `candidate`, revisão `draft` e situação jurídica `not_assessed`. Os achados já gravados passam para o mesmo estado. A revisão humana (T08) promove a `public_reviewed` ou retira (`withdrawn`). `private` fica para o que não deve sair.
2. O dossiê de um candidato carrega, além dos estados:
   - o método (`candidate.method`);
   - a descrição;
   - cada dispositivo citado: versão imutável (`provision_version_id`), norma, caminho, trecho exato e posições no texto;
   - a pontuação do passo 1;
   - no passo 2, a hipótese, o veredito e o resumo do contestador, e o modelo de IA usado.
   Como não há IR, `rules`, `smt`, `scope` e `solver_chosen` vão vazios e `proof` vai nulo.
3. As limitações do dossiê dizem, sempre:
   - que não é conclusão de conflito;
   - que não houve representação formal, solver nem prova;
   - que ninguém revisou;
   - no passo 1, que é semelhança de texto e que a maioria dos pares não é conflito;
   - no passo 2, que a hipótese e a contestação foram escritas por IA, e que só as citações foram conferidas contra o texto.
4. Na interface, o candidato aparece como "possível divergência" e com "Não revisado" visível na lista e no caso. Nada de "conflito", "ilegal" ou "inconstitucional" (C09). A contestação da IA aparece ao lado da hipótese, inclusive quando a refuta: estados rejeitados também são exibidos (AGENTS).

## Relação com a constituição
- C01 pede que toda conclusão publicada aponte versões imutáveis, fontes, representação formal, interpretação, contexto e método. O candidato não é conclusão e se apresenta assim. Ele traz versões, fontes e método, e declara a ausência de representação formal.
- C02 e C09 ficam atendidos pela separação dos estados e pela marca de não revisado.

## Consequências
- O site passa a listar centenas de pares, a maioria ruído do método lexical. A lista diz isso, e o filtro por estado separa o que for revisado.
- A spec 03 e o item 6 do ADR-005 foram ajustados para esta decisão.
