//! Step 1 of the crossing (ADR-005; spec 03, Descoberta): typed candidate pairs over every provision in force,
//! found without an LLM. A candidate is a pair worth reading, never a conflict.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use lexbrasil_domain::finding::FindingType;
use lexbrasil_export::search::tokens;
use regex::Regex;
use serde::Serialize;

pub const METHOD: &str = "lexical-candidates-v7";

// Leftmost match wins, so "não deve" is read as prohibition before "deve" alone; `neutral` only absorbs
// "não é obrigatório", which removes a duty without forbidding anything.
static MODAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?P<neutral>\bnão\s+(?:é|são|será|serão|fica|ficam)\s+(?:obrigad|obrigatóri)\w*)",
        r"|(?P<permission_negated>\bnão\s+(?:é|são|será|serão|fica|ficam)\s+(?:vedad|proibid)\w*)",
        r"|(?P<prohibition>\bnão\s+(?:se\s+)?(?:poderá|poderão|pode|podem|deverá|deverão|deve|devem)\b",
        r"|\bnão\s+(?:é|são|será|serão|fica|ficam)\s+(?:permitid|autorizad|facultad)\w*",
        r"|\b(?:vedad[oa]s?|proibid[oa]s?|defeso)\b)",
        r"|(?P<obligation>\b(?:deverá|deverão|deve|devem|obriga-se|obrigam-se|incumbe)\b",
        r"|\b(?:é|são|fica|ficam|será|serão)\s+(?:obrigad[oa]s?|obrigatóri[oa]s?)\b)",
        r"|(?P<permission>\b(?:poderá|poderão|pode|podem)\b",
        r"|\b(?:é|são|fica|ficam|será|serão)\s+(?:facultad[oa]s?|permitid[oa]s?|autorizad[oa]s?)\b)",
    ))
    .expect("valid modal pattern")
});

static DEADLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:prazo\s+(?:máximo\s+|mínimo\s+|improrrogável\s+)?(?:de|não\s+superior\s+a|não\s+inferior\s+a)",
        r"|dentro\s+(?:do\s+prazo\s+)?de|em\s+até)\s+(?:até\s+)?",
        r"(?P<number>\d{1,4}|\p{L}+(?:\s+(?:e\s+)?\p{L}+){0,5}?)\s*(?:\([^)]{1,40}\)\s*)?",
        r"(?P<unit>dias?|meses|m[eê]s|anos?|horas?)\b(?P<working>\s+úteis)?",
    ))
    .expect("valid deadline pattern")
});

// The competent body is the run of capitalised words after the preposition ("Superior Tribunal de Justiça").
static COMPETENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?:\b[Cc]ompete|\bCOMPETE)(?:\s+\p{Ll}+mente)?(?:\s*,\s*[^,:;]{1,40},)?\s+(?:à|ao|aos|às|a)\s+",
        r"(?P<body>\p{Lu}\p{L}*(?:\s+(?:(?:de|do|da|dos|das|e)\s+)?\p{Lu}\p{L}*)*)",
    ))
    .expect("valid competence pattern")
});

// "Esta Lei" in two different norms names two different laws, so equal wording does not mean the same object.
static SELF_REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:esta|desta|nesta|presente)\s+(?:lei|medida\s+provisória|código|decreto|consolidação|emenda)\b",
    )
    .expect("valid self-reference pattern")
});

// "Sua competência", "seus julgados": each body speaks of its own, so equal wording is not the same object.
static POSSESSIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:sua|seu|suas|seus)\b").expect("valid possessive pattern"));

// Shared competence is the rule (Estados and Municípios may both act); overlap only conflicts when one is exclusive.
static EXCLUSIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:privativ|exclusiv)\w*|\boriginariamente\b").expect("valid exclusivity pattern")
});

/// A task found almost verbatim under this many bodies is institutional routine ("aprovar o regimento interno"),
/// like a frequent term in IDF, not an overlap between them.
const ROUTINE_BODIES: usize = 3;
const ROUTINE_SCORE: f64 = 0.9;

/// Fewer content terms than this cannot say what the clause is about ("licitação;").
const MIN_TERMS: usize = 4;

// Amending provisions quote another norm's wording; reading the quote as a rule of their own would pair a law with itself.
static AMENDMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\bpassam?\s+a\s+vigorar\b|[“"]\s*(?:art\.|§)|\bacrescid[oa]s?\s+d[oa]s?\s+seguintes?\b"#)
        .expect("valid amendment pattern")
});

