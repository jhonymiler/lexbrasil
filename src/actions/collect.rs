//! Federal collection (docs/specs/01-corpus.md, FR01/FR02/FR14): Senado inventory → normas.leg.br JSON-LD.
//! Only norms in force are kept: one the source marks `NotInForce` stays as a capture with a diagnostic.
//! One request at a time and a pause per host; every attempt, failed or not, is recorded as a capture (C03).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use laravel::db;
use laravel::http::client::{Backoff, Client, Error};
use laravel::prelude::*;
use lexbrasil_domain::hash::{opaque_id, sha256_hex};
use lexbrasil_domain::norm::{Bound, Validity};
use lexbrasil_ingest::{
    CompiledText, ListedNorm, NormasDocument, ParsedDocument, compiled_text, compiled_url, detail_urn, is_unknown_urn,
    parse_compiled, parse_list, parse_normas, urn_for,
};
use serde_json::json;

use super::ingest::{IngestReport, Item, NormMeta, NormRecord, Source, ensure_source, persist_norm, store_raw};

pub const CONSTITUTION: &str = "urn:lex:br:federal:constituicao:1988-10-05;1988";
pub const ADCT: &str = "urn:lex:br:federal:ato.disposicoes.constitucionais.transitorias:1988-10-05;1988";
const USER_AGENT: &str = "LexBrasil/0.1 (pesquisa; coleta sequencial de dados abertos legislativos)";
const PAUSE: Duration = Duration::from_millis(1200);
/// Diagnostic of a guessed-URN capture the source did not know; `collected` ignores it so a later run retries.
const UNKNOWN_URN: &str = "URN não encontrada no normas.leg.br";

pub struct FederalOptions {
    /// `CON`, `ADCT`, or a Senado list type (`EMC`, `LCP`, `LEI`, `DEL`, `MPV`, `DEC`).
    pub types: Vec<String>,
    pub from: i32,
    pub to: i32,
    pub limit: Option<usize>,
    pub refresh: bool,
}

#[derive(Debug, Default)]
pub struct CollectSummary {
    pub listed: usize,
    pub stored: usize,
    pub already_collected: usize,
    pub not_in_force: usize,
    pub without_text: usize,
    pub failed: usize,
}

fn senado() -> Source {
    Source {
        id: "senado_dadosabertos".into(),
        authority: "Senado Federal — Dados Abertos".into(),
        jurisdiction: "federal".into(),
        base_url: "https://legis.senado.leg.br/dadosabertos/".into(),
        adapter_version: "senado-lista-1".into(),
    }
}

fn normas() -> Source {
    Source {
        id: "normas_leg_br".into(),
        authority: "Congresso Nacional — normas.leg.br (CC BY 4.0)".into(),
        jurisdiction: "federal".into(),
        base_url: "https://normas.leg.br/api/public/normas".into(),
        adapter_version: "lexml-jsonld-1".into(),
    }
}

fn compilation() -> Source {
    Source {
        id: "senado_compilacao".into(),
        authority: "Senado Federal / Câmara dos Deputados — compilação monovigente (não substitui o DOU)".into(),
        jurisdiction: "federal".into(),
        base_url: "https://legis.senado.leg.br/norma/".into(),
        adapter_version: "compilacao-html-1".into(),
    }
}

const COMPILED_KIND: &str = "source_compilacao_monovigente";

fn normas_url(urn: &str) -> String {
    format!("https://normas.leg.br/api/public/normas?urn={urn}&tipo_documento=maior-detalhe")
}

