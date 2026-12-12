# Plano de arquitetura e decisões técnicas

## ADR-001 — Laravel Rust oficial + publicação estática
Adotar scaffold oficial `https://github.com/laravel/rust` e framework `https://github.com/laravel/rust-framework`. A versão disponível está em beta na data desta spec. T00 deve verificar versão e comandos, compilar e testar um handler, persistência SQLite, integração de serviços e execução em lote. Não impor API fictícia do framework. Se algum recurso não existir, implementar adapter Rust e manter Laravel Rust como host/orquestrador, documentando a decisão.

Laravel Rust é a composição da aplicação: integra serviços de ingestão, normalização, formalização, execução de análise, persistência, tarefas e exposição local do snapshot. O domínio é Rust puro. O pipeline opera em processo local/CI; o frontend é um artefato de distribuição independente. Inertia é opcional no modo servidor (por exemplo, admin privado); não pode ser requisito do site estático, que não possui protocolo de resposta Inertia no servidor.

## Stack
Rust + Laravel Rust, SQLite com migrações e transações (adapter do framework se validado, caso contrário driver compatível), Serde/JSON, cliente HTTP com timeout, parser HTML/XML robusto, React/TypeScript/Vite com o CSS e os SVGs do template do usuário para layout, grafo e gráficos (ADR-006), bloco somente leitura para Lean. Preferir grafo de relações em SQLite antes de Neo4j; busca estática via índice segmentado (escolher biblioteca e testar pt-BR). Z3 CLI via SMT-LIB 2; Lean 4/Lake via toolchain fixa. Integração IA por interface de provider (API externa/local ou fixture); nenhuma dependência exclusiva de modelo.

## Fluxo
```mermaid
flowchart TD
    A[Fontes oficiais] --> B[Laravel Rust: coleta e normalização]
    B --> C[(SQLite + objetos brutos por hash)]
    C --> D[Candidatos tipados sem LLM]
    D --> E[Agentes investigador e contestador]
    E --> F[Formalização IR das hipóteses mantidas + revisão]
    F --> G[Z3 e compilação determinística IR para Lean]
    G --> H[Verificação isolada, evidência e revisão humana]
    H --> I[Exportador de snapshot]
    C --> I
    I --> J[React/Vite site estático]
    J --> K[GitHub Pages ou Vercel]
```

## Organização proposta (adaptar ao scaffold verificado)
```
/                  # Laravel Rust scaffold, Cargo.toml e lock
/src/              # bootstrap, adapters Laravel Rust
/crates/domain/    # tipos de norma, IR, identidade, classificação
/crates/ingest/    # fontes e parser, sem UI
/crates/analysis/  # índice, SMT, compilador e verificador Lean
/crates/export/    # manifesto, dados e busca
/frontend/         # SPA independente, Vite + TypeScript
/proofs/           # lakefile, lean-toolchain, biblioteca de semântica confiável
/contracts/        # schemas versionados e exemplos
/fixtures/         # dados sintéticos e testes dourados
/scripts/          # wrappers de comandos validados
/.github/workflows/
/docs/decisions/
/data/             # ignorado: SQLite, raw, logs, staging
```

## Interfaces estáveis de operação (wrappers a implementar)
`./scripts/bootstrap`, `./scripts/collect --scope constitution --as-of YYYY-MM-DD`, `./scripts/formalize --budget-usd N`, `./scripts/analyze --scope ...` (`./scripts/analyze-federal` gera candidatos no banco federal), `./scripts/investigate`, `./scripts/verify`, `./scripts/export --mode production --output frontend/public/data`, `./scripts/test`, `./scripts/build-site`. Nomes são contratos deste projeto, não comandos nativos do framework. Todos retornam código não zero em falha crítica; resultados parciais registrados de forma estruturada, sem sobrescrever snapshot aprovado. `--mode demo` usa apenas fixtures e publica em destino separado.

## Estratégia de escala
Usar ingestão incremental e jobs idempotentes, índices por ação/sujeito/contexto/vigência, fecho de dependências, SCC para ciclos, particionamento temático; usar similaridade semântica como auxílio, não filtro exclusivo. A análise exaustiva só é declarada para conjunto fechado e fragmento finito explicitamente enumerado, com escopo registrado. Relatar candidatos não explorados e limites de profundidade. Inicialmente concorrência pequena e processo único; não adicionar Redis, Kubernetes ou bancos de grafos sem medição. Adicionar Postgres/worker distribuído após benchmark justificar.

## ADRs pendentes obrigatórias
T00: versão exata e API real do Laravel Rust; T03: ontologia e semântica formal inicial; T05: publicação/revisão; T07: limite de fragmentação e orçamento. Registrar contexto, opções, decisão, consequências e como reverter.
