//! Persists captures and parsed provisions (docs/specs/01-corpus.md, FR01/FR02/FR14).
//! IDs derive from content, so repeated ingestion is idempotent and only changed provisions get new versions.

use laravel::db;
use lexbrasil_domain::hash::{opaque_id, sha256_hex};
use lexbrasil_domain::norm::{Bound, Validity};
use lexbrasil_ingest::{NoteKind, ParsedProvision, Part, parse_html};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Source {
    pub id: String,
    pub authority: String,
    pub jurisdiction: String,
    pub base_url: String,
    pub adapter_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NormMeta {
    pub canonical_key: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub number: Option<String>,
    pub title: String,
    pub authority: String,
    pub jurisdiction: String,
    #[serde(default)]
    pub urn: Option<String>,
    pub publication_date: Option<String>,
    pub validity: Validity,
}

/// What came back from the source: bytes, or a failure that must stay visible (C03).
pub enum Fetched {
    Bytes { bytes: Vec<u8>, charset: Option<String> },
    Failed { status: i32, message: String },
}

#[derive(Debug, Default)]
pub struct IngestReport {
    pub status: i32,
    pub norm_versions_created: u64,
    pub provision_versions_created: u64,
    pub provisions: usize,
    pub diagnostics: Vec<String>,
}

pub async fn ensure_source(source: &Source) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO sources (id, authority, jurisdiction, base_url, adapter_version)
         VALUES ({source.id}, {source.authority}, {source.jurisdiction}, {source.base_url}, {source.adapter_version})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

pub async fn ingest(
    source: &Source,
    url: &str,
    fetched: Fetched,
    meta: &NormMeta,
    synthetic: bool,
) -> laravel::Result<IngestReport> {
    let fetched_at = laravel::now().timestamp();

    let (bytes, charset) = match fetched {
        Fetched::Bytes { bytes, charset } => (bytes, charset),
        Fetched::Failed { status, message } => {
            let id = opaque_id("cap", &[&source.id, url, &status.to_string(), &fetched_at.to_string()]);
            db::query!(
                "INSERT INTO captures (id, source_id, url, fetched_at, status, diagnostic)
                 VALUES ({id}, {source.id}, {url}, {fetched_at}, {status}, {message})"
            )
            .insert()
            .await?;

            return Ok(IngestReport {
                status,
                diagnostics: vec![message],
                ..IngestReport::default()
            });
        }
    };

    let bytes_hash = sha256_hex(&bytes);
    let storage_ref = store_raw(&bytes_hash, &bytes).await?;
    let document = parse_html(&bytes, charset.as_deref());
    let mut report = IngestReport {
        status: 200,
        diagnostics: document.diagnostics.iter().map(|d| d.message.clone()).collect(),
        provisions: document.provisions.len(),
        ..IngestReport::default()
    };

    let capture_id = opaque_id("cap", &[&source.id, url, &bytes_hash]);
    let diagnostic = (!report.diagnostics.is_empty()).then(|| report.diagnostics.join("\n"));

    if document.provisions.is_empty() {
        report
            .diagnostics
            .push("nenhum dispositivo extraído; nenhuma versão criada".into());
    }

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO captures (id, source_id, url, fetched_at, status, bytes_hash, media_type, encoding, storage_ref, diagnostic)
             VALUES ({capture_id}, {source.id}, {url}, {fetched_at}, 200, {bytes_hash}, 'text/html', {document.encoding}, {storage_ref}, {diagnostic})
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        for part in [Part::Main, Part::Transitional] {
            let provisions: Vec<&ParsedProvision> = document.provisions.iter().filter(|p| p.part == part).collect();
            if !provisions.is_empty() {
                persist_part(meta, part, &provisions, &capture_id, synthetic, &mut report).await?;
            }
        }

        Ok(())
    })
    .await?;

    Ok(report)
}

async fn persist_part(
    meta: &NormMeta,
    part: Part,
    provisions: &[&ParsedProvision],
    capture_id: &str,
    synthetic: bool,
    report: &mut IngestReport,
) -> laravel::Result<()> {
    let (key, title) = match part {
        Part::Main => (meta.canonical_key.clone(), meta.title.clone()),
        Part::Transitional => (
            format!("{}:transitorias", meta.canonical_key),
            format!("{} — disposições transitórias", meta.title),
        ),
    };
    let items: Vec<Item> = provisions
        .iter()
        .map(|provision| Item {
            path: provision.path.as_str().to_owned(),
            label: provision.label.clone(),
            text: provision.text.clone(),
            notes: serde_json::to_string(&provision.notes).expect("notes serialize"),
            validity: provision_validity(meta.validity, provision),
            locator: serde_json::json!({ "block": provision.block, "part": provision.part }).to_string(),
            current: true,
        })
        .collect();
    let norm = NormRecord {
        key: &key,
        title: &title,
        meta,
        editorial_kind: "source_html",
        summary: None,
        metadata: None,
        synthetic,
    };

    persist_norm(&norm, &items, capture_id, report).await
}

/// One provision version ready to store. Only `current` items make up the norm version's text.
pub struct Item {
    pub path: String,
    pub label: String,
    pub text: String,
    pub notes: String,
    pub validity: Validity,
    pub locator: String,
    pub current: bool,
}

pub struct NormRecord<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub meta: &'a NormMeta,
    pub editorial_kind: &'a str,
    pub summary: Option<&'a str>,
    pub metadata: Option<String>,
    pub synthetic: bool,
}

