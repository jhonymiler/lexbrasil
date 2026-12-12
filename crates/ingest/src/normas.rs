//! normas.leg.br JSON-LD (schema.org `Legislation` with LexML URNs, CC BY 4.0) → provisions and their dated versions.
//!
//! A LexML node keeps its identity when renumbered, but our provision paths are addresses (labels, as in the
//! HTML parser), so each version is placed at the path its label had on the version's start date. Version
//! intervals come from the source's dates (date of the act); vacatio legis is not modelled here.

use std::collections::HashMap;
use std::sync::LazyLock;

use lexbrasil_domain::Date;
use lexbrasil_domain::norm::{Bound, ProvisionPath, Validity};
use regex::Regex;
use scraper::Html;
use serde::Serialize;
use serde_json::{Value, json};

use crate::html::{Note, NoteKind, normalize};

#[derive(Debug, Serialize)]
pub struct NormasDocument {
    pub urn: String,
    pub title: String,
    pub summary: Option<String>,
    pub signed_on: Option<String>,
    pub published_on: Option<String>,
    pub keywords: Vec<String>,
    /// Senado's thematic classes (`about`), as published.
    pub classes: Vec<String>,
    pub alternate_names: Vec<String>,
    pub same_as: Vec<String>,
    /// `NotInForce` when the source marks the whole norm as no longer in force.
    pub legal_force: Option<String>,
    /// URNs of the norms that repealed this one, as the source records them.
    pub repealed_by: Vec<String>,
    /// URNs of the norms whose text this one alters (from its alteration blocks).
    pub amends: Vec<String>,
    pub provisions: Vec<NormasProvision>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct NormasProvision {
    pub path: ProvisionPath,
    pub label: String,
    /// In today's consolidated text: its last version has no end. Repealed or moved provisions keep only history.
    pub current: bool,
    /// Chronological.
    pub versions: Vec<NormasVersion>,
}

#[derive(Clone, Debug, Serialize)]
pub struct NormasVersion {
    pub label: String,
    pub text: String,
    pub validity: Validity,
    pub notes: Vec<Note>,
    pub locator: Value,
}

struct Emitted {
    start: Option<Date>,
    version: NormasVersion,
}

struct Ancestor {
    kind: &'static str,
    /// (start, path segment) of each version, chronological.
    timeline: Vec<(Option<Date>, String)>,
}

static ART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Art\.?\s*(\d+)\s*[º°o]?\s*(?:-\s*([A-Z]{1,3})\b)?").unwrap());
static PAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^§\s*(\d+)\s*[º°o]?\s*(?:-\s*([A-Z]{1,3})\b)?").unwrap());
static PAR_UNICO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^par[áa]grafo\s+[úu]nico").unwrap());
static INC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([IVXLCDM]+)(?:\s*-\s*([A-Z]{1,3}))?(?:\s|[-–—.]|$)").unwrap());
static ALI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([a-z]{1,3})(?:\s*-\s*([A-Z]{1,3}))?\s*\)").unwrap());
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)(?:\s*-\s*([A-Z]{1,3}))?\s*[.)]").unwrap());
static ID_SEGMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+(\d+)(u?)((?:-\d+)*)$").unwrap());

/// normas.leg.br answers 200 with only `{"urn": …}` for a URN it does not know.
pub fn is_unknown_urn(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes)
        .is_ok_and(|root| root.get("urn").is_some() && root.get("legislationIdentifier").is_none())
}

