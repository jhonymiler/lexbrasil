//! Builds the public static snapshot from the research database (docs/specs/04-dados.md, FR08–FR12).

use std::collections::BTreeMap;
use std::path::PathBuf;

use laravel::db;
use lexbrasil_domain::ir::IR_VERSION;
use lexbrasil_export::search::{SearchDoc, snippet};
use lexbrasil_export::{Asset, Coverage, Manifest, Mode, SnapshotMeta, Stage, publish};
use serde::Serialize;
use serde_json::{Value, json};

use super::formalize::current_rules;

pub struct ExportOptions {
    pub mode: Mode,
    pub output: PathBuf,
    pub as_of: String,
    pub prune: bool,
}

#[derive(db::FromRow, Serialize)]
struct NormRow {
    id: String,
    canonical_key: String,
    #[db(rename = "type")]
    #[serde(rename = "type")]
    kind: String,
    number: Option<String>,
    title: String,
    authority: String,
    jurisdiction: String,
    urn: Option<String>,
    synthetic: bool,
    summary: Option<String>,
    #[serde(skip)]
    metadata: Option<String>,
}

#[derive(db::FromRow, Serialize)]
struct VersionRow {
    id: String,
    norm_id: String,
    text_hash: String,
    publication_date: Option<String>,
    effect: String,
    last_seen_at: String,
    url: String,
    fetched_at: String,
    bytes_hash: Option<String>,
    encoding: Option<String>,
}

#[derive(db::FromRow)]
struct ProvisionRow {
    norm_id: String,
    norm_version_id: String,
    id: String,
    path: String,
    label: String,
    text: String,
    hash: String,
    validity: String,
    notes: String,
    source_locator: String,
}

/// Any version of a provision, current or not: the history shown next to the current text.
#[derive(db::FromRow)]
struct HistoryRow {
    norm_id: String,
    path: String,
    id: String,
    label: String,
    text: String,
    validity: String,
    notes: String,
    source_locator: String,
}

#[derive(db::FromRow)]
struct FindingRow {
    id: String,
    fingerprint: String,
    #[db(rename = "type")]
    kind: String,
    logical_status: String,
    semantic_status: String,
    legal_status: String,
    publication: String,
    scenario: String,
    /// Day of the run that produced the finding: the reference date of a candidate, whose scenario has none.
    run_date: Option<String>,
}

#[derive(db::FromRow)]
struct FindingRuleRow {
    formal_rule_id: String,
    role: String,
    premise_name: String,
    ir_json: String,
    provision_version_id: String,
    path: String,
    label: String,
    text: String,
    hash: String,
    norm_id: String,
    norm_title: String,
}

#[derive(db::FromRow)]
struct EvidenceRow {
    kind: String,
    hash: String,
    storage_ref: String,
    metadata: String,
}

#[derive(db::FromRow)]
struct DiagnosticRow {
    url: String,
    status: i64,
    diagnostic: Option<String>,
}

