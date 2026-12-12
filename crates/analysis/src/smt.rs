//! Compliance semantics (docs/specs/03-motor-logico.md): obligation ⇒ done(event), prohibition ⇒ ¬done(event),
//! constitutive ⇒ factual consequence. First a context query, then a compliance query in the witness context.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use lexbrasil_domain::Date;
use lexbrasil_domain::finding::{FactValue, Scenario, SmtVerdict};
use lexbrasil_domain::ir::{Comparison, Expr, FactType, IrError, Modality, Ontology, Rule, Term, fact};
use lexbrasil_domain::norm::InForce;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CompileError {
    #[error(transparent)]
    Ir(#[from] IrError),
    #[error("{0}")]
    Scenario(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Context,
    Background,
    Activation,
    Rule,
}

/// One named assertion, with the same premise in SMT-LIB and Lean syntax.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Premise {
    pub name: String,
    pub role: Role,
    /// Rule ID or fact ID the premise comes from.
    pub source: String,
    pub smt: String,
    pub lean: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    Bool,
    Int,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Query {
    pub script: String,
    pub declarations: Vec<(String, Sort)>,
    pub premises: Vec<Premise>,
    /// Fact IDs whose values the context query asks for.
    pub facts: Vec<String>,
}

/// Which rules take part on the analysis date, and why the others do not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Scope {
    pub normative: Vec<String>,
    pub background: Vec<String>,
    pub out_of_force: Vec<String>,
    /// Validity unknown on the date: analysed, but the result carries this caveat (FR02).
    pub assumed_in_force: Vec<String>,
    /// Permissions and unsupported rules impose nothing in this fragment (Q06).
    pub not_modelled: Vec<String>,
}

pub fn scope(rules: &[&Rule], as_of: Date) -> Scope {
    let mut scope = Scope::default();

    for rule in rules {
        let id = rule.rule_id.clone();

        match rule.validity.in_force_on(as_of) {
            InForce::No => {
                scope.out_of_force.push(id);
                continue;
            }
            InForce::Unknown => scope.assumed_in_force.push(id.clone()),
            InForce::Yes => {}
        }

        match rule.modality {
            Modality::Obligation | Modality::Prohibition => scope.normative.push(id),
            Modality::Constitutive => scope.background.push(id),
            Modality::WeakPermission | Modality::StrongPermission | Modality::Unsupported => {
                scope.not_modelled.push(id)
            }
        }
    }

    scope
}

/// Is there a factually possible context? With a scenario: is it consistent with the background?
/// Without one: is there a context where every normative rule is active?
pub fn context_query(
    ontology: &Ontology,
    rules: &[&Rule],
    scenario: Option<&Scenario>,
    as_of: Date,
) -> Result<Query, CompileError> {
    let scope = scope(rules, as_of);
    let mut builder = Builder::new(ontology);

    builder.background(rules, &scope)?;
    // Every fact of the case gets a value in the witness, so compliance never runs with free facts...
    for rule in in_scope(rules, &scope.normative) {
        builder.facts.extend(rule.facts());
    }
    match scenario {
        Some(scenario) => builder.context(scenario)?,
        None => {
            for rule in in_scope(rules, &scope.normative) {
                let active = builder.active(rule)?;
                builder.premise(format!("act_{}", rule.rule_id), Role::Activation, &rule.rule_id, active);
            }
        }
    }

    let facts: Vec<String> = builder.facts.iter().cloned().collect();
    let symbols: Vec<String> = facts.iter().map(|id| format!("f_{id}")).collect();
    let tail = if symbols.is_empty() {
        "(check-sat)\n".to_owned()
    } else {
        format!("(check-sat)\n(get-value ({}))\n", symbols.join(" "))
    };

    Ok(builder.finish("(set-option :produce-models true)\n", &tail, facts))
}

/// Can every active obligation and prohibition be complied with at once in the witness context?
pub fn compliance_query(
    ontology: &Ontology,
    rules: &[&Rule],
    witness: &Scenario,
    as_of: Date,
) -> Result<Query, CompileError> {
    let scope = scope(rules, as_of);
    let mut builder = Builder::new(ontology);

    builder.context(witness)?;
    builder.background(rules, &scope)?;

    for rule in in_scope(rules, &scope.normative) {
        let active = builder.active(rule)?;
        let event = format!("d__{}", rule.event());
        builder.events.insert(event.clone());

        let (smt, lean) = match rule.modality {
            Modality::Obligation => (event.clone(), event),
            _ => (format!("(not {event})"), format!("¬ {event}")),
        };
        builder.premise(
            format!("rule_{}", rule.rule_id),
            Role::Rule,
            &rule.rule_id,
            (
                format!("(=> {} {smt})", active.0),
                format!("{} → {lean}", paren(&active.1)),
            ),
        );
    }

    let facts = builder.facts.iter().cloned().collect();
    let tail = "(check-sat)\n(get-unsat-core)\n(get-info :reason-unknown)\n";

    Ok(builder.finish("(set-option :produce-unsat-cores true)\n", tail, facts))
}

fn in_scope<'a>(rules: &'a [&'a Rule], ids: &'a [String]) -> impl Iterator<Item = &'a Rule> {
    rules.iter().copied().filter(|rule| ids.contains(&rule.rule_id))
}

