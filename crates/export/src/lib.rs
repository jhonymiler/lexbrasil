//! Static snapshot publication (docs/specs/04-dados.md): immutable content-addressed snapshot directories,
//! blobs written and re-verified before the manifest is atomically swapped. A failure keeps the previous manifest.

pub mod search;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use lexbrasil_domain::hash::sha256_hex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCHEMA_VERSION: &str = "2.0.0";
/// The snapshot's inventory, `snapshots/{id}/assets.json`: every other asset with its hash. Kept out of the
/// manifest, which the site loads first, so the first load does not grow with the corpus (spec 07).
pub const ASSET_INDEX: &str = "assets.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Demo,
    Production,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Collection,
    Formalization,
    Analysis,
    Review,
}

/// `total: None` means the denominator is unknown; the UI must not show a percentage (Q18).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub stage: Stage,
    pub completed: u64,
    pub total: Option<u64>,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRef {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub media_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: String,
    pub snapshot_id: String,
    pub mode: Mode,
    pub as_of: String,
    pub generated_at: String,
    pub scope: String,
    pub coverage: Vec<Coverage>,
    pub tool_versions: BTreeMap<String, String>,
    pub asset_index: AssetRef,
    pub asset_count: u64,
}

/// A file of the snapshot, addressed relative to `snapshots/{id}/`, such as `findings/fd_x.json`.
pub struct Asset {
    pub path: String,
    pub content: Vec<u8>,
    pub media_type: &'static str,
}

impl Asset {
    pub fn json(path: impl Into<String>, value: &impl Serialize) -> Self {
        Self {
            path: path.into(),
            content: serde_json::to_vec(value).expect("snapshot JSON serializes"),
            media_type: "application/json",
        }
    }
}

pub struct SnapshotMeta {
    pub mode: Mode,
    pub as_of: String,
    pub generated_at: String,
    pub scope: String,
    pub coverage: Vec<Coverage>,
    pub tool_versions: BTreeMap<String, String>,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("invalid snapshot: {0}")]
    Invalid(String),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

