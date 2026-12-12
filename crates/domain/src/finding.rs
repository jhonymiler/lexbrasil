//! Findings and their independent status dimensions (docs/specs/03-motor-logico.md).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Date;
use crate::hash::opaque_id;
use crate::ir::{FactType, IrError, Ontology, fact, is_identifier};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogicalStatus {
    Candidate,
    ContextInfeasible,
    SatisfiableInScope,
    SmtUnsat,
    Unknown,
    ProofFailed,
    ProofVerified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticStatus {
    Draft,
    Reviewed,
    Disputed,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegalStatus {
    NotAssessed,
    PossibleResolution,
    ResolvedByPrecedence,
    Disputed,
    JudicialDecisionLinked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Publication {
    Private,
    PublicConditional,
    PublicReviewed,
    Withdrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingType {
    Direct,
    Chained,
    Temporal,
    Numeric,
    CircularDependency,
    Competence,
    GapCandidate,
    PrincipleTension,
}

/// Solver answer for one query. `Unknown` carries the reason (timeout, incomplete theory, crash).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum SmtVerdict {
    Sat,
    Unsat,
    Unknown { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum ProofVerdict {
    Verified { axioms: Vec<String> },
    Rejected { reason: String },
}

/// The only path to `proof_verified`: feasible context, UNSAT compliance and an accepted proof (Q08–Q10).
pub fn logical_status(
    context: &SmtVerdict,
    compliance: Option<&SmtVerdict>,
    proof: Option<&ProofVerdict>,
) -> LogicalStatus {
    match (context, compliance, proof) {
        (SmtVerdict::Unsat, ..) => LogicalStatus::ContextInfeasible,
        (SmtVerdict::Unknown { .. }, ..) | (SmtVerdict::Sat, Some(SmtVerdict::Unknown { .. }), _) => {
            LogicalStatus::Unknown
        }
        (SmtVerdict::Sat, None, _) => LogicalStatus::Candidate,
        (SmtVerdict::Sat, Some(SmtVerdict::Sat), _) => LogicalStatus::SatisfiableInScope,
        (SmtVerdict::Sat, Some(SmtVerdict::Unsat), None) => LogicalStatus::SmtUnsat,
        (SmtVerdict::Sat, Some(SmtVerdict::Unsat), Some(ProofVerdict::Verified { .. })) => LogicalStatus::ProofVerified,
        (SmtVerdict::Sat, Some(SmtVerdict::Unsat), Some(ProofVerdict::Rejected { .. })) => LogicalStatus::ProofFailed,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FactValue {
    Bool(bool),
    Int(i64),
    Date(Date),
}

/// Fixed fact values by fact id. Money facts take integer minor units.
pub type Scenario = BTreeMap<String, FactValue>;

/// A candidate to analyze: which rules, under which (possibly partial) scenario, on which date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseSpec {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: FindingType,
    pub description: String,
    pub rule_ids: Vec<String>,
    #[serde(default)]
    pub scenario: Option<Scenario>,
    pub as_of: Date,
}

impl CaseSpec {
    pub fn validate(&self, ontology: &Ontology) -> Result<(), IrError> {
        if !is_identifier(&self.id) {
            return Err(IrError::Identifier {
                field: "case id",
                value: self.id.clone(),
            });
        }

        if self.rule_ids.len() < 2 {
            return Err(IrError::Type(format!("case `{}` needs at least two rules", self.id)));
        }

        for (id, value) in self.scenario.iter().flatten() {
            let matches = matches!(
                (fact(ontology, id)?.kind, value),
                (FactType::Bool, FactValue::Bool(_))
                    | (FactType::Int | FactType::Money, FactValue::Int(_))
                    | (FactType::Date, FactValue::Date(_))
            );

            if !matches {
                return Err(IrError::Type(format!(
                    "scenario value for `{id}` does not match its type"
                )));
            }
        }

        Ok(())
    }

    /// Fingerprint: sorted rule IR hashes, scenario, date and type. Changed premises give a new finding.
    pub fn fingerprint(&self, rule_hashes: &[String]) -> String {
        let mut hashes = rule_hashes.to_vec();
        hashes.sort();

        let scenario = serde_json::to_string(&self.scenario).expect("scenario serializes");
        let kind = serde_json::to_string(&self.kind).expect("type serializes");

        opaque_id("fp", &[&hashes.join(","), &scenario, &self.as_of.to_string(), &kind])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAT: SmtVerdict = SmtVerdict::Sat;
    const UNSAT: SmtVerdict = SmtVerdict::Unsat;

    fn unknown() -> SmtVerdict {
        SmtVerdict::Unknown {
            reason: "timeout".into(),
        }
    }

    fn verified() -> ProofVerdict {
        ProofVerdict::Verified { axioms: vec![] }
    }

    #[test]
    fn verified_requires_feasible_context_unsat_and_accepted_proof() {
        assert_eq!(
            logical_status(&SAT, Some(&UNSAT), Some(&verified())),
            LogicalStatus::ProofVerified
        );
        assert_eq!(logical_status(&SAT, Some(&UNSAT), None), LogicalStatus::SmtUnsat);

        let rejected = ProofVerdict::Rejected {
            reason: "sorryAx".into(),
        };
        assert_eq!(
            logical_status(&SAT, Some(&UNSAT), Some(&rejected)),
            LogicalStatus::ProofFailed
        );
    }

    #[test]
    fn unknown_and_infeasible_are_never_promoted() {
        assert_eq!(
            logical_status(&unknown(), Some(&UNSAT), Some(&verified())),
            LogicalStatus::Unknown
        );
        assert_eq!(
            logical_status(&SAT, Some(&unknown()), Some(&verified())),
            LogicalStatus::Unknown
        );
        assert_eq!(
            logical_status(&UNSAT, Some(&UNSAT), Some(&verified())),
            LogicalStatus::ContextInfeasible
        );
        assert_eq!(
            logical_status(&SAT, Some(&SAT), Some(&verified())),
            LogicalStatus::SatisfiableInScope
        );
    }

    #[test]
    fn fingerprint_ignores_rule_order() {
        let case = CaseSpec {
            id: "c1".into(),
            kind: FindingType::Direct,
            description: String::new(),
            rule_ids: vec!["a".into(), "b".into()],
            scenario: None,
            as_of: Date::parse("2026-01-01").unwrap(),
        };

        assert_eq!(
            case.fingerprint(&["h1".into(), "h2".into()]),
            case.fingerprint(&["h2".into(), "h1".into()])
        );
        assert_ne!(
            case.fingerprint(&["h1".into(), "h2".into()]),
            case.fingerprint(&["h1".into(), "h3".into()])
        );
    }
}
