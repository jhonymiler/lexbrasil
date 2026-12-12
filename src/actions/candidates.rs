//! Step 1 of the crossing (ADR-005; spec 03, Descoberta): typed candidate pairs over every provision in force,
//! without an LLM. Each kept pair becomes a `candidate` finding, published as not reviewed (ADR-009); nothing here claims a
//! conflict.

use laravel::db;
use lexbrasil_analysis::candidates::{self, Candidate, Limits, METHOD, Provision, Role};
use lexbrasil_domain::finding::FindingType;
use lexbrasil_domain::hash::{opaque_id, sha256_hex};
use serde_json::{Value, json};

#[derive(db::FromRow)]
struct Row {
    id: String,
    text: String,
    path: String,
    norm_id: String,
    norm_title: String,
}

#[derive(Debug, Default)]
pub struct CandidatesReport {
    pub run_id: String,
    pub counters: Value,
    pub stored: usize,
    pub existing: usize,
    /// Descriptions of the best kept pairs, best first within each type.
    pub top: Vec<String>,
}

/// `synthetic` picks the fixture norms instead of the real ones, so the same database never mixes both. Oldest norms
/// come first: of identical texts the detector keeps the first, which is the law amended rather than the amending one.
pub async fn find_candidates(synthetic: bool, limits: Limits) -> laravel::Result<CandidatesReport> {
    let rows = db::query!(
        "SELECT pv.id, pv.text, p.path, n.id AS norm_id, n.title AS norm_title
         FROM current_items ci
         JOIN provision_versions pv ON pv.id = ci.provision_version_id
         JOIN provisions p ON p.id = pv.provision_id
         JOIN norms n ON n.id = p.norm_id
         WHERE n.synthetic = {synthetic} AND NOT (
             -- Annual budget laws (LDO, LOA, PPA) bind only their own fiscal period: two years never apply together.
             coalesce(n.summary, '') LIKE '%diretrizes para a elabora%Lei Orçamentária%'
             OR coalesce(n.summary, '') LIKE '%diretrizes orçamentárias para%'
             OR coalesce(n.summary, '') LIKE '%Estima a receita e fixa a despesa%'
             OR coalesce(n.summary, '') LIKE '%Plano Plurianual%para o período%'
         )
         ORDER BY substr(n.canonical_key, instr(n.canonical_key, ';') - 10, 10), n.id, ci.position"
    )
    .select_as::<Row>()
    .await?;
    let provisions: Vec<Provision> = rows
        .iter()
        .map(|row| Provision {
            norm: &row.norm_id,
            path: &row.path,
            text: &row.text,
        })
        .collect();
    let outcome = candidates::find(&provisions, &limits);

    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    let input_hash = sha256_hex(json!([METHOD, limits, ids]).to_string());
    let scope = format!("{}:{METHOD}", if synthetic { "fixture" } else { "federal" });
    let started_at = laravel::now().timestamp();
    let run_id = opaque_id("run", &[&input_hash, &started_at.to_string()]);
    let tool_versions = json!({ "method": METHOD }).to_string();
    let limits_json = json!(limits).to_string();
    db::query!(
        "INSERT INTO analysis_runs (id, scope, tool_versions, input_hash, limits, status, counters, started_at)
         VALUES ({run_id}, {scope}, {tool_versions}, {input_hash}, {limits_json}, 'running', '{{}}', {started_at})"
    )
    .insert()
    .await?;

    let mut report = CandidatesReport {
        run_id: run_id.clone(),
        ..CandidatesReport::default()
    };
    for candidate in &outcome.candidates {
        let kind = kind_name(candidate.kind);
        let mut pair = [
            rows[candidate.sides[0].provision].id.as_str(),
            rows[candidate.sides[1].provision].id.as_str(),
        ];
        pair.sort_unstable();
        let fingerprint = opaque_id("fp", &[METHOD, kind, &pair.join(",")]);
        let finding_id = opaque_id("fd", &[&fingerprint]);
        let exists = db::query!("SELECT COUNT(*) FROM findings WHERE id = {finding_id}")
            .scalar::<i64>()
            .await?;
        if exists.unwrap_or(0) > 0 {
            // A finding keeps its first dossier and any review (C08).
            report.existing += 1;
            continue;
        }
        let description = describe(candidate, &rows);
        if report.top.len() < 15 {
            report.top.push(format!("[{kind}] {description}"));
        }
        let sides: Vec<Value> = candidate.sides.iter().map(|side| side_json(side, &rows)).collect();
        let scenario = json!({
            "method": METHOD,
            "description": description,
            "requires_human_review": true,
            "score": candidate.score,
            "sides": sides,
        })
        .to_string();
        db::query!(
            "INSERT INTO findings (id, fingerprint, type, logical_status, semantic_status, legal_status, publication, scenario, analysis_run_id)
             VALUES ({finding_id}, {fingerprint}, {kind}, 'candidate', 'draft', 'not_assessed', 'public_conditional', {scenario}, {run_id})"
        )
        .insert()
        .await?;
        report.stored += 1;
    }

    let mut counters = json!(outcome.counters);
    counters["stored"] = json!(report.stored);
    counters["existing"] = json!(report.existing);
    report.counters = counters.clone();
    let counters = counters.to_string();
    let finished_at = laravel::now().timestamp();
    db::query!(
        "UPDATE analysis_runs SET status = 'finished', counters = {counters}, finished_at = {finished_at} WHERE id = {run_id}"
    )
    .update()
    .await?;

    Ok(report)
}

