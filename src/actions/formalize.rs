//! Formalization through a provider (docs/specs/02-formalizacao.md, FR03). Provider output is untrusted:
//! strict parsing, ontology check and source-span check happen before anything is stored.

use std::collections::BTreeMap;
use std::path::Path;

use laravel::db;
use lexbrasil_domain::hash::opaque_id;
use lexbrasil_domain::ir::{Ontology, Rule};
use serde::Deserialize;

use super::read_json;

#[derive(Deserialize)]
struct FormalizationFile {
    provider: String,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    norm: String,
    path: String,
    output: Vec<serde_json::Value>,
}

#[derive(Debug, Default)]
pub struct FormalizeReport {
    pub accepted: usize,
    pub unchanged: usize,
    pub rejected: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CurrentRule {
    pub id: String,
    pub ir_hash: String,
    pub rule: Rule,
}

#[derive(db::FromRow)]
struct ProvisionRow {
    id: String,
    text: String,
}

#[derive(db::FromRow)]
struct RuleRow {
    id: String,
    ir_hash: String,
    ir_json: String,
}

pub async fn formalize_fixture(dir: &Path) -> laravel::Result<FormalizeReport> {
    let ontology = load_ontology(dir).await?;
    let file: FormalizationFile = read_json(&dir.join("formalizations.json"))?;
    let mut report = FormalizeReport::default();

    for entry in file.entries {
        let Some(provision) = current_provision(&entry.norm, &entry.path).await? else {
            report.rejected.push(format!(
                "{} {}: dispositivo ausente da versão vigente",
                entry.norm, entry.path
            ));
            continue;
        };

        for output in entry.output {
            match Rule::from_provider(output, &provision.id, &provision.text, &ontology) {
                Ok(rule) => {
                    if store(&rule, &file.provider).await? {
                        report.accepted += 1;
                    } else {
                        report.unchanged += 1;
                    }
                }
                Err(error) => report.rejected.push(format!("{} {}: {error}", entry.norm, entry.path)),
            }
        }
    }

    let duplicated = db::query!(
        "SELECT fr.rule_id FROM formal_rules fr JOIN current_items ci ON ci.provision_version_id = fr.provision_version_id
         GROUP BY fr.rule_id HAVING COUNT(*) > 1"
    )
    .select_as::<String>()
    .await?;

    if !duplicated.is_empty() {
        return Err(laravel::Error::msg(format!(
            "rule_id repetido entre regras vigentes: {duplicated:?}"
        )));
    }

    Ok(report)
}

/// Validates the ontology and records its concepts for provenance.
pub async fn load_ontology(dir: &Path) -> laravel::Result<Ontology> {
    let ontology: Ontology = read_json(&dir.join("ontology.json"))?;
    ontology.validate()?;

    let mut concepts: Vec<(&str, String, String, String, Vec<String>)> = ontology
        .facts
        .iter()
        .map(|fact| ("fact", fact.id.clone(), fact.label.clone(), String::new(), Vec::new()))
        .collect();
    for (kind, list) in [
        ("actor", &ontology.actors),
        ("action", &ontology.actions),
        ("object", &ontology.objects),
        ("jurisdiction", &ontology.jurisdictions),
    ] {
        concepts.extend(list.iter().map(|c| {
            (
                kind,
                c.id.clone(),
                c.label.clone(),
                c.definition.clone(),
                c.aliases.clone(),
            )
        }));
    }

    for (kind, id, label, definition, aliases) in concepts {
        let concept_id = opaque_id("cn", &[&ontology.ontology_version, kind, &id]);
        let aliases = serde_json::to_string(&aliases)?;
        db::query!(
            "INSERT INTO concepts (id, ontology_version, kind, label, definition, aliases)
             VALUES ({concept_id}, {ontology.ontology_version}, {kind}, {label}, {definition}, {aliases})
             ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await?;
    }

    Ok(ontology)
}

async fn current_provision(canonical_key: &str, path: &str) -> laravel::Result<Option<ProvisionRow>> {
    db::query!(
        "SELECT pv.id, pv.text FROM provision_versions pv
         JOIN provisions p ON p.id = pv.provision_id
         JOIN norms n ON n.id = p.norm_id
         JOIN current_items ci ON ci.provision_version_id = pv.id
         WHERE n.canonical_key = {canonical_key} AND p.path = {path}"
    )
    .select_one_as()
    .await
}

/// Stores a validated rule; `false` when the same IR was already stored for this provision version.
async fn store(rule: &Rule, provider: &str) -> laravel::Result<bool> {
    let ir_hash = rule.ir_hash();
    let id = opaque_id("fr", &[&rule.provision_version_id, &ir_hash]);
    let ir_json = serde_json::to_string(rule)?;

    let inserted = db::query!(
        "INSERT INTO formal_rules (id, rule_id, provision_version_id, ir_hash, ir_json, status, provider_run_id)
         VALUES ({id}, {rule.rule_id}, {rule.provision_version_id}, {ir_hash}, {ir_json}, 'schema_valid', {provider})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(inserted.rows_affected() > 0)
}

/// Schema-valid rules attached to current provision versions, by IR `rule_id`.
/// Rules of superseded provision versions drop out here: that is the invalidation of derived data (FR14).
pub async fn current_rules() -> laravel::Result<BTreeMap<String, CurrentRule>> {
    let rows = db::query!(
        "SELECT fr.id, fr.ir_hash, fr.ir_json FROM formal_rules fr
         JOIN current_items ci ON ci.provision_version_id = fr.provision_version_id
         WHERE fr.status IN ('schema_valid', 'needs_review', 'reviewed')
         ORDER BY fr.id"
    )
    .select_as::<RuleRow>()
    .await?;

    rows.into_iter()
        .map(|row| {
            let rule: Rule = serde_json::from_str(&row.ir_json)?;
            Ok((
                rule.rule_id.clone(),
                CurrentRule {
                    id: row.id,
                    ir_hash: row.ir_hash,
                    rule,
                },
            ))
        })
        .collect()
}
