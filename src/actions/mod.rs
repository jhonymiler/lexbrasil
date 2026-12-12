pub mod analyze;
pub mod candidates;
pub mod collect;
pub mod export;
pub mod formalize;
pub mod ingest;
pub mod investigate;
pub mod verify;

use std::path::Path;

use serde::de::DeserializeOwned;

pub fn read_json<T: DeserializeOwned>(path: &Path) -> laravel::Result<T> {
    let text =
        std::fs::read_to_string(path).map_err(|error| laravel::Error::msg(format!("{}: {error}", path.display())))?;

    serde_json::from_str(&text).map_err(|error| laravel::Error::msg(format!("{}: {error}", path.display())))
}

/// Content-addressed artifact under `storage/app/{dir}`; returns `(storage_ref, sha256)`.
pub async fn store_artifact(dir: &str, extension: &str, content: &str) -> laravel::Result<(String, String)> {
    let hash = lexbrasil_domain::hash::sha256_hex(content);
    let storage_ref = format!("{dir}/{hash}.{extension}");
    let path = laravel::config().app.storage_path(format!("app/{storage_ref}"));

    tokio::fs::create_dir_all(path.parent().expect("artifact path has a parent")).await?;
    tokio::fs::write(&path, content).await?;

    Ok((storage_ref, hash))
}
