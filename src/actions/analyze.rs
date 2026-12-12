//! Runs the two-step SMT analysis for each candidate case (docs/specs/03-motor-logico.md, FR05).

use std::path::Path;
use std::time::Duration;

use laravel::db;
use laravel::process::ProcessTimedOut;
use laravel::time::ExactDuration;
use lexbrasil_analysis::smt::{self, Query, SolverOutput};
use lexbrasil_domain::finding::{CaseSpec, LogicalStatus, Scenario, SmtVerdict, logical_status};
use lexbrasil_domain::hash::opaque_id;
use lexbrasil_domain::ir::{Ontology, Rule};
use serde::Deserialize;
use serde_json::json;

use super::formalize::{CurrentRule, current_rules, load_ontology};
use super::{read_json, store_artifact};
use crate::services::sandbox::Sandbox;

#[derive(Deserialize)]
struct CasesFile {
    cases: Vec<CaseSpec>,
}

#[derive(Debug, Default)]
pub struct AnalyzeReport {
    pub run_id: String,
    pub findings: Vec<(String, LogicalStatus)>,
    pub skipped: Vec<String>,
}

pub async fn analyze_cases(dir: &Path, sandbox: &Sandbox) -> laravel::Result<AnalyzeReport> {
    let ontology = load_ontology(dir).await?;
    let file: CasesFile = read_json(&dir.join("cases.json"))?;
    let rules = current_rules().await?;
    let started_at = laravel::now().timestamp();
    let run_id = opaque_id("run", &[&started_at.to_string()]);
    let z3 = tool_version(sandbox).await?;
    let tool_versions = json!({ "z3": z3 }).to_string();
    let limits = json!({ "solver_timeout_s": Duration::from(sandbox.toolchain.solver_timeout).as_secs(), "sandbox_data_mb": sandbox.toolchain.data_mb }).to_string();
    let input_hash = lexbrasil_domain::hash::sha256_hex(serde_json::to_string(
        &file.cases.iter().map(|c| &c.id).collect::<Vec<_>>(),
    )?);

    db::query!(
        "INSERT INTO analysis_runs (id, scope, tool_versions, input_hash, limits, status, counters, started_at)
         VALUES ({run_id}, 'fixture:synthetic', {tool_versions}, {input_hash}, {limits}, 'running', '{{}}', {started_at})"
    )
    .insert()
    .await?;

    let mut report = AnalyzeReport {
        run_id: run_id.clone(),
        ..AnalyzeReport::default()
    };

    for case in &file.cases {
        case.validate(&ontology)?;

        let found: Vec<&CurrentRule> = case.rule_ids.iter().filter_map(|id| rules.get(id)).collect();
        if found.len() != case.rule_ids.len() {
            report.skipped.push(format!(
                "{}: regra ausente ou invalidada por nova versão do texto",
                case.id
            ));
            continue;
        }

        let status = analyze_case(case, &found, &ontology, sandbox, &run_id).await?;
        report.findings.push((case.id.clone(), status));
    }

    let counters = json!({ "findings": report.findings.len(), "skipped": report.skipped.len() }).to_string();
    let finished_at = laravel::now().timestamp();
    db::query!("UPDATE analysis_runs SET status = 'finished', counters = {counters}, finished_at = {finished_at} WHERE id = {run_id}")
        .update()
        .await?;

    Ok(report)
}

