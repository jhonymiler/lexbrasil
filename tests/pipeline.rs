//! Acceptance tests of the fixture vertical slice (docs/SPEC.md Q01–Q12, Q14). Real Z3 and Lean run in the sandbox:
//! `source scripts/env` before `cargo test`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use app::actions::analyze::{analyze_cases, solve};
use app::actions::export::{ExportOptions, export_snapshot};
use app::actions::formalize::{current_rules, formalize_fixture, load_ontology};
use app::actions::ingest::collect_fixture;
use app::actions::verify::{lean_version, run_lean, verify_finding, verify_findings};
use app::services::sandbox::Sandbox;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::ExactDuration;
use lexbrasil_domain::finding::{ProofVerdict, SmtVerdict};
use lexbrasil_export::Mode;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/synthetic")
}

/// A private copy of the fixtures that a test may alter.
fn fixture_copy(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lexbrasil-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&fixtures(), &dir);
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to.join(entry.file_name()));
        } else {
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

async fn statuses() -> BTreeMap<String, String> {
    #[derive(db::FromRow)]
    struct Row {
        case_id: String,
        logical_status: String,
    }

    db::query!("SELECT json_extract(scenario, '$.case_id') AS case_id, logical_status FROM findings")
        .select_as::<Row>()
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.case_id, row.logical_status))
        .collect()
}

async fn version_counts() -> Option<String> {
    db::query!(
        "SELECT (SELECT COUNT(*) FROM norm_versions) || '/' || (SELECT COUNT(*) FROM provision_versions) || '/' || (SELECT COUNT(*) FROM norm_version_items)"
    )
    .scalar::<String>()
    .await
    .unwrap()
}

#[laravel::test]
async fn the_fixture_pipeline_reaches_the_expected_statuses(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;

    let collected: BTreeMap<String, _> = collect_fixture(&fixtures()).await?.into_iter().collect();
    // Q12: a missing document is a visible 404 diagnostic, not a silent skip.
    assert_eq!(collected["synthetic:norma:9"].status, 404);
    assert!(collected["synthetic:norma:9"].diagnostics[0].contains("ausente.html"));

    // C04: injected instructions in the provider output are rejected by the strict IR schema.
    let formalized = formalize_fixture(&fixtures()).await?;
    assert_eq!(formalized.accepted, 6);
    assert_eq!(formalized.rejected.len(), 1);
    assert!(formalized.rejected[0].contains("art:8") && formalized.rejected[0].contains("logical_status"));

    analyze_cases(&fixtures(), &sandbox).await?;
    assert_eq!(
        statuses().await["direct_x_y"],
        "smt_unsat",
        "SMT alone never reaches proof_verified"
    );

    verify_findings(&fixtures(), &sandbox).await?;
    let expected = [
        ("direct_x_y", "proof_verified"),
        ("exception_applies", "satisfiable_in_scope"),
        ("infeasible_x_z", "context_infeasible"),
        ("disjoint_validity", "satisfiable_in_scope"),
        ("weak_permission", "satisfiable_in_scope"),
    ];
    assert_eq!(
        statuses().await,
        expected
            .iter()
            .map(|(case, status)| (case.to_string(), status.to_string()))
            .collect()
    );

    Ok(())
}

#[laravel::test]
async fn repeated_ingestion_creates_no_duplicates(_app: Application) -> laravel::Result<()> {
    collect_fixture(&fixtures()).await?;
    let before = version_counts().await;

    let again = collect_fixture(&fixtures()).await?;

    assert!(
        again
            .iter()
            .all(|(_, report)| report.norm_versions_created == 0 && report.provision_versions_created == 0)
    );
    assert_eq!(before, version_counts().await);

    Ok(())
}

#[laravel::test]
async fn latin1_documents_keep_their_accents(_app: Application) -> laravel::Result<()> {
    collect_fixture(&fixtures()).await?;

    let text = db::query!("SELECT pv.text FROM provision_versions pv JOIN provisions p ON p.id = pv.provision_id WHERE pv.text LIKE '%relatórios anteriores%'")
        .scalar::<String>()
        .await?;

    assert_eq!(
        text.as_deref(),
        Some("Os relatórios anteriores a esta norma permanecem válidos até sua substituição.")
    );

    Ok(())
}

