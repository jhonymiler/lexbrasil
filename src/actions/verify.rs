//! Lean proof gate (docs/specs/03-motor-logico.md "Verificação", FR06, C05).

use std::collections::BTreeMap;
use std::path::Path;

use laravel::db;
use laravel::process::ProcessTimedOut;
use lexbrasil_analysis::{lean, smt};
use lexbrasil_domain::Date;
use lexbrasil_domain::finding::{LogicalStatus, ProofVerdict, Scenario, SmtVerdict, logical_status};
use lexbrasil_domain::hash::opaque_id;
use lexbrasil_domain::ir::{Ontology, Rule};
use serde::Deserialize;
use serde_json::json;

use super::formalize::{CurrentRule, current_rules, load_ontology};
use super::store_artifact;
use crate::services::sandbox::Sandbox;

#[derive(Debug, Default)]
pub struct VerifyReport {
    pub results: Vec<(String, LogicalStatus, ProofVerdict)>,
}

#[derive(db::FromRow)]
struct FindingRow {
    id: String,
    scenario: String,
}

#[derive(Deserialize)]
struct StoredScenario {
    as_of: Date,
    witness: Option<Scenario>,
}

pub async fn verify_findings(dir: &Path, sandbox: &Sandbox) -> laravel::Result<VerifyReport> {
    let ontology = load_ontology(dir).await?;
    let rules = current_rules().await?;
    let lean_version = lean_version(sandbox).await?;
    let findings = db::query!(
        "SELECT id, scenario FROM findings WHERE logical_status IN ('smt_unsat', 'proof_failed', 'proof_verified') ORDER BY id"
    )
    .select_as::<FindingRow>()
    .await?;

    let mut report = VerifyReport::default();

    for finding in findings {
        let verdict = verify_finding(
            &finding.id,
            &finding.scenario,
            &ontology,
            &rules,
            sandbox,
            &lean_version,
            None,
        )
        .await?;
        let status = logical_status(&SmtVerdict::Sat, Some(&SmtVerdict::Unsat), Some(&verdict));
        report.results.push((finding.id, status, verdict));
    }

    Ok(report)
}

/// Verifies one finding. `proof_source` replaces the generated file, for proofs from elsewhere (and Q09/Q10 tests).
pub async fn verify_finding(
    finding_id: &str,
    stored_scenario: &str,
    ontology: &Ontology,
    rules: &BTreeMap<String, CurrentRule>,
    sandbox: &Sandbox,
    lean_version: &str,
    proof_source: Option<String>,
) -> laravel::Result<ProofVerdict> {
    let stored: StoredScenario = serde_json::from_str(stored_scenario)?;
    let formal_ids = db::query!("SELECT rule_id FROM finding_rules WHERE finding_id = {finding_id} ORDER BY rule_id")
        .select_as::<String>()
        .await?;
    let finding_rules: Vec<&Rule> = formal_ids
        .iter()
        .filter_map(|id| rules.values().find(|current| &current.id == id))
        .map(|current| &current.rule)
        .collect();

    let (artifact, verdict) = match (&stored.witness, finding_rules.len() == formal_ids.len()) {
        (Some(witness), true) => {
            let compliance = smt::compliance_query(ontology, &finding_rules, witness, stored.as_of)?;
            let artifact = lean::artifact(finding_id, &compliance);
            let source = proof_source.unwrap_or_else(|| artifact.source.clone());
            let verdict = match lean::audit_source(&source, &artifact) {
                Ok(()) => run_lean(&source, sandbox).await?,
                Err(reason) => ProofVerdict::Rejected { reason },
            };
            (Some((artifact, source)), verdict)
        }
        (None, _) => (
            None,
            ProofVerdict::Rejected {
                reason: "achado sem testemunha de contexto".into(),
            },
        ),
        (_, false) => (
            None,
            ProofVerdict::Rejected {
                reason: "regras do achado mudaram; reanalisar antes de provar".into(),
            },
        ),
    };

    record(finding_id, artifact, &verdict, lean_version).await?;

    let status = logical_status(&SmtVerdict::Sat, Some(&SmtVerdict::Unsat), Some(&verdict));
    let status = serde_json::to_value(status)?.as_str().unwrap_or_default().to_owned();
    db::query!("UPDATE findings SET logical_status = {status} WHERE id = {finding_id}")
        .update()
        .await?;

    Ok(verdict)
}