pub async fn collect_federal(
    options: &FederalOptions,
    mut progress: impl FnMut(String),
) -> laravel::Result<CollectSummary> {
    let synthetic = db::query!("SELECT COUNT(*) FROM norms WHERE synthetic")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if synthetic > 0 {
        return Err(laravel::Error::msg(
            "este banco tem fixtures sintéticos; colete dados oficiais em outro banco (scripts/collect-federal)",
        ));
    }

    let (senado, normas) = (senado(), normas());
    ensure_source(&senado).await?;
    ensure_source(&normas).await?;

    let mut fetcher = Fetcher::new();
    let mut summary = CollectSummary::default();

    for kind in &options.types {
        let listed: Vec<(Option<ListedNorm>, Option<String>)> = match kind.as_str() {
            "CON" => vec![(None, Some(CONSTITUTION.to_owned()))],
            "ADCT" => vec![(None, Some(ADCT.to_owned()))],
            sigla => {
                let mut all = Vec::new();
                for year in options.from..=options.to {
                    let url =
                        format!("https://legis.senado.leg.br/dadosabertos/legislacao/lista?tipo={sigla}&ano={year}");
                    let response = fetcher.get(&url).await;
                    let norms = match &response {
                        Ok(response) if response.status == 200 => parse_list(&response.bytes),
                        _ => Vec::new(),
                    };
                    record(&senado, &url, &response, "application/xml", None).await?;
                    progress(format!("{sigla} {year}: {} normas no inventário", norms.len()));
                    all.extend(norms.into_iter().map(|norm| {
                        let urn = urn_for(&norm);
                        (Some(norm), urn)
                    }));
                }
                all
            }
        };

        for (norm, urn) in listed {
            if options
                .limit
                .is_some_and(|limit| summary.stored + summary.not_in_force + summary.failed >= limit)
            {
                return Ok(summary);
            }
            summary.listed += 1;
            let line = collect_norm(
                &mut fetcher,
                &senado,
                &normas,
                norm.as_ref(),
                urn,
                options.refresh,
                &mut summary,
            )
            .await?;
            if let Some(line) = line {
                progress(line);
            }
        }
    }

    Ok(summary)
}

/// Parses again every stored normas.leg.br capture (no network): parser fixes reach the corpus without recollection.
pub async fn reparse_federal(mut progress: impl FnMut(String)) -> laravel::Result<CollectSummary> {
    #[derive(db::FromRow)]
    struct Stored {
        id: String,
        url: String,
        storage_ref: String,
    }

    let normas = normas();
    let stored = db::query!(
        "SELECT id, url, storage_ref FROM captures
         WHERE source_id = {normas.id} AND status = 200 AND storage_ref IS NOT NULL ORDER BY url"
    )
    .select_as::<Stored>()
    .await?;
    let mut summary = CollectSummary::default();

    for capture in stored {
        summary.listed += 1;
        let bytes = tokio::fs::read(
            laravel::config()
                .app
                .storage_path(format!("app/{}", capture.storage_ref)),
        )
        .await?;
        let document = match parse_normas(&bytes) {
            Ok(document) => document,
            Err(error) => {
                summary.failed += 1;
                progress(format!("{}: {error}", capture.url));
                continue;
            }
        };
        if document.legal_force.as_deref() == Some("NotInForce") {
            summary.not_in_force += 1;
            continue;
        }
        let mut diagnostics = document.diagnostics.clone();
        if document.provisions.is_empty() {
            diagnostics.push("fonte sem texto estruturado; apenas metadados".into());
            summary.without_text += 1;
        }
        let diagnostic = (!diagnostics.is_empty()).then(|| diagnostics.join("\n"));
        db::query!("UPDATE captures SET diagnostic = {diagnostic} WHERE id = {capture.id}")
            .update()
            .await?;

        let senado: Option<ListedNorm> = db::query!("SELECT metadata FROM norms WHERE urn = {document.urn}")
            .scalar::<String>()
            .await?
            .and_then(|metadata| serde_json::from_str::<serde_json::Value>(&metadata).ok())
            .and_then(|metadata| serde_json::from_value(metadata["senado"].clone()).ok());
        let mut report = IngestReport::default();
        db::transaction(async |_| store_norm(&document, senado.as_ref(), &capture.id, &mut report).await).await?;
        summary.stored += 1;
        if report.provision_versions_created > 0 {
            progress(format!(
                "{}: {} versões novas",
                document.title, report.provision_versions_created
            ));
        }
    }

    Ok(summary)
}

#[derive(db::FromRow)]
struct TextlessNorm {
    id: String,
    canonical_key: String,
    #[db(rename = "type")]
    kind: String,
    number: Option<String>,
    title: String,
    authority: String,
    jurisdiction: String,
    urn: Option<String>,
    summary: Option<String>,
    metadata: Option<String>,
}