/// Words that carry the role itself, numbers and units: they must not make two clauses look alike.
const IGNORED: &[&str] = &[
    "deve",
    "devem",
    "devera",
    "deverao",
    "vedado",
    "vedada",
    "vedados",
    "vedadas",
    "proibido",
    "proibida",
    "proibidos",
    "proibidas",
    "defeso",
    "pode",
    "podem",
    "podera",
    "poderao",
    "obrigado",
    "obrigada",
    "obrigados",
    "obrigadas",
    "obrigatorio",
    "obrigatoria",
    "obrigatorios",
    "obrigatorias",
    "obriga",
    "obrigam",
    "facultado",
    "facultada",
    "facultados",
    "facultadas",
    "permitido",
    "permitida",
    "permitidos",
    "permitidas",
    "autorizado",
    "autorizada",
    "autorizados",
    "autorizadas",
    "fica",
    "ficam",
    "incumbe",
    "compete",
    "prazo",
    "dias",
    "dia",
    "meses",
    "mes",
    "anos",
    "ano",
    "horas",
    "uteis",
];

/// One provision in force. `path` is structural (`art:5/inc:II`); its ancestors are its prefixes. Of identical texts
/// in different norms only the first in input order takes part, so callers pass the oldest norms first: an amending law that repeats the
/// wording it inserts, or a yearly law that repeats last year's, then adds nothing.
pub struct Provision<'a> {
    pub norm: &'a str,
    pub path: &'a str,
    pub text: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Obligation,
    Permission,
    Prohibition,
    Deadline,
    Competence,
}

