//! Typed, versioned intermediate representation (docs/specs/02-formalizacao.md).
//! Provider output is untrusted: it is parsed strictly and checked against the ontology before use.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::Date;
use crate::hash::sha256_hex;
use crate::norm::Validity;

pub const IR_VERSION: &str = "1.0.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Obligation,
    Prohibition,
    WeakPermission,
    StrongPermission,
    Constitutive,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSpan {
    pub text: String,
    /// Offsets in Unicode scalar values over the normalized provision text.
    pub start: usize,
    pub end: usize,
}

impl SourceSpan {
    pub fn check_against(&self, provision_text: &str) -> Result<(), IrError> {
        let excerpt: String = provision_text
            .chars()
            .skip(self.start)
            .take(self.end - self.start)
            .collect();

        if excerpt != self.text {
            return Err(IrError::Span(format!(
                "[{}, {}) does not match the provision text",
                self.start, self.end
            )));
        }

        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub ir_version: String,
    pub rule_id: String,
    pub provision_version_id: String,
    pub source_span: SourceSpan,
    pub modality: Modality,
    pub actor: String,
    pub action: String,
    pub object: String,
    #[serde(default)]
    pub addressee: Option<String>,
    pub jurisdiction: String,
    #[serde(default)]
    pub validity: Validity,
    pub conditions: Expr,
    #[serde(default)]
    pub exceptions: Vec<Expr>,
    /// Constitutive rules only: the factual consequence they establish.
    #[serde(default)]
    pub consequence: Option<Expr>,
    #[serde(default)]
    pub references: Vec<String>,
    pub interpretation: String,
    /// Alternative readings kept for vague terms; never collapsed silently.
    #[serde(default)]
    pub alternatives: Vec<String>,
    #[serde(default)]
    pub uncertainty: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expr {
    True,
    False,
    Atom { id: String },
    Not { arg: Box<Expr> },
    And { args: Vec<Expr> },
    Or { args: Vec<Expr> },
    Eq { lhs: Term, rhs: Term },
    Lt { lhs: Term, rhs: Term },
    Lte { lhs: Term, rhs: Term },
    Gt { lhs: Term, rhs: Term },
    Gte { lhs: Term, rhs: Term },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Eq,
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Term {
    Var(String),
    Int(i64),
    Date(Date),
    Money(Money),
}

/// Integer amount in the currency's minor unit; floats are forbidden for monetary values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Money {
    pub amount: i64,
    pub currency: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactType {
    Bool,
    Int,
    Date,
    Money,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: FactType,
    #[serde(default)]
    pub currency: Option<String>,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concept {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub definition: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Versioned vocabulary: the only facts, actors, actions, objects and jurisdictions a rule may use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ontology {
    pub ontology_version: String,
    pub synthetic: bool,
    pub facts: Vec<Fact>,
    pub actors: Vec<Concept>,
    pub actions: Vec<Concept>,
    pub objects: Vec<Concept>,
    pub jurisdictions: Vec<Concept>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IrError {
    #[error("invalid IR JSON: {0}")]
    Json(String),
    #[error("unsupported ir_version `{0}`")]
    Version(String),
    #[error("invalid identifier in `{field}`: `{value}`")]
    Identifier { field: &'static str, value: String },
    #[error("unknown {kind} `{id}` (not in ontology)")]
    Unknown { kind: &'static str, id: String },
    #[error("type error: {0}")]
    Type(String),
    #[error("source span: {0}")]
    Span(String),
    #[error("modality: {0}")]
    Modality(String),
    #[error("validity: {0}")]
    Validity(String),
    #[error("provider tried to set provision_version_id `{0}`")]
    ForeignProvision(String),
}

/// Lowercase ASCII identifier, safe as an SMT-LIB symbol and a Lean name: no `__`, no trailing `_`.
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();

    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && text.len() <= 64
        && !text.contains("__")
        && !text.ends_with('_')
}

impl Rule {
    /// Strictly parses untrusted provider output, binding it to the provision it was asked about.
    pub fn from_provider(
        mut output: serde_json::Value,
        provision_version_id: &str,
        provision_text: &str,
        ontology: &Ontology,
    ) -> Result<Self, IrError> {
        let object = output
            .as_object_mut()
            .ok_or_else(|| IrError::Json("rule must be an object".into()))?;

        if let Some(claimed) = object.get("provision_version_id")
            && claimed.as_str() != Some(provision_version_id)
        {
            return Err(IrError::ForeignProvision(claimed.to_string()));
        }

        object.insert("provision_version_id".into(), provision_version_id.into());

        let rule: Self = serde_json::from_value(output).map_err(|error| IrError::Json(error.to_string()))?;
        rule.validate(ontology)?;
        rule.source_span.check_against(provision_text)?;

        Ok(rule)
    }

    pub fn validate(&self, ontology: &Ontology) -> Result<(), IrError> {
        if self.ir_version != IR_VERSION {
            return Err(IrError::Version(self.ir_version.clone()));
        }

        identifier("rule_id", &self.rule_id)?;
        identifier("provision_version_id", &self.provision_version_id)?;
        known("actor", &self.actor, &ontology.actors)?;
        known("action", &self.action, &ontology.actions)?;
        known("object", &self.object, &ontology.objects)?;
        known("jurisdiction", &self.jurisdiction, &ontology.jurisdictions)?;

        if let Some(addressee) = &self.addressee {
            known("actor", addressee, &ontology.actors)?;
        }

        let span = &self.source_span;
        if span.start > span.end || span.text.chars().count() != span.end - span.start {
            return Err(IrError::Span(format!(
                "[{}, {}) does not match the text length",
                span.start, span.end
            )));
        }

        self.validity.check().map_err(IrError::Validity)?;

        match (self.modality, &self.consequence) {
            (Modality::Constitutive, None) => {
                return Err(IrError::Modality("constitutive rule needs a consequence".into()));
            }
            (Modality::Constitutive, Some(_)) | (_, None) => {}
            (modality, Some(_)) => {
                return Err(IrError::Modality(format!(
                    "{modality:?} rule cannot have a consequence"
                )));
            }
        }

        for expr in self.expressions() {
            expr.check(ontology)?;
        }

        Ok(())
    }

    pub fn expressions(&self) -> impl Iterator<Item = &Expr> {
        std::iter::once(&self.conditions)
            .chain(&self.exceptions)
            .chain(&self.consequence)
    }

    /// The atomic event `done(actor, action, object)` the rule obliges or prohibits.
    pub fn event(&self) -> String {
        format!("{}__{}__{}", self.actor, self.action, self.object)
    }

    pub fn facts(&self) -> BTreeSet<String> {
        let mut facts = BTreeSet::new();
        self.expressions().for_each(|expr| expr.collect_facts(&mut facts));
        facts
    }

    /// Canonical JSON (struct field order) hashed for identity and invalidation.
    pub fn ir_hash(&self) -> String {
        sha256_hex(serde_json::to_string(self).expect("IR serializes"))
    }
}

impl Expr {
    pub fn comparison(&self) -> Option<(Comparison, &Term, &Term)> {
        match self {
            Self::Eq { lhs, rhs } => Some((Comparison::Eq, lhs, rhs)),
            Self::Lt { lhs, rhs } => Some((Comparison::Lt, lhs, rhs)),
            Self::Lte { lhs, rhs } => Some((Comparison::Lte, lhs, rhs)),
            Self::Gt { lhs, rhs } => Some((Comparison::Gt, lhs, rhs)),
            Self::Gte { lhs, rhs } => Some((Comparison::Gte, lhs, rhs)),
            _ => None,
        }
    }

    pub fn collect_facts(&self, facts: &mut BTreeSet<String>) {
        match self {
            Self::True | Self::False => {}
            Self::Atom { id } => {
                facts.insert(id.clone());
            }
            Self::Not { arg } => arg.collect_facts(facts),
            Self::And { args } | Self::Or { args } => args.iter().for_each(|arg| arg.collect_facts(facts)),
            _ => {
                let (_, lhs, rhs) = self.comparison().expect("remaining variants are comparisons");
                for term in [lhs, rhs] {
                    if let Term::Var(id) = term {
                        facts.insert(id.clone());
                    }
                }
            }
        }
    }

    fn check(&self, ontology: &Ontology) -> Result<(), IrError> {
        match self {
            Self::True | Self::False => Ok(()),
            Self::Atom { id } => match fact(ontology, id)?.kind {
                FactType::Bool => Ok(()),
                other => Err(IrError::Type(format!("atom `{id}` is {other:?}, not Bool"))),
            },
            Self::Not { arg } => arg.check(ontology),
            Self::And { args } | Self::Or { args } if args.is_empty() => {
                Err(IrError::Type("`and`/`or` need at least one argument".into()))
            }
            Self::And { args } | Self::Or { args } => args.iter().try_for_each(|arg| arg.check(ontology)),
            _ => {
                let (_, lhs, rhs) = self.comparison().expect("remaining variants are comparisons");
                let (left, right) = (term_type(ontology, lhs)?, term_type(ontology, rhs)?);

                if left != right {
                    return Err(IrError::Type(format!("cannot compare {left:?} with {right:?}")));
                }

                Ok(())
            }
        }
    }
}

/// Numeric sort of a term; money carries its currency so BRL never compares with USD.
#[derive(Debug, PartialEq, Eq)]
enum Sort {
    Int,
    Date,
    Money(String),
}

fn term_type(ontology: &Ontology, term: &Term) -> Result<Sort, IrError> {
    Ok(match term {
        Term::Int(_) => Sort::Int,
        Term::Date(_) => Sort::Date,
        Term::Money(money) => Sort::Money(money.currency.clone()),
        Term::Var(id) => {
            let fact = fact(ontology, id)?;
            match fact.kind {
                FactType::Int => Sort::Int,
                FactType::Date => Sort::Date,
                FactType::Money => Sort::Money(fact.currency.clone().unwrap_or_default()),
                FactType::Bool => return Err(IrError::Type(format!("`{id}` is Bool; use `atom`, not a comparison"))),
            }
        }
    })
}

pub fn fact<'a>(ontology: &'a Ontology, id: &str) -> Result<&'a Fact, IrError> {
    ontology
        .facts
        .iter()
        .find(|fact| fact.id == id)
        .ok_or_else(|| IrError::Unknown {
            kind: "fact",
            id: id.into(),
        })
}

fn identifier(field: &'static str, value: &str) -> Result<(), IrError> {
    if is_identifier(value) {
        Ok(())
    } else {
        Err(IrError::Identifier {
            field,
            value: value.into(),
        })
    }
}

fn known(kind: &'static str, id: &str, concepts: &[Concept]) -> Result<(), IrError> {
    if concepts.iter().any(|concept| concept.id == id) {
        Ok(())
    } else {
        Err(IrError::Unknown { kind, id: id.into() })
    }
}

impl Ontology {
    pub fn validate(&self) -> Result<(), IrError> {
        let concepts = self
            .actors
            .iter()
            .chain(&self.actions)
            .chain(&self.objects)
            .chain(&self.jurisdictions);

        for id in self
            .facts
            .iter()
            .map(|fact| &fact.id)
            .chain(concepts.map(|concept| &concept.id))
        {
            identifier("ontology", id)?;
        }

        for fact in &self.facts {
            if (fact.kind == FactType::Money) != fact.currency.is_some() {
                return Err(IrError::Type(format!(
                    "fact `{}`: currency is required for Money only",
                    fact.id
                )));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    pub(crate) fn ontology() -> Ontology {
        serde_json::from_value(json!({
            "ontology_version": "test-1",
            "synthetic": true,
            "facts": [
                {"id": "belongs_x", "type": "bool", "label": "X"},
                {"id": "belongs_y", "type": "bool", "label": "Y"},
                {"id": "exception", "type": "bool", "label": "exceção"},
                {"id": "employees", "type": "int", "label": "empregados"},
                {"id": "fee", "type": "money", "currency": "BRL", "label": "taxa"}
            ],
            "actors": [{"id": "company", "label": "empresa"}],
            "actions": [{"id": "disclose", "label": "divulgar"}],
            "objects": [{"id": "data", "label": "dados"}],
            "jurisdictions": [{"id": "synthetic", "label": "sintética"}]
        }))
        .unwrap()
    }

    fn draft() -> serde_json::Value {
        json!({
            "ir_version": "1.0.0",
            "rule_id": "synthetic_a",
            "source_span": {"text": "Se X e não houver exceção, divulgar.", "start": 0, "end": 36},
            "modality": "obligation",
            "actor": "company",
            "action": "disclose",
            "object": "data",
            "jurisdiction": "synthetic",
            "conditions": {"op": "atom", "id": "belongs_x"},
            "exceptions": [{"op": "atom", "id": "exception"}],
            "interpretation": "Exemplo didático"
        })
    }

    const TEXT: &str = "Se X e não houver exceção, divulgar.";

    fn parse(value: serde_json::Value) -> Result<Rule, IrError> {
        Rule::from_provider(value, "pv_test", TEXT, &ontology())
    }

    #[test]
    fn obligation_with_exception_keeps_the_exception() {
        let rule = parse(draft()).unwrap();

        assert_eq!(rule.modality, Modality::Obligation);
        assert_eq!(rule.exceptions, vec![Expr::Atom { id: "exception".into() }]);
        assert_eq!(rule.provision_version_id, "pv_test");
        assert_eq!(rule.validity, Validity::UNKNOWN);
        assert_eq!(rule.event(), "company__disclose__data");
    }

    #[test]
    fn rejects_unknown_operators_fields_and_ids() {
        let mut unknown_op = draft();
        unknown_op["conditions"] = json!({"op": "implies", "args": []});
        assert!(matches!(parse(unknown_op), Err(IrError::Json(_))));

        let mut extra_field = draft();
        extra_field["conditions"] = json!({"op": "atom", "id": "belongs_x", "weight": 0.9});
        assert!(matches!(parse(extra_field), Err(IrError::Json(_))));

        let mut extra_top = draft();
        extra_top["confidence"] = json!(0.97);
        assert!(matches!(parse(extra_top), Err(IrError::Json(_))));

        let mut unknown_fact = draft();
        unknown_fact["conditions"] = json!({"op": "atom", "id": "belongs_z"});
        assert_eq!(
            parse(unknown_fact),
            Err(IrError::Unknown {
                kind: "fact",
                id: "belongs_z".into()
            })
        );

        let mut unknown_action = draft();
        unknown_action["action"] = json!("delete");
        assert!(matches!(
            parse(unknown_action),
            Err(IrError::Unknown { kind: "action", .. })
        ));
    }

    #[test]
    fn provider_cannot_choose_the_provision() {
        let mut foreign = draft();
        foreign["provision_version_id"] = json!("pv_other");

        assert!(matches!(parse(foreign), Err(IrError::ForeignProvision(_))));
    }

    #[test]
    fn span_must_match_the_provision_text() {
        let mut shifted = draft();
        shifted["source_span"] = json!({"text": "Se X e não houver exceção, divulgar.", "start": 1, "end": 37});

        assert!(matches!(parse(shifted), Err(IrError::Span(_))));
    }

    #[test]
    fn comparisons_are_type_checked() {
        let mut bool_compare = draft();
        bool_compare["conditions"] = json!({"op": "gt", "lhs": {"var": "belongs_x"}, "rhs": {"int": 1}});
        assert!(matches!(parse(bool_compare), Err(IrError::Type(_))));

        let mut currency = draft();
        currency["conditions"] =
            json!({"op": "gt", "lhs": {"var": "fee"}, "rhs": {"money": {"amount": 100, "currency": "USD"}}});
        assert!(matches!(parse(currency), Err(IrError::Type(_))));

        let mut ok = draft();
        ok["conditions"] = json!({"op": "gte", "lhs": {"var": "employees"}, "rhs": {"int": 50}});
        assert!(parse(ok).is_ok());

        let mut float = draft();
        float["conditions"] = json!({"op": "gte", "lhs": {"var": "employees"}, "rhs": {"int": 50.5}});
        assert!(matches!(parse(float), Err(IrError::Json(_))));
    }

    #[test]
    fn unsupported_modality_is_kept_not_turned_into_false() {
        let mut unsupported = draft();
        unsupported["modality"] = json!("unsupported");

        assert_eq!(parse(unsupported).unwrap().modality, Modality::Unsupported);
    }

    #[test]
    fn constitutive_rules_need_a_consequence() {
        let mut constitutive = draft();
        constitutive["modality"] = json!("constitutive");
        assert!(matches!(parse(constitutive.clone()), Err(IrError::Modality(_))));

        constitutive["consequence"] = json!({"op": "not", "arg": {"op": "atom", "id": "belongs_y"}});
        assert!(parse(constitutive).is_ok());
    }

    #[test]
    fn identifiers_are_safe_symbols() {
        assert!(is_identifier("synthetic_a"));
        assert!(!is_identifier("a__b"));
        assert!(!is_identifier("a_"));
        assert!(!is_identifier("A"));
        assert!(!is_identifier("x)(assert false"));
        assert!(!is_identifier("1x"));
    }

    #[test]
    fn hash_is_stable_and_content_sensitive() {
        let rule = parse(draft()).unwrap();
        let mut other = rule.clone();
        other.interpretation.push('!');

        assert_eq!(rule.ir_hash(), parse(draft()).unwrap().ir_hash());
        assert_ne!(rule.ir_hash(), other.ir_hash());
    }

    #[test]
    fn contract_examples_parse_strictly() {
        let examples: serde_json::Value =
            serde_json::from_str(include_str!("../../../contracts/examples.json")).unwrap();

        for rule in examples["rules"].as_array().unwrap() {
            let rule: Rule = serde_json::from_value(rule.clone()).unwrap();
            rule.validate(&ontology()).unwrap();
        }
    }
}
