//! Contract of the AI investigation (docs/decisions/ADR-005): the JSON the agents must return and the check that
//! every cited excerpt exists in the stored text. Nothing here trusts the model: offsets are recomputed.

use lexbrasil_domain::finding::FindingType;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// A literal excerpt of a provision version, identified by the `provision_version_id` shown to the agent.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    pub id: String,
    pub excerpt: String,
}

/// A possible divergence. It is a hypothesis to review, never a conclusion (C02, C09).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hypothesis {
    #[serde(rename = "type")]
    pub kind: FindingType,
    pub summary: String,
    pub citations: Vec<Citation>,
    #[serde(default)]
    pub conditions: Vec<String>,
    #[serde(default)]
    pub exceptions: Vec<String>,
    pub reasoning: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvestigatorReply {
    pub hypotheses: Vec<Hypothesis>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// No objection removes the divergence.
    Sustained,
    /// An exception, hierarchy, time frame or misreading removes it.
    Refuted,
    Uncertain,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Objection {
    pub kind: String,
    pub argument: String,
    #[serde(default)]
    pub citations: Vec<Citation>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengerReply {
    pub verdict: Verdict,
    pub summary: String,
    pub objections: Vec<Objection>,
}

/// Where an excerpt sits in a text, in characters (the unit the browser uses to highlight).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Parses the JSON object of an agent reply, tolerating prose or a ```json fence around it.
pub fn parse_reply<T: DeserializeOwned>(reply: &str) -> Result<T, String> {
    let start = reply.find('{').ok_or("a resposta não contém um objeto JSON")?;
    let end = reply.rfind('}').ok_or("a resposta não contém um objeto JSON")?;
    if end < start {
        return Err("a resposta não contém um objeto JSON".into());
    }

    serde_json::from_str(&reply[start..=end]).map_err(|error| format!("JSON fora do contrato: {error}"))
}

/// Finds `excerpt` in `text` ignoring differences of whitespace, typographic quotes and dashes, which models
/// normalise freely. Anything else (a changed word, an ellipsis joining two passages) is not found.
pub fn locate(text: &str, excerpt: &str) -> Option<Span> {
    let (haystack, positions) = normalise(text);
    let (needle, _) = normalise(excerpt);
    if needle.chars().filter(|c| c.is_alphanumeric()).count() < 3 {
        return None;
    }

    let byte = haystack.find(&needle)?;
    let first = haystack[..byte].chars().count();
    let last = first + needle.chars().count() - 1;

    Some(Span {
        start: positions[first],
        end: positions[last] + 1,
    })
}

/// Normalised text plus, for each of its characters, the index of the original character it came from.
fn normalise(text: &str) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut positions = Vec::new();
    let mut pending_space = false;

    for (index, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            positions.push(index);
            pending_space = false;
        }
        out.push(match c {
            '“' | '”' | '„' | '«' | '»' => '"',
            '‘' | '’' | '´' | '`' => '\'',
            '–' | '—' | '‒' => '-',
            other => other,
        });
        positions.push(index);
    }

    (out, positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "Art. 5º Todos são iguais perante a lei,\n  sem distinção de “qualquer” natureza — garantindo-se.";

    #[test]
    fn locates_excerpts_in_characters_across_whitespace_and_quotes() {
        let span = locate(
            TEXT,
            "iguais perante a lei, sem distinção de \"qualquer\" natureza - garantindo",
        )
        .unwrap();
        let found: String = TEXT.chars().skip(span.start).take(span.end - span.start).collect();

        assert!(found.starts_with("iguais perante"));
        assert!(found.ends_with("garantindo"));
        assert_eq!(span.start, TEXT.chars().position(|c| c == 'i').unwrap());
    }

    #[test]
    fn rejects_invented_or_stitched_excerpts() {
        assert_eq!(locate(TEXT, "Todos são desiguais perante a lei"), None);
        assert_eq!(locate(TEXT, "Todos são iguais ... garantindo-se"), None);
        assert_eq!(locate(TEXT, "a"), None);
    }

    #[test]
    fn parses_replies_inside_prose_and_rejects_unknown_fields() {
        let reply = r#"Segue: ```json
{"hypotheses": [{"type": "direct", "summary": "s", "citations": [{"id": "pv_1", "excerpt": "x"}], "reasoning": "r"}]}
```"#;
        let parsed: InvestigatorReply = parse_reply(reply).unwrap();
        assert_eq!(parsed.hypotheses[0].kind, FindingType::Direct);

        let extra = r#"{"hypotheses": [], "confidence": 0.99}"#;
        assert!(parse_reply::<InvestigatorReply>(extra).is_err());
        assert!(parse_reply::<InvestigatorReply>("sem json").is_err());
    }
}