/// The part of a provision that carries the role. Offsets are in characters of the provision text.
#[derive(Clone, Debug, Serialize)]
pub struct Side {
    pub provision: usize,
    pub role: Role,
    pub start: usize,
    pub end: usize,
    pub excerpt: String,
    /// The enumerating provision the role comes from ("É vedado à União:"), when the text itself has none.
    pub header: Option<usize>,
    /// Deadline (`30 dias`) or competent body (`Supremo Tribunal Federal`).
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub kind: FindingType,
    pub score: f64,
    pub sides: [Side; 2],
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Limits {
    /// Minimum TF-IDF cosine between the two clauses.
    pub min_score: f64,
    pub per_type: usize,
    /// How many kept pairs of one type a single provision may appear in, so one busy text does not fill the list.
    pub per_provision: usize,
    /// How many kept pairs of one type the same two norms may share, so parallel lists of one law do not fill it.
    pub per_norm_pair: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Counters {
    pub provisions: usize,
    pub amendments_skipped: usize,
    pub duplicates_skipped: usize,
    pub sides: BTreeMap<&'static str, usize>,
    /// Distinct provision pairs at or above `min_score`.
    pub generated: BTreeMap<&'static str, usize>,
    pub kept: BTreeMap<&'static str, usize>,
}

pub struct Outcome {
    pub candidates: Vec<Candidate>,
    pub counters: Counters,
}

struct Draft {
    side: Side,
    /// Text compared with the other side: the clause, or the enumeration that leads to it.
    compared: String,
    /// `(value, unit)` of a deadline, or the folded competent body.
    key: Option<(u32, String)>,
    /// Modal roles found in the same clause, as bits. A clause that both orders and forbids ("deverá…, vedado…")
    /// already holds its own exception and stays out of direct pairs.
    signature: u8,
    /// Every deadline of the clause: two clauses that both say "180 dias … ou 90 dias" do not disagree.
    deadlines: Vec<(u32, String)>,
    /// The competence is given as exclusive somewhere along its enumeration.
    exclusive: bool,
    self_reference: bool,
}

pub fn find(provisions: &[Provision], limits: &Limits) -> Outcome {
    let mut counters = Counters {
        provisions: provisions.len(),
        ..Counters::default()
    };
    let index: HashMap<(&str, &str), usize> = provisions
        .iter()
        .enumerate()
        .map(|(i, provision)| ((provision.norm, provision.path), i))
        .collect();

    let mut drafts = Vec::new();
    let mut seen: HashMap<String, &str> = HashMap::new();
    for (i, provision) in provisions.iter().enumerate() {
        // The wording an amending article inserts is stored as that article's items, so the whole subtree goes.
        let amended = std::iter::once(provision.path)
            .chain(ancestors(provision.path))
            .filter_map(|path| index.get(&(provision.norm, path)))
            .any(|&a| AMENDMENT.is_match(provisions[a].text));
        if amended {
            counters.amendments_skipped += 1;
            continue;
        }
        if is_header(provision.text) {
            continue;
        }
        // Inside one norm equal items under different headers mean different things; only copies between norms go.
        if *seen.entry(normalized(provision.text)).or_insert(provision.norm) != provision.norm {
            counters.duplicates_skipped += 1;
            continue;
        }
        drafts.extend(modal_sides(provisions, &index, i));
        drafts.extend(deadline_sides(provision.text, i));
        drafts.extend(competence_sides(provisions, &index, i));
    }
    for draft in &drafts {
        *counters.sides.entry(role_name(draft.side.role)).or_default() += 1;
    }

    let vocabulary = Vocabulary::new(provisions);
    let vectors: Vec<Vec<(u32, f64)>> = drafts.iter().map(|draft| vocabulary.vector(&draft.compared)).collect();
    let apart = |a: usize, b: usize| {
        let (x, y) = (
            &provisions[drafts[a].side.provision],
            &provisions[drafts[b].side.provision],
        );
        let same_norm = x.norm == y.norm;
        drafts[a].side.provision != drafts[b].side.provision
            && (!same_norm || root(x.path) != root(y.path))
            && (same_norm || !(drafts[a].self_reference && drafts[b].self_reference))
    };
    let with = |roles: &[Role]| -> Vec<usize> {
        (0..drafts.len())
            .filter(|&d| roles.contains(&drafts[d].side.role) && vectors[d].len() >= MIN_TERMS)
            .collect()
    };

    let mut candidates = Vec::new();
    let searches: [(FindingType, Vec<usize>, Vec<usize>); 3] = [
        (
            FindingType::Direct,
            with(&[Role::Obligation, Role::Permission]),
            with(&[Role::Prohibition]),
        ),
        (FindingType::Numeric, with(&[Role::Deadline]), with(&[Role::Deadline])),
        (
            FindingType::Competence,
            with(&[Role::Competence]),
            with(&[Role::Competence]),
        ),
    ];
    for (kind, left, right) in searches {
        let pairs = score_pairs(&vectors, &left, &right, limits.min_score, |a, b| {
            apart(a, b)
                && match kind {
                    FindingType::Direct => pure(drafts[a].signature) && pure(drafts[b].signature),
                    FindingType::Numeric => {
                        let (x, y) = (&drafts[a], &drafts[b]);
                        a < b
                            && x.key.as_ref().zip(y.key.as_ref()).is_some_and(|(kx, ky)| {
                                kx.1 == ky.1 && !y.deadlines.contains(kx) && !x.deadlines.contains(ky)
                            })
                    }
                    _ => {
                        a < b
                            && drafts[a].key != drafts[b].key
                            && (drafts[a].exclusive || drafts[b].exclusive)
                            && !(drafts[a].self_reference && drafts[b].self_reference)
                            && normalized(&drafts[a].compared) != normalized(&drafts[b].compared)
                    }
                }
        });
        let pairs = if kind == FindingType::Competence {
            without_routine(pairs, &drafts)
        } else {
            pairs
        };
        let distinct = distinct_pairs(pairs, &drafts);
        counters.generated.insert(kind_name(kind), distinct.len());

        let mut uses: HashMap<usize, usize> = HashMap::new();
        let mut norm_pairs: HashMap<(&str, &str), usize> = HashMap::new();
        let mut kept = 0;
        for (a, b, score) in distinct {
            if kept == limits.per_type {
                break;
            }
            let (pa, pb) = (drafts[a].side.provision, drafts[b].side.provision);
            if [pa, pb]
                .iter()
                .any(|p| uses.get(p).copied().unwrap_or(0) >= limits.per_provision)
            {
                continue;
            }
            let norms = {
                let (x, y) = (provisions[pa].norm, provisions[pb].norm);
                (x.min(y), x.max(y))
            };
            if norm_pairs.get(&norms).copied().unwrap_or(0) >= limits.per_norm_pair {
                continue;
            }
            *norm_pairs.entry(norms).or_default() += 1;
            *uses.entry(pa).or_default() += 1;
            *uses.entry(pb).or_default() += 1;
            kept += 1;
            candidates.push(Candidate {
                kind,
                score: (score * 1000.0).round() / 1000.0,
                sides: [drafts[a].side.clone(), drafts[b].side.clone()],
            });
        }
        counters.kept.insert(kind_name(kind), kept);
    }

    Outcome { candidates, counters }
}

fn modal_sides(provisions: &[Provision], index: &HashMap<(&str, &str), usize>, i: usize) -> Vec<Draft> {
    let text = provisions[i].text;
    let mut clauses: BTreeMap<(usize, usize), Vec<Role>> = BTreeMap::new();
    for captures in MODAL.captures_iter(text) {
        if let Some((role, found)) = modal_role(&captures) {
            let roles = clauses.entry(clause(text, found.start(), found.end())).or_default();
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
    }
    if !clauses.is_empty() {
        return clauses
            .into_iter()
            .flat_map(|((start, end), roles)| {
                let signature = roles.iter().fold(0, |bits, &role| bits | bit(role));
                roles.into_iter().map(move |role| Draft {
                    side: side(i, role, text, start, end, None, None),
                    compared: text[start..end].to_owned(),
                    key: None,
                    signature,
                    deadlines: Vec::new(),
                    exclusive: false,
                    self_reference: SELF_REFERENCE.is_match(&text[start..end]),
                })
            })
            .collect();
    }

    // An enumerated item takes its role from the header that introduces it ("É vedado à União:").
    let inherited = inherited(provisions, index, i, |header| {
        let colon = header.trim_end().len() - 1;
        MODAL.captures_iter(header).find_map(|captures| {
            let (role, found) = modal_role(&captures)?;
            (clause(header, found.start(), found.end()).1 == colon)
                .then(|| (role, header[found.end()..colon].to_owned()))
        })
    });
    let Some((header, (role, rest), chain)) = inherited else {
        return Vec::new();
    };
    segments(text)
        .into_iter()
        .map(|(start, end)| {
            let compared = format!("{rest} {chain} {}", &text[start..end]);
            Draft {
                side: side(i, role, text, start, end, Some(header), None),
                self_reference: SELF_REFERENCE.is_match(&compared),
                compared,
                key: None,
                signature: bit(role),
                deadlines: Vec::new(),
                exclusive: false,
            }
        })
        .collect()
}

fn modal_role<'t>(captures: &regex::Captures<'t>) -> Option<(Role, regex::Match<'t>)> {
    [
        ("prohibition", Role::Prohibition),
        ("obligation", Role::Obligation),
        ("permission", Role::Permission),
        ("permission_negated", Role::Permission),
    ]
    .into_iter()
    .find_map(|(name, role)| captures.name(name).map(|found| (role, found)))
}

fn deadline_sides(text: &str, i: usize) -> Vec<Draft> {
    let mut drafts: Vec<Draft> = DEADLINE
        .captures_iter(text)
        .filter_map(|captures| {
            let found = captures.get(0)?;
            let value = number(&captures["number"])?;
            let unit = match captures["unit"].to_lowercase().as_str() {
                "dia" | "dias" if captures.name("working").is_some() => "dias úteis",
                "dia" | "dias" => "dias",
                "mês" | "mes" | "meses" => "meses",
                "ano" | "anos" => "anos",
                _ => "horas",
            };
            let (start, end) = clause(text, found.start(), found.end());
            Some(Draft {
                side: side(
                    i,
                    Role::Deadline,
                    text,
                    start,
                    end,
                    None,
                    Some(format!("{value} {unit}")),
                ),
                compared: text[start..end].to_owned(),
                key: Some((value, unit.to_owned())),
                signature: 0,
                deadlines: Vec::new(),
                exclusive: false,
                self_reference: SELF_REFERENCE.is_match(&text[start..end]),
            })
        })
        .collect();
    let all: Vec<(usize, (u32, String))> = drafts
        .iter()
        .filter_map(|draft| Some((draft.side.start, draft.key.clone()?)))
        .collect();
    for draft in &mut drafts {
        draft.deadlines = all
            .iter()
            .filter(|(at, _)| *at == draft.side.start)
            .map(|(_, key)| key.clone())
            .collect();
    }
    drafts
}

fn competence_sides(provisions: &[Provision], index: &HashMap<(&str, &str), usize>, i: usize) -> Vec<Draft> {
    let text = provisions[i].text;
    if let Some(captures) = COMPETENCE.captures(text) {
        let (found, body) = (captures.get(0).expect("whole match"), &captures["body"]);
        let (start, end) = clause(text, found.start(), found.end());
        let compared = text[found.end()..end.max(found.end())].to_owned();
        return vec![Draft {
            side: side(i, Role::Competence, text, start, end, None, Some(body.to_owned())),
            self_reference: SELF_REFERENCE.is_match(&compared) || POSSESSIVE.is_match(&compared),
            compared,
            key: Some((0, body.to_lowercase())),
            signature: 0,
            deadlines: Vec::new(),
            exclusive: EXCLUSIVE.is_match(&text[start..end]),
        }];
    }
    let Some((header, body, chain)) = inherited(provisions, index, i, |header| {
        COMPETENCE.captures(header).map(|captures| captures["body"].to_owned())
    }) else {
        return Vec::new();
    };
    segments(text)
        .into_iter()
        .map(|(start, end)| {
            let compared = format!("{chain} {}", &text[start..end]);
            Draft {
                exclusive: EXCLUSIVE.is_match(&compared) || EXCLUSIVE.is_match(provisions[header].text),
                side: side(i, Role::Competence, text, start, end, Some(header), Some(body.clone())),
                self_reference: SELF_REFERENCE.is_match(&compared) || POSSESSIVE.is_match(&compared),
                compared,
                key: Some((0, body.to_lowercase())),
                signature: 0,
                deadlines: Vec::new(),
            }
        })
        .collect()
}

/// The nearest enumerating ancestor whose text yields `found`, with the texts of the headers in between. The chain
/// stops at the first ancestor that is not a header ending in ':'.
fn inherited<T>(
    provisions: &[Provision],
    index: &HashMap<(&str, &str), usize>,
    i: usize,
    found: impl Fn(&str) -> Option<T>,
) -> Option<(usize, T, String)> {
    let provision = &provisions[i];
    let mut compared = Vec::new();
    for path in ancestors(provision.path) {
        let &a = index.get(&(provision.norm, path))?;
        let text = provisions[a].text;
        if !is_header(text) {
            return None;
        }
        if let Some(value) = found(text) {
            compared.reverse();
            return Some((a, value, compared.join(" ")));
        }
        compared.push(text);
    }
    None
}

fn side(
    provision: usize,
    role: Role,
    text: &str,
    start: usize,
    end: usize,
    header: Option<usize>,
    detail: Option<String>,
) -> Side {
    let excerpt = text[start..end].trim();
    let start = start + (text[start..end].len() - text[start..end].trim_start().len());
    Side {
        provision,
        role,
        start: chars(text, start),
        end: chars(text, start) + excerpt.chars().count(),
        excerpt: excerpt.to_owned(),
        header,
        detail,
    }
}

/// Byte bounds of the clause around `from..to`: between `;`, `:` or a sentence-ending period.
fn clause(text: &str, from: usize, to: usize) -> (usize, usize) {
    let stop = |at: usize, c: char| match c {
        ';' | ':' => true,
        '.' => {
            let rest = &text[at + 1..];
            rest.chars().next().is_none_or(char::is_whitespace)
                && rest.trim_start().chars().next().is_none_or(char::is_uppercase)
        }
        _ => false,
    };
    let start = text[..from]
        .char_indices()
        .rev()
        .find(|&(at, c)| stop(at, c))
        .map_or(0, |(at, c)| at + c.len_utf8());
    let end = text[to..]
        .char_indices()
        .find(|&(at, c)| stop(to + at, c))
        .map_or(text.len(), |(at, _)| to + at);
    (start, end)
}

fn bit(role: Role) -> u8 {
    match role {
        Role::Obligation => 1,
        Role::Permission => 2,
        Role::Prohibition => 4,
        _ => 0,
    }
}

/// False when the clause orders or permits and also forbids.
fn pure(signature: u8) -> bool {
    signature & 4 == 0 || signature & 3 == 0
}

/// Structural ancestors of a path, nearest first: `art:1/inc:I/ali:a` → `art:1/inc:I`, `art:1`.
fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    path.rmatch_indices('/').map(move |(at, _)| &path[..at])
}

fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Byte ranges of the clauses of an enumerated item: "o habeas corpus …; o mandado de segurança …" are two matters.
fn segments(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let end = clause(text, start, start).1;
        if !text[start..end].trim().is_empty() {
            ranges.push((start, end));
        }
        start = end + text[end..].chars().next().map_or(1, char::len_utf8);
    }
    ranges
}

