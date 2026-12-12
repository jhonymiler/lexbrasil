# ADR-002 — Nome do projeto: LexBrasil

**Estado:** aceita · 09/12/2026 · decisão do responsável pelo projeto

## Contexto
As specs usavam "LexGraph", e a spec 05 já dizia que essa marca era provisória.

## Decisão
O projeto chama-se **LexBrasil**. Os pacotes Cargo passam a `lexbrasil`, `lexbrasil-domain`, `lexbrasil-ingest`, `lexbrasil-analysis` e `lexbrasil-export`. Os comandos ficam `lexbrasil:*`, o banco local fica em `storage/app/lexbrasil.sqlite`, e o subcaminho de teste do site estático (Q15) passa a ser `/lexbrasil/`.

## Consequências
Só o nome muda. Requisitos, princípios e contratos continuam os mesmos.