struct Builder<'a> {
    ontology: &'a Ontology,
    facts: BTreeSet<String>,
    events: BTreeSet<String>,
    premises: Vec<Premise>,
}

/// An expression rendered for both targets: (SMT-LIB, Lean).
type Rendered = (String, String);

impl<'a> Builder<'a> {
    fn new(ontology: &'a Ontology) -> Self {
        Self {
            ontology,
            facts: BTreeSet::new(),
            events: BTreeSet::new(),
            premises: Vec::new(),
        }
    }

    fn premise(&mut self, name: String, role: Role, source: &str, (smt, lean): Rendered) {
        self.premises.push(Premise {
            name,
            role,
            source: source.to_owned(),
            smt,
            lean,
        });
    }

    fn context(&mut self, scenario: &Scenario) -> Result<(), CompileError> {
        for (id, value) in scenario {
            let kind = fact(self.ontology, id)?.kind;
            let symbol = format!("f_{id}");
            self.facts.insert(id.clone());

            let rendered = match (kind, value) {
                (FactType::Bool, FactValue::Bool(true)) => (symbol.clone(), symbol),
                (FactType::Bool, FactValue::Bool(false)) => (format!("(not {symbol})"), format!("¬ {symbol}")),
                (FactType::Int | FactType::Money | FactType::Date, FactValue::Int(n)) => (
                    format!("(= {symbol} {})", smt_int(*n)),
                    format!("{symbol} = {}", lean_int(*n)),
                ),
                (FactType::Date, FactValue::Date(date)) => {
                    let days = date.days_since_epoch();
                    (
                        format!("(= {symbol} {})", smt_int(days)),
                        format!("{symbol} = {}", lean_int(days)),
                    )
                }
                _ => {
                    return Err(CompileError::Scenario(format!(
                        "value of `{id}` does not match its type"
                    )));
                }
            };

            self.premise(format!("ctx_{id}"), Role::Context, id, rendered);
        }

        Ok(())
    }

    fn background(&mut self, rules: &[&Rule], scope: &Scope) -> Result<(), CompileError> {
        for rule in in_scope(rules, &scope.background) {
            let active = self.active(rule)?;
            let consequence = self.expr(rule.consequence.as_ref().expect("validated constitutive rule"))?;

            self.premise(
                format!("bg_{}", rule.rule_id),
                Role::Background,
                &rule.rule_id,
                (
                    format!("(=> {} {})", active.0, consequence.0),
                    format!("{} → {}", paren(&active.1), paren(&consequence.1)),
                ),
            );
        }

        Ok(())
    }

    /// conditions ∧ ¬(exception₁ ∨ …): exceptions are kept, never dropped for simplicity.
    fn active(&mut self, rule: &Rule) -> Result<Rendered, CompileError> {
        let conditions = self.expr(&rule.conditions)?;

        if rule.exceptions.is_empty() {
            return Ok(conditions);
        }

        let exceptions = self.expr(&Expr::Or {
            args: rule.exceptions.clone(),
        })?;

        Ok((
            format!("(and {} (not {}))", conditions.0, exceptions.0),
            format!("{} ∧ ¬ {}", paren(&conditions.1), paren(&exceptions.1)),
        ))
    }

