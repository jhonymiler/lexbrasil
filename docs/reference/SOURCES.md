# Referências técnicas e jurídicas

Consulta documental: 09/12/2026. Verificar versões, limites e disponibilidade no início da implementação; links não significam que APIs ou deploy tenham sido testados.

- Laravel Rust oficial: https://laravel.com/blog/introducing-laravel-for-rust — beta, arquitetura e deploy do binário.
- Scaffold: https://github.com/laravel/rust — começar aqui, ler AGENTS e docs correspondentes.
- Framework: https://github.com/laravel/rust-framework — implementação oficial.
- GitHub Pages: https://docs.github.com/pt/pages/getting-started-with-github-pages/what-is-github-pages — hospedagem estática.
- Vite: https://vite.dev/guide/static-deploy — base path e deploy estático.
- Vercel Vite: https://vercel.com/docs/frameworks/frontend/vite — build e distribuição.
- Vercel Rust: https://vercel.com/docs/functions/runtimes/rust — runtime de funções, não confirmação de compatibilidade Laravel Rust.
- Planalto, CF compilada: https://planalto.gov.br/ccivil_03/constituicao/constituicaocompilado.htm
- Planalto, CF original: https://planalto.gov.br/ccivil_03/constituicao/constituicao.htm
- Planalto, índice de emendas: https://www.planalto.gov.br/ccivil_03/constituicao/emendas/emc/quadro_emc.htm
- Senado, legislação: https://www12.senado.leg.br/dados-abertos/legislativo/legislacao
- Senado, API LexML: https://www12.senado.leg.br/dados-abertos/legislativo/legislacao/acervo-do-portal-lexml — pesquisa XML e metadados.
- LexML dados abertos: https://projeto.lexml.gov.br/transparencia/dados-abertos
- Lean axiomas: https://lean-lang.org/doc/reference/latest/Axioms/ — inspeção transitiva com print axioms.
- Lean validação independente: https://github.com/leanprover/downstream-lean4/blob/master/reference-manual/Manual/ValidatingProofs.lean
- Z3: https://microsoft.github.io/z3guide/docs/logic/basiccommands/ — SAT/UNSAT e unsat cores.
- Sigma.js: https://www.sigmajs.org/ ; ECharts: https://echarts.apache.org/ ; Graphology: https://graphology.github.io/ ; React Flow: https://reactflow.dev/ — opções gráficas, validar compatibilidade/licenças na implementação.
- Referência conceitual: https://github.com/CatalaLang/catala ; https://www.oasis-open.org/2021/09/08/legalruleml-core-specification-v1-0-oasis-standard-published/ — representação de regras jurídicas, não dependências obrigatórias.

## Mockup
`mockup.png` é uma imagem conceitual gerada anteriormente nesta conversa, não um painel real. Contém dados simulados e rótulos que não devem ser publicados como evidência. O design system da spec 05 prevalece, incluindo a exclusão de verde e elementos brilhantes.

## Sondagem de fontes (09/12/2026, ~20 requisições manuais)
Resultados observados, não garantia de disponibilidade futura. Revalidar antes de coleta em massa.

- Senado Dados Abertos `GET https://legis.senado.leg.br/dadosabertos/legislacao/lista?tipo=LEI&ano=AAAA` (XML): inventário por tipo e ano (2024: 291 leis numeradas; sem `ano` devolve só o ano corrente). `GET …/legislacao/{id}`: metadados, publicações no DOU (`urlPubOficial`, `idBinario` .docx da publicação original), `edivs`/`vides` com alterações por dispositivo (acréscimo, alteração, veto). `robots.txt` responde 403 (WAF); a API respondeu 200. Termos de uso ainda não lidos.
- normas.leg.br `GET https://normas.leg.br/api/public/normas?urn={URN}&tipo_documento=maior-detalhe` (JSON-LD schema.org `Legislation`): árvore de dispositivos com ids LexML (`art3_cpt_inc6`), texto por versão datada (`workExample`), `legislationChanges` e licença declarada CC BY 4.0. CF/88: 3.193 nós e 3.612 versões com texto. Lei 15.081/2024: estruturada. Lei 8.078/1990: só metadados (`hasPart` nulo). `robots.txt`: `Allow: /`.
- LexML: `robots.txt` permite apenas `/urn` e `/sru` (Crawl-delay 5) e proíbe `/busca/`; `/sru` respondeu 404.
- Planalto: conexão TLS resetada em todas as tentativas desta máquina (IPv4 e IPv6/HTTP); causa não determinada.
- Querido Diário (diários oficiais municipais): `api.queridodiario.ok.org.br` falhou no handshake TLS; `https://queridodiario.ok.org.br/api/gazettes?querystring=…` redireciona para `https://api.queridodiario.org.br` e respondeu 200 com município (código IBGE), data, URL do PDF e trechos de texto. `/cities` excedeu 40 s; cobertura de municípios não medida. `total_gazettes` veio 10000, possivelmente um teto da busca, não um total.
- Ferramentas locais: `pdftotext`, `pdfinfo`, `tesseract` e `ocrmypdf` ausentes nesta máquina; Playwright e Chromium já instalados em `frontend/` para os testes e2e.
- Senado, classificação temática: `GET https://legis.senado.leg.br/dadosabertos/legislacao/classes` redireciona para `…/dados/ListaClasses.json` (203 classes em 4 níveis; ramo "Jurídico" com Direito Civil, Penal e Penitenciário, Processo Civil/Penal/Trabalho etc.). Amostra de 5 leis de 1990 (8.009, 8.069, 8.078, 8.112, 8.137): só a 8.112 tem classe preenchida; as 5 têm ementa e indexação (palavras-chave livres).

## Sondagem de textos consolidados (09/12/2026)
- Senado, compilações: o detalhe `GET https://legis.senado.leg.br/dadosabertos/legislacao/{id}` lista publicações com `tipo`, `idBinario`, `temTexto` e `dataAtualizacao`. `ATMVA` (Compilação Monovigente) e `ATMVACD` (Compilação Monovigente na CD) trazem só a redação em vigor; `ATU` é multivigente. O HTML sai em `https://legis.senado.leg.br/norma/{id}/publicacao/{idBinario}`, com o aviso "Este texto não substitui o original publicado no Diário Oficial". Lei 8.078/1990: `ATMVACD` atualizada em 2026-09-28. Amostra de 8 leis sem texto no normas.leg.br: 2 com compilação. Tipos em `…/legislacao/tiposPublicacao`; OpenAPI em `…/dadosabertos/v3/api-docs` (sem endpoint de binário).
- Senado, Biblioteca Digital (Edições Técnicas, EPUB e PDF, `www2.senado.leg.br/bdsf/bitstream/…`): responde com "Verificação de segurança", um desafio JavaScript. Não contornado.
- Câmara, Biblioteca Digital (`bd.camara.leg.br`, DSpace 7): os links de bitstream devolvem a casca da aplicação, e `assets/config.json` responde 403 a clientes que não são navegador. A LEGIN (`www2.camara.leg.br/legin/`) também responde 403. Não contornado.