fn is_header(text: &str) -> bool {
    text.trim_end().ends_with(':')
}

fn chars(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

fn root(path: &str) -> &str {
    path.split('/').next().unwrap_or(path)
}

fn without_routine(pairs: Vec<(usize, usize, f64)>, drafts: &[Draft]) -> Vec<(usize, usize, f64)> {
    let mut bodies: HashMap<usize, HashSet<&str>> = HashMap::new();
    for &(a, b, score) in &pairs {
        if score >= ROUTINE_SCORE {
            for (side, other) in [(a, b), (b, a)] {
                let entry = bodies.entry(side).or_default();
                entry.extend(drafts[side].key.as_ref().map(|key| key.1.as_str()));
                entry.extend(drafts[other].key.as_ref().map(|key| key.1.as_str()));
            }
        }
    }
    let routine = |side: usize| bodies.get(&side).is_some_and(|set| set.len() >= ROUTINE_BODIES);
    pairs
        .into_iter()
        .filter(|&(a, b, _)| !routine(a) && !routine(b))
        .collect()
}

/// Best score per distinct provision pair, best first; ties ordered by position for a stable result.
fn distinct_pairs(mut pairs: Vec<(usize, usize, f64)>, drafts: &[Draft]) -> Vec<(usize, usize, f64)> {
    pairs.sort_by(|x, y| y.2.total_cmp(&x.2).then(x.0.cmp(&y.0)).then(x.1.cmp(&y.1)));
    let mut seen = HashSet::new();
    pairs
        .into_iter()
        .filter(|&(a, b, _)| {
            let (pa, pb) = (drafts[a].side.provision, drafts[b].side.provision);
            seen.insert((pa.min(pb), pa.max(pb)))
        })
        .collect()
}

/// Cosine of every left/right pair sharing a term, through an inverted index of the right side.
fn score_pairs(
    vectors: &[Vec<(u32, f64)>],
    left: &[usize],
    right: &[usize],
    min_score: f64,
    keep: impl Fn(usize, usize) -> bool,
) -> Vec<(usize, usize, f64)> {
    let mut postings: HashMap<u32, Vec<(usize, f64)>> = HashMap::new();
    for (position, &draft) in right.iter().enumerate() {
        for &(term, weight) in &vectors[draft] {
            postings.entry(term).or_default().push((position, weight));
        }
    }
    let mut scores = vec![0.0; right.len()];
    let mut touched = Vec::new();
    let mut pairs = Vec::new();
    for &a in left {
        for (term, weight) in &vectors[a] {
            for &(position, other) in postings.get(term).map_or(&[][..], Vec::as_slice) {
                if scores[position] == 0.0 {
                    touched.push(position);
                }
                scores[position] += weight * other;
            }
        }
        for position in touched.drain(..) {
            let score = std::mem::take(&mut scores[position]);
            if score >= min_score && keep(a, right[position]) {
                pairs.push((a, right[position], score));
            }
        }
    }
    pairs
}

struct Vocabulary {
    ids: HashMap<String, u32>,
    idf: Vec<f64>,
}

impl Vocabulary {
    fn new(provisions: &[Provision]) -> Self {
        let mut ids = HashMap::new();
        let mut df: Vec<u32> = Vec::new();
        for provision in provisions {
            let mut terms = tokens(provision.text);
            terms.sort();
            terms.dedup();
            for term in terms {
                let next = ids.len() as u32;
                let id = *ids.entry(term).or_insert(next);
                if id as usize == df.len() {
                    df.push(0);
                }
                df[id as usize] += 1;
            }
        }
        let total = provisions.len() as f64;
        let idf = df
            .iter()
            .map(|&df| (1.0 + (total - f64::from(df) + 0.5) / (f64::from(df) + 0.5)).ln())
            .collect();

        Self { ids, idf }
    }

    /// Normalised TF-IDF vector sorted by term id, without role words and numbers.
    fn vector(&self, text: &str) -> Vec<(u32, f64)> {
        let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
        for term in tokens(text) {
            if IGNORED.contains(&term.as_str()) || term.chars().all(|c| c.is_ascii_digit()) || unit(&term).is_some() {
                continue;
            }
            if let Some(&id) = self.ids.get(&term) {
                *counts.entry(id).or_default() += 1;
            }
        }
        let mut vector: Vec<(u32, f64)> = counts
            .into_iter()
            .map(|(id, count)| (id, (1.0 + f64::from(count).ln()) * self.idf[id as usize]))
            .collect();
        let norm = vector.iter().map(|(_, weight)| weight * weight).sum::<f64>().sqrt();
        for (_, weight) in &mut vector {
            *weight /= norm.max(f64::MIN_POSITIVE);
        }
        vector
    }
}

/// Cardinal written in digits or in Portuguese words ("cento e oitenta", "dois mil").
fn number(words: &str) -> Option<u32> {
    if let Ok(value) = words.parse() {
        return Some(value);
    }
    let (mut total, mut group) = (0, 0);
    for word in words.split_whitespace().map(str::to_lowercase) {
        match word.as_str() {
            "e" => {}
            "mil" => {
                total += group.max(1) * 1000;
                group = 0;
            }
            _ => group += unit(&word)?,
        }
    }
    Some(total + group).filter(|&value| value > 0)
}

fn unit(word: &str) -> Option<u32> {
    let value = match word {
        "um" | "uma" => 1,
        "dois" | "duas" => 2,
        "três" | "tres" => 3,
        "quatro" => 4,
        "cinco" => 5,
        "seis" => 6,
        "sete" => 7,
        "oito" => 8,
        "nove" => 9,
        "dez" => 10,
        "onze" => 11,
        "doze" => 12,
        "treze" => 13,
        "catorze" | "quatorze" => 14,
        "quinze" => 15,
        "dezesseis" => 16,
        "dezessete" => 17,
        "dezoito" => 18,
        "dezenove" => 19,
        "vinte" => 20,
        "trinta" => 30,
        "quarenta" => 40,
        "cinquenta" | "cinqüenta" => 50,
        "sessenta" => 60,
        "setenta" => 70,
        "oitenta" => 80,
        "noventa" => 90,
        "cem" | "cento" => 100,
        "duzentos" | "duzentas" => 200,
        "trezentos" | "trezentas" => 300,
        "quatrocentos" | "quatrocentas" => 400,
        "quinhentos" | "quinhentas" => 500,
        "seiscentos" | "seiscentas" => 600,
        "setecentos" | "setecentas" => 700,
        "oitocentos" | "oitocentas" => 800,
        "novecentos" | "novecentas" => 900,
        _ => return None,
    };
    Some(value)
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Obligation => "obligation",
        Role::Permission => "permission",
        Role::Prohibition => "prohibition",
        Role::Deadline => "deadline",
        Role::Competence => "competence",
    }
}