pub fn parse_normas(bytes: &[u8]) -> Result<NormasDocument, String> {
    let root: Value = serde_json::from_slice(bytes).map_err(|error| format!("JSON inválido: {error}"))?;
    let urn = root["legislationIdentifier"]
        .as_str()
        .ok_or("JSON-LD sem legislationIdentifier")?
        .to_owned();

    let mut walker = Walker::default();
    for child in list(&root["hasPart"]) {
        walker.node(child, &[], &[]);
    }

    let strings = |key: &str| -> Vec<String> {
        list(&root[key])
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect()
    };
    let text = |key: &str| root[key].as_str().map(normalize).filter(|text| !text.is_empty());
    let mut amends = std::mem::take(&mut walker.amends);
    amends.sort();
    amends.dedup();

    Ok(NormasDocument {
        title: text("headline").or_else(|| text("name")).unwrap_or_else(|| urn.clone()),
        summary: walker.summary.take().or_else(|| text("abstract")),
        signed_on: text("legislationDate"),
        published_on: text("datePublished"),
        keywords: strings("keywords"),
        classes: list(&root["about"])
            .filter_map(|class| class["name"].as_str().map(str::to_owned))
            .collect(),
        alternate_names: strings("alternateName"),
        same_as: strings("sameAs"),
        legal_force: text("legislationLegalForce"),
        repealed_by: list(&root["@reverse"]["legislationRepeals"])
            .filter_map(|norm| norm["@id"].as_str().and_then(urn_of).map(str::to_owned))
            .collect(),
        amends,
        provisions: walker.finish(),
        diagnostics: walker.diagnostics,
        urn,
    })
}

#[derive(Default)]
struct Walker {
    order: Vec<ProvisionPath>,
    emitted: HashMap<ProvisionPath, Vec<Emitted>>,
    summary: Option<String>,
    amends: Vec<String>,
    diagnostics: Vec<String>,
}

impl Walker {
    fn node(&mut self, node: &Value, ancestors: &[&Ancestor], context: &[String]) {
        match kind_of(node) {
            "ementa" => {
                self.summary = latest(node)
                    .map(|version| clean(&version["text"]))
                    .filter(|s| !s.is_empty())
            }
            // `complementares` is the tail of `assinaturas_complementares`.
            "preambulo" | "fecho" | "assinaturas" | "complementares" | "alt" | "omi" => {}
            "art" | "par" | "inc" | "ali" | "ite" => self.provision(node, ancestors, context),
            "liv" | "prt" | "tit" | "cap" | "sec" | "sub" => {
                let mut context = context.to_vec();
                context.extend(heading(node));
                for child in list(&node["hasPart"]) {
                    self.node(child, ancestors, &context);
                }
            }
            kind => {
                if !matches!(kind, "" | "articulacao" | "cpt") {
                    self.diagnostics
                        .push(format!("nó LexML não classificado `{}`", id_of(node)));
                }
                for child in list(&node["hasPart"]) {
                    self.node(child, ancestors, context);
                }
            }
        }
    }

