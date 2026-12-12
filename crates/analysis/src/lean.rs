//! Lean 4 artifacts compiled from the same premises as the SMT compliance query, and the proof gate:
//! statement must match the IR, the source must avoid trust escapes, and `#print axioms` must be clean (C05).

use lexbrasil_domain::finding::ProofVerdict;
use lexbrasil_domain::hash::sha256_hex;
use serde::Serialize;

use crate::smt::{Query, Sort};

pub const THEOREM: &str = "compliance_impossible";

/// Foundational axioms of Lean 4 core; `propext` comes from `simp`. Anything else rejects (ADR-003).
pub const ALLOWED_AXIOMS: [&str; 3] = ["propext", "Classical.choice", "Quot.sound"];

const PROOF: &str = "by\n  first\n  | (simp_all; done)\n  | omega\n";

const FORBIDDEN: [&str; 20] = [
    "sorry",
    "admit",
    "axiom",
    "unsafe",
    "implemented_by",
    "extern",
    "native_decide",
    "ofReduceBool",
    "trustCompiler",
    "import",
    "macro",
    "syntax",
    "elab",
    "set_option",
    "opaque",
    "run_cmd",
    "run_tac",
    "#eval",
    "initialize",
    "@[",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeanArtifact {
    pub statement: String,
    pub statement_hash: String,
    pub source: String,
}

/// `theorem compliance_impossible (facts…) (events…) (premises…) : False`.
pub fn artifact(finding_id: &str, compliance: &Query) -> LeanArtifact {
    let mut binders = Vec::new();

    for sort in [Sort::Bool, Sort::Int] {
        let symbols: Vec<&str> = compliance
            .declarations
            .iter()
            .filter(|(_, s)| *s == sort)
            .map(|(symbol, _)| symbol.as_str())
            .collect();
        if !symbols.is_empty() {
            binders.push(format!(
                "({} : {})",
                symbols.join(" "),
                if sort == Sort::Bool { "Prop" } else { "Int" }
            ));
        }
    }
    binders.extend(
        compliance
            .premises
            .iter()
            .map(|premise| format!("({} : {})", premise.name, premise.lean)),
    );

    let statement = format!("theorem {THEOREM}\n    {} :\n    False", binders.join("\n    "));
    let statement_hash = sha256_hex(&statement);
    let source = format!(
        "-- LexBrasil: artefato gerado deterministicamente a partir da IR e do cenário. Não editar.\n\
         -- achado: {finding_id}\n-- statement_sha256: {statement_hash}\n{statement} := {PROOF}\n#print axioms {THEOREM}\n"
    );

    LeanArtifact {
        statement,
        statement_hash,
        source,
    }
}

/// Checks a proof file before running Lean: same statement as compiled from the IR, no trust escapes.
pub fn audit_source(source: &str, expected: &LeanArtifact) -> Result<(), String> {
    let statement = source
        .find("theorem ")
        .and_then(|start| source[start..].find(" := ").map(|end| &source[start..start + end]))
        .ok_or("arquivo sem enunciado `theorem … :=`")?;

    if statement != expected.statement {
        return Err(format!(
            "enunciado diferente do compilado a partir da IR e do contexto (esperado sha256 {}, recebido {})",
            expected.statement_hash,
            sha256_hex(statement)
        ));
    }

    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    let Some(body) = code.trim_end().strip_suffix(&format!("#print axioms {THEOREM}")) else {
        return Err(format!("o arquivo deve terminar em `#print axioms {THEOREM}`"));
    };

    // Whole words, so a fact named `imported_goods` passes while `sorry`, `Lean.ofReduceBool` or `«axiom»` do not.
    let words: Vec<&str> = body
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '#'))
        .collect();
    if let Some(token) = FORBIDDEN.iter().find(|token| {
        if **token == "@[" {
            body.contains("@[")
        } else {
            words.contains(token)
        }
    }) {
        return Err(format!("token proibido `{token}` na prova"));
    }

    if words.iter().filter(|word| **word == "theorem").count() != 1 || body.contains("/-") {
        return Err("o arquivo deve ter um único teorema e nenhum comentário de bloco".into());
    }

    Ok(())
}