    fn expr(&mut self, expr: &Expr) -> Result<Rendered, CompileError> {
        Ok(match expr {
            Expr::True => ("true".into(), "True".into()),
            Expr::False => ("false".into(), "False".into()),
            Expr::Atom { id } => {
                fact(self.ontology, id)?;
                self.facts.insert(id.clone());
                (format!("f_{id}"), format!("f_{id}"))
            }
            Expr::Not { arg } => {
                let arg = self.expr(arg)?;
                (format!("(not {})", arg.0), format!("¬ {}", paren(&arg.1)))
            }
            Expr::And { args } | Expr::Or { args } => {
                let (smt_op, lean_op) = if matches!(expr, Expr::And { .. }) {
                    ("and", " ∧ ")
                } else {
                    ("or", " ∨ ")
                };
                let args = args.iter().map(|arg| self.expr(arg)).collect::<Result<Vec<_>, _>>()?;

                if args.len() == 1 {
                    args.into_iter().next().unwrap()
                } else {
                    let smt = args.iter().map(|arg| arg.0.as_str()).collect::<Vec<_>>().join(" ");
                    let lean = args.iter().map(|arg| paren(&arg.1)).collect::<Vec<_>>().join(lean_op);
                    (format!("({smt_op} {smt})"), lean)
                }
            }
            _ => {
                let (comparison, lhs, rhs) = expr.comparison().expect("remaining variants are comparisons");
                let (lhs, rhs) = (self.term(lhs)?, self.term(rhs)?);
                let (smt_op, lean_op) = match comparison {
                    Comparison::Eq => ("=", "="),
                    Comparison::Lt => ("<", "<"),
                    Comparison::Lte => ("<=", "≤"),
                    Comparison::Gt => (">", ">"),
                    Comparison::Gte => (">=", "≥"),
                };
                (
                    format!("({smt_op} {} {})", lhs.0, rhs.0),
                    format!("{} {lean_op} {}", lhs.1, rhs.1),
                )
            }
        })
    }

    /// Dates become day numbers and money its integer minor units: everything numeric is Int.
    fn term(&mut self, term: &Term) -> Result<Rendered, CompileError> {
        let number = |n: i64| (smt_int(n), lean_int(n));

        Ok(match term {
            Term::Var(id) => {
                fact(self.ontology, id)?;
                self.facts.insert(id.clone());
                (format!("f_{id}"), format!("f_{id}"))
            }
            Term::Int(n) => number(*n),
            Term::Date(date) => number(date.days_since_epoch()),
            Term::Money(money) => number(money.amount),
        })
    }

    fn finish(self, header: &str, tail: &str, facts: Vec<String>) -> Query {
        let mut declarations: Vec<(String, Sort)> = self
            .facts
            .iter()
            .map(|id| {
                let sort = match fact(self.ontology, id).map(|fact| fact.kind) {
                    Ok(FactType::Bool) => Sort::Bool,
                    _ => Sort::Int,
                };
                (format!("f_{id}"), sort)
            })
            .collect();
        declarations.extend(self.events.iter().map(|event| (event.clone(), Sort::Bool)));

        let mut script = String::from(header);
        for (symbol, sort) in &declarations {
            let _ = writeln!(script, "(declare-const {symbol} {sort:?})");
        }
        for premise in &self.premises {
            let _ = writeln!(script, "(assert (! {} :named {}))", premise.smt, premise.name);
        }
        script.push_str(tail);

        Query {
            script,
            declarations,
            premises: self.premises,
            facts,
        }
    }
}

fn paren(lean: &str) -> String {
    if lean.contains(' ') {
        format!("({lean})")
    } else {
        lean.to_owned()
    }
}