    fn provision(&mut self, node: &Value, ancestors: &[&Ancestor], context: &[String]) {
        let kind = match kind_of(node) {
            "ite" => "item",
            "art" => "art",
            "par" => "par",
            "inc" => "inc",
            _ => "ali",
        };
        // An article's text and its incisos live in its caput (`cpt`) child; the caput itself has no address.
        let caput = (kind == "art")
            .then(|| list(&node["hasPart"]).find(|child| kind_of(child) == "cpt"))
            .flatten();
        let text_node = caput.unwrap_or(node);

        let labels = versions(node);
        let id_segment = segment_from_id(kind, node);
        let me = Ancestor {
            kind,
            timeline: labels
                .iter()
                .map(|version| {
                    let segment = segment_from_label(kind, &label(version)).or_else(|| id_segment.clone());
                    (date(version), segment.unwrap_or_default())
                })
                .collect(),
        };
        let mut chain = ancestors.to_vec();
        chain.push(&me);

        let (quoted, changes) = self.alterations(text_node);
        let texts = versions(text_node);
        let mut last: Option<(ProvisionPath, usize)> = None;

        for (index, version) in texts.iter().enumerate() {
            let types = type_tokens(version);
            let start = date(version);
            let terminal = types.iter().find_map(|token| terminal(token));

            if let Some(verb) = terminal {
                match &last {
                    Some((path, at)) => {
                        let closed = &mut self.emitted.get_mut(path).expect("emitted path")[*at];
                        closed.version.notes.push(editorial(with_author(verb, version)));
                    }
                    None => self
                        .diagnostics
                        .push(format!("`{}` começa por {verb}; ignorado", id_of(node))),
                }
                continue;
            }

            let end = match texts.get(index + 1) {
                Some(next) => date(next).map_or(Bound::Unknown, Bound::Date),
                None => final_end(version),
            };
            let validity = Validity {
                start: start.map_or(Bound::Unknown, Bound::Date),
                end,
            };
            if validity.check().is_err() {
                // Two versions on the same day: the later one is the one that held.
                continue;
            }

            let Some(path) = path_at(&chain, start) else {
                self.diagnostics
                    .push(format!("endereço inválido para `{}`", id_of(node)));
                return;
            };
            let label = label_at(&labels, start);
            let mut text = clean(&version["text"]);
            if !quoted.is_empty() {
                text = format!("{text}\n“{quoted}”").trim().to_owned();
            }
            let mut notes: Vec<Note> = types
                .iter()
                .filter_map(|token| describe(token))
                .map(|verb| editorial(with_author(verb, version)))
                .collect();
            if let Some(note) = version["publisherNote"].as_str() {
                notes.push(editorial(normalize(note)));
            }
            let locator = json!({
                "lexml": version["legislationIdentifier"], "node": id_of(node), "type": version["legislationType"],
                "by": author(version), "legal_force": version["legislationLegalForce"], "context": context,
                "changes": changes,
            });

            let entries = self.emitted.entry(path.clone()).or_default();
            if entries.is_empty() {
                self.order.push(path.clone());
            }
            entries.push(Emitted {
                start,
                version: NormasVersion {
                    label,
                    text,
                    validity,
                    notes,
                    locator,
                },
            });
            last = Some((path, entries.len() - 1));
        }

        let children = caput
            .into_iter()
            .flat_map(|caput| list(&caput["hasPart"]))
            .chain(list(&node["hasPart"]).filter(|child| kind_of(child) != "cpt"));
        for child in children {
            self.node(child, &chain, context);
        }
    }

    /// Text quoted by alteration blocks (`alt`): the new wording this norm gives another norm.
    fn alterations(&mut self, node: &Value) -> (String, Vec<String>) {
        let mut lines = Vec::new();
        let mut targets = Vec::new();

        for alt in list(&node["hasPart"]).filter(|child| kind_of(child) == "alt") {
            for target in list(&alt["legislationChanges"]) {
                if let Some(urn) = target["@id"].as_str().and_then(urn_of) {
                    targets.push(urn.to_owned());
                    self.amends.push(urn.split('!').next().unwrap_or(urn).to_owned());
                }
            }
            quote(alt, &mut lines);
        }

        (lines.join("\n"), targets)
    }

    fn finish(&mut self) -> Vec<NormasProvision> {
        std::mem::take(&mut self.order)
            .into_iter()
            .map(|path| {
                let mut entries = self.emitted.remove(&path).unwrap_or_default();
                entries.sort_by_key(|entry| entry.start);
                let last = entries.last().expect("a path is recorded with its first version");
                let current = last.version.validity.end == Bound::Open;

                NormasProvision {
                    label: last.version.label.clone(),
                    current,
                    versions: entries.into_iter().map(|entry| entry.version).collect(),
                    path,
                }
            })
            .collect()
    }
}

fn quote(node: &Value, lines: &mut Vec<String>) {
    for child in list(&node["hasPart"]) {
        if let Some(version) = latest(child) {
            let line = format!("{} {}", label(version), clean(&version["text"]));
            let line = line.trim();
            if !line.is_empty() {
                lines.push(line.to_owned());
            }
        }
        quote(child, lines);
    }
}

fn list(value: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match value {
        Value::Array(items) => Box::new(items.iter()),
        Value::Null => Box::new(std::iter::empty()),
        other => Box::new(std::iter::once(other)),
    }
}

