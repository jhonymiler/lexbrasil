//! Step 1 of the crossing (ADR-005; spec 03, Descoberta) on the synthetic norms: typed pairs are stored as candidates
//! published as not reviewed (ADR-009) with checked excerpts, the run is recorded, a second run adds nothing, and the
//! exported dossier carries both provisions and its limitations.

use std::path::PathBuf;

use app::actions::candidates::find_candidates;
use app::actions::export::{ExportOptions, export_snapshot};
use app::actions::ingest::collect_fixture;
use laravel::db;
use laravel::testing::prelude::*;
use lexbrasil_analysis::candidates::Limits;
use lexbrasil_export::Mode;
use serde_json::Value;

#[derive(db::FromRow)]
struct Finding {
    #[db(rename = "type")]
    kind: String,
    logical_status: String,
    publication: String,
    scenario: String,
}

const LIMITS: Limits = Limits {
    min_score: 0.5,
    per_type: 50,
    per_provision: 5,
    per_norm_pair: 50,
};

#[laravel::test]
async fn synthetic_norms_yield_published_unreviewed_candidates(_app: Application) -> laravel::Result<()> {
    collect_fixture(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic")).await?;

    let first = find_candidates(true, LIMITS).await?;
    assert!(first.stored > 0, "{:?}", first.counters);
    let findings = db::query!("SELECT type, logical_status, publication, scenario FROM findings")
        .select_as::<Finding>()
        .await?;
    assert_eq!(findings.len(), first.stored);
    assert!(
        findings
            .iter()
            .all(|f| f.logical_status == "candidate" && f.publication == "public_conditional")
    );

    // Art. 1º ("deve divulgar os dados") against art. 2º ("não deve divulgar os dados") of the first synthetic norm.
    let direct: Vec<Value> = findings
        .iter()
        .filter(|f| f.kind == "direct")
        .map(|f| serde_json::from_str(&f.scenario).expect("scenario is JSON"))
        .collect();
    let pair = direct
        .iter()
        .find(|s| s["sides"][0]["path"] == "art:1" && s["sides"][1]["path"] == "art:2")
        .unwrap_or_else(|| panic!("no art. 1 × art. 2 pair in {direct:#?}"));
    assert_eq!(pair["sides"][0]["role"], "obligation");
    assert_eq!(pair["sides"][1]["role"], "prohibition");
    assert_eq!(pair["requires_human_review"], true);
    for side in pair["sides"].as_array().expect("two sides") {
        let id = side["provision_version_id"].as_str().unwrap_or_default();
        let text = db::query!("SELECT text FROM provision_versions WHERE id = {id}")
            .scalar::<String>()
            .await?
            .unwrap_or_default();
        let (start, end) = (
            side["start"].as_u64().unwrap_or(0) as usize,
            side["end"].as_u64().unwrap_or(0) as usize,
        );
        assert_eq!(
            text.chars().skip(start).take(end - start).collect::<String>(),
            side["excerpt"].as_str().unwrap_or_default()
        );
    }

    let counters = db::query!("SELECT counters FROM analysis_runs WHERE id = {first.run_id} AND status = 'finished'")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    let counters: Value = serde_json::from_str(&counters)?;
    assert_eq!(counters["stored"], first.stored);
    assert!(counters["generated"]["direct"].as_u64().unwrap_or(0) >= 1);

    let second = find_candidates(true, LIMITS).await?;
    assert_eq!((second.stored, second.existing), (0, first.stored));

    let output = std::env::temp_dir().join(format!("lexbrasil-candidates-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output);
    let manifest = export_snapshot(ExportOptions {
        mode: Mode::Demo,
        output: output.clone(),
        as_of: "2026-12-11".into(),
        prune: true,
    })
    .await?;
    let read = |path: &str| -> laravel::Result<Value> {
        let path = output.join(format!("snapshots/{}/{path}", manifest.snapshot_id));
        Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
    };
    let overview = read("overview.json")?;
    let summary = overview["findings"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["title"] == pair["description"]))
        .expect("the pair is listed");
    assert_eq!(summary["publication"], "public_conditional");
    assert_eq!(summary["semantic_status"], "draft");
    assert!(!summary["norms"].as_array().expect("norm titles").is_empty());

    let dossier = read(&format!("findings/{}.json", summary["id"].as_str().unwrap_or_default()))?;
    assert_eq!(dossier["candidate"]["method"], pair["method"]);
    assert_eq!(dossier["candidate"]["sides"][1]["excerpt"], pair["sides"][1]["excerpt"]);
    assert!(
        dossier["limitations"][0]
            .as_str()
            .unwrap_or_default()
            .contains("não revisada")
    );
    assert_eq!(dossier["rules"], serde_json::json!([]));
    assert!(dossier["as_of"].is_string(), "the run date dates the candidate");
    assert_eq!(dossier["scope"]["normative"], serde_json::json!([]));

    // The norm reader links the cited provision to the case.
    let norm_id = pair["sides"][0]["norm_id"].as_str().unwrap_or_default();
    let norm = read(&format!("norms/{norm_id}.json"))?;
    let cited = norm["provisions"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["path"] == "art:1"))
        .expect("art. 1 exported");
    assert!(
        cited["findings"]
            .as_array()
            .is_some_and(|ids| ids.contains(&summary["id"]))
    );

    Ok(())
}
