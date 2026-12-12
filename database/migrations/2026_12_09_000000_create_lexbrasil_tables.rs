use laravel::db::Transaction;

/// Logical model from docs/specs/04-dados.md. Text IDs are opaque content-derived hashes so exports are reproducible.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sources", |table| {
            table.string("id").primary();
            table.string("authority");
            table.string("jurisdiction");
            table.string("base_url");
            table.string("adapter_version");
        })
        .await?;

    tx.schema()
        .create("captures", |table| {
            table.string("id").primary();
            table.string("source_id");
            table.text("url");
            table.timestamp("fetched_at");
            table.integer("status");
            table.string("bytes_hash").nullable();
            table.string("media_type").nullable();
            table.string("encoding").nullable();
            table.string("storage_ref").nullable();
            table.text("diagnostic").nullable();
            table.foreign(["source_id"]).references("sources", ["id"]);
            table.index(["source_id", "url"]);
        })
        .await?;

    tx.schema()
        .create("norms", |table| {
            table.string("id").primary();
            table.string("canonical_key").unique();
            table.string("type");
            table.string("number").nullable();
            table.text("title");
            table.string("authority");
            table.string("jurisdiction");
            table.string("urn").nullable();
            table.boolean("synthetic");
        })
        .await?;

    tx.schema()
        .create("norm_versions", |table| {
            table.string("id").primary();
            table.string("norm_id");
            table.string("capture_id");
            table.string("text_hash");
            table.string("publication_date").nullable();
            table.json("effect");
            table.string("editorial_kind");
            table.timestamp("last_seen_at");
            table.foreign(["norm_id"]).references("norms", ["id"]);
            table.foreign(["capture_id"]).references("captures", ["id"]);
            table.unique(["norm_id", "text_hash"]);
        })
        .await?;

    tx.schema()
        .create("provisions", |table| {
            table.string("id").primary();
            table.string("norm_id");
            table.string("path");
            table.string("parent_id").nullable();
            table.foreign(["norm_id"]).references("norms", ["id"]);
            table.unique(["norm_id", "path"]);
        })
        .await?;

    tx.schema()
        .create("provision_versions", |table| {
            table.string("id").primary();
            table.string("provision_id");
            table.string("norm_version_id");
            table.string("label");
            table.text("text");
            table.string("hash");
            table.json("source_locator");
            table.json("validity");
            table.json("notes");
            table.foreign(["provision_id"]).references("provisions", ["id"]);
            table.foreign(["norm_version_id"]).references("norm_versions", ["id"]);
            table.unique(["provision_id", "hash"]);
        })
        .await?;

    tx.schema()
        .create("norm_version_items", |table| {
            table.string("norm_version_id");
            table.string("provision_version_id");
            table.integer("position");
            table.primary(["norm_version_id", "provision_version_id"]);
            table.foreign(["norm_version_id"]).references("norm_versions", ["id"]);
            table.foreign(["provision_version_id"]).references("provision_versions", ["id"]);
        })
        .await?;

    tx.schema()
        .create("relations", |table| {
            table.string("id").primary();
            table.string("from_version");
            table.string("to_version");
            table.string("type");
            table.string("origin");
            table.string("evidence_id").nullable();
            table.json("temporal_scope");
            table.index(["from_version"]);
            table.index(["to_version"]);
        })
        .await?;

    tx.schema()
        .create("concepts", |table| {
            table.string("id").primary();
            table.string("ontology_version");
            table.string("kind");
            table.string("label");
            table.text("definition");
            table.json("aliases");
        })
        .await?;

    tx.schema()
        .create("formal_rules", |table| {
            table.string("id").primary();
            table.string("rule_id");
            table.string("provision_version_id");
            table.string("ir_hash");
            table.json("ir_json");
            table.string("status");
            table.string("provider_run_id").nullable();
            table.foreign(["provision_version_id"]).references("provision_versions", ["id"]);
            table.unique(["provision_version_id", "ir_hash"]);
            table.index(["rule_id"]);
        })
        .await?;

    tx.schema()
        .create("analysis_runs", |table| {
            table.string("id").primary();
            table.string("scope");
            table.json("tool_versions");
            table.string("input_hash");
            table.json("limits");
            table.string("status");
            table.json("counters");
            table.timestamp("started_at");
            table.timestamp("finished_at").nullable();
        })
        .await?;

    tx.schema()
        .create("findings", |table| {
            table.string("id").primary();
            table.string("fingerprint").unique();
            table.string("type");
            table.string("logical_status");
            table.string("semantic_status");
            table.string("legal_status");
            table.string("publication");
            table.json("scenario");
            table.string("analysis_run_id").nullable();
            table.index(["logical_status"]);
        })
        .await?;

    tx.schema()
        .create("finding_rules", |table| {
            table.string("finding_id");
            table.string("rule_id");
            table.string("role");
            table.string("premise_name");
            table.primary(["finding_id", "rule_id"]);
            table.foreign(["finding_id"]).references("findings", ["id"]);
            table.foreign(["rule_id"]).references("formal_rules", ["id"]);
        })
        .await?;

    tx.schema()
        .create("evidence", |table| {
            table.string("id").primary();
            table.string("finding_id");
            table.string("kind");
            table.string("hash");
            table.string("storage_ref");
            table.timestamp("created_at");
            table.json("metadata");
            table.foreign(["finding_id"]).references("findings", ["id"]);
            table.index(["finding_id", "kind"]);
        })
        .await?;

    tx.schema()
        .create("reviews", |table| {
            table.id();
            table.string("subject_kind");
            table.string("subject_id");
            table.string("reviewer_role");
            table.string("decision");
            table.text("notes");
            table.json("evidence_refs");
            table.timestamp("created_at");
            table.index(["subject_kind", "subject_id"]);
        })
        .await?;

    tx.schema()
        .create("snapshots", |table| {
            table.string("id").primary();
            table.timestamp("created_at");
            table.string("as_of");
            table.text("scope");
            table.string("mode");
            table.string("manifest_hash");
            table.string("status");
        })
        .await
}