fn id_of(node: &Value) -> &str {
    node["legislationIdentifier"].as_str().unwrap_or_default()
}

/// `…!art5_cpt_inc46-1,emc-142-2026-12-03` → `inc`.
fn kind_of(node: &Value) -> &str {
    let token = id_of(node).rsplit(['!', '_']).next().unwrap_or_default();
    let base = token.split(',').next().unwrap_or_default();
    let end = base.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(base.len());

    &base[..end]
}

fn versions(node: &Value) -> Vec<&Value> {
    let mut versions: Vec<&Value> = list(&node["workExample"]).collect();
    versions.sort_by_key(|version| version["legislationDate"].as_str().unwrap_or_default());
    versions
}

fn latest(node: &Value) -> Option<&Value> {
    versions(node).pop()
}

fn date(version: &Value) -> Option<Date> {
    version["legislationDate"]
        .as_str()
        .and_then(|text| Date::parse(text).ok())
}

/// The last version is open unless the source marks it out of force; then its inclusive end, if published.
fn final_end(version: &Value) -> Bound {
    if version["legislationLegalForce"].as_str() != Some("NotInForce") {
        return Bound::Open;
    }

    version["temporalCoverage"]
        .as_str()
        .and_then(|coverage| coverage.split_once('/'))
        .and_then(|(_, end)| Date::parse(end).ok())
        .map_or(Bound::Unknown, |end| Bound::Date(end.next_day()))
}

fn type_tokens(version: &Value) -> Vec<&str> {
    let mut tokens: Vec<&str> = version["legislationType"]
        .as_str()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    tokens.dedup();
    tokens
}

/// Versions that end a provision at an address instead of giving it a new text.
fn terminal(token: &str) -> Option<&'static str> {
    match token {
        "Repeal_Version" => Some("Revogado"),
        "Suppression_Version" => Some("Suprimido"),
        "Suppression_By_Moviment_Version" => Some("Reposicionado"),
        _ => None,
    }
}

fn describe(token: &str) -> Option<&str> {
    Some(match token {
        "Original_Version" => return None,
        "Text_Change_Version" => "Redação dada",
        "Insertion_Version" | "Insertion_By_Moviment_Version" => "Incluído",
        "Reinsertion_Version" => "Reincluído",
        "Renumbering_Version" => "Renumerado",
        "Court_Decision_Version" => "Decisão judicial",
        "Text_Rectification_Version" => "Retificado",
        "Text_Indirect_Change_Version" => "Alteração indireta",
        "Text_Restoration_Version" => "Texto restabelecido",
        "Applicability_Suppression_Version" => "Aplicabilidade suprimida",
        other => other,
    })
}

fn author(version: &Value) -> Value {
    let by = &version["legislationConsolidates"];
    let urn = by["@id"].as_str().and_then(urn_of);

    match (by["name"].as_str(), urn) {
        (None, None) => Value::Null,
        (name, urn) => json!({ "name": name, "urn": urn }),
    }
}

fn with_author(verb: &str, version: &Value) -> String {
    let by = &version["legislationConsolidates"];
    match by["name"].as_str().or_else(|| by["@id"].as_str().and_then(urn_of)) {
        Some(name) => format!("{verb} por {}", normalize(name)),
        None => verb.to_owned(),
    }
}

fn editorial(text: String) -> Note {
    Note {
        kind: NoteKind::Editorial,
        text,
    }
}

fn urn_of(id: &str) -> Option<&str> {
    id.split_once("urn=").map(|(_, urn)| urn)
}

fn label(version: &Value) -> String {
    let name = version["name"].as_str().map(normalize).unwrap_or_default();

    name.trim_end_matches(|c: char| matches!(c, '–' | '—' | '-' | '.') || c.is_whitespace())
        .to_owned()
}

fn label_at(labels: &[&Value], start: Option<Date>) -> String {
    labels
        .iter()
        .rev()
        .find(|version| date(version) <= start)
        .or_else(|| labels.first())
        .map(|version| label(version))
        .unwrap_or_default()
}

