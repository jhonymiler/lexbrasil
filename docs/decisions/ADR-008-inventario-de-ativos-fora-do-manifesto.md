# ADR-008 — Inventário de ativos fora do manifesto (contrato v2)

**Estado:** aceita · 11/12/2026 · T13

## Contexto
Até a v1, o `manifest.json` listava todos os arquivos do snapshot, cada um com caminho, SHA-256, tamanho e tipo. O site baixa esse manifesto antes de qualquer outra coisa.

Com o corpus federal completo (35.823 normas, 5.263 com texto), o snapshot de produção de 11/12/2026 tinha 36.624 arquivos. Medições:

| Arquivo | Bruto | gzip -9 |
|---|---|---|
| `manifest.json` (v1) | 8,8 MB | 2,1 MB |
| `overview.json` | 488 KB | 61 KB |
| `norms/index-all.json` | 28,4 MB | 5,1 MB |

A spec 07 limita o payload inicial de dados a 500 KB comprimido. Só o manifesto v1 já passava de quatro vezes esse limite, e a lista cresce com cada norma coletada: estados e municípios vêm depois.

No navegador, o manifesto servia apenas para recusar caminhos não declarados. Os hashes só são verificados no export (`check_assets`) e antes do build (`check-data.mjs`).

## Decisão
1. Contrato `2.0.0`. O manifesto perde `assets` e ganha:
   - `asset_index`: caminho, hash, tamanho e tipo de `snapshots/{id}/assets.json`;
   - `asset_count`.
   O inventário é um array de `$defs/asset` com todos os demais arquivos. O schema fica em `contracts/manifest.schema.json`.
2. Export e build continuam verificando tudo:
   - o hash do inventário contra o manifesto;
   - a contagem;
   - o hash e o tamanho de cada arquivo listado;
   - o schema de cada dossiê e a presença dos índices obrigatórios.
   `assets.json` é nome reservado.
3. O id do snapshot inclui a versão do contrato. Assim, um diretório escrito sob outro contrato não é reaproveitado.
4. No navegador, `assetPath` aceita apenas caminhos no mesmo padrão seguro do export (`is_safe_asset_path`): segmentos restritos, sem `..`, URL ou codificação. Um ativo inexistente responde 404 e aparece como erro com nova tentativa.
5. O site recusa com mensagem clara um manifesto de major diferente de 2, como pede a spec 04 e como o site ainda não fazia.

## Consequências
- O manifesto de produção volta a ter poucos KB, qualquer que seja o tamanho do corpus.
- O navegador não confere hash nenhum, nem antes nem agora. A integridade é garantida no export e no build, e o deploy publica manifesto e ativos juntos (spec 06).
- Ainda falta atender a spec 04: índice de normas e grafo continuam num arquivo só (`norms/index-all.json`, 5,1 MB comprimido). Esse índice não entra no carregamento inicial, mas a busca, o Radar, o Atlas e os Estudos o baixam inteiro. A partição por `index-{partition}` fica para quando esse custo for medido nas telas.
- O tamanho total do snapshot de produção, cerca de 515 MB, ainda precisa ser confrontado com os limites do plano de hospedagem antes do deploy (spec 06).