async fn analyze_case(
    case: &CaseSpec,
    found: &[&CurrentRule],
    ontology: &Ontology,
    sandbox: &Sandbox,
    run_id: &str,
) -> laravel::Result<LogicalStatus> {
    let rules: Vec<&Rule> = found.iter().map(|current| &current.rule).collect();
    let timeout = sandbox.toolchain.solver_timeout;

    let context = smt::context_query(ontology, &rules, case.scenario.as_ref(), case.as_of)?;
    let context_output = solve(sandbox, &context.script, timeout).await?;

    let mut compliance: Option<(Query, SolverOutput)> = None;
    let mut witness: Option<Scenario> = None;

    if context_output.verdict == SmtVerdict::Sat {
        let chosen = smt::witness(ontology, &context.facts, &context_output.values)?;
        let query = smt::compliance_query(ontology, &rules, &chosen, case.as_of)?;
        let output = solve(sandbox, &query.script, timeout).await?;
        compliance = Some((query, output));
        witness = Some(chosen);
    }

    let status = logical_status(
        &context_output.verdict,
        compliance.as_ref().map(|(_, output)| &output.verdict),
        None,
    );
    let hashes: Vec<String> = found.iter().map(|current| current.ir_hash.clone()).collect();
    let fingerprint = case.fingerprint(&hashes);
    let finding_id = opaque_id("fd", &[&fingerprint]);
    let scope = smt::scope(&rules, case.as_of);
    let solver_chosen: Vec<&String> = witness
        .iter()
        .flat_map(|w| w.keys())
        .filter(|fact| case.scenario.as_ref().is_none_or(|given| !given.contains_key(*fact)))
        .collect();
    let scenario = json!({
        "case_id": case.id,
        "description": case.description,
        "as_of": case.as_of,
        "scenario": case.scenario,
        "witness": witness,
        "solver_chosen": solver_chosen,
        "scope": scope,
    })
    .to_string();
    let kind = serde_json::to_value(case.kind)?.as_str().unwrap_or_default().to_owned();
    let status_text = serde_json::to_value(status)?.as_str().unwrap_or_default().to_owned();

    db::query!(
        "INSERT INTO findings (id, fingerprint, type, logical_status, semantic_status, legal_status, publication, scenario, analysis_run_id)
         VALUES ({finding_id}, {fingerprint}, {kind}, {status_text}, 'draft', 'not_assessed', 'private', {scenario}, {run_id})
         ON CONFLICT (id) DO UPDATE SET logical_status = excluded.logical_status, scenario = excluded.scenario,
             analysis_run_id = excluded.analysis_run_id"
    )
    .insert()
    .await?;

    for current in found {
        let rule_id = &current.rule.rule_id;
        let (role, premise) = if scope.normative.contains(rule_id) {
            ("normative", format!("rule_{rule_id}"))
        } else if scope.background.contains(rule_id) {
            ("background", format!("bg_{rule_id}"))
        } else if scope.out_of_force.contains(rule_id) {
            ("out_of_force", String::new())
        } else {
            ("not_modelled", String::new())
        };

        db::query!(
            "INSERT INTO finding_rules (finding_id, rule_id, role, premise_name) VALUES ({finding_id}, {current.id}, {role}, {premise})
             ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;
    }

    record_smt(&finding_id, "smt_context", &context, &context_output).await?;
    if let Some((query, output)) = &compliance {
        record_smt(&finding_id, "smt_compliance", query, output).await?;
    }

    Ok(status)
}

/// Runs Z3 on a script. Timeouts become `unknown`, never a verdict (Q08); a missing binary is an error.
pub async fn solve(sandbox: &Sandbox, script: &str, timeout: ExactDuration) -> laravel::Result<SolverOutput> {
    let soft = Duration::from(timeout);
    let soft_ms = format!("-t:{}", soft.as_millis());
    let base = laravel::config().app.base_path.clone();

    match sandbox
        .run(
            &sandbox.toolchain.z3,
            &["-in", &soft_ms],
            &base,
            Some(script),
            ExactDuration::from(soft * 2),
        )
        .await
    {
        Ok(result) => Ok(smt::parse_output(&result.output())),
        Err(error) if error.downcast_ref::<ProcessTimedOut>().is_some() => Ok(SolverOutput {
            verdict: SmtVerdict::Unknown {
                reason: "tempo esgotado no processo do solver".into(),
            },
            core: Vec::new(),
            values: Default::default(),
        }),
        Err(error) => Err(error),
    }
}

async fn record_smt(finding_id: &str, kind: &str, query: &Query, output: &SolverOutput) -> laravel::Result<()> {
    let document =
        serde_json::to_string_pretty(&json!({ "script": query.script, "premises": query.premises, "output": output }))?;
    let (storage_ref, hash) = store_artifact("evidence", "json", &document).await?;
    let id = opaque_id("ev", &[finding_id, kind, &hash]);
    let metadata = json!({ "verdict": output.verdict, "core": output.core }).to_string();
    let created_at = laravel::now().timestamp();

    db::query!(
        "INSERT INTO evidence (id, finding_id, kind, hash, storage_ref, created_at, metadata)
         VALUES ({id}, {finding_id}, {kind}, {hash}, {storage_ref}, {created_at}, {metadata})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

async fn tool_version(sandbox: &Sandbox) -> laravel::Result<String> {
    let base = laravel::config().app.base_path.clone();
    let result = sandbox
        .run(
            &sandbox.toolchain.z3,
            &["--version"],
            &base,
            None,
            sandbox.toolchain.solver_timeout,
        )
        .await?
        .ensure_successful()?;

    Ok(result.output().trim().to_owned())
}