fn heading(node: &Value) -> Option<String> {
    let version = latest(node)?;
    let parts: Vec<String> = [label(version), clean(&version["text"])]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();

    (!parts.is_empty()).then(|| parts.join(" — "))
}

fn clean(text: &Value) -> String {
    let Some(text) = text.as_str() else {
        return String::new();
    };
    if !text.contains(['<', '&']) {
        return normalize(text);
    }
    // Block-level LexML paragraphs separate words; inline spans must not.
    let fragment = Html::parse_fragment(&text.replace("<lx:p", " <lx:p").replace("<p ", " <p "));

    normalize(&fragment.root_element().text().collect::<String>())
}

/// The address segment for a version's label (`Art. 5º-A` → `5-A`, `XLVI-A –` → `XLVI-A`).
fn segment_from_label(kind: &str, label: &str) -> Option<String> {
    let numbered = |caps: regex::Captures<'_>| match caps.get(2) {
        Some(suffix) => format!("{}-{}", &caps[1], suffix.as_str()),
        None => caps[1].to_owned(),
    };

    match kind {
        "art" => ART.captures(label).map(numbered),
        "par" if PAR_UNICO.is_match(label) => Some("unico".to_owned()),
        "par" => PAR.captures(label).map(numbered),
        "inc" => INC.captures(label).map(numbered),
        "ali" => ALI.captures(label).map(numbered),
        _ => ITEM.captures(label).map(numbered),
    }
}

/// Fallback when the label is missing or unusual: the LexML id (`inc46-1` → `XLVI-A`, `par1u` → `unico`).
fn segment_from_id(kind: &str, node: &Value) -> Option<String> {
    let token = id_of(node).rsplit(['!', '_']).next()?.split(',').next()?;
    let caps = ID_SEGMENT.captures(token)?;
    let number: u32 = caps[1].parse().ok()?;
    if &caps[2] == "u" {
        return Some("unico".to_owned());
    }

    let base = match kind {
        "inc" => roman(number),
        "ali" => letter(number)?,
        _ => number.to_string(),
    };
    let suffixes = caps[3]
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok().and_then(letter))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .map(|letter| letter.to_uppercase());

    Some(std::iter::once(base).chain(suffixes).collect::<Vec<_>>().join("-"))
}

fn path_at(chain: &[&Ancestor], start: Option<Date>) -> Option<ProvisionPath> {
    let segments: Vec<String> = chain
        .iter()
        .map(|ancestor| {
            let segment = ancestor
                .timeline
                .iter()
                .rev()
                .find(|(date, _)| *date <= start)
                .or_else(|| ancestor.timeline.first())
                .map(|(_, segment)| segment.as_str())
                .unwrap_or_default();
            format!("{}:{segment}", ancestor.kind)
        })
        .collect();

    ProvisionPath::parse(&segments.join("/")).ok()
}

pub(crate) fn roman(mut number: u32) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    for (value, numeral) in NUMERALS {
        while number >= value {
            text.push_str(numeral);
            number -= value;
        }
    }
    text
}

