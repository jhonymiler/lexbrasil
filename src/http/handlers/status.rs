use laravel::db;
use laravel::prelude::*;
use serde_json::{Value, json};

/// Counts of the local research database; never part of the public static site.
pub async fn show() -> laravel::Result<Json<Value>> {
    let snapshots = db::query!("SELECT COUNT(*) FROM snapshots")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    Ok(Json(
        json!({ "laravel": laravel::VERSION, "database": "ok", "snapshots": snapshots }),
    ))
}