pub async fn export_snapshot(options: ExportOptions) -> laravel::Result<Manifest> {
    let norms = db::query!("SELECT id, canonical_key, type, number, title, authority, jurisdiction, urn, synthetic, summary, metadata FROM norms ORDER BY canonical_key")
        .select_as::<NormRow>()
        .await?;

    if options.mode == Mode::Production && norms.iter().any(|norm| norm.synthetic) {
        return Err(laravel::Error::msg(
            "modo production recusa dados sintéticos (fixtures); use --mode demo",
        ));
    }

    let versions = db::query!(
        "SELECT nv.id, nv.norm_id, nv.text_hash, nv.publication_date, nv.effect, nv.last_seen_at, c.url, c.fetched_at, c.bytes_hash, c.encoding
         FROM norm_versions nv JOIN captures c ON c.id = nv.capture_id ORDER BY nv.norm_id, nv.last_seen_at"
    )
    .select_as::<VersionRow>()
    .await?;
    let provisions = db::query!(
        "SELECT ci.norm_id, ci.norm_version_id, pv.id, p.path, pv.label, pv.text, pv.hash, pv.validity, pv.notes, pv.source_locator
         FROM current_items ci
         JOIN provision_versions pv ON pv.id = ci.provision_version_id
         JOIN provisions p ON p.id = pv.provision_id
         ORDER BY ci.norm_id, ci.position"
    )
    .select_as::<ProvisionRow>()
    .await?;
    let history = db::query!(
        "SELECT p.norm_id, p.path, pv.id, pv.label, pv.text, pv.validity, pv.notes, pv.source_locator
         FROM provision_versions pv JOIN provisions p ON p.id = pv.provision_id ORDER BY p.norm_id, p.path"
    )
    .select_as::<HistoryRow>()
    .await?;
    let rules = current_rules().await?;
    let findings = load_findings(options.mode).await?;
    // Out-of-force norms are a scope decision, not a failure; they are counted apart.
    let diagnostics = db::query!(
        "SELECT url, status, diagnostic FROM captures c
         WHERE (status <> 200 OR diagnostic IS NOT NULL) AND COALESCE(diagnostic, '') NOT LIKE 'norma fora de vigência%'
           AND c.id = (SELECT latest.id FROM captures latest WHERE latest.url = c.url ORDER BY latest.fetched_at DESC, latest.id DESC LIMIT 1)
         ORDER BY url"
    )
    .select_as::<DiagnosticRow>()
    .await?;

    let not_in_force =
        db::query!("SELECT COUNT(DISTINCT url) FROM captures WHERE diagnostic LIKE 'norma fora de vigência%'")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

    let mut assets = Vec::new();
    let mut search_docs = Vec::new();
    let mut rules_by_version: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for current in rules.values() {
        rules_by_version
            .entry(&current.rule.provision_version_id)
            .or_default()
            .push(json!({
                "rule_id": current.rule.rule_id, "formal_rule_id": current.id, "modality": current.rule.modality,
            }));
    }

    let mut findings_by_version: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut summaries: Vec<((u8, u8, i64), Value)> = Vec::new();

    for finding in &findings {
        let (dossier, summary, proof) = dossier(finding).await?;
        let cited = dossier["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|rule| &rule["provision"]["version_id"])
            .chain(
                dossier["candidate"]["sides"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|side| &side["provision_version_id"]),
            );
        for version in cited {
            if let Some(id) = version.as_str() {
                findings_by_version
                    .entry(id.to_owned())
                    .or_default()
                    .push(finding.id.clone());
            }
        }
        if let Some(proof) = proof {
            assets.push(Asset {
                path: format!("proofs/{}.lean", finding.id),
                content: proof.into_bytes(),
                media_type: "text/plain",
            });
        }
        assets.push(Asset::json(format!("findings/{}.json", finding.id), &dossier));
        summaries.push((strength(&dossier), summary));
    }
    // Lists open on the strongest evidence: proofs and solver results, then candidates (ADR-009).
    summaries.sort_by_key(|(key, _)| *key);
    let summaries: Vec<Value> = summaries.into_iter().map(|(_, summary)| summary).collect();

    let mut versions_by_norm: BTreeMap<&str, Vec<&VersionRow>> = BTreeMap::new();
    for version in &versions {
        versions_by_norm.entry(&version.norm_id).or_default().push(version);
    }
    let mut provisions_by_norm: BTreeMap<&str, Vec<&ProvisionRow>> = BTreeMap::new();
    for provision in &provisions {
        provisions_by_norm
            .entry(&provision.norm_id)
            .or_default()
            .push(provision);
    }
    let mut history_by_path: BTreeMap<(&str, &str), Vec<&HistoryRow>> = BTreeMap::new();
    for row in &history {
        history_by_path.entry((&row.norm_id, &row.path)).or_default().push(row);
    }

    let mut norm_index = Vec::new();
    let mut with_text = 0;

    for norm in &norms {
        let norm_versions = versions_by_norm.remove(norm.id.as_str()).unwrap_or_default();
        let current = provisions_by_norm.remove(norm.id.as_str()).unwrap_or_default();
        with_text += usize::from(!current.is_empty());
        let items: Vec<Value> = current
            .iter()
            .map(|provision| {
                let locator = parse(&provision.source_locator);
                let context: Vec<&str> =
                    locator["context"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                search_docs.push(SearchDoc {
                    norm_id: norm.id.clone(),
                    path: provision.path.clone(),
                    label: provision.label.clone(),
                    norm_title: norm.title.clone(),
                    snippet: snippet(&provision.text),
                    fields: vec![
                        (provision.label.clone(), 2),
                        (provision.text.clone(), 1),
                        (norm.title.clone(), 1),
                        (context.join(" "), 1),
                    ],
                });
                let mut history: Vec<Value> = history_by_path
                    .get(&(norm.id.as_str(), provision.path.as_str()))
                    .into_iter()
                    .flatten()
                    .filter(|row| row.id != provision.id)
                    .map(|row| {
                        json!({ "version_id": row.id, "label": row.label, "text": row.text, "validity": parse(&row.validity),
                                "notes": parse(&row.notes), "source_locator": parse(&row.source_locator) })
                    })
                    .collect();
                history.sort_by(|a, b| a["validity"]["start"].as_str().cmp(&b["validity"]["start"].as_str()));
                json!({
                    "version_id": provision.id, "path": provision.path, "label": provision.label, "text": provision.text,
                    "hash": provision.hash, "validity": parse(&provision.validity), "notes": parse(&provision.notes),
                    "source_locator": locator,
                    "formal_rules": rules_by_version.get(provision.id.as_str()).cloned().unwrap_or_default(),
                    "findings": findings_by_version.get(&provision.id).cloned().unwrap_or_default(),
                    "history": history,
                })
            })
            .collect();
        let current_version = current.first().map(|provision| &provision.norm_version_id);
        let versions_json: Vec<Value> = norm_versions
            .iter()
            .map(|version| {
                let mut value = serde_json::to_value(version).expect("version serializes");
                value["effect"] = parse(&version.effect);
                value["current"] = json!(Some(&version.id) == current_version);
                value
            })
            .collect();
        // Distinct: one finding usually cites several provisions of the same norm.
        let finding_count = items
            .iter()
            .flat_map(|item| {
                item["findings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            })
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let metadata = norm.metadata.as_deref().map(parse).unwrap_or(Value::Null);

        norm_index.push(json!({
            "id": norm.id, "canonical_key": norm.canonical_key, "title": norm.title, "type": norm.kind, "number": norm.number,
            "jurisdiction": norm.jurisdiction, "synthetic": norm.synthetic, "versions": norm_versions.len(),
            "provisions": items.len(), "findings": finding_count,
            "summary": norm.summary.as_deref().map(snippet_long),
            "signed_on": metadata["signed_on"], "classes": metadata["classes"], "keywords": metadata["keywords"],
            "alternate_names": metadata["alternate_names"],
        }));
        assets.push(Asset::json(
            format!("norms/{}.json", norm.id),
            &json!({ "norm": norm, "metadata": metadata, "versions": versions_json, "current_version_id": current_version, "provisions": items }),
        ));
    }

    let coverage = coverage(&findings).await?;
    let mut by_status: BTreeMap<&str, usize> = BTreeMap::new();
    for finding in &findings {
        *by_status.entry(finding.logical_status.as_str()).or_default() += 1;
    }
    let scope = match options.mode {
        Mode::Demo => "Demonstração com fixtures sintéticos — não é legislação brasileira",
        Mode::Production => "Produção",
    };
    let overview = json!({
        "mode": options.mode, "as_of": options.as_of, "scope": scope,
        "counts": {
            "norms": norms.len(), "norms_with_text": with_text, "not_in_force": not_in_force,
            "provisions": provisions.len(), "provision_versions": history.len(), "formal_rules": rules.len(),
            "findings": findings.len(), "by_logical_status": by_status,
            "verified": findings.iter().filter(|finding| finding.logical_status == "proof_verified").count(),
        },
        "coverage": coverage,
        "diagnostics_total": diagnostics.len(),
        "diagnostics": diagnostics.iter().take(MAX_DIAGNOSTICS).map(|row| json!({ "url": row.url, "status": row.status, "message": row.diagnostic })).collect::<Vec<_>>(),
        "sources": sources().await?,
        "findings": summaries,
    });

    let (stats, graph) = insights(&norms, &norm_index, &history);
    assets.push(Asset::json("stats.json", &stats));
    assets.push(Asset::json("graph.json", &graph));
    assets.push(Asset::json("overview.json", &overview));
    assets.push(Asset::json("norms/index-all.json", &norm_index));
    assets.push(Asset::json("findings/index-all.json", &overview["findings"]));
    assets.extend(
        lexbrasil_export::search::build(&search_docs)
            .into_iter()
            .map(|(path, value)| Asset::json(path, &value)),
    );

    let meta = SnapshotMeta {
        mode: options.mode,
        as_of: options.as_of,
        generated_at: laravel::now().timestamp().to_string(),
        scope: scope.to_owned(),
        coverage,
        tool_versions: tool_versions().await?,
    };

    let output = options.output.clone();
    let manifest = tokio::task::spawn_blocking(move || publish(&output, meta, assets))
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))??;

    if options.prune {
        lexbrasil_export::prune(&options.output, &manifest)?;
    }

    Ok(manifest)
}

async fn load_findings(mode: Mode) -> laravel::Result<Vec<FindingRow>> {
    let findings = db::query!(
        "SELECT f.id, f.fingerprint, f.type, f.logical_status, f.semantic_status, f.legal_status, f.publication, f.scenario,
                substr(r.started_at, 1, 10) AS run_date
         FROM findings f LEFT JOIN analysis_runs r ON r.id = f.analysis_run_id ORDER BY f.id"
    )
    .select_as::<FindingRow>()
    .await?;

    // Production publishes only findings released by the editorial rule; demo shows all, each with its state.
    Ok(findings
        .into_iter()
        .filter(|finding| {
            mode == Mode::Demo || matches!(finding.publication.as_str(), "public_conditional" | "public_reviewed")
        })
        .collect())
}

/// The dossier (FR10), its summary row, and the Lean source when the proof state is coherent with it.
async fn dossier(finding: &FindingRow) -> laravel::Result<(Value, Value, Option<String>)> {
    let scenario = parse(&finding.scenario);
    let rules = db::query!(
        "SELECT fr.id AS formal_rule_id, frs.role, frs.premise_name, fr.ir_json, pv.id AS provision_version_id, p.path, pv.label, pv.text,
                pv.hash, n.id AS norm_id, n.title AS norm_title
         FROM finding_rules frs
         JOIN formal_rules fr ON fr.id = frs.rule_id
         JOIN provision_versions pv ON pv.id = fr.provision_version_id
         JOIN provisions p ON p.id = pv.provision_id
         JOIN norms n ON n.id = p.norm_id
         WHERE frs.finding_id = {finding.id}
         ORDER BY fr.rule_id"
    )
    .select_as::<FindingRuleRow>()
    .await?;
    let evidence = db::query!(
        "SELECT kind, hash, storage_ref, metadata FROM evidence WHERE finding_id = {finding.id} ORDER BY created_at DESC, id DESC"
    )
    .select_as::<EvidenceRow>()
    .await?;

    let latest = |kind: &str| evidence.iter().find(|row| row.kind == kind);
    let mut smt = json!({});
    for kind in ["smt_context", "smt_compliance"] {
        if let Some(row) = latest(kind) {
            let mut document = parse(&read_storage(&row.storage_ref).await?);
            document["sha256"] = json!(row.hash);
            smt[kind.trim_start_matches("smt_")] = document;
        }
    }

    let proof_state = matches!(finding.logical_status.as_str(), "proof_verified" | "proof_failed");
    let (proof, proof_source) = match latest("lean_proof").filter(|_| proof_state) {
        Some(row) => {
            let metadata = parse(&row.metadata);
            let source = match metadata["proof_ref"].as_str() {
                Some(proof_ref) => Some(read_storage(proof_ref).await?),
                None => None,
            };
            let file = source.as_ref().map(|_| format!("proofs/{}.lean", finding.id));
            (
                json!({ "verdict": metadata["verdict"], "statement_hash": metadata["statement_hash"], "lean_version": metadata["lean_version"], "file": file, "evidence_sha256": row.hash }),
                source,
            )
        }
        None => (Value::Null, None),
    };

    let rules_json: Vec<Value> = rules
        .iter()
        .map(|rule| {
            json!({
                "formal_rule_id": rule.formal_rule_id, "role": rule.role, "premise_name": rule.premise_name, "ir": parse(&rule.ir_json),
                "provision": { "version_id": rule.provision_version_id, "path": rule.path, "label": rule.label, "text": rule.text,
                               "hash": rule.hash, "norm_id": rule.norm_id, "norm_title": rule.norm_title },
            })
        })
        .collect();

    let title = scenario["description"].as_str().unwrap_or(&finding.id).to_owned();
    let as_of = match &scenario["as_of"] {
        Value::Null => json!(finding.run_date),
        date => date.clone(),
    };
    let candidate = if rules.is_empty() {
        candidate(&scenario)
    } else {
        Value::Null
    };
    let norms: Vec<&str> = {
        let mut titles: Vec<&str> = rules.iter().map(|rule| rule.norm_title.as_str()).collect();
        titles.extend(
            candidate["sides"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|side| side["norm_title"].as_str()),
        );
        let mut seen = std::collections::BTreeSet::new();
        titles.retain(|title| seen.insert(*title));
        titles
    };
    let summary = json!({
        "id": finding.id, "title": title, "type": finding.kind, "logical_status": finding.logical_status,
        "semantic_status": finding.semantic_status, "legal_status": finding.legal_status, "publication": finding.publication,
        "as_of": as_of, "norms": norms,
    });

    let dossier = json!({
        "id": finding.id, "fingerprint": finding.fingerprint, "title": title, "type": finding.kind,
        "logical_status": finding.logical_status, "semantic_status": finding.semantic_status,
        "legal_status": finding.legal_status, "publication": finding.publication,
        "as_of": as_of, "scenario": scenario["scenario"], "witness": scenario["witness"],
        "solver_chosen": if scenario["solver_chosen"].is_null() { json!([]) } else { scenario["solver_chosen"].clone() },
        "scope": if scenario["scope"].is_null() { json!({ "normative": [], "background": [], "out_of_force": [], "assumed_in_force": [], "not_modelled": [] }) } else { scenario["scope"].clone() },
        "rules": rules_json, "smt": smt, "proof": proof, "reviews": [],
        "limitations": limitations(finding, &scenario, !candidate.is_null()),
        "candidate": candidate,
    });

    Ok((dossier, summary, proof_source))
}

/// Sort key, strongest first: logical state, then for candidates an AI hypothesis the challenger did not refute,
/// lexical pairs, and refuted hypotheses last; then the lexical score.
fn strength(dossier: &Value) -> (u8, u8, i64) {
    let state = match dossier["logical_status"].as_str().unwrap_or_default() {
        "proof_verified" => 0,
        "smt_unsat" => 1,
        "proof_failed" => 2,
        "unknown" => 3,
        "satisfiable_in_scope" => 4,
        "context_infeasible" => 5,
        _ => 6,
    };
    let candidate = &dossier["candidate"];
    let kind = match candidate["challenge"]["verdict"].as_str() {
        Some("refuted") => 2,
        Some(_) => 0,
        None => 1,
    };
    let score = (candidate["score"].as_f64().unwrap_or(0.0) * 1000.0) as i64;

    (state, kind, -score)
}

/// A finding without formal rules (ADR-009): the method, the cited provisions and, for an AI hypothesis, the
/// challenger's verdict. Lexical pairs keep `sides`; AI hypotheses keep checked `citations`.
fn candidate(scenario: &Value) -> Value {
    let Some(method) = scenario["method"].as_str() else {
        return Value::Null;
    };
    let offset = |side: &Value, key: &str| side.get(key).or_else(|| side.get(format!("{key}_offset"))).cloned();
    let sides: Vec<Value> = scenario["sides"]
        .as_array()
        .or_else(|| scenario["citations"].as_array())
        .into_iter()
        .flatten()
        .map(|side| {
            json!({
                "provision_version_id": side["provision_version_id"], "norm_id": side["norm_id"],
                "norm_title": side["norm_title"], "path": side["path"], "label": side["label"], "role": side["role"],
                "excerpt": side["excerpt"], "start": offset(side, "start"), "end": offset(side, "end"),
            })
        })
        .collect();
    let challenge = &scenario["challenge"];

    json!({
        "method": method, "description": scenario["description"], "score": scenario["score"], "sides": sides,
        "hypothesis": scenario.get("hypothesis"), "model": scenario.get("model"),
        "challenge": (!challenge.is_null()).then(|| json!({ "verdict": challenge["verdict"], "summary": challenge["summary"] })),
    })
}

/// What the result does not establish (C02, C03): always shown with the dossier.
fn limitations(finding: &FindingRow, scenario: &Value, candidate: bool) -> Vec<String> {
    let list = |key: &str| -> Vec<String> {
        scenario["scope"][key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    let mut notes = Vec::new();
    if candidate {
        notes.push(
            "Possível divergência ainda não revisada por pessoa: não é conclusão de conflito, ilegalidade ou inconstitucionalidade.".to_owned(),
        );
        notes.push("Sem representação formal: o par não passou por solver nem por prova.".to_owned());
        let method = scenario["method"].as_str().unwrap_or_default();
        if method.starts_with("lexical-candidates") {
            notes.push(
                "Encontrado por semelhança de texto e por palavras de obrigação, proibição, prazo ou competência; a maioria dos pares assim encontrados não é conflito.".to_owned(),
            );
        } else if method.starts_with("ai-investigation") {
            notes.push(format!(
                "Hipótese e contestação escritas por modelo de IA ({}); só as citações foram conferidas contra o texto, não o raciocínio.",
                scenario["model"].as_str().unwrap_or("modelo não registrado")
            ));
        }
    }
    notes.push(
        "Uma prova Lean certifica a impossibilidade de cumprimento simultâneo sob as premissas formais declaradas; não certifica a tradução jurídica, a constitucionalidade nem a aplicação concreta.".to_owned(),
    );

    if finding.semantic_status != "reviewed" && !candidate {
        notes.push(
            "A representação formal (IR) não foi revisada por jurista: é uma hipótese metodológica condicional.".into(),
        );
    }
    if !list("assumed_in_force").is_empty() {
        notes.push(format!(
            "Vigência desconhecida na data analisada, assumida para a análise: {}.",
            list("assumed_in_force").join(", ")
        ));
    }
    if !list("out_of_force").is_empty() {
        notes.push(format!(
            "Fora de vigência na data analisada e excluídas: {}.",
            list("out_of_force").join(", ")
        ));
    }
    if !list("not_modelled").is_empty() {
        notes.push(format!(
            "Não impõem restrição neste fragmento (permissões ou não suportadas): {}.",
            list("not_modelled").join(", ")
        ));
    }
    let chosen: Vec<&str> = scenario["solver_chosen"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !chosen.is_empty() {
        notes.push(format!(
            "Fatos não fixados pelo caso foram escolhidos pelo solver como testemunha: {}.",
            chosen.join(", ")
        ));
    }
    if finding.logical_status == "satisfiable_in_scope" {
        notes.push(
            "Satisfatível apenas no contexto analisado; não prova ausência de conflito em outros contextos.".into(),
        );
    }

    notes
}

async fn coverage(findings: &[FindingRow]) -> laravel::Result<Vec<Coverage>> {
    let count = |n: Option<i64>| n.unwrap_or(0).max(0) as u64;
    let attempted = count(
        db::query!("SELECT COUNT(DISTINCT url) FROM captures")
            .scalar::<i64>()
            .await?,
    );
    let collected = count(
        db::query!("SELECT COUNT(DISTINCT c.url) FROM captures c JOIN norm_versions nv ON nv.capture_id = c.id")
            .scalar::<i64>()
            .await?,
    );
    let provisions = count(db::query!("SELECT COUNT(*) FROM current_items").scalar::<i64>().await?);
    let formalized = count(
        db::query!(
            "SELECT COUNT(DISTINCT ci.provision_version_id) FROM current_items ci
             JOIN formal_rules fr ON fr.provision_version_id = ci.provision_version_id"
        )
        .scalar::<i64>()
        .await?,
    );
    let total = findings.len() as u64;
    let determined = findings
        .iter()
        .filter(|finding| !matches!(finding.logical_status.as_str(), "candidate" | "unknown"))
        .count() as u64;
    let reviewed = findings
        .iter()
        .filter(|finding| finding.semantic_status == "reviewed")
        .count() as u64;

    Ok(vec![
        Coverage {
            stage: Stage::Collection,
            completed: collected,
            total: Some(attempted),
            unit: "documentos do inventário".into(),
        },
        Coverage {
            stage: Stage::Formalization,
            completed: formalized,
            total: Some(provisions),
            unit: "dispositivos vigentes extraídos".into(),
        },
        Coverage {
            stage: Stage::Analysis,
            completed: determined,
            total: Some(total),
            unit: "candidatos com resultado determinado".into(),
        },
        Coverage {
            stage: Stage::Review,
            completed: reviewed,
            total: Some(total),
            unit: "achados com revisão semântica".into(),
        },
    ])
}

async fn tool_versions() -> laravel::Result<BTreeMap<String, String>> {
    let mut versions = BTreeMap::from([
        ("lexbrasil".to_owned(), env!("CARGO_PKG_VERSION").to_owned()),
        ("laravel-rust".to_owned(), laravel::VERSION.to_owned()),
        ("ir".to_owned(), IR_VERSION.to_owned()),
    ]);

    let z3 = db::query!("SELECT tool_versions FROM analysis_runs ORDER BY started_at DESC LIMIT 1")
        .scalar::<String>()
        .await?;
    if let Some(version) = z3
        .as_deref()
        .map(parse)
        .and_then(|value| value["z3"].as_str().map(str::to_owned))
    {
        versions.insert("z3".into(), version);
    }
    let lean = db::query!("SELECT metadata FROM evidence WHERE kind = 'lean_proof' ORDER BY created_at DESC LIMIT 1")
        .scalar::<String>()
        .await?;
    if let Some(version) = lean
        .as_deref()
        .map(parse)
        .and_then(|value| value["lean_version"].as_str().map(str::to_owned))
    {
        versions.insert("lean".into(), version);
    }
    if let Some(ontology) = db::query!("SELECT ontology_version FROM concepts ORDER BY ontology_version DESC LIMIT 1")
        .scalar::<String>()
        .await?
    {
        versions.insert("ontology".into(), ontology);
    }

    Ok(versions)
}

async fn read_storage(storage_ref: &str) -> laravel::Result<String> {
    let path = laravel::config().app.storage_path(format!("app/{storage_ref}"));

    Ok(tokio::fs::read_to_string(path).await?)
}

const MAX_DIAGNOSTICS: usize = 200;

fn snippet_long(text: &str) -> String {
    match text.char_indices().nth(400) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

#[derive(db::FromRow, Serialize)]
struct SourceRow {
    id: String,
    authority: String,
    base_url: String,
    adapter_version: String,
}

async fn sources() -> laravel::Result<Vec<SourceRow>> {
    db::query!("SELECT id, authority, base_url, adapter_version FROM sources ORDER BY id")
        .select_as::<SourceRow>()
        .await
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

const MAX_LISTED: usize = 40;

/// One version of a provision with its parsed source locator and validity.
type ParsedVersion<'a> = (&'a HistoryRow, Value, Value);

/// Year of a canonical key (`urn:lex:br:federal:lei:1990-07-13;8069` → `1990`).
fn key_year(key: &str) -> Option<&str> {
    let date = key.split(':').nth(5)?;
    date.get(..4).filter(|year| year.bytes().all(|b| b.is_ascii_digit()))
}

/// Norm type of a canonical key (`…:emenda.constitucional:…` → `emenda.constitucional`).
fn key_type(key: &str) -> &str {
    key.split(':').nth(4).unwrap_or("desconhecido")
}

/// Aggregates for the observatory panels, all derived from collected text: inventory by type and year,
/// text changes per year, most amended and most recently changed provisions, and the amendment graph
/// (an edge means "this norm gave the wording of provisions of that norm", per the source's `by`).
fn insights(norms: &[NormRow], index: &[Value], history: &[HistoryRow]) -> (Value, Value) {
    let titles: BTreeMap<&str, &NormRow> = norms.iter().map(|norm| (norm.id.as_str(), norm)).collect();
    let ids: BTreeMap<&str, &str> = norms
        .iter()
        .map(|norm| (norm.canonical_key.as_str(), norm.id.as_str()))
        .collect();

    let mut types: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    let mut inventory: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for (norm, item) in norms.iter().zip(index) {
        let provisions = item["provisions"].as_u64().unwrap_or(0) as usize;
        let entry = types.entry(&norm.kind).or_default();
        entry.0 += 1;
        entry.1 += usize::from(provisions > 0);
        entry.2 += provisions;
        *inventory
            .entry(&norm.kind)
            .or_default()
            .entry(key_year(&norm.canonical_key).unwrap_or("desconhecido"))
            .or_default() += 1;
    }

    let mut changes_by_year: BTreeMap<String, usize> = BTreeMap::new();
    let mut versions: BTreeMap<(&str, &str), Vec<ParsedVersion>> = BTreeMap::new();
    let mut edges: BTreeMap<(String, &str), std::collections::BTreeSet<&str>> = BTreeMap::new();
    let mut external: BTreeMap<String, String> = BTreeMap::new();
    for row in history {
        let locator = parse(&row.source_locator);
        let validity = parse(&row.validity);
        let original = locator["type"]
            .as_str()
            .is_some_and(|kind| kind.contains("Original_Version"));
        if !original {
            if let Some(year) = validity["start"]
                .as_str()
                .and_then(|start| start.get(..4))
                .filter(|y| y.bytes().all(|b| b.is_ascii_digit()))
            {
                *changes_by_year.entry(year.to_owned()).or_default() += 1;
            }
            if let Some(urn) = locator["by"]["urn"].as_str() {
                let key = urn.split(['@', '!']).next().unwrap_or(urn).to_owned();
                if let Some(name) = locator["by"]["name"].as_str() {
                    external.entry(key.clone()).or_insert_with(|| name.to_owned());
                }
                edges.entry((key, row.norm_id.as_str())).or_default().insert(&row.path);
            }
        }
        versions
            .entry((&row.norm_id, &row.path))
            .or_default()
            .push((row, locator, validity));
    }

    let title = |id: &str| titles.get(id).map_or_else(|| id.to_owned(), |norm| norm.title.clone());
    let entry = |norm_id: &str, path: &str, row: &HistoryRow, locator: &Value, validity: &Value| {
        json!({
            "norm_id": norm_id, "norm_title": title(norm_id), "path": path, "label": row.label,
            "context": locator["context"], "date": validity["start"], "type": locator["type"], "by": locator["by"]["name"],
        })
    };

    let mut amended: Vec<_> = versions.iter().filter(|(_, rows)| rows.len() > 1).collect();
    amended.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    let most_amended: Vec<Value> = amended
        .iter()
        .take(MAX_LISTED)
        .map(|((norm_id, path), rows)| {
            let latest = rows
                .iter()
                .max_by(|a, b| a.2["start"].as_str().cmp(&b.2["start"].as_str()))
                .expect("non-empty");
            let mut value = entry(norm_id, path, latest.0, &latest.1, &latest.2);
            value["versions"] = json!(rows.len());
            value
        })
        .collect();

    let mut changes: Vec<_> = versions
        .iter()
        .flat_map(|((norm_id, path), rows)| rows.iter().map(move |row| (*norm_id, *path, row)))
        .filter(|(_, _, row)| {
            !row.1["type"]
                .as_str()
                .is_some_and(|kind| kind.contains("Original_Version"))
        })
        .filter(|(_, _, row)| row.2["start"].as_str().is_some_and(|start| start.len() == 10))
        .collect();
    changes.sort_by(|a, b| {
        b.2.2["start"]
            .as_str()
            .cmp(&a.2.2["start"].as_str())
            .then(a.0.cmp(b.0))
            .then(a.1.cmp(b.1))
    });
    let recent_changes: Vec<Value> = changes
        .iter()
        .take(MAX_LISTED)
        .map(|(norm_id, path, row)| entry(norm_id, path, row.0, &row.1, &row.2))
        .collect();

    let stats = json!({
        "types": types.iter().map(|(kind, (count, with_text, provisions))| json!({
            "type": kind, "norms": count, "with_text": with_text, "provisions": provisions,
        })).collect::<Vec<_>>(),
        "inventory": inventory,
        "changes_by_year": changes_by_year,
        "most_amended": most_amended,
        "recent_changes": recent_changes,
    });

    // Nodes: norms with text plus every norm that amended one; amenders outside the inventory stay, marked external.
    let mut nodes: BTreeMap<String, Value> = BTreeMap::new();
    for (norm, item) in norms.iter().zip(index) {
        if item["provisions"].as_u64().unwrap_or(0) > 0 {
            nodes.insert(norm.id.clone(), node(norm, item));
        }
    }
    let mut links = Vec::new();
    for ((key, to), paths) in &edges {
        let from =
            match ids.get(key.as_str()) {
                Some(id) => {
                    let position = norms.iter().position(|norm| norm.id == *id).expect("indexed norm");
                    nodes
                        .entry((*id).to_owned())
                        .or_insert_with(|| node(&norms[position], &index[position]));
                    (*id).to_owned()
                }
                None => {
                    nodes.entry(key.clone()).or_insert_with(|| json!({
                    "id": key, "title": external.get(key).map(String::as_str).unwrap_or(key), "type": key_type(key),
                    "year": key_year(key), "provisions": 0, "external": true,
                }));
                    key.clone()
                }
            };
        if from != *to {
            links.push(json!({ "from": from, "to": to, "provisions": paths.len() }));
        }
    }
    let graph = json!({ "nodes": nodes.into_values().collect::<Vec<_>>(), "edges": links });

    (stats, graph)
}

fn node(norm: &NormRow, item: &Value) -> Value {
    json!({
        "id": norm.id, "title": norm.title, "type": norm.kind, "year": key_year(&norm.canonical_key),
        "provisions": item["provisions"], "classes": item["classes"], "external": false,
    })
}