pub async fn persist_norm(
    norm: &NormRecord<'_>,
    items: &[Item],
    capture_id: &str,
    report: &mut IngestReport,
) -> laravel::Result<()> {
    let meta = norm.meta;
    let norm_id = opaque_id("nm", &[norm.key]);

    // Official norms refresh their metadata on recollection; their text history lives in versions.
    db::query!(
        "INSERT INTO norms (id, canonical_key, type, number, title, authority, jurisdiction, urn, synthetic, summary, metadata)
         VALUES ({norm_id}, {norm.key}, {meta.kind}, {meta.number}, {norm.title}, {meta.authority}, {meta.jurisdiction}, {meta.urn},
                 {norm.synthetic}, {norm.summary}, {norm.metadata})
         ON CONFLICT (id) DO UPDATE SET title = excluded.title, summary = excluded.summary, metadata = excluded.metadata"
    )
    .insert()
    .await?;

    // A source with metadata only is not a text version: an empty one would hide text from another source.
    if items.is_empty() {
        return Ok(());
    }

    let versions: Vec<(String, &Item, String)> = items
        .iter()
        .map(|item| {
            let validity_json = serde_json::to_string(&item.validity).expect("validity serializes");
            let hash = sha256_hex(format!("{}\u{1f}{}\u{1f}{validity_json}", item.text, item.notes));
            (hash, item, validity_json)
        })
        .collect();

    let content: Vec<String> = versions
        .iter()
        .map(|(hash, item, _)| format!("{}={hash}", item.path))
        .collect();
    let text_hash = sha256_hex(content.join("\n"));
    let norm_version_id = opaque_id("nv", &[&norm_id, &text_hash]);
    let effect = serde_json::to_string(&meta.validity).expect("validity serializes");
    let seen_at = laravel::now().timestamp();

    let existed = db::query!("SELECT COUNT(*) FROM norm_versions WHERE id = {norm_version_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
        > 0;

    // last_seen_at decides which version is current, even when a source reverts to an older text...
    db::query!(
        "INSERT INTO norm_versions (id, norm_id, capture_id, text_hash, publication_date, effect, editorial_kind, last_seen_at)
         VALUES ({norm_version_id}, {norm_id}, {capture_id}, {text_hash}, {meta.publication_date}, {effect}, {norm.editorial_kind}, {seen_at})
         ON CONFLICT (id) DO UPDATE SET last_seen_at = excluded.last_seen_at"
    )
    .insert()
    .await?;

    report.norm_versions_created += u64::from(!existed);

    let mut position = 0_i64;
    for (hash, item, validity) in &versions {
        let provision_id = opaque_id("pr", &[&norm_id, &item.path]);
        let parent_id = item
            .path
            .rsplit_once('/')
            .map(|(parent, _)| opaque_id("pr", &[&norm_id, parent]));
        let version_id = opaque_id("pv", &[&provision_id, hash]);

        db::query!(
            "INSERT INTO provisions (id, norm_id, path, parent_id) VALUES ({provision_id}, {norm_id}, {item.path}, {parent_id})
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;

        report.provision_versions_created += db::query!(
            "INSERT INTO provision_versions (id, provision_id, norm_version_id, label, text, hash, source_locator, validity, notes)
             VALUES ({version_id}, {provision_id}, {norm_version_id}, {item.label}, {item.text}, {hash}, {item.locator}, {validity}, {item.notes})
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?
        .rows_affected();

        if item.current {
            db::query!(
                "INSERT INTO norm_version_items (norm_version_id, provision_version_id, position)
                 VALUES ({norm_version_id}, {version_id}, {position}) ON CONFLICT DO NOTHING"
            )
            .insert()
            .await?;
            position += 1;
        }
    }

    Ok(())
}

/// Provisions inherit the document's validity; a revocation note without a date makes the end unknown.
fn provision_validity(document: Validity, provision: &ParsedProvision) -> Validity {
    let revoked = provision
        .notes
        .iter()
        .any(|note| note.kind == NoteKind::Editorial && note.text.contains("Revogad"));

    if revoked {
        Validity {
            end: Bound::Unknown,
            ..document
        }
    } else {
        document
    }
}

pub async fn store_raw(hash: &str, bytes: &[u8]) -> laravel::Result<String> {
    let storage_ref = format!("raw/{}/{hash}", &hash[..2]);
    let path = laravel::config().app.storage_path(format!("app/{storage_ref}"));

    if !tokio::fs::try_exists(&path).await? {
        tokio::fs::create_dir_all(path.parent().expect("raw path has a parent")).await?;
        tokio::fs::write(&path, bytes).await?;
    }

    Ok(storage_ref)
}

#[derive(Deserialize)]
struct Inventory {
    source: Source,
    documents: Vec<InventoryDocument>,
}

#[derive(Deserialize)]
struct InventoryDocument {
    #[serde(flatten)]
    meta: NormMeta,
    file: String,
}

/// Ingests every document of a fixture inventory; a missing file is recorded as a 404 capture, not skipped.
pub async fn collect_fixture(dir: &std::path::Path) -> laravel::Result<Vec<(String, IngestReport)>> {
    let inventory: Inventory = super::read_json(&dir.join("inventory.json"))?;
    ensure_source(&inventory.source).await?;

    let mut reports = Vec::new();
    for document in &inventory.documents {
        let url = format!("{}{}", inventory.source.base_url, document.file);
        let fetched = match tokio::fs::read(dir.join(&document.file)).await {
            Ok(bytes) => Fetched::Bytes { bytes, charset: None },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Fetched::Failed {
                status: 404,
                message: format!("arquivo não encontrado: {}", document.file),
            },
            Err(error) => return Err(error.into()),
        };
        let report = ingest(&inventory.source, &url, fetched, &document.meta, true).await?;
        reports.push((document.meta.canonical_key.clone(), report));
    }

    Ok(reports)
}