#[laravel::test]
async fn changed_text_creates_a_version_and_invalidates_its_rules(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;
    let dir = fixture_copy("changed-text");
    collect_fixture(&dir).await?;
    formalize_fixture(&dir).await?;
    assert!(current_rules().await?.contains_key("synthetic_b"));

    let html = dir.join("html/norma-sintetica-1.html");
    let changed = std::fs::read_to_string(&html)?.replace(
        "pertencer ao grupo Y, não deve divulgar os dados",
        "pertencer ao grupo Y, deve arquivar os dados",
    );
    std::fs::write(&html, changed)?;

    let collected: BTreeMap<String, _> = collect_fixture(&dir).await?.into_iter().collect();
    assert_eq!(collected["synthetic:norma:1"].norm_versions_created, 1);
    assert_eq!(
        collected["synthetic:norma:1"].provision_versions_created, 1,
        "only art. 2 changed"
    );

    // FR14: the rule derived from the old text drops out; rules of unchanged provisions stay current.
    let rules = current_rules().await?;
    assert!(!rules.contains_key("synthetic_b"));
    assert!(rules.contains_key("synthetic_a"));

    let formalized = formalize_fixture(&dir).await?;
    assert!(
        formalized.rejected.iter().any(|reason| reason.contains("art:2")),
        "{:?}",
        formalized.rejected
    );

    let report = analyze_cases(&dir, &sandbox).await?;
    assert!(report.skipped.iter().any(|reason| reason.starts_with("direct_x_y")));

    std::fs::remove_dir_all(dir)?;
    Ok(())
}

/// Q08: a real solver timeout ends as `unknown`, never as satisfiable or proven.
#[laravel::test]
async fn a_solver_timeout_is_unknown(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;
    // Pigeonhole 14→13: unsatisfiable, and exponential for resolution-based solvers.
    let (pigeons, holes) = (14, 13);
    let mut script = String::new();
    for p in 0..pigeons {
        for h in 0..holes {
            script += &format!("(declare-const p{p}_{h} Bool)\n");
        }
        script += &format!(
            "(assert (or {}))\n",
            (0..holes).map(|h| format!("p{p}_{h}")).collect::<Vec<_>>().join(" ")
        );
    }
    for h in 0..holes {
        for a in 0..pigeons {
            for b in a + 1..pigeons {
                script += &format!("(assert (not (and p{a}_{h} p{b}_{h})))\n");
            }
        }
    }
    script += "(check-sat)\n(get-info :reason-unknown)\n";

    let output = solve(&sandbox, &script, ExactDuration::from(Duration::from_secs(1))).await?;

    // Z3's own limit says "timeout"; under machine load the sandbox's process limit can fire first. Both are Unknown.
    assert!(
        matches!(&output.verdict, SmtVerdict::Unknown { reason } if reason.contains("timeout") || reason.contains("tempo esgotado")),
        "{:?}",
        output.verdict
    );

    Ok(())
}

async fn verified_finding(sandbox: &Sandbox) -> laravel::Result<(String, String)> {
    collect_fixture(&fixtures()).await?;
    formalize_fixture(&fixtures()).await?;
    analyze_cases(&fixtures(), sandbox).await?;

    let row = db::query!(
        "SELECT id || char(31) || scenario FROM findings WHERE json_extract(scenario, '$.case_id') = 'direct_x_y'"
    )
    .scalar::<String>()
    .await?
    .expect("direct_x_y finding");
    let (id, scenario) = row.split_once('\u{1f}').expect("separator");

    Ok((id.to_owned(), scenario.to_owned()))
}

