use laravel::db::Transaction;

/// Provision versions of each norm's current version: the one seen most recently at its source.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE VIEW current_items AS
         SELECT i.provision_version_id, i.norm_version_id, i.position, nv.norm_id
         FROM norm_version_items i
         JOIN norm_versions nv ON nv.id = i.norm_version_id
         WHERE nv.id = (
             SELECT latest.id FROM norm_versions latest
             WHERE latest.norm_id = nv.norm_id
             ORDER BY latest.last_seen_at DESC, latest.id DESC
             LIMIT 1
         )"
    )
    .statement()
    .await?;

    Ok(())
}
