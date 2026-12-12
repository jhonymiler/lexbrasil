use laravel::db::Transaction;

/// Ementa and source metadata (keywords, Senado classes, alternate names, repeal links) of official norms.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("norms", |table| {
            table.text("summary").nullable();
            table.json("metadata").nullable();
        })
        .await?;

    Ok(())
}