/// Fills norms that have only metadata with the consolidated current text the Senado links to (ADR-007).
/// normas.leg.br text, which carries history, always wins: only norms without current text are visited.
/// With `refresh`, norms whose current text came from a compilation are fetched and parsed again.
pub async fn collect_compiled(
    limit: Option<usize>,
    refresh: bool,
    mut progress: impl FnMut(String),
) -> laravel::Result<CollectSummary> {
    let (senado, compilation) = (senado(), compilation());
    ensure_source(&senado).await?;
    ensure_source(&compilation).await?;

    let norms = db::query!(
        "SELECT id, canonical_key, type, number, title, authority, jurisdiction, urn, summary, metadata FROM norms n
         WHERE NOT n.synthetic AND json_extract(n.metadata, '$.senado.id') IS NOT NULL
           AND (NOT EXISTS (SELECT 1 FROM current_items ci WHERE ci.norm_id = n.id)
                OR ({refresh} AND (SELECT nv.editorial_kind FROM current_items ci JOIN norm_versions nv ON nv.id = ci.norm_version_id
                                   WHERE ci.norm_id = n.id LIMIT 1) = {COMPILED_KIND}))
         ORDER BY n.canonical_key"
    )
    .select_as::<TextlessNorm>()
    .await?;
    progress(format!("{} normas sem texto vigente a consultar", norms.len()));

    let mut fetcher = Fetcher::new();
    let mut summary = CollectSummary::default();

    for norm in norms.iter().take(limit.unwrap_or(usize::MAX)) {
        summary.listed += 1;
        let metadata: serde_json::Value =
            serde_json::from_str(norm.metadata.as_deref().unwrap_or("null")).unwrap_or_default();
        let senado_id = metadata["senado"]["id"].as_str().unwrap_or_default();

        let url = format!("https://legis.senado.leg.br/dadosabertos/legislacao/{senado_id}");
        // A detail already stored is read from disk, so reruns only reach norms never checked.
        let detail = match stored_capture(&senado, &url).await? {
            Some(bytes) if !refresh => Ok(Fetched { status: 200, bytes }),
            _ => {
                let detail = fetcher.get(&url).await;
                record(&senado, &url, &detail, "application/xml", None).await?;
                detail
            }
        };
        let compiled = match &detail {
            Ok(detail) if detail.status == 200 => compiled_text(&detail.bytes),
            _ => {
                summary.failed += 1;
                progress(format!(
                    "{}: detalhe no Senado falhou ({})",
                    norm.title,
                    describe(&detail)
                ));
                continue;
            }
        };
        let Some(compiled) = compiled else {
            summary.without_text += 1;
            continue;
        };

        let url = compiled_url(senado_id, &compiled.binary);
        let response = fetcher.get(&url).await;
        let document = match &response {
            Ok(fetched) if fetched.status == 200 => parse_compiled(&fetched.bytes),
            _ => {
                record(&compilation, &url, &response, "text/html", None).await?;
                summary.failed += 1;
                progress(format!("{}: compilação falhou ({})", norm.title, describe(&response)));
                continue;
            }
        };
        let mut diagnostics: Vec<String> = document.diagnostics.iter().map(|d| d.message.clone()).collect();
        if document.provisions.is_empty() {
            diagnostics.push("compilação sem dispositivos reconhecidos".into());
        }
        let capture_id = record(
            &compilation,
            &url,
            &response,
            "text/html",
            Some(diagnostics.join("\n")).filter(|d| !d.is_empty()),
        )
        .await?;
        if document.provisions.is_empty() {
            summary.failed += 1;
            progress(format!("{}: compilação sem dispositivos reconhecidos", norm.title));
            continue;
        }

        let mut report = IngestReport::default();
        db::transaction(async |_| {
            store_compiled(norm, &metadata, &compiled, &url, &document, &capture_id, &mut report).await
        })
        .await?;
        summary.stored += 1;
        progress(format!(
            "{}: {} dispositivos (compilação {}, atualizada em {})",
            norm.title,
            document.provisions.len(),
            compiled.kind,
            compiled.updated_at.as_deref().unwrap_or("data não informada")
        ));
    }

    Ok(summary)
}