fn side_json(side: &candidates::Side, rows: &[Row]) -> Value {
    let row = &rows[side.provision];
    json!({
        "provision_version_id": row.id,
        "norm_id": row.norm_id,
        "norm_title": row.norm_title,
        "path": row.path,
        "role": side.role,
        "excerpt": side.excerpt,
        "start": side.start,
        "end": side.end,
        "detail": side.detail,
        "header": side.header.map(|header| json!({
            "provision_version_id": rows[header].id,
            "path": rows[header].path,
            "text": rows[header].text,
        })),
    })
}

fn describe(candidate: &Candidate, rows: &[Row]) -> String {
    let [a, b] = &candidate.sides;
    let place = |side: &candidates::Side| {
        let row = &rows[side.provision];
        format!("{}, {}", row.norm_title, display_path(&row.path))
    };
    let detail = |side: &candidates::Side| side.detail.clone().unwrap_or_default();
    let score = format!("{:.2}", candidate.score).replace('.', ",");
    let what = match candidate.kind {
        FindingType::Direct => format!(
            "{} em {} e proibição em {}",
            if a.role == Role::Obligation {
                "Obrigação"
            } else {
                "Permissão"
            },
            place(a),
            place(b)
        ),
        FindingType::Numeric => format!(
            "Prazos diferentes: {} em {} e {} em {}",
            detail(a),
            place(a),
            detail(b),
            place(b)
        ),
        _ => format!(
            "Competência de {} ({}) e de {} ({})",
            detail(a),
            place(a),
            detail(b),
            place(b)
        ),
    };

    format!("{what}, sobre textos parecidos (similaridade {score}). Par lexical a ler, não conflito afirmado.")
}

/// `art:102/inc:I/ali:d` → `art. 102, I, d`.
fn display_path(path: &str) -> String {
    path.split('/')
        .map(|segment| match segment.split_once(':') {
            Some(("art", number)) => format!("art. {number}"),
            Some(("par", "unico")) => "parágrafo único".to_owned(),
            Some(("par", number)) => format!("§ {number}"),
            Some(("ite", number)) => format!("item {number}"),
            Some((_, value)) => value.to_owned(),
            None => segment.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn kind_name(kind: FindingType) -> &'static str {
    match kind {
        FindingType::Direct => "direct",
        FindingType::Numeric => "numeric",
        _ => "competence",
    }
}
