//! ADR-007: a norm with metadata only gets the Senado's consolidated current text (real CDC samples, faked HTTP),
//! and a later metadata-only capture from normas.leg.br does not hide it.

use app::actions::collect::collect_compiled;
use app::actions::ingest::{IngestReport, NormMeta, NormRecord, persist_norm};
use laravel::db;
use laravel::http::client;
use laravel::testing::prelude::*;
use lexbrasil_domain::hash::opaque_id;
use lexbrasil_domain::norm::Validity;
use serde_json::json;

const DETAIL: &str = include_str!("../crates/ingest/tests/data/senado-detalhe-lei-8078.xml");
const COMPILED: &str = include_str!("../crates/ingest/tests/data/senado-compilacao-lei-8078.html");
const KEY: &str = "urn:lex:br:federal:lei:1990-09-11;8078";
const TITLE: &str = "Lei nº 8.078, de 11 de setembro de 1990";

async fn current_count(norm_id: &str) -> laravel::Result<i64> {
    Ok(
        db::query!("SELECT COUNT(*) FROM current_items WHERE norm_id = {norm_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}

#[laravel::test]
async fn a_metadata_only_norm_gets_the_compiled_current_text(_app: Application) -> laravel::Result<()> {
    let id = opaque_id("nm", &[KEY]);
    let metadata = json!({ "published_on": "1990-09-12", "senado": { "id": "549954" } }).to_string();
    db::query!(
        "INSERT INTO norms (id, canonical_key, type, number, title, authority, jurisdiction, urn, synthetic, summary, metadata)
         VALUES ({id}, {KEY}, 'lei', '8078', {TITLE}, 'União', 'federal', {KEY}, false, 'Dispõe sobre a proteção do consumidor', {metadata})"
    )
    .insert()
    .await?;
    let http = client::fake()
        .with("legis.senado.leg.br/dadosabertos/legislacao/549954", DETAIL)
        .with("legis.senado.leg.br/norma/549954/publicacao/34619932", COMPILED);

    let summary = collect_compiled(None, false, |_| {}).await?;
    assert_eq!((summary.listed, summary.stored, summary.failed), (1, 1, 0));
    assert_eq!(current_count(&id).await?, 432);
    let locator = db::query!(
        "SELECT pv.source_locator FROM current_items ci
         JOIN provision_versions pv ON pv.id = ci.provision_version_id JOIN provisions p ON p.id = pv.provision_id
         WHERE ci.norm_id = {id} AND p.path = 'art:2/par:unico'"
    )
    .scalar::<String>()
    .await?
    .unwrap();
    assert!(locator.contains(r#""compilation":"ATMVACD""#) && locator.contains("2026-09-28T12:44:48Z"));

    // normas.leg.br answering metadata only again (a reparse) must not hide the compiled text.
    let meta = NormMeta {
        canonical_key: KEY.into(),
        kind: "lei".into(),
        number: Some("8078".into()),
        title: TITLE.into(),
        authority: "União".into(),
        jurisdiction: "federal".into(),
        urn: Some(KEY.into()),
        publication_date: Some("1990-09-12".into()),
        validity: Validity::UNKNOWN,
    };
    let record = NormRecord {
        key: KEY,
        title: TITLE,
        meta: &meta,
        editorial_kind: "source_lexml_jsonld",
        summary: None,
        metadata: Some(metadata),
        synthetic: false,
    };
    persist_norm(&record, &[], "cap_metadados", &mut IngestReport::default()).await?;
    assert_eq!(current_count(&id).await?, 432);

    // The norm has text now: a second pass visits nothing.
    assert_eq!(collect_compiled(None, false, |_| {}).await?.listed, 0);
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn a_detail_without_compilation_is_read_from_disk_on_the_next_pass(_app: Application) -> laravel::Result<()> {
    let key = "urn:lex:br:federal:lei:1891-01-01;1";
    let id = opaque_id("nm", &[key]);
    let metadata = json!({ "senado": { "id": "1" } }).to_string();
    db::query!(
        "INSERT INTO norms (id, canonical_key, type, number, title, authority, jurisdiction, urn, synthetic, metadata)
         VALUES ({id}, {key}, 'lei', '1', 'Lei nº 1', 'União', 'federal', {key}, false, {metadata})"
    )
    .insert()
    .await?;
    let http = client::fake().with(
        "legis.senado.leg.br/dadosabertos/legislacao/1",
        "<DetalheDocumento><publicacao><tipo>PUB</tipo></publicacao></DetalheDocumento>",
    );

    for _ in 0..2 {
        let summary = collect_compiled(None, false, |_| {}).await?;
        assert_eq!((summary.listed, summary.without_text, summary.failed), (1, 1, 0));
    }
    http.assert_sent_count(1);

    Ok(())
}
