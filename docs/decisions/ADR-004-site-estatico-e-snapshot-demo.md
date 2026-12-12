# ADR-004 — Site estático mínimo e separação do snapshot demo

**Estado:** aceita · 09/12/2026 · T04

## Contexto
A spec 06 pede que o modo demo publique "em destino separado" e que um snapshot demo promovido a produção faça o build falhar (Q14). A spec 05 pede rotas em hash, sem depender de fallback do servidor, funcionando em `/` e em `/lexbrasil/` (Q15).

## Decisão
1. `lexbrasil:export --mode demo` grava por padrão em `frontend/demo/data`, e `--mode production` grava em `frontend/public/data`. O Vite usa `publicDir: demo` só em `--mode demo`.
2. `npm run build` valida `public/data` exigindo `mode: production`, e `npm run build:demo` valida `demo/data` exigindo `mode: demo`. O validador (`frontend/scripts/check-data.mjs`) aplica os schemas de `contracts/` e confere hashes, tamanhos, caminhos, duplicatas e cobertura (Q17). Sem snapshot de produção aprovado, o build de produção falha.
3. Roteamento por hash próprio (`src/router.ts`, cerca de 30 linhas) em vez de `react-router`: a versão atual exige Node ≥ 22.22 e o projeto fixa 22.16.0. Basta para as rotas mínimas.
4. A interface só lê ativos declarados no manifesto. Um ativo fora do manifesto é tratado como erro, não como dado.
5. T04 entrega overview, normas, norma, achados, dossiê e metodologia. Grafo (Sigma.js), mapas de calor (ECharts), timeline, catálogo de provas e simulador ficam para T09–T12.

## Consequências
- O snapshot demo é versionado em Git (`frontend/demo/data`) para que Vercel e Pages construam sem Rust, Z3 ou Lean.
- O snapshot demo não é reprodutível byte a byte, porque datas de captura entram nos ativos. O CI valida o contrato do snapshot regenerado, não a igualdade de bytes.
- Para publicar o demo na Vercel, use um projeto separado com o comando de build `npm run build:demo`. O `vercel.json` versionado aponta para o build de produção.