fn letter(number: u32) -> Option<String> {
    (1..=26)
        .contains(&number)
        .then(|| char::from(b'a' + (number - 1) as u8).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_an_unknown_urn_from_a_document() {
        assert!(is_unknown_urn(
            br#"{ "urn": "urn:lex:br:federal:medida.provisoria:2001-08-24;2200"}"#
        ));
        assert!(!is_unknown_urn(include_bytes!(
            "../tests/data/normas-lei-15081-2024.json"
        )));
        assert!(!is_unknown_urn(b"<html>"));
    }

    fn version(id: &str, date: &str, kind: &str, name: Option<&str>, text: &str, extra: Value) -> Value {
        let mut value = json!({
            "legislationIdentifier": format!("urn:x@{date}!{id}"), "legislationDate": date, "legislationType": kind,
            "name": name, "text": text,
        });
        for (key, field) in extra.as_object().unwrap() {
            value[key] = field.clone();
        }
        value
    }

    fn node(id: &str, versions: Vec<Value>, parts: Vec<Value>) -> Value {
        json!({ "legislationIdentifier": format!("urn:x!{id}"), "workExample": versions, "hasPart": parts })
    }

    fn document(parts: Vec<Value>) -> NormasDocument {
        let root = json!({ "legislationIdentifier": "urn:x", "headline": "Norma X", "hasPart": [
            node("articulacao", vec![], parts)
        ]});
        parse_normas(root.to_string().as_bytes()).unwrap()
    }

    fn provision<'a>(document: &'a NormasDocument, path: &str) -> &'a NormasProvision {
        document
            .provisions
            .iter()
            .find(|provision| provision.path.as_str() == path)
            .unwrap_or_else(|| {
                panic!(
                    "{path} missing in {:?}",
                    document.provisions.iter().map(|p| p.path.as_str()).collect::<Vec<_>>()
                )
            })
    }

    #[test]
    fn article_text_comes_from_the_caput_with_dated_versions() {
        let by = json!({ "legislationConsolidates": { "name": "Emenda Constitucional nº 26 de 14/02/2000" } });
        let doc = document(vec![node(
            "art6",
            vec![version(
                "art6",
                "1988-10-05",
                "Original_Version",
                Some("Art. 6º"),
                "",
                json!({}),
            )],
            vec![node(
                "art6_cpt",
                vec![
                    version(
                        "art6_cpt",
                        "1988-10-05",
                        "Original_Version",
                        None,
                        "São direitos sociais a educação.",
                        json!({ "legislationLegalForce": "NotInForce", "temporalCoverage": "1988-10-05/2000-02-13" }),
                    ),
                    version(
                        "art6_cpt",
                        "2000-02-14",
                        "Text_Change_Version",
                        None,
                        "São direitos sociais a educação, a <span xlink:href=\"urn:y\">moradia</span>.",
                        by,
                    ),
                ],
                vec![],
            )],
        )]);

        let art = provision(&doc, "art:6");
        assert!(art.current);
        assert_eq!(art.label, "Art. 6º");
        assert_eq!(art.versions.len(), 2);
        assert_eq!(
            art.versions[0].validity.end,
            Bound::Date(Date::parse("2000-02-14").unwrap())
        );
        assert_eq!(art.versions[1].validity.end, Bound::Open);
        assert_eq!(art.versions[1].text, "São direitos sociais a educação, a moradia.");
        assert_eq!(
            art.versions[1].notes[0].text,
            "Redação dada por Emenda Constitucional nº 26 de 14/02/2000"
        );
    }

    #[test]
    fn repeal_closes_the_last_text_and_leaves_the_current_text() {
        let doc = document(vec![node(
            "art7",
            vec![version(
                "art7",
                "1988-10-05",
                "Original_Version",
                Some("Art. 7º"),
                "",
                json!({}),
            )],
            vec![node(
                "art7_cpt",
                vec![version(
                    "art7_cpt",
                    "1988-10-05",
                    "Original_Version",
                    None,
                    "Direitos:",
                    json!({}),
                )],
                vec![node(
                    "art7_cpt_inc29_ali1",
                    vec![
                        version(
                            "x",
                            "1988-10-05",
                            "Original_Version",
                            Some("a)"),
                            "cinco anos;",
                            json!({}),
                        ),
                        version(
                            "x",
                            "2000-05-25",
                            "Repeal_Version",
                            Some("a)"),
                            "(Revogado)",
                            json!({ "legislationConsolidates": { "name": "EC 28" } }),
                        ),
                    ],
                    vec![],
                )],
            )],
        )]);

        let alinea = provision(&doc, "art:7/ali:a");
        assert!(!alinea.current);
        assert!(provision(&doc, "art:7").current);
        assert_eq!(alinea.versions.len(), 1);
        assert_eq!(alinea.versions[0].text, "cinco anos;");
        assert_eq!(
            alinea.versions[0].validity.end,
            Bound::Date(Date::parse("2000-05-25").unwrap())
        );
        assert_eq!(alinea.versions[0].notes.last().unwrap().text, "Revogado por EC 28");
    }

    #[test]
    fn renumbering_moves_versions_to_the_new_address() {
        let doc = document(vec![node(
            "art29",
            vec![version(
                "art29",
                "1988-10-05",
                "Original_Version",
                Some("Art. 29."),
                "",
                json!({}),
            )],
            vec![node(
                "art29_cpt",
                vec![version(
                    "art29_cpt",
                    "1988-10-05",
                    "Original_Version",
                    None,
                    "O Município:",
                    json!({}),
                )],
                vec![
                    node(
                        "art29_cpt_inc6",
                        vec![
                            version(
                                "a",
                                "1988-10-05",
                                "Original_Version",
                                Some("VI –"),
                                "inviolabilidade",
                                json!({}),
                            ),
                            version(
                                "a",
                                "1992-03-31",
                                "Renumbering_Version",
                                Some("VIII – "),
                                "inviolabilidade",
                                json!({}),
                            ),
                        ],
                        vec![],
                    ),
                    node(
                        "art29_cpt_inc6,emc-1-1992-03-31",
                        vec![version(
                            "b",
                            "1992-03-31",
                            "Insertion_Version",
                            Some("VI –"),
                            "remuneração",
                            json!({}),
                        )],
                        vec![],
                    ),
                ],
            )],
        )]);

        let six = provision(&doc, "art:29/inc:VI");
        assert_eq!(six.versions.len(), 2);
        assert_eq!(six.versions[0].text, "inviolabilidade");
        assert_eq!(six.versions[1].text, "remuneração");
        assert!(six.current);
        let eight = provision(&doc, "art:29/inc:VIII");
        assert_eq!(eight.versions[0].text, "inviolabilidade");
        assert_eq!(eight.label, "VIII");
    }

    #[test]
    fn segments_fall_back_to_the_lexml_id() {
        let node = |id: &str| json!({ "legislationIdentifier": format!("urn:x!art5_cpt_{id}") });

        assert_eq!(
            segment_from_id("inc", &node("inc46-1,emc-142-2026-12-03")).unwrap(),
            "XLVI-A"
        );
        assert_eq!(segment_from_id("par", &node("par1u")).unwrap(), "unico");
        assert_eq!(segment_from_id("ali", &node("ali2")).unwrap(), "b");
        assert_eq!(segment_from_label("art", "Art. 5º-A").unwrap(), "5-A");
        assert_eq!(segment_from_label("par", "Parágrafo único").unwrap(), "unico");
        assert_eq!(segment_from_label("inc", "XLVI-A –").unwrap(), "XLVI-A");
        assert_eq!(segment_from_label("inc", "IV –").unwrap(), "IV");
    }

    #[test]
    fn parses_a_real_capture_with_alteration_blocks() {
        let bytes = include_bytes!("../tests/data/normas-lei-15081-2024.json");
        let doc = parse_normas(bytes).unwrap();

        assert_eq!(doc.urn, "urn:lex:br:federal:lei:2024-12-30;15081");
        assert_eq!(doc.title, "Lei nº 15.081, de 30 de dezembro de 2024");
        assert!(doc.summary.as_deref().unwrap().starts_with("Altera a Lei nº 11.977"));
        assert_eq!(doc.amends, ["urn:lex:br:federal:lei:2009-07-07;11977"]);
        assert!(doc.diagnostics.is_empty(), "{:?}", doc.diagnostics);
        let art3 = provision(&doc, "art:3");
        assert!(art3.versions[0].text.contains("“Art. 2º"), "{}", art3.versions[0].text);
        assert!(art3.versions[0].text.contains("VI apoiará técnica"));
        assert!(doc.provisions.iter().all(|provision| provision.current));
    }
}