fn smt_int(n: i64) -> String {
    if n < 0 {
        format!("(- {})", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

fn lean_int(n: i64) -> String {
    format!("({n} : Int)")
}

/// Parsed solver output. Anything unexpected is `unknown` with the reason, never a guess.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SolverOutput {
    pub verdict: SmtVerdict,
    pub core: Vec<String>,
    pub values: BTreeMap<String, String>,
}

pub fn parse_output(stdout: &str) -> SolverOutput {
    let mut lines = stdout.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    let rest: String = lines.collect::<Vec<_>>().join(" ");
    let expressions = parse_sexps(&rest);

    let reason = expressions.iter().find_map(|sexp| match sexp {
        Sexp::List(items) if items.first() == Some(&Sexp::Atom(":reason-unknown".into())) => {
            items.get(1).map(Sexp::text)
        }
        _ => None,
    });

    let verdict = match first {
        "sat" => SmtVerdict::Sat,
        "unsat" => SmtVerdict::Unsat,
        "unknown" => SmtVerdict::Unknown {
            reason: reason.unwrap_or_else(|| "unknown".into()),
        },
        other => SmtVerdict::Unknown {
            reason: format!(
                "saída inesperada do solver: {}",
                other.chars().take(200).collect::<String>()
            ),
        },
    };

    let mut core = Vec::new();
    let mut values = BTreeMap::new();

    for sexp in &expressions {
        let Sexp::List(items) = sexp else { continue };

        let is_error = items.first() == Some(&Sexp::Atom("error".into()));
        if verdict == SmtVerdict::Unsat
            && core.is_empty()
            && !is_error
            && items.iter().all(|item| matches!(item, Sexp::Atom(_)))
        {
            core = items.iter().map(Sexp::text).collect();
        }

        if verdict == SmtVerdict::Sat {
            for item in items {
                if let Sexp::List(pair) = item
                    && let [Sexp::Atom(symbol), value] = pair.as_slice()
                {
                    values.insert(symbol.clone(), value.text());
                }
            }
        }
    }

    SolverOutput { verdict, core, values }
}

/// Turns `get-value` output into a witness scenario over the declared facts.
pub fn witness(
    ontology: &Ontology,
    facts: &[String],
    values: &BTreeMap<String, String>,
) -> Result<Scenario, CompileError> {
    facts
        .iter()
        .map(|id| {
            let raw = values
                .get(&format!("f_{id}"))
                .ok_or_else(|| CompileError::Scenario(format!("solver gave no value for `{id}`")))?;
            let value = match fact(ontology, id)?.kind {
                FactType::Bool => FactValue::Bool(raw == "true"),
                _ => FactValue::Int(
                    parse_int(raw)
                        .ok_or_else(|| CompileError::Scenario(format!("`{id}` = {raw} is not an integer")))?,
                ),
            };
            Ok((id.clone(), value))
        })
        .collect()
}

fn parse_int(raw: &str) -> Option<i64> {
    match raw.strip_prefix("(- ").and_then(|rest| rest.strip_suffix(')')) {
        Some(negated) => negated.trim().parse::<i64>().ok().map(|n| -n),
        None => raw.parse().ok(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Sexp {
    Atom(String),
    List(Vec<Sexp>),
}

impl Sexp {
    fn text(&self) -> String {
        match self {
            Self::Atom(atom) => atom.trim_matches('"').to_owned(),
            Self::List(items) => format!("({})", items.iter().map(Self::text).collect::<Vec<_>>().join(" ")),
        }
    }
}

fn parse_sexps(text: &str) -> Vec<Sexp> {
    let mut stack: Vec<Vec<Sexp>> = vec![Vec::new()];
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '(' => stack.push(Vec::new()),
            ')' if stack.len() > 1 => {
                let list = stack.pop().unwrap();
                stack.last_mut().unwrap().push(Sexp::List(list));
            }
            '"' => {
                let mut atom = String::from('"');
                for next in chars.by_ref() {
                    atom.push(next);
                    if next == '"' {
                        break;
                    }
                }
                stack.last_mut().unwrap().push(Sexp::Atom(atom));
            }
            c if c.is_whitespace() || c == ')' => {}
            c => {
                let mut atom = String::from(c);
                while let Some(&next) = chars.peek() {
                    if next.is_whitespace() || next == '(' || next == ')' {
                        break;
                    }
                    atom.push(next);
                    chars.next();
                }
                stack.last_mut().unwrap().push(Sexp::Atom(atom));
            }
        }
    }

    stack.swap_remove(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sat_with_values() {
        let output = parse_output("sat\n((f_x true)\n (f_n (- 3)))\n");

        assert_eq!(output.verdict, SmtVerdict::Sat);
        assert_eq!(output.values["f_x"], "true");
        assert_eq!(parse_int(&output.values["f_n"]), Some(-3));
    }

    #[test]
    fn reads_unsat_core() {
        let output = parse_output("unsat\n(ctx_x rule_a rule_b)\n(error \"line 9: no reason\")\n");

        assert_eq!(output.verdict, SmtVerdict::Unsat);
        assert_eq!(output.core, vec!["ctx_x", "rule_a", "rule_b"]);
    }

    #[test]
    fn unknown_and_garbage_stay_unknown() {
        assert_eq!(
            parse_output("unknown\n(error \"no core\")\n(:reason-unknown \"timeout\")\n").verdict,
            SmtVerdict::Unknown {
                reason: "timeout".into()
            }
        );
        assert!(matches!(parse_output("").verdict, SmtVerdict::Unknown { .. }));
        assert!(matches!(
            parse_output("Segmentation fault").verdict,
            SmtVerdict::Unknown { .. }
        ));
    }
}