/// Reads `lean --json` output. A zero exit code alone never verifies (Q09).
pub fn judge(exit_code: Option<i32>, stdout: &str) -> ProofVerdict {
    let reject = |reason: String| ProofVerdict::Rejected { reason };
    let mut axioms = None;

    for line in stdout.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else {
            return reject(format!(
                "saída do Lean fora do formato JSON: {}",
                line.chars().take(200).collect::<String>()
            ));
        };
        let severity = message["severity"].as_str().unwrap_or_default();
        let data = message["data"].as_str().unwrap_or_default();

        if severity == "error" {
            return reject(format!("erro do Lean: {data}"));
        }
        if data.contains("sorry") {
            return reject(format!("prova usa sorry: {data}"));
        }
        if let Some(found) = axioms_in(data) {
            axioms = Some(found);
        }
    }

    let Some(axioms) = axioms else {
        return reject("relatório `#print axioms` ausente".into());
    };

    if let Some(axiom) = axioms.iter().find(|axiom| !ALLOWED_AXIOMS.contains(&axiom.as_str())) {
        return reject(format!("axioma não autorizado `{axiom}`"));
    }

    match exit_code {
        Some(0) => ProofVerdict::Verified { axioms },
        other => reject(format!("Lean terminou com código {other:?}")),
    }
}

fn axioms_in(data: &str) -> Option<Vec<String>> {
    let rest = data.strip_prefix(&format!("'{THEOREM}' "))?;

    if rest.starts_with("does not depend on any axioms") {
        return Some(Vec::new());
    }

    let list = rest.strip_prefix("depends on axioms: [")?.strip_suffix(']')?;

    Some(
        list.split(',')
            .map(|axiom| axiom.trim().to_owned())
            .filter(|axiom| !axiom.is_empty())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smt::{Premise, Role};

    fn sample() -> LeanArtifact {
        let premise = |name: &str, lean: &str| Premise {
            name: name.into(),
            role: Role::Rule,
            source: name.into(),
            smt: String::new(),
            lean: lean.into(),
        };
        artifact(
            "fd_test",
            &Query {
                script: String::new(),
                declarations: vec![
                    ("f_imported_goods".into(), Sort::Bool),
                    ("d__a__b__c".into(), Sort::Bool),
                ],
                premises: vec![
                    premise("ctx_imported_goods", "f_imported_goods"),
                    premise("rule_p", "f_imported_goods → d__a__b__c"),
                    premise("rule_q", "f_imported_goods → ¬ d__a__b__c"),
                ],
                facts: vec![],
            },
        )
    }

    #[test]
    fn generated_artifact_passes_audit() {
        let artifact = sample();

        assert_eq!(audit_source(&artifact.source, &artifact), Ok(()));
    }

    #[test]
    fn audit_rejects_escapes_and_other_statements() {
        let artifact = sample();
        let with = |from: &str, to: &str| artifact.source.replacen(from, to, 1);

        for source in [
            with("by\n", "by\n  sorry\n"),
            with("by\n", "by\n  exact Lean.ofReduceBool _ _ rfl\n"),
            with("theorem", "axiom cheat : False\ntheorem"),
            with("theorem", "@[simp] theorem"),
            with("theorem", "/- hidden -/ theorem"),
            with("(rule_q : f_imported_goods → ¬ d__a__b__c)", "(rule_q : True)"),
            artifact.source.replace("#print axioms compliance_impossible\n", ""),
        ] {
            assert!(audit_source(&source, &artifact).is_err(), "aceitou: {source}");
        }
    }

    fn info(data: &str) -> String {
        serde_json::json!({ "severity": "information", "data": data }).to_string()
    }

    #[test]
    fn verified_needs_clean_axioms_and_zero_exit() {
        let clean = info("'compliance_impossible' depends on axioms: [propext]");

        assert_eq!(
            judge(Some(0), &clean),
            ProofVerdict::Verified {
                axioms: vec!["propext".into()]
            }
        );
        assert!(matches!(judge(Some(1), &clean), ProofVerdict::Rejected { .. }));
        assert_eq!(
            judge(Some(0), &info("'compliance_impossible' does not depend on any axioms")),
            ProofVerdict::Verified { axioms: vec![] }
        );
    }

    #[test]
    fn sorry_ax_is_rejected_even_with_exit_zero() {
        let output = [
            serde_json::json!({ "severity": "warning", "data": "declaration uses `sorry`" }).to_string(),
            info("'compliance_impossible' depends on axioms: [sorryAx]"),
        ]
        .join("\n");

        assert!(matches!(judge(Some(0), &output), ProofVerdict::Rejected { reason } if reason.contains("sorry")));
        assert!(matches!(
            judge(Some(0), &info("'compliance_impossible' depends on axioms: [sorryAx]")),
            ProofVerdict::Rejected { reason } if reason.contains("sorryAx")
        ));
    }

    #[test]
    fn missing_axiom_report_or_foreign_axiom_rejects() {
        assert!(matches!(judge(Some(0), ""), ProofVerdict::Rejected { .. }));
        assert!(matches!(
            judge(Some(0), &info("'compliance_impossible' depends on axioms: [propext, Lean.ofReduceBool]")),
            ProofVerdict::Rejected { reason } if reason.contains("Lean.ofReduceBool")
        ));
        assert!(matches!(judge(Some(0), "not json"), ProofVerdict::Rejected { .. }));
    }
}
