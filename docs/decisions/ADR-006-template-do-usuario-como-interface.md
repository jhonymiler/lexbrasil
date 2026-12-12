# ADR-006 — Template HTML do usuário como interface do site

**Estado:** aceita pelo usuário · 09/12/2026 · T09–T12

## Contexto
O usuário pediu que o site use o próprio template HTML "com tudo que ele tem": CSS, marcação, classes, fotos, ícones, as 16 telas e seus comportamentos. Isso conflita com partes da spec 05 e do PLAN:
- PLAN e spec 05 pedem Tailwind, Sigma.js + Graphology e ECharts. O template usa CSS próprio, grafo em SVG e gráficos em SVG.
- A spec 05 veta fotografias decorativas e gradientes decorativos. O template tem fotos do Congresso e do Planalto, com gradiente, na lateral e no cabeçalho.
- Os tokens de cor da spec 05 diferem um pouco dos do template, que também não usa verde.

## Decisão
1. Usar o CSS do template literalmente (`frontend/src/template.css`), com as fotos importadas como assets. React continua sendo o motor, para escapar o texto legal externo (dado não confiável), manter os deep links por hash e os testes.
2. Ajustes de acessibilidade ficam isolados em `frontend/src/extra.css`: tons escurecidos para atingir contraste AA, skip link e `prefers-reduced-motion`. O CSS do template não é editado.
3. Remover Tailwind. Sigma.js e ECharts não entram: grafo, mapa de calor e gráfico de alterações seguem o SVG do template, alimentados por `graph.json` e `stats.json`, que o export passa a gerar.
4. Cada tela mostra dado real do snapshot ou um estado vazio honesto. Os números de exemplo do template não são reaproveitados.

## O que da spec 05 continua pendente
- Tabela equivalente ao grafo, para navegação por teclado. Hoje só os nós maiores recebem foco.
- O mapa de calor é tipo de norma × período, não área × tipo de achado. A produção ainda não tem achados publicados, então não há dado para o heatmap de achados.
- Níveis agregado → tema → norma → dispositivo no grafo. Hoje o grafo é de normas e alteradoras.

## Consequências
- Spec 05, PLAN e TASKS foram atualizados (bibliotecas, fotos, tokens). Os requisitos funcionais da spec 05 continuam valendo; nenhum é dado como cumprido por semelhança visual.
- O axe (WCAG 2.1 AA) e a checagem de "sem verde" continuam no e2e, em `/` e em `/lexbrasil/`, desktop e 390px.
