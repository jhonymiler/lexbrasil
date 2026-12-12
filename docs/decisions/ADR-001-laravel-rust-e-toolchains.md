# ADR-001 — Laravel Rust oficial, versões fixadas e publicação estática

**Estado:** aceita · 09/12/2026 · Tarefa T00 · Requisitos: C06, C07, FR12

## Contexto
O PLAN exige o scaffold oficial `laravel/rust` com o framework `laravel/rust-framework`, verificados em T00, sem API inventada. O framework está em beta (versões 0.x podem quebrar a API pública a cada minor).

## Verificação feita
- `github.com/laravel/rust` (branch `0.x`, commit `fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2`, 08/12/2026) e `github.com/laravel/rust-framework` (commit `2983be09528a5b19d29c7a71087d692d495c468b`) existem e são públicos.
- crates.io: `laravel-rust` 0.3.0 publicado em 08/12/2026, `rust-version = 1.99`, edition 2024.
- A documentação da versão vem dentro do crate (`docs/*.md`); localize com `node .claude/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`. APIs usadas e onde foram lidas: `console.md` (`#[command]`, código de saída, `app.command` em testes), `database.md` (`db::query!`, `db::transaction`, SQLite), `migrations.md`/`schema.md` (schema builder), `processes.md` (`Process`, timeout, `without_inheriting_env`, kill do grupo), `container.md` (`#[singleton]`, `Inject`), `configuration.md` (`Section`, `base_path`), `testing.md` (`#[laravel::test]`, `refresh_database`).
- O Laravel Boost (`laravel/boost`) é um pacote Composer que exige PHP 8.2 e `illuminate/*` 12/13. Não existe variante para Rust (`laravel/rust-boost` não existe). O equivalente para Rust são as skills do scaffold, agora em `.claude/skills/`.

## Decisão
1. Copiar o scaffold oficial (commit acima) para a raiz em vez de usar `laravel new --rust`, que baixa o mesmo scaffold mas instala uma CLI e altera o PATH do shell. Os comandos ficam como `cargo run -- <comando>`, forma documentada no AGENTS.md do scaffold.
2. Fixar `laravel-rust = "=0.3.0"` com `default-features = false` e features `minijinja` + `database-sqlite`. Remover Inertia, auth, broadcasting, o model `User` e o exemplo de evento/listener. O MVP não tem contas, e o PLAN diz que Inertia não pode ser requisito do site estático.
3. O Laravel Rust é o host: comandos de console `lexbrasil:*` (pipeline em lote), persistência SQLite por migrations, serviço `Sandbox` no container para executar Z3/Lean, e HTTP local opcional (`/api/status`, `/up`). O domínio fica em crates Rust puros (`crates/domain|ingest|analysis|export`), sem HTTP, LLM nem banco.
4. A publicação é a SPA React/Vite em `frontend/`, que lê JSON estático. Os mesmos arquivos podem ser servidos localmente pelo Laravel Rust via `public/` (`ServeDir` do framework).
5. Toolchains fixadas:
   - Rust 1.100.1 (`rust-toolchain.toml`).
   - Lean `leanprover/lean4:v4.36.0` (`proofs/lean-toolchain`, via elan).
   - Z3 4.16.0: binário extraído do wheel oficial `manylinux_2_27`, sha256 do wheel `afae2551f795670f0522cfce82132d129c408a2694adff71eb01ba0f2ece44f9`. O zip oficial pede glibc 2.39 e a máquina de referência tem 2.35.
   - Node 22.16.0 (`.nvmrc`).
6. Sandbox (C07): `unshare -rn` (sem rede, sem root), `prlimit --data`, ambiente limpo (`without_inheriting_env` com só `PATH` e `HOME`), timeout do framework com kill do grupo de processos, e `lean -j1 --memory`. O `RLIMIT_AS` foi descartado: o Lean reserva espaço de endereçamento para threads e falha com `failed to create thread`.

## Consequências
- Atualizar o framework exige seguir o `upgrade.md` do crate (skill `upgrading-laravel-rust`), porque 0.x muda a API.
- Limitação conhecida do sandbox: o sistema de arquivos não fica somente leitura. Isso exigiria namespace de montagem e bind mounts, e está registrado como pendência de T07.
- Se `unshare` não existir (por exemplo, macOS), a verificação falha. Isso é intencional: falha de sandbox é falha de verificação (spec 03).

## Como reverter
Reativar as features padrão (`inertia`) e restaurar os arquivos do scaffold a partir do commit citado. A SPA estática não depende disso.
