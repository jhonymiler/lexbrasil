# 05 — Experiência, gráficos e design system (FR04, FR08–FR13, FR15)

## Direção visual
A interface é o template HTML do usuário (ADR-006): CSS, marcação, classes, ícones e as fotos do Congresso e do Planalto, que são as únicas fotografias permitidas. Ajustes de acessibilidade ficam em arquivo próprio, sem editar o CSS do template. Nada de verde, 3D, glassmorphism, neon ou brilho. Números, nomes de leis e afirmações de exemplo do template não são publicados: cada tela usa dado do snapshot ou estado vazio honesto.

Tokens: os do template (`frontend/src/template.css`, `:root`), com tons escurecidos onde o contraste AA exigir (`frontend/src/extra.css`). Sem verde. Contrastes WCAG AA validados em cada combinação; cores de grafo redundantes com forma, padrão/linha e rótulo. Tipografia Inter ou equivalente local/licenciada, títulos editoriais discretos (serif opcional), código JetBrains Mono ou equivalente. Corpo 14–16px, título 28–34px, labels 12–13px; espaçamento múltiplos de 4px. Preferir lucide icons de traço consistente.

## Layout
Desktop 1440px: navegação lateral 224px recolhível, topbar 56px (busca, snapshot, escopo), área principal com grid de 12 colunas. KPIs em faixa com divisores e sem caixas multicoloridas; mapa ocupa 7–8 colunas e inspeção 4–5, abaixo tabela de achados e distribuição. Não forçar todas as informações na primeira dobra. Tablet: inspetor abaixo ou drawer; mobile: lista primeiro, grafo opcional, sem overflow da página. Busca por teclado e foco visível. Modo claro obrigatório, dark opcional posterior, mesmos contrastes.

## Rotas estáticas (HashRouter ou equivalente, sem dependência de fallback)
| Rota | Conteúdo |
|---|---|
| `#/` | Cobertura, data/escopo, métricas, grafo agregado, achados recentes, heatmap e histórico |
| `#/graph` | Grafo por tema/nível/tempo, filtros, caminhos, vizinhança e tabela equivalente |
| `#/norms` | Busca facetada por tipo, jurisdição, data, status e assunto |
| `#/norms/:id` | Texto estruturado, versão, fontes, referências, diff e achados |
| `#/findings` | Tabela com tipo, gravidade editorial justificada, estados lógico/semântico/jurídico e filtros |
| `#/findings/:id` | Dossiê, trechos, cenário, cadeia, SMT, Lean, revisão e download |
| `#/timeline` | Vigência, emendas, detecção e revisão em trilhas distintas |
| `#/proofs` | Catálogo de provas, falhas e metadados publicáveis |
| `#/simulator` | Sandbox de regras estruturadas e cenários finitos, apenas operações permitidas; não alegar verificação Lean no browser |
| `#/methodology` | Fontes, cobertura, limitações, fragmento, versões, critérios e reprodução |

## Visualizações e comportamento
- Grafo em SVG do template: níveis agregado -> tema -> norma -> dispositivo. Tamanho do nó por métrica declarada (ex.: grau), não autoridade jurídica sem indicação; cor por tipo, linha contínua para referência explícita e tracejada para inferência, destaque rubro para conflito do snapshot. Layout determinístico/cacheado; clique abre inspector com foco; zoom, fit, reset, legenda, teclado via tabela. Não colocar Constituição como centro de todas as leis se grafo real não demonstrar essa relação. Limitar nós/arestas visíveis, expandir sob demanda e mostrar contagens ocultas.
- Gráficos em SVG do template: heatmap área × tipo de achado; tooltip com contagem e denominador; modo normalizado por mil formalizadas onde válido. Barras de cobertura por etapa, timeline com lacunas e datas de referência. Não usar donut decorativo nem linhas que misturem séries de detecção e surgimento jurídico. Fornecer tabela e texto alternativo para todos os gráficos.
- Dossiê: cabeçalho com estado lógico, revisão semântica e situação jurídica lado a lado; duas ou mais fontes com versão e trecho; premissas numeradas, grafo dirigido da derivação (SVG/React Flow), contexto e exceções, solver e core, código Lean somente leitura, hash e logs saneados, resolução alternativa, botão copiar/download. Separar severidade editorial de certeza formal. Nunca rotular prova verificada como inconstitucionalidade.
- Busca e filtros: persistir filtros na URL hash, debounce, normalização de acentos para pesquisa sem alterar texto legal, paginação, contagem, limpar filtros. Clique no heatmap filtra casos. Voltar preserva filtros e seleção. Exportar caso inclui snapshot e avisos.

## Estados e acessibilidade
Skeleton apenas durante carga; erro com retry, estado vazio honesto, cobertura parcial, denominador desconhecido, não verificado, snapshot desatualizado e dataset demo com aviso fixo. Não animar dados a ponto de confundir. Respeitar prefers-reduced-motion, focus management, labels ARIA, navegação por teclado e contraste; não depender de tooltip hover. Testes a 390, 768, 1440 e 1920px, zoom 200%. UX final aprovada por screenshots e testes, não por semelhança literal com mockup.