/// Runs Lean in the sandbox. Sandbox failures and timeouts are verification failures, not passes.
pub async fn run_lean(source: &str, sandbox: &Sandbox) -> laravel::Result<ProofVerdict> {
    let config = laravel::config();
    // Content-addressed, so concurrent checks of different sources for one finding never share a file.
    let (storage_ref, _) = store_artifact("proofs", "lean", source).await?;
    // Lean runs with cwd proofs/, so a relative storage path would not resolve.
    let file = tokio::fs::canonicalize(config.app.storage_path(format!("app/{storage_ref}")))
        .await?
        .to_string_lossy()
        .into_owned();
    let cwd = config.app.base_path.join("proofs");
    let args = ["--json", "-j1", "--memory=2048", file.as_str()];

    match sandbox
        .run(
            &sandbox.toolchain.lean,
            &args,
            &cwd,
            None,
            sandbox.toolchain.proof_timeout,
        )
        .await
    {
        Ok(result) => Ok(match lean::judge(result.exit_code(), &result.output()) {
            ProofVerdict::Rejected { reason } if !result.successful() => {
                let stderr: String = result.error_output().trim().chars().take(300).collect();
                ProofVerdict::Rejected {
                    reason: format!("{reason}; stderr: {stderr}"),
                }
            }
            verdict => verdict,
        }),
        Err(error) if error.downcast_ref::<ProcessTimedOut>().is_some() => Ok(ProofVerdict::Rejected {
            reason: "tempo esgotado na verificação Lean".into(),
        }),
        Err(error) => Err(error),
    }
}

async fn record(
    finding_id: &str,
    artifact: Option<(lean::LeanArtifact, String)>,
    verdict: &ProofVerdict,
    lean_version: &str,
) -> laravel::Result<()> {
    let (proof_ref, statement_hash) = match &artifact {
        Some((artifact, source)) => (
            Some(store_artifact("proofs", "lean", source).await?.0),
            Some(artifact.statement_hash.clone()),
        ),
        None => (None, None),
    };
    let document = serde_json::to_string_pretty(&json!({
        "verdict": verdict,
        "statement_hash": statement_hash,
        "lean_version": lean_version,
        "proof_ref": proof_ref,
        "command": "lean --json -j1 --memory=2048 <arquivo> (unshare -rn, prlimit --data)",
        "allowed_axioms": lean::ALLOWED_AXIOMS,
    }))?;
    let (storage_ref, hash) = store_artifact("evidence", "json", &document).await?;
    let id = opaque_id("ev", &[finding_id, "lean_proof", &hash]);
    let metadata = json!({ "verdict": verdict, "statement_hash": statement_hash, "proof_ref": proof_ref, "lean_version": lean_version }).to_string();
    let created_at = laravel::now().timestamp();

    db::query!(
        "INSERT INTO evidence (id, finding_id, kind, hash, storage_ref, created_at, metadata)
         VALUES ({id}, {finding_id}, 'lean_proof', {hash}, {storage_ref}, {created_at}, {metadata})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

pub async fn lean_version(sandbox: &Sandbox) -> laravel::Result<String> {
    let cwd = laravel::config().app.base_path.join("proofs");
    let result = sandbox
        .run(
            &sandbox.toolchain.lean,
            &["--version"],
            &cwd,
            None,
            sandbox.toolchain.proof_timeout,
        )
        .await?
        .ensure_successful()?;

    Ok(result.output().trim().to_owned())
}