pub fn is_safe_id(id: &str) -> bool {
    (1..=100).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `dir/…/name.ext` with safe segments only: no traversal, URLs, percent-encoding or absolute paths.
pub fn is_safe_asset_path(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    let (name, dirs) = segments.split_last().expect("split yields at least one segment");

    dirs.iter().all(|dir| is_safe_id(dir))
        && name.rsplit_once('.').is_some_and(|(stem, ext)| {
            is_safe_id(stem) && !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// Writes the snapshot under `output/snapshots/{id}` and then swaps `output/manifest.json`.
pub fn publish(output: &Path, meta: SnapshotMeta, assets: Vec<Asset>) -> Result<Manifest, ExportError> {
    validate(&meta, &assets)?;

    let snapshot_id = snapshot_id(meta.mode, &assets);
    let snapshot_dir = output.join("snapshots").join(&snapshot_id);
    let asset_ref = |path: &str, content: &[u8], media_type: &str| AssetRef {
        path: format!("snapshots/{snapshot_id}/{path}"),
        sha256: sha256_hex(content),
        bytes: content.len() as u64,
        media_type: media_type.to_owned(),
    };
    let refs: Vec<AssetRef> = assets
        .iter()
        .map(|asset| asset_ref(&asset.path, &asset.content, asset.media_type))
        .collect();
    let index = serde_json::to_vec(&refs).expect("asset index serializes");

    if !snapshot_dir.exists() {
        let staging = output.join("snapshots").join(format!(".staging-{snapshot_id}"));
        let _ = fs::remove_dir_all(&staging);

        for (path, content) in assets
            .iter()
            .map(|asset| (asset.path.as_str(), asset.content.as_slice()))
            .chain([(ASSET_INDEX, index.as_slice())])
        {
            let path = staging.join(path);
            fs::create_dir_all(path.parent().expect("asset path has a parent"))?;
            fs::write(path, content)?;
        }

        fs::rename(&staging, &snapshot_dir)?;
    }

    let asset_index = asset_ref(ASSET_INDEX, &index, "application/json");
    let manifest = Manifest {
        schema_version: SCHEMA_VERSION.to_owned(),
        snapshot_id,
        mode: meta.mode,
        as_of: meta.as_of,
        generated_at: meta.generated_at,
        scope: meta.scope,
        coverage: meta.coverage,
        tool_versions: meta.tool_versions,
        asset_index,
        asset_count: refs.len() as u64,
    };

    check_assets(output, &manifest).map_err(|problems| ExportError::Invalid(problems.join("; ")))?;

    let staging_manifest = output.join(".manifest.json.tmp");
    fs::write(
        &staging_manifest,
        serde_json::to_vec_pretty(&manifest).expect("manifest serializes"),
    )?;
    fs::rename(staging_manifest, output.join("manifest.json"))?;

    Ok(manifest)
}

/// Removes snapshot directories the manifest no longer references (Git history keeps them for rollback).
pub fn prune(output: &Path, manifest: &Manifest) -> Result<Vec<String>, ExportError> {
    let mut removed = Vec::new();

    for entry in fs::read_dir(output.join("snapshots"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name != manifest.snapshot_id {
            fs::remove_dir_all(output.join("snapshots").join(&name))?;
            removed.push(name);
        }
    }

    Ok(removed)
}

/// Re-reads the inventory and every asset it lists: present, same size, same hash (Q17).
pub fn check_assets(output: &Path, manifest: &Manifest) -> Result<(), Vec<String>> {
    let read = |asset: &AssetRef| match fs::read(output.join(&asset.path)) {
        Err(error) => Err(format!("{}: ausente ({error})", asset.path)),
        Ok(bytes) if bytes.len() as u64 != asset.bytes => Err(format!("{}: tamanho divergente", asset.path)),
        Ok(bytes) if sha256_hex(&bytes) != asset.sha256 => Err(format!("{}: hash divergente", asset.path)),
        Ok(bytes) => Ok(bytes),
    };
    let index = read(&manifest.asset_index).map_err(|problem| vec![problem])?;
    let assets = asset_list(&index).map_err(|error| vec![format!("{}: {error}", manifest.asset_index.path)])?;

    let mut problems: Vec<String> = assets.iter().filter_map(|asset| read(asset).err()).collect();
    if assets.len() as u64 != manifest.asset_count {
        problems.push(format!(
            "inventário com {} arquivos, manifesto diz {}",
            assets.len(),
            manifest.asset_count
        ));
    }

    if problems.is_empty() { Ok(()) } else { Err(problems) }
}

/// The assets an inventory (`assets.json`) lists.
pub fn asset_list(index: &[u8]) -> Result<Vec<AssetRef>, serde_json::Error> {
    serde_json::from_slice(index)
}

fn validate(meta: &SnapshotMeta, assets: &[Asset]) -> Result<(), ExportError> {
    let invalid = |message: String| Err(ExportError::Invalid(message));

    if assets.is_empty() {
        return invalid("snapshot sem arquivos".into());
    }

    let mut seen = BTreeSet::new();
    for asset in assets {
        if !is_safe_asset_path(&asset.path) {
            return invalid(format!("caminho de arquivo inseguro `{}`", asset.path));
        }
        if asset.path == ASSET_INDEX {
            return invalid(format!("`{ASSET_INDEX}` é reservado ao inventário"));
        }
        if !seen.insert(&asset.path) {
            return invalid(format!("arquivo duplicado `{}`", asset.path));
        }
    }

    for coverage in &meta.coverage {
        if coverage.total.is_some_and(|total| coverage.completed > total) {
            return invalid(format!("cobertura {:?}: completed > total", coverage.stage));
        }
    }

    Ok(())
}

fn snapshot_id(mode: Mode, assets: &[Asset]) -> String {
    let mut parts: Vec<String> = assets
        .iter()
        .map(|asset| format!("{}:{}", asset.path, sha256_hex(&asset.content)))
        .collect();
    parts.sort();
    // The layout belongs to the content: a directory written under another contract version is not reused.
    parts.push(format!("schema:{SCHEMA_VERSION}"));

    let prefix = if mode == Mode::Demo { "demo" } else { "prod" };
    format!("{prefix}-{}", &sha256_hex(parts.join("\n"))[..16])
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn meta(mode: Mode) -> SnapshotMeta {
        SnapshotMeta {
            mode,
            as_of: "2026-12-09".into(),
            generated_at: "2026-12-09T00:00:00Z".into(),
            scope: "teste".into(),
            coverage: vec![Coverage {
                stage: Stage::Collection,
                completed: 1,
                total: None,
                unit: "documentos".into(),
            }],
            tool_versions: BTreeMap::new(),
        }
    }

    fn listed(output: &Path, manifest: &Manifest) -> Vec<AssetRef> {
        asset_list(&fs::read(output.join(&manifest.asset_index.path)).unwrap()).unwrap()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lexbrasil-export-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn publishes_and_verifies_an_immutable_snapshot() {
        let output = temp_dir("publish");
        let manifest = publish(
            &output,
            meta(Mode::Demo),
            vec![Asset::json("overview.json", &serde_json::json!({"a": 1}))],
        )
        .unwrap();

        assert!(manifest.snapshot_id.starts_with("demo-"));
        assert_eq!(
            listed(&output, &manifest)[0].path,
            format!("snapshots/{}/overview.json", manifest.snapshot_id)
        );
        assert_eq!(manifest.asset_count, 1);
        assert!(check_assets(&output, &manifest).is_ok());

        let again = publish(
            &output,
            meta(Mode::Demo),
            vec![Asset::json("overview.json", &serde_json::json!({"a": 1}))],
        )
        .unwrap();
        assert_eq!(again.snapshot_id, manifest.snapshot_id, "same content, same snapshot");
    }

    #[test]
    fn divergent_hash_or_missing_asset_is_reported() {
        let output = temp_dir("tamper");
        let manifest = publish(
            &output,
            meta(Mode::Demo),
            vec![Asset::json("a.json", &1), Asset::json("b.json", &2)],
        )
        .unwrap();

        let assets = listed(&output, &manifest);
        fs::write(output.join(&assets[0].path), b"9").unwrap();
        fs::remove_file(output.join(&assets[1].path)).unwrap();

        let problems = check_assets(&output, &manifest).unwrap_err();
        assert!(problems[0].contains("hash divergente"), "{problems:?}");
        assert!(problems[1].contains("ausente"), "{problems:?}");

        // A tampered inventory is caught before the assets it lists.
        fs::write(output.join(&manifest.asset_index.path), b"[]").unwrap();
        let problems = check_assets(&output, &manifest).unwrap_err();
        assert!(problems[0].contains("assets.json: tamanho divergente"), "{problems:?}");
        assert!(publish(&output, meta(Mode::Demo), vec![Asset::json("assets.json", &1)]).is_err());
    }

    #[test]
    fn failed_export_keeps_the_previous_manifest() {
        let output = temp_dir("keep");
        let first = publish(&output, meta(Mode::Demo), vec![Asset::json("a.json", &1)]).unwrap();

        let traversal = publish(&output, meta(Mode::Demo), vec![Asset::json("../escape.json", &1)]);
        assert!(traversal.is_err());

        let mut bad = meta(Mode::Demo);
        bad.coverage[0].total = Some(0);
        assert!(publish(&output, bad, vec![Asset::json("a.json", &2)]).is_err());

        let current: Manifest = serde_json::from_slice(&fs::read(output.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(current, first);
    }

    #[test]
    fn asset_paths_are_restricted() {
        assert!(is_safe_asset_path("findings/fd_1.json"));
        assert!(is_safe_asset_path("proofs/fd_1.lean"));
        for path in [
            "../x.json",
            "/abs.json",
            "a/../b.json",
            "https://x/y.json",
            "a%2e%2e/b.json",
            "noext",
            "a//b.json",
            "a b.json",
        ] {
            assert!(!is_safe_asset_path(path), "{path}");
        }
    }
}
