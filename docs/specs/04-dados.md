# 04 — Dados, integridade e exportação (FR01–FR04, FR08–FR12, FR14)

## Modelo lógico de persistência
SQLite inicial, foreign keys habilitadas, transações, índices e migrações versionadas. Objetos brutos/artefatos em armazenamento endereçado por hash, fora do Git. Campos de timestamp UTC e datas civis separadas; intervalos [início, fim), fim nulo somente quando conhecido como aberto; data desconhecida possui estado próprio.

| Entidade | Campos essenciais |
|---|---|
| sources | id, authority, jurisdiction, base_url, adapter_version |
| captures | id, source_id, url, fetched_at, status, bytes_hash, media_type, storage_ref |
| norms | id, canonical_key unique, type, number, authority, jurisdiction, urn nullable |
| norm_versions | id, norm_id, capture_id, text_hash, publication_date, effect metadata, editorial_kind |
| provisions | id, norm_id, path, parent_id |
| provision_versions | id, provision_id, norm_version_id, text, hash, source_locator, validity |
| relations | id, from_version, to_version, type, origin, evidence_id, temporal_scope |
| concepts | id, ontology_version, kind, label, definition, aliases |
| formal_rules | id, provision_version_id, ir_hash, ir_json, status, provider_run_id |
| analysis_runs | id, scope, tool_versions, input_hash, limits, status, counters |
| findings | id, fingerprint, type, logical_status, semantic_status, legal_status, publication, scenario |
| finding_rules | finding_id, rule_id, role, premise_name |
| evidence | id, finding_id, kind, hash, storage_ref, created_at, metadata |
| reviews | id, subject_kind, subject_id, reviewer_role, decision, notes, evidence_refs, timestamp |
| snapshots | id, created_at, as_of, scope, manifest_hash, status |

Imutabilidade de versões e evidências; revisão cria evento, não reescreve prova histórica. Índices por canonical_key, tempo, path, modalidade/ação, relações de origem/destino e status. Finding fingerprint ordena IDs das regras, contexto/IR versionado e tipo; mudança de premissas cria nova revisão/caso vinculado.

## Contrato de leitura do frontend
Raiz relativa ao `BASE_URL`, `data/manifest.json` -> snapshot imutável e assets com URLs relativas, hashes, tamanho e tipo. `contracts/manifest.schema.json` é inicial. JSON UTF-8, versionamento semântico do contrato; frontend falha claramente em major incompatível. Layout:
```
data/manifest.json
data/snapshots/{id}/overview.json
data/snapshots/{id}/graph/summary.json
data/snapshots/{id}/graph/{partition}.json
data/snapshots/{id}/norms/index-{partition}.json
data/snapshots/{id}/norms/{id}.json
data/snapshots/{id}/findings/index-{partition}.json
data/snapshots/{id}/findings/{id}.json
data/snapshots/{id}/search/{partition}.json
data/snapshots/{id}/proofs/{id}.lean
```
Manifesto inclui inventário, datas, cobertura, estado demo/production, versões de ferramentas e referências de assets. Validar caminhos: sem `..`, sem URL externa em assets, sem dupla codificação, IDs restritos. Publicar primeiro blobs e depois manifesto; em site estático o deploy deve ser atômico. Cache imutável por ID, manifesto revalidável quando possível. Busca por número, ano, tipo, caminho e tokens pt-BR; resultados acessíveis sem LLM. Não enviar SQLite bruto ao navegador. Índices e grafo particionados; o navegador carrega somente vizinhança e página solicitadas. Dados sensíveis, logs internos e credenciais não são publicados.

## Aceite
Exportação de fixture gera manifesto válido, soma correta de status e links resolvíveis; todos os IDs e hashes válidos, assets menores que limites acordados, nenhuma referência quebrada. Falha na geração mantém snapshot anterior. Teste de conteúdo malicioso com HTML/script e traversal; renderizar texto como texto, não HTML remoto. Verificar que modo production rejeita fixture e que mode demo sempre tem marca d'água textual.
