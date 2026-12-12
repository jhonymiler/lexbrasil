//! Pipeline commands called by the `scripts/` wrappers. Non-zero exit means a critical failure.

use std::path::PathBuf;

use laravel::console::{Console, command};
use laravel::container::Inject;
use lexbrasil_analysis::candidates::Limits;
use lexbrasil_domain::finding::ProofVerdict;
use lexbrasil_export::Mode;

use crate::actions::analyze::analyze_cases;
use crate::actions::candidates::find_candidates;
use crate::actions::collect::{FederalOptions, collect_compiled, collect_federal, reparse_federal};
use crate::actions::export::{ExportOptions, export_snapshot};
use crate::actions::formalize::formalize_fixture;
use crate::actions::ingest::collect_fixture;
use crate::actions::investigate::{InvestigateOptions, investigate, verdict_text};
use crate::actions::verify::verify_findings;
use crate::services::ai_gateway::AiGateway;
use crate::services::sandbox::Sandbox;

const FIXTURES: &str = "fixtures/synthetic";

fn fixtures(dir: Option<PathBuf>) -> PathBuf {
    dir.unwrap_or_else(|| laravel::config().app.base_path.join(FIXTURES))
}

/// Collect the documents of an inventory and store captures, versions and provisions.
#[command("lexbrasil:collect")]
#[allow(clippy::too_many_arguments)]
async fn collect(
    /// `fixture` (synthetic HTML) or `federal` (Senado inventory + normas.leg.br, norms in force only).
    #[arg(long, default_value = "fixture")]
    scope: String,
    /// Fixture directory (default: fixtures/synthetic).
    #[arg(long)]
    dir: Option<PathBuf>,
    /// Federal types, comma-separated: CON, ADCT, EMC, LCP, LEI, DEL, MPV, DEC.
    #[arg(long, default_value = "CON,ADCT,EMC,LCP,LEI")]
    types: String,
    /// First signature year of the Senado inventory.
    #[arg(long, default_value_t = 1988)]
    from: i32,
    /// Last signature year (default: current year).
    #[arg(long)]
    to: Option<i32>,
    /// Stop after this many norms fetched (stored, out of force or failed).
    #[arg(long)]
    limit: Option<usize>,
    /// Fetch again norms already captured.
    #[arg(long)]
    refresh: bool,
    /// Parse the stored federal captures again, without network.
    #[arg(long)]
    reparse: bool,
    /// Fill norms without text from the Senado's consolidated current-wording compilations (ADR-007).
    #[arg(long)]
    compiled: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    match scope.as_str() {
        "fixture" => {}
        "federal" if compiled => {
            let summary = collect_compiled(limit, refresh, |line| console.line(line)).await?;
            console.success(format!(
                "normas consultadas {}: {} com texto compilado, {} sem compilação na fonte, {} falhas",
                summary.listed, summary.stored, summary.without_text, summary.failed
            ));
            return Ok(0);
        }
        "federal" if reparse => {
            let summary = reparse_federal(|line| console.line(line)).await?;
            console.success(format!(
                "capturas {}: {} reprocessadas, {} fora de vigência, {} sem texto estruturado, {} falhas",
                summary.listed, summary.stored, summary.not_in_force, summary.without_text, summary.failed
            ));
            return Ok(0);
        }
        "federal" => {
            let options = FederalOptions {
                types: types.split(',').map(|kind| kind.trim().to_uppercase()).collect(),
                from,
                to: to.unwrap_or_else(|| laravel::now().year() as i32),
                limit,
                refresh,
            };
            let summary = collect_federal(&options, |line| console.line(line)).await?;
            console.success(format!(
                "inventário {}: {} gravadas, {} já coletadas, {} fora de vigência, {} sem texto estruturado, {} falhas",
                summary.listed,
                summary.stored,
                summary.already_collected,
                summary.not_in_force,
                summary.without_text,
                summary.failed
            ));
            return Ok(0);
        }
        other => {
            console.error(format!("escopo `{other}` não implementado; use fixture ou federal"));
            return Ok(2);
        }
    }

    for (key, report) in collect_fixture(&fixtures(dir)).await? {
        console.line(format!(
            "{key}: status {}, {} dispositivos, {} versões de norma e {} de dispositivo novas",
            report.status, report.provisions, report.norm_versions_created, report.provision_versions_created
        ));
        for diagnostic in report.diagnostics {
            console.warn(format!("  diagnóstico: {diagnostic}"));
        }
    }

    Ok(0)
}

/// Validate and store the formal rules (IR) of the fixture provider.
#[command("lexbrasil:formalize")]
async fn formalize(#[arg(long)] dir: Option<PathBuf>, console: &mut Console) -> laravel::Result<u8> {
    let report = formalize_fixture(&fixtures(dir)).await?;

    console.line(format!(
        "regras aceitas: {}, inalteradas: {}, rejeitadas: {}",
        report.accepted,
        report.unchanged,
        report.rejected.len()
    ));
    for rejected in report.rejected {
        console.warn(format!("  rejeitada: {rejected}"));
    }

    Ok(0)
}

