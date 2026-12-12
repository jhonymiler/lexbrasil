# 06 — Operação, deploy e segurança (FR12, FR14)

## Modos
1. Local/pesquisa: Laravel Rust executa pipeline e, opcionalmente, servidor HTTP para consulta privada; SQLite e objetos locais; ferramentas Lean/Z3 instaladas e fixadas. Scripts estáveis no PLAN. Para protótipo, um único processo de cada vez.
2. CI de análise: workflow manual `workflow_dispatch` inicialmente, agenda opt-in após custos medidos; captura/revisão/geração de snapshot não executam em PR não confiável. Persistência local ou armazenamento externo autorizado; artefatos de CI expiram, não são banco permanente. Publicar somente saída aprovada. O operador pode executar localmente e versionar apenas snapshot público compactado ou usar release/dedicated publish branch. Manter manifesto e assets no mesmo deploy.
3. Site estático: build Vite sem IA, Rust em runtime ou banco. Tanto Vercel como Pages servem o mesmo `dist`; análise pode ocorrer separadamente antes do build. Não prometer Laravel Rust full-stack hospedado no Pages.
4. Servidor futuro: binário Laravel Rust em VPS/Laravel Cloud (verificar documentação e custos); API autenticada e jobs privados; não necessário para MVP. Vercel Rust Functions são opcionais e exigem spike separado para compatibilidade, limites e persistência; não executar Lean/ingestão longa nelas.

## GitHub Pages
Configurar Settings > Pages > GitHub Actions. Workflow em push de branch de publicação e manual: checkout, setup Node fixado, `npm ci` em frontend, validar snapshot, `npm run build` com base `/REPO/` para project site ou `/` para domínio/usuário, upload-pages-artifact do `frontend/dist`, deploy-pages com permissões mínimas (pages:write, id-token:write no job de deploy). Fixar versões/SHAs revisadas de actions; environment github-pages, concurrency e cancelamento controlado. HashRouter permite refresh/deep link em hosting estático. Não incluir `.env`, SQLite, arquivos brutos, segredos ou provas não revisadas. Testar com prefixo antes de publicar.

## Vercel
Importar repositório, root `frontend`, framework Vite, install `npm ci`, build `npm run build`, output `dist`, base `/`. Snapshot aprovado disponível em `frontend/public/data` antes do build; build sem segredo/LLM. HashRouter dispensa rewrite geral que poderia mascarar 404 de JSON. Preview e produção distinguem data e origem; deploy de demo em projeto/branch separado. Validar limite de arquivos, tamanho, banda e condições do plano atual antes de publicação de corpus maior. Não assumir plano gratuito para todo uso.

## CI e publicação
`test.yml`: fmt/clippy/test Rust, validação schemas, testes de frontend, prova synthetic com Lean e SMT fixados, build dos dois base paths, checagem de links/assets/segredos. `analyze.yml`: coleta incremental, budgets, revisão e verificação, export em staging, relatório, promoção explícita. `pages.yml`: somente build do snapshot aprovado e deploy. Para Vercel, integração Git com branch aprovada. Nunca disponibilizar token LLM ou publicar produção a partir de workflow de PR externo. Usar branch protection, revisar lockfiles, dependabot equivalente, SBOM opcional e auditoria de dependências.

## Segurança/limites
Allowlist de fontes, escapes XML/HTML, bloquear XXE e SSRF, tamanho máximo de download, logs sem chaves, secrets de CI de menor privilégio, CSP quando hosting permitir (Pages tem controle limitado de headers), frontend sem HTML arbitrário; dependências com lock. Prova em sandbox isolada, LLM sem ferramentas privilegiadas, timeout em subprocessos, kill de grupo e limites de recursos. Cache e orçamento de coleta/modelo; registrar custo por run, versão e taxa de falha. Não publicar informações pessoais de documentos irrelevantes. Exportação atômica, retenção de snapshots e rollback por commit/redeploy. Alerta operacional por manifesto inválido, fontes indisponíveis ou análise incompleta.

## Aceite
Build limpo reproduzível sem credenciais; site abre raiz e subpath, links e assets sem 404; preview/offline fixture via HTTP estático; simular falha da coleta e confirmar último snapshot intacto. Registrar URLs de deploy somente depois de publicação real, data, hash e testes smoke. Se acesso à conta indisponível, registrar que deploy não foi executado, não inventar URL.