/// Q09: Lean exits 0 on a proof with `sorry`; the verdict is still rejected.
#[laravel::test]
async fn a_sorry_proof_is_rejected_although_lean_exits_zero(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;
    let (id, scenario) = verified_finding(&sandbox).await?;
    let ontology = load_ontology(&fixtures()).await?;
    let rules = current_rules().await?;
    let version = lean_version(&sandbox).await?;

    let generated = db::query!("SELECT storage_ref FROM evidence WHERE finding_id = {id} AND kind = 'smt_compliance'")
        .scalar::<String>()
        .await?;
    assert!(generated.is_some());

    let source = "theorem compliance_impossible (p : Prop) (h : p) : False := by\n  sorry\n\n#print axioms compliance_impossible\n".to_owned();
    // Straight to Lean, bypassing the audit: the judge alone must reject it.
    let verdict = run_lean(&source, &sandbox).await?;
    assert!(
        matches!(&verdict, ProofVerdict::Rejected { reason } if reason.contains("sorry")),
        "{verdict:?}"
    );

    // Through the gate, the audit stops it before Lean runs.
    let verdict = verify_finding(&id, &scenario, &ontology, &rules, &sandbox, &version, Some(source)).await?;
    assert!(matches!(verdict, ProofVerdict::Rejected { .. }));
    assert_eq!(statuses().await["direct_x_y"], "proof_failed");

    Ok(())
}

/// Q10: a valid proof of a different statement does not verify the finding.
#[laravel::test]
async fn a_valid_proof_of_another_statement_is_rejected(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;
    let (id, scenario) = verified_finding(&sandbox).await?;
    let ontology = load_ontology(&fixtures()).await?;
    let rules = current_rules().await?;
    let version = lean_version(&sandbox).await?;

    assert!(matches!(
        verify_finding(&id, &scenario, &ontology, &rules, &sandbox, &version, None).await?,
        ProofVerdict::Verified { .. }
    ));

    let generated = std::fs::read_dir(laravel::config().app.storage_path("app/proofs"))?
        .filter_map(Result::ok)
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap_or_default())
        .find(|source| source.contains(&format!("-- achado: {id}")))
        .expect("generated proof file");
    // An extra `False` hypothesis keeps the proof valid but changes what it proves.
    let other = generated.replacen(") :\n    False :=", ")\n    (cheat : False) :\n    False :=", 1);
    assert_ne!(other, generated);

    assert!(
        matches!(run_lean(&other, &sandbox).await?, ProofVerdict::Verified { .. }),
        "the altered proof is valid Lean"
    );

    let verdict = verify_finding(&id, &scenario, &ontology, &rules, &sandbox, &version, Some(other)).await?;
    assert!(
        matches!(&verdict, ProofVerdict::Rejected { reason } if reason.contains("enunciado diferente")),
        "{verdict:?}"
    );
    assert_eq!(statuses().await["direct_x_y"], "proof_failed");

    Ok(())
}

#[laravel::test]
async fn the_demo_snapshot_is_published_and_production_refuses_fixtures(app: Application) -> laravel::Result<()> {
    let sandbox = app.resolve::<Sandbox>().await;
    collect_fixture(&fixtures()).await?;
    formalize_fixture(&fixtures()).await?;
    analyze_cases(&fixtures(), &sandbox).await?;
    let output = std::env::temp_dir().join(format!("lexbrasil-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output);
    let options = |mode| ExportOptions {
        mode,
        output: output.clone(),
        as_of: "2026-12-09".into(),
        prune: true,
    };

    // Q14: production never publishes synthetic norms, and writes nothing.
    assert!(export_snapshot(options(Mode::Production)).await.is_err());
    assert!(!output.join("manifest.json").exists());

    let manifest = export_snapshot(options(Mode::Demo)).await?;
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(output.join("manifest.json"))?)?;
    assert_eq!(written["snapshot_id"], manifest.snapshot_id);
    assert_eq!(written["mode"], "demo");

    let overview: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
        output.join(format!("snapshots/{}/overview.json", manifest.snapshot_id)),
    )?)?;
    assert_eq!(overview["counts"]["findings"], 5);
    assert_eq!(overview["diagnostics"][0]["status"], 404);
    // Without verification, nothing is presented as proven.
    assert_eq!(overview["counts"]["verified"], 0);

    let norms: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
        output.join(format!("snapshots/{}/norms/index-all.json", manifest.snapshot_id)),
    )?)?;
    let norm = norms
        .as_array()
        .unwrap()
        .iter()
        .find(|norm| norm["canonical_key"] == "synthetic:norma:1")
        .unwrap();
    // Every fixture case cites norma 1, each counted once even when it cites several of its provisions.
    assert_eq!(norm["findings"], 5);

    std::fs::remove_dir_all(output)?;
    Ok(())
}