/// Run the SMT analysis of the candidate cases in the sandbox.
#[command("lexbrasil:analyze")]
async fn analyze(
    #[arg(long)] dir: Option<PathBuf>,
    /// `fixture` (synthetic cases through Z3 and Lean), `federal` (typed candidate pairs over the provisions in force) or
    /// `fixture-candidates` (the same pairs over the synthetic norms, for the demo).
    #[arg(long, default_value = "fixture")]
    scope: String,
    /// Minimum TF-IDF cosine between the two clauses of a candidate.
    #[arg(long, default_value_t = 0.5)]
    min_score: f64,
    #[arg(long, default_value_t = 200)] per_type: usize,
    #[arg(long, default_value_t = 3)] per_provision: usize,
    #[arg(long, default_value_t = 3)] per_norm_pair: usize,
    console: &mut Console,
    sandbox: Inject<Sandbox>,
) -> laravel::Result<u8> {
    if scope == "federal" || scope == "fixture-candidates" {
        let limits = Limits {
            min_score,
            per_type,
            per_provision,
            per_norm_pair,
        };
        let report = find_candidates(scope == "fixture-candidates", limits).await?;
        console.line(format!("execução {}", report.run_id));
        console.line(format!("contadores {}", report.counters));
        console.line(format!(
            "{} candidatos novos publicados como não revisados, {} já existiam",
            report.stored, report.existing
        ));
        for line in report.top {
            console.line(format!("  {line}"));
        }
        return Ok(0);
    }
    let report = analyze_cases(&fixtures(dir), &sandbox).await?;

    console.line(format!("execução {}", report.run_id));
    for (case, status) in report.findings {
        console.line(format!(
            "  {case}: {}",
            serde_json::to_value(status)?.as_str().unwrap_or_default()
        ));
    }
    for skipped in report.skipped {
        console.warn(format!("  ignorado: {skipped}"));
    }

    Ok(0)
}

/// Look for possible divergences with the AI agents (ADR-005). Findings are published as not reviewed (ADR-009).
#[command("lexbrasil:investigate")]
async fn investigate_command(
    /// Seed provisions, `canonical_key#path`, comma-separated.
    #[arg(long)]
    seed: Option<String>,
    /// Random in-force provisions to use as seeds as well.
    #[arg(long, default_value_t = 0)]
    sample: usize,
    /// Lexical neighbours given to the investigator per seed.
    #[arg(long, default_value_t = 8)]
    candidates: usize,
    console: &mut Console,
    gateway: Inject<AiGateway>,
) -> laravel::Result<u8> {
    let options = InvestigateOptions {
        seeds: seed
            .iter()
            .flat_map(|seeds| seeds.split(','))
            .map(|seed| seed.trim().to_owned())
            .filter(|seed| !seed.is_empty())
            .collect(),
        sample,
        candidates,
    };
    if options.seeds.is_empty() && sample == 0 {
        console.error("informe --seed CHAVE#CAMINHO ou --sample N");
        return Ok(2);
    }
    console.line(format!(
        "modelo {} em {}",
        gateway.config.model, gateway.config.base_url
    ));

    let report = investigate(&gateway, &options, |line| console.line(line)).await?;

    for (finding, verdict, summary) in &report.findings {
        console.line(format!("{finding} [{}]: {summary}", verdict_text(*verdict)));
    }
    for failed in &report.failed {
        console.warn(format!("falha: {failed}"));
    }
    console.success(format!(
        "{} investigações, {} já respondidas, {} hipóteses registradas (privadas), {} descartadas pela conferência de citações, {} falhas; {} chamadas ao modelo, {} tokens informados",
        report.runs.len(),
        report.cached.len(),
        report.findings.len(),
        report.rejected.len(),
        report.failed.len(),
        report.calls,
        report.tokens
    ));

    Ok(u8::from(
        report.runs.is_empty() && report.cached.is_empty() && !report.failed.is_empty(),
    ))
}

/// Generate, audit and check the Lean proofs of the SMT-unsat findings.
#[command("lexbrasil:verify")]
async fn verify(
    #[arg(long)] dir: Option<PathBuf>,
    console: &mut Console,
    sandbox: Inject<Sandbox>,
) -> laravel::Result<u8> {
    let report = verify_findings(&fixtures(dir), &sandbox).await?;

    for (finding, status, verdict) in report.results {
        let detail = match verdict {
            ProofVerdict::Verified { axioms } => format!("axiomas: [{}]", axioms.join(", ")),
            ProofVerdict::Rejected { reason } => format!("rejeitada: {reason}"),
        };
        console.line(format!(
            "{finding}: {} ({detail})",
            serde_json::to_value(status)?.as_str().unwrap_or_default()
        ));
    }

    Ok(0)
}

/// Publish the static snapshot read by the public site.
#[command("lexbrasil:export")]
async fn export(
    /// `demo` (fixtures, marked) or `production` (refuses synthetic data).
    #[arg(long)]
    mode: String,
    /// Site data directory (default: frontend/public/data, or frontend/demo/data for demo, kept apart from production).
    #[arg(long)]
    output: Option<PathBuf>,
    /// Reference date of the analysis, YYYY-MM-DD (default: today).
    #[arg(long)]
    as_of: Option<String>,
    /// Remove snapshots not referenced by the new manifest.
    #[arg(long)]
    prune: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mode = match mode.as_str() {
        "demo" => Mode::Demo,
        "production" => Mode::Production,
        other => {
            console.error(format!("modo `{other}` inválido; use demo ou production"));
            return Ok(2);
        }
    };
    let default = if mode == Mode::Demo {
        "frontend/demo/data"
    } else {
        "frontend/public/data"
    };
    let output = output.unwrap_or_else(|| laravel::config().app.base_path.join(default));
    let as_of = as_of.unwrap_or_else(|| laravel::now().date().to_string());

    let manifest = export_snapshot(ExportOptions {
        mode,
        output,
        as_of,
        prune,
    })
    .await?;
    console.success(format!(
        "snapshot {} publicado com {} arquivos",
        manifest.snapshot_id, manifest.asset_count
    ));

    Ok(0)
}