async fn store_compiled(
    norm: &TextlessNorm,
    metadata: &serde_json::Value,
    compiled: &CompiledText,
    url: &str,
    document: &ParsedDocument,
    capture_id: &str,
    report: &mut IngestReport,
) -> laravel::Result<()> {
    let mut metadata = metadata.clone();
    metadata["compiled_text"] = json!({ "kind": compiled.kind, "updated_at": compiled.updated_at, "url": url });
    let meta = NormMeta {
        canonical_key: norm.canonical_key.clone(),
        kind: norm.kind.clone(),
        number: norm.number.clone(),
        title: norm.title.clone(),
        authority: norm.authority.clone(),
        jurisdiction: norm.jurisdiction.clone(),
        urn: norm.urn.clone(),
        publication_date: metadata["published_on"].as_str().map(str::to_owned),
        validity: Validity::UNKNOWN,
    };
    // In force at the compilation date; when each wording started is not in this source.
    let validity = Validity {
        start: Bound::Unknown,
        end: Bound::Open,
    };
    let items = document
        .provisions
        .iter()
        .map(|provision| {
            Ok(Item {
                path: provision.path.as_str().to_owned(),
                label: provision.label.clone(),
                text: provision.text.clone(),
                notes: serde_json::to_string(&provision.notes)?,
                validity,
                locator: json!({
                    "compilation": compiled.kind, "url": url, "updated_at": compiled.updated_at, "block": provision.block,
                })
                .to_string(),
                current: true,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let record = NormRecord {
        key: &norm.canonical_key,
        title: &norm.title,
        meta: &meta,
        editorial_kind: COMPILED_KIND,
        summary: norm.summary.as_deref(),
        metadata: Some(metadata.to_string()),
        synthetic: false,
    };
    debug_assert_eq!(opaque_id("nm", &[record.key]), norm.id);

    persist_norm(&record, &items, capture_id, report).await
}

async fn collect_norm(
    fetcher: &mut Fetcher,
    senado: &Source,
    normas: &Source,
    listed: Option<&ListedNorm>,
    urn: Option<String>,
    refresh: bool,
    summary: &mut CollectSummary,
) -> laravel::Result<Option<String>> {
    let name = listed.map_or_else(|| urn.clone().unwrap_or_default(), |norm| norm.name.clone());

    if let Some(known) = &urn
        && !refresh
        && collected(&normas_url(known)).await?
    {
        summary.already_collected += 1;
        return Ok(None);
    }

    let first = match &urn {
        Some(urn) => Some(fetcher.get(&normas_url(urn)).await),
        None => None,
    };
    let found = matches!(&first, Some(Ok(response)) if response.status == 200 && !is_unknown_urn(&response.bytes));

    // The URN built from the inventory may not be the one normas.leg.br uses: ask the Senado detail.
    let (urn, response) = match (found, listed, urn) {
        (true, _, urn) | (false, None, urn) => (urn, first),
        (false, Some(norm), guess) => {
            if let (Some(guess), Some(first)) = (&guess, &first) {
                record(
                    normas,
                    &normas_url(guess),
                    first,
                    "application/ld+json",
                    Some(UNKNOWN_URN.into()),
                )
                .await?;
            }
            let url = format!("https://legis.senado.leg.br/dadosabertos/legislacao/{}", norm.id);
            let detail = fetcher.get(&url).await;
            record(senado, &url, &detail, "application/xml", None).await?;
            let Some(found) = detail
                .ok()
                .filter(|detail| detail.status == 200)
                .and_then(|detail| detail_urn(&detail.bytes))
                .filter(|found| Some(found) != guess.as_ref())
            else {
                summary.failed += 1;
                let reason = first.as_ref().map_or_else(|| "sem URN".to_owned(), describe);
                return Ok(Some(format!("{name}: não encontrada no normas.leg.br ({reason})")));
            };
            if !refresh && collected(&normas_url(&found)).await? {
                summary.already_collected += 1;
                return Ok(None);
            }
            let response = fetcher.get(&normas_url(&found)).await;
            (Some(found), Some(response))
        }
    };

    let (Some(urn), Some(response)) = (urn, response) else {
        summary.failed += 1;
        return Ok(Some(format!("{name}: sem URN no normas.leg.br")));
    };
    let url = normas_url(&urn);
    let bytes = match &response {
        Ok(fetched) if fetched.status == 200 => &fetched.bytes,
        _ => {
            record(normas, &url, &response, "application/ld+json", None).await?;
            summary.failed += 1;
            return Ok(Some(format!("{name}: falhou ({})", describe(&response))));
        }
    };

    let document = match parse_normas(bytes) {
        Ok(document) => document,
        Err(error) => {
            record(normas, &url, &response, "application/ld+json", Some(error.clone())).await?;
            summary.failed += 1;
            return Ok(Some(format!("{name}: {error}")));
        }
    };

    if document.legal_force.as_deref() == Some("NotInForce") {
        let by = document.repealed_by.join(", ");
        let note = format!("norma fora de vigência na fonte (revogada por: {by}); não incluída no corpus vigente");
        record(normas, &url, &response, "application/ld+json", Some(note)).await?;
        summary.not_in_force += 1;
        return Ok(Some(format!("{}: fora de vigência", document.title)));
    }

    let mut diagnostics = document.diagnostics.clone();
    if document.urn != urn {
        diagnostics.push(format!("a fonte respondeu {} para {urn}", document.urn));
    }
    if document.provisions.is_empty() {
        diagnostics.push("fonte sem texto estruturado; apenas metadados".into());
        summary.without_text += 1;
    }
    let diagnostic = (!diagnostics.is_empty()).then(|| diagnostics.join("\n"));
    let capture_id = record(normas, &url, &response, "application/ld+json", diagnostic).await?;

    let mut report = IngestReport::default();
    db::transaction(async |_| store_norm(&document, listed, &capture_id, &mut report).await).await?;
    summary.stored += 1;

    let current = document.provisions.iter().filter(|p| p.current).count();
    Ok(Some(format!(
        "{}: {current} dispositivos vigentes, {} versões novas",
        document.title, report.provision_versions_created
    )))
}

async fn store_norm(
    document: &NormasDocument,
    listed: Option<&ListedNorm>,
    capture_id: &str,
    report: &mut IngestReport,
) -> laravel::Result<()> {
    let urn = &document.urn;
    let (kind, number) = urn
        .strip_prefix("urn:lex:br:federal:")
        .and_then(|rest| rest.split_once(':'))
        .map(|(kind, rest)| {
            (
                kind.to_owned(),
                rest.split_once(';').map(|(_, number)| number.to_owned()),
            )
        })
        .unwrap_or_else(|| ("desconhecido".to_owned(), None));
    let meta = NormMeta {
        canonical_key: urn.clone(),
        kind,
        number,
        title: document.title.clone(),
        authority: "União".into(),
        jurisdiction: "federal".into(),
        urn: Some(urn.clone()),
        publication_date: document.published_on.clone(),
        validity: Validity::UNKNOWN,
    };
    let metadata = json!({
        "signed_on": document.signed_on, "published_on": document.published_on, "keywords": document.keywords,
        "classes": document.classes, "alternate_names": document.alternate_names, "same_as": document.same_as,
        "amends": document.amends, "legal_force": document.legal_force, "senado": listed,
        "validity_basis": "datas das versões em normas.leg.br (data do ato); vacatio legis não modelada",
    });

    let mut items = Vec::new();
    for provision in &document.provisions {
        let last = provision.versions.len() - 1;
        for (index, version) in provision.versions.iter().enumerate() {
            items.push(Item {
                path: provision.path.as_str().to_owned(),
                label: version.label.clone(),
                text: version.text.clone(),
                notes: serde_json::to_string(&version.notes)?,
                validity: version.validity,
                locator: version.locator.to_string(),
                current: provision.current && index == last,
            });
        }
    }

    let norm = NormRecord {
        key: urn,
        title: &document.title,
        meta: &meta,
        editorial_kind: "source_lexml_jsonld",
        summary: document.summary.as_deref(),
        metadata: Some(metadata.to_string()),
        synthetic: false,
    };

    persist_norm(&norm, &items, capture_id, report).await
}

async fn collected(url: &str) -> laravel::Result<bool> {
    Ok(
        db::query!(
            "SELECT COUNT(*) FROM captures WHERE url = {url} AND status = 200 AND (diagnostic IS NULL OR diagnostic <> {UNKNOWN_URN})"
        )
            .scalar::<i64>()
            .await?
            .unwrap_or(0)
            > 0,
    )
}

/// Bytes of the latest successful stored capture of `url`.
async fn stored_capture(source: &Source, url: &str) -> laravel::Result<Option<Vec<u8>>> {
    let storage_ref = db::query!(
        "SELECT storage_ref FROM captures
         WHERE source_id = {source.id} AND url = {url} AND status = 200 AND storage_ref IS NOT NULL
         ORDER BY fetched_at DESC LIMIT 1"
    )
    .scalar::<String>()
    .await?;
    let Some(storage_ref) = storage_ref else {
        return Ok(None);
    };
    let path = laravel::config().app.storage_path(format!("app/{storage_ref}"));

    Ok(Some(tokio::fs::read(path).await?))
}

/// Stores the raw bytes (when any) and the capture row; returns the capture id.
async fn record(
    source: &Source,
    url: &str,
    response: &Result<Fetched, String>,
    media_type: &str,
    diagnostic: Option<String>,
) -> laravel::Result<String> {
    let fetched_at = laravel::now().timestamp();
    let (status, bytes, diagnostic) = match response {
        Ok(response) => (response.status, Some(&response.bytes), diagnostic),
        Err(error) => (0, None, Some(error.clone())),
    };
    let bytes = bytes.filter(|bytes| !bytes.is_empty());
    let (bytes_hash, storage_ref) = match bytes {
        Some(bytes) => {
            let hash = sha256_hex(bytes);
            let storage_ref = store_raw(&hash, bytes).await?;
            (Some(hash), Some(storage_ref))
        }
        None => (None, None),
    };
    let id = match (&bytes_hash, status) {
        (Some(hash), 200) => opaque_id("cap", &[&source.id, url, hash]),
        _ => opaque_id("cap", &[&source.id, url, &status.to_string(), &fetched_at.to_string()]),
    };
    let encoding = bytes.map(|_| "utf-8");
    let media_type = bytes.map(|_| media_type);

    db::query!(
        "INSERT INTO captures (id, source_id, url, fetched_at, status, bytes_hash, media_type, encoding, storage_ref, diagnostic)
         VALUES ({id}, {source.id}, {url}, {fetched_at}, {status}, {bytes_hash}, {media_type}, {encoding}, {storage_ref}, {diagnostic})
         ON CONFLICT (id) DO UPDATE SET fetched_at = excluded.fetched_at, diagnostic = excluded.diagnostic"
    )
    .insert()
    .await?;

    Ok(id)
}

fn describe(response: &Result<Fetched, String>) -> String {
    match response {
        Ok(response) => format!("HTTP {}", response.status),
        Err(error) => error.clone(),
    }
}

struct Fetched {
    status: i32,
    bytes: Vec<u8>,
}

struct Fetcher {
    http: Client,
    last: HashMap<String, Instant>,
}

impl Fetcher {
    fn new() -> Self {
        Self {
            http: Client::new()
                .user_agent(USER_AGENT)
                .timeout(120.seconds())
                .connect_timeout(20.seconds()),
            last: HashMap::new(),
        }
    }

    /// GET with a pause per host; retries only connection errors, 429 and 5xx. `Err` when no response arrived.
    async fn get(&mut self, url: &str) -> Result<Fetched, String> {
        let host = url.split('/').nth(2).unwrap_or_default().to_owned();
        if let Some(at) = self.last.get(&host) {
            tokio::time::sleep(PAUSE.saturating_sub(at.elapsed())).await;
        }

        let result = self
            .http
            .get(url)
            .retry(4, Backoff::exponential(3.seconds()))
            .retry_when(|error, _| match error {
                Error::Connection(_) => true,
                Error::Status(response) => response.status() == 429 || response.status().is_server_error(),
                _ => false,
            })
            .await;
        self.last.insert(host, Instant::now());

        match result {
            Ok(response) => Ok(Fetched {
                status: i32::from(response.status().as_u16()),
                bytes: response.bytes().to_vec(),
            }),
            Err(Error::Status(response)) => Ok(Fetched {
                status: i32::from(response.status().as_u16()),
                bytes: response.bytes().to_vec(),
            }),
            Err(error) => Err(error.to_string()),
        }
    }
}