fn kind_name(kind: FindingType) -> &'static str {
    match kind {
        FindingType::Direct => "direct",
        FindingType::Numeric => "numeric",
        _ => "competence",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        min_score: 0.5,
        per_type: 10,
        per_provision: 3,
        per_norm_pair: 3,
    };

    fn corpus(items: &[(&'static str, &'static str, &'static str)]) -> Vec<Provision<'static>> {
        let filler = [
            ("f", "art:1", "A empresa manterá registro das reuniões do conselho."),
            ("f", "art:2", "O órgão publicará relatório anual de atividades."),
            ("f", "art:3", "Esta norma entra em vigor na data de sua publicação."),
        ];
        items
            .iter()
            .chain(filler.iter())
            .map(|&(norm, path, text)| Provision { norm, path, text })
            .collect()
    }

    fn of(outcome: &Outcome, kind: FindingType) -> Vec<&Candidate> {
        outcome.candidates.iter().filter(|c| c.kind == kind).collect()
    }

    #[test]
    fn pairs_obligation_and_prohibition_of_the_same_action() {
        let provisions = corpus(&[
            (
                "a",
                "art:1",
                "Se a empresa pertencer ao grupo X, deve divulgar os dados financeiros anuais.",
            ),
            (
                "b",
                "art:7",
                "Se a empresa pertencer ao grupo Y, não deve divulgar os dados financeiros anuais.",
            ),
            (
                "a",
                "art:2",
                "A sociedade não deverá divulgar os dados financeiros anuais.",
            ),
            (
                "a",
                "art:2/par:1",
                "A sociedade deverá divulgar os dados financeiros anuais.",
            ),
        ]);
        let outcome = find(&provisions, &LIMITS);
        let direct = of(&outcome, FindingType::Direct);

        assert!(
            direct
                .iter()
                .any(|c| c.sides[0].provision == 0 && c.sides[1].provision == 1)
        );
        assert!(
            !direct
                .iter()
                .any(|c| [2, 3].contains(&c.sides[0].provision) && [2, 3].contains(&c.sides[1].provision)),
            "a pair inside one article is a rule and its exception, not a candidate"
        );
        let side = &direct.iter().find(|c| c.sides[1].provision == 1).unwrap().sides[1];
        assert_eq!(side.role, Role::Prohibition);
        let text: Vec<char> = provisions[1].text.chars().collect();
        assert_eq!(text[side.start..side.end].iter().collect::<String>(), side.excerpt);
    }

    #[test]
    fn enumerated_items_take_the_role_of_their_header_and_quotes_are_skipped() {
        let provisions = corpus(&[
            (
                "cf",
                "art:150",
                "Sem prejuízo de outras garantias, é vedado à União, aos Estados e aos Municípios:",
            ),
            (
                "cf",
                "art:150/inc:I",
                "instituir tributo sobre templos de qualquer culto;",
            ),
            (
                "l",
                "art:3",
                "A União deverá instituir tributo sobre templos de qualquer culto.",
            ),
            (
                "m",
                "art:1",
                "A Lei nº 1 passa a vigorar com a seguinte redação: “Art. 2º A União deverá instituir tributo sobre templos de qualquer culto.”",
            ),
        ]);
        let outcome = find(&provisions, &LIMITS);
        let direct = of(&outcome, FindingType::Direct);

        assert_eq!(direct.len(), 1, "{direct:?}");
        assert_eq!(direct[0].sides[0].provision, 2);
        assert_eq!(direct[0].sides[1].provision, 1);
        assert_eq!(direct[0].sides[1].header, Some(0));
        assert_eq!(outcome.counters.amendments_skipped, 1);
    }

    #[test]
    fn pairs_different_deadlines_for_the_same_act() {
        let provisions = corpus(&[
            (
                "a",
                "art:4",
                "O recurso será interposto no prazo de 30 (trinta) dias da intimação da decisão.",
            ),
            (
                "b",
                "art:9",
                "O recurso será interposto no prazo de quinze dias da intimação da decisão.",
            ),
            (
                "c",
                "art:2",
                "O recurso será interposto no prazo de trinta dias da intimação da decisão.",
            ),
            (
                "d",
                "art:5",
                "O recurso será interposto no prazo de quinze dias úteis da intimação da decisão.",
            ),
        ]);
        let outcome = find(&provisions, &LIMITS);
        let numeric = of(&outcome, FindingType::Numeric);
        let pairs: Vec<(usize, usize)> = numeric
            .iter()
            .map(|c| (c.sides[0].provision, c.sides[1].provision))
            .collect();

        assert!(pairs.contains(&(0, 1)) && pairs.contains(&(1, 2)), "{pairs:?}");
        assert!(!pairs.contains(&(0, 2)), "equal deadlines are not a candidate");
        assert!(
            !pairs.iter().any(|&(a, b)| a == 3 || b == 3),
            "working days are another unit"
        );
        let side = &numeric.iter().find(|c| c.sides[0].provision == 0).unwrap().sides[0];
        assert_eq!(side.detail.as_deref(), Some("30 dias"));
    }

    #[test]
    fn pairs_the_same_matter_given_to_different_bodies() {
        let provisions = corpus(&[
            (
                "cf",
                "art:102",
                "Compete ao Supremo Tribunal Federal, precipuamente, a guarda da Constituição, cabendo-lhe:",
            ),
            ("cf", "art:102/inc:I", "processar e julgar, originariamente:"),
            (
                "cf",
                "art:102/inc:I/ali:d",
                "o habeas corpus, sendo paciente Ministro de Estado ou Comandante; o mandado de segurança contra atos \
                 do Presidente da República e das Mesas da Câmara dos Deputados e do Senado Federal;",
            ),
            ("cf", "art:105", "Compete ao Superior Tribunal de Justiça:"),
            ("cf", "art:105/inc:I", "processar e julgar, originariamente:"),
            (
                "cf",
                "art:105/inc:I/ali:c",
                "o habeas corpus, quando o coator for Ministro de Estado ou Comandante;",
            ),
        ]);
        let outcome = find(&provisions, &LIMITS);
        let competence = of(&outcome, FindingType::Competence);

        assert_eq!(competence.len(), 1, "{competence:?}");
        let [a, b] = &competence[0].sides;
        assert_eq!((a.provision, b.provision), (2, 5));
        assert_eq!(a.detail.as_deref(), Some("Supremo Tribunal Federal"));
        assert_eq!(b.detail.as_deref(), Some("Superior Tribunal de Justiça"));
        assert_eq!(a.header, Some(0));
    }

    #[test]
    fn copies_self_references_and_parallel_lists_are_not_candidates() {
        let provisions = corpus(&[
            // An older law and the later law that repeats the paragraph it inserts.
            (
                "old",
                "art:2/par:7",
                "A licitação deverá ser específica para novos empreendimentos, sendo vedada a participação de usinas existentes.",
            ),
            (
                "new",
                "art:18/par:7",
                "A licitação deverá ser específica para novos empreendimentos, sendo vedada a participação de usinas existentes.",
            ),
            // Yearly law with the same structure and a slightly different wording.
            (
                "ldo",
                "art:9",
                "A licitação deverá ser específica para novos empreendimentos ou ampliações, sendo vedada a participação de usinas existentes.",
            ),
            // "Esta Lei" names a different law in each norm.
            (
                "x",
                "art:30",
                "O Poder Executivo regulamentará esta Lei no prazo de noventa dias, contado da data de sua publicação.",
            ),
            (
                "y",
                "art:40",
                "O Poder Executivo regulamentará esta Lei no prazo de sessenta dias, contado da data de sua publicação.",
            ),
            // The same task given to each level of government in parallel lists.
            ("z", "art:42", "Compete aos Estados:"),
            (
                "z",
                "art:42/inc:III",
                "criar e manter programas e projetos para as políticas públicas de juventude;",
            ),
            ("z", "art:43", "Compete aos Municípios:"),
            (
                "z",
                "art:43/inc:III",
                "criar e manter programas e projetos para as políticas públicas de juventude;",
            ),
            // Items of the wording an amending article inserts into another law.
            (
                "w",
                "art:1",
                "A Lei nº 11.508 passa a vigorar acrescida do seguinte art. 6º-A:",
            ),
            (
                "w",
                "art:1/par:4",
                "A empresa não poderá alienar os bens antes de incorporados ao ativo imobilizado da empresa.",
            ),
            (
                "v",
                "art:8",
                "A empresa deverá alienar os bens antes de incorporados ao ativo imobilizado da empresa.",
            ),
            // Two clauses that both carry the same pair of deadlines.
            (
                "p",
                "art:219/inc:I",
                "pensão requerida em até 180 (cento e oitenta) dias após o óbito, para os filhos menores, ou em até 90 (noventa) dias após o óbito, para os demais dependentes;",
            ),
            (
                "q",
                "art:74/inc:I",
                "pensão requerida em até cento e oitenta dias após o óbito, para os filhos menores, ou em até noventa dias após o óbito, para os demais dependentes;",
            ),
            // The same task for every agency board.
            ("ag1", "art:22", "Compete privativamente ao Conselho Diretor:"),
            (
                "ag1",
                "art:22/inc:XI",
                "resolver sobre a aquisição e a alienação de bens imóveis da agência;",
            ),
            ("ag2", "art:89", "Compete privativamente à Diretoria Colegiada:"),
            (
                "ag2",
                "art:89/inc:V",
                "resolver sobre a aquisição e alienação de bens imóveis da agência;",
            ),
            ("ag3", "art:15", "Compete privativamente à Diretoria Executiva:"),
            (
                "ag3",
                "art:15/inc:IV",
                "resolver sobre aquisição e a alienação de bens imóveis da agência;",
            ),
            // Shared tasks of two levels of government, neither exclusive.
            ("u", "art:7", "Compete à União:"),
            (
                "u",
                "art:7/inc:II",
                "apoiar os Estados e os Municípios no mapeamento das áreas de risco de desastre;",
            ),
            ("u", "art:8", "Compete aos Estados:"),
            (
                "u",
                "art:8/inc:V",
                "apoiar os Municípios no mapeamento das áreas de risco de desastre;",
            ),
            // Each court protects its own competence.
            (
                "cf",
                "art:102",
                "Compete ao Supremo Tribunal Federal processar e julgar a reclamação para a preservação de sua competência e garantia da autoridade de suas decisões.",
            ),
            (
                "cf",
                "art:111-A",
                "Compete ao Tribunal Superior do Trabalho processar e julgar a reclamação para a preservação de sua competência e garantia da autoridade de suas decisões.",
            ),
        ]);
        let outcome = find(&provisions, &LIMITS);

        assert_eq!(outcome.counters.duplicates_skipped, 1);
        assert_eq!(outcome.counters.amendments_skipped, 2);
        assert!(outcome.candidates.is_empty(), "{:#?}", outcome.candidates);
    }

    #[test]
    fn reads_numbers_written_in_words() {
        assert_eq!(number("cento e oitenta"), Some(180));
        assert_eq!(number("dois mil"), Some(2000));
        assert_eq!(number("30"), Some(30));
        assert_eq!(number("vigência de dois"), None);
    }
}
