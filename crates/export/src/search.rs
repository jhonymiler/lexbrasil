//! Static search index for provisions: BM25F postings sharded by term hash, read by frontend/src/search.ts.
//! The browser downloads only the buckets of the query terms, so the index scales without a server.
//! Tokenizer and bucket hash must match the TypeScript side; contracts/search-vectors.json is checked by both.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};

pub const BUCKETS: u32 = 512;
pub const DOC_SHARD: usize = 1000;
/// Terms present in more than this share of provisions carry almost no BM25 weight; they are left out.
pub const MAX_DF_RATIO: f64 = 0.25;
pub const SNIPPET_CHARS: usize = 180;

const STOPWORDS: [&str; 73] = [
    "a", "o", "as", "os", "um", "uma", "uns", "umas", "de", "da", "do", "das", "dos", "em", "na", "no", "nas", "nos",
    "por", "pela", "pelo", "pelas", "pelos", "para", "com", "sem", "sob", "sobre", "que", "e", "ou", "se", "ao", "aos",
    "ate", "entre", "como", "mais", "menos", "seu", "sua", "seus", "suas", "este", "esta", "estes", "estas", "esse",
    "essa", "esses", "essas", "isto", "isso", "aquele", "aquela", "ele", "ela", "eles", "elas", "ser", "sera", "sao",
    "foi", "ha", "nao", "ja", "tambem", "quando", "onde", "qual", "quais", "cujo", "cuja",
];

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Lowercase, accent-folded terms; `8.078` → `8078`; drops stopwords and single letters (digits stay).
pub fn tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().flat_map(char::to_lowercase).map(fold).collect();
    let mut terms = Vec::new();
    let mut current = String::new();

    for (index, &c) in chars.iter().enumerate() {
        let digit_dot = c == '.'
            && index > 0
            && chars[index - 1].is_ascii_digit()
            && chars.get(index + 1).is_some_and(char::is_ascii_digit);
        if digit_dot {
            continue;
        }
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() {
            terms.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        terms.push(current);
    }

    terms
        .into_iter()
        .filter(|term| {
            (term.len() > 1 || term.chars().all(|c| c.is_ascii_digit())) && !STOPWORDS.contains(&term.as_str())
        })
        .collect()
}

/// FNV-1a (32 bits) of the term's UTF-8 bytes, modulo the bucket count.
pub fn bucket(term: &str) -> u32 {
    let hash = term.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });

    hash % BUCKETS
}

/// One searchable provision. `fields` are (text, weight) pairs; weights multiply term frequency and length (BM25F).
pub struct SearchDoc {
    pub norm_id: String,
    pub path: String,
    pub label: String,
    pub norm_title: String,
    pub snippet: String,
    pub fields: Vec<(String, u32)>,
}

#[derive(Serialize)]
pub struct IndexMeta {
    pub version: u32,
    pub buckets: u32,
    pub doc_shard: usize,
    pub documents: usize,
    pub average_length: f64,
    pub k1: f64,
    pub b: f64,
    pub max_df_ratio: f64,
    pub dropped_terms: usize,
}

/// Returns `(asset path, JSON)` for the meta file, every bucket and every document shard.
pub fn build(docs: &[SearchDoc]) -> Vec<(String, Value)> {
    let mut postings: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut total_length = 0_u64;

    for (index, doc) in docs.iter().enumerate() {
        let mut frequencies: BTreeMap<String, u32> = BTreeMap::new();
        let mut length = 0_u32;
        for (text, weight) in &doc.fields {
            for term in tokens(text) {
                *frequencies.entry(term).or_default() += weight;
                length += weight;
            }
        }
        total_length += u64::from(length);
        for (term, frequency) in frequencies {
            postings
                .entry(term)
                .or_default()
                .extend([index as u32, frequency, length]);
        }
    }

    let limit = (docs.len() as f64 * MAX_DF_RATIO).max(1.0) as usize;
    let before = postings.len();
    postings.retain(|_, list| list.len() / 3 <= limit);

    let mut buckets: Vec<BTreeMap<String, Vec<u32>>> = vec![BTreeMap::new(); BUCKETS as usize];
    for (term, list) in postings {
        buckets[bucket(&term) as usize].insert(term, list);
    }

    let meta = IndexMeta {
        version: 1,
        buckets: BUCKETS,
        doc_shard: DOC_SHARD,
        documents: docs.len(),
        average_length: if docs.is_empty() {
            0.0
        } else {
            total_length as f64 / docs.len() as f64
        },
        k1: 1.2,
        b: 0.75,
        max_df_ratio: MAX_DF_RATIO,
        dropped_terms: before - buckets.iter().map(BTreeMap::len).sum::<usize>(),
    };

    let mut assets = vec![("search/meta.json".to_owned(), json!(meta))];
    assets.extend(
        buckets
            .into_iter()
            .enumerate()
            .map(|(index, bucket)| (format!("search/p/{index:03}.json"), json!(bucket))),
    );
    assets.extend(docs.chunks(DOC_SHARD).enumerate().map(|(index, chunk)| {
        let rows: Vec<Value> = chunk
            .iter()
            .map(|doc| json!([doc.norm_id, doc.path, doc.label, doc.norm_title, doc.snippet]))
            .collect();
        (format!("search/d/{index}.json"), json!(rows))
    }));

    assets
}

/// In-memory BM25 over plain texts, with the site's tokenizer: candidate selection and the agents' search tool.
pub struct Index {
    postings: BTreeMap<String, Vec<(u32, u32)>>,
    lengths: Vec<u32>,
    average: f64,
}

impl Index {
    pub fn new<'a>(texts: impl IntoIterator<Item = &'a str>) -> Self {
        let mut postings: BTreeMap<String, Vec<(u32, u32)>> = BTreeMap::new();
        let mut lengths = Vec::new();

        for (doc, text) in texts.into_iter().enumerate() {
            let terms = tokens(text);
            lengths.push(terms.len() as u32);
            let mut frequencies: BTreeMap<String, u32> = BTreeMap::new();
            for term in terms {
                *frequencies.entry(term).or_default() += 1;
            }
            for (term, frequency) in frequencies {
                postings.entry(term).or_default().push((doc as u32, frequency));
            }
        }
        let average = lengths.iter().map(|&length| f64::from(length)).sum::<f64>() / lengths.len().max(1) as f64;

        Self {
            postings,
            lengths,
            average,
        }
    }

    /// `(document index, score)`, best first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<(usize, f64)> {
        let (k1, b) = (1.2, 0.75);
        let total = self.lengths.len() as f64;
        let mut terms = tokens(query);
        terms.sort();
        terms.dedup();

        let mut scores: BTreeMap<u32, f64> = BTreeMap::new();
        for term in terms {
            let Some(list) = self.postings.get(&term) else {
                continue;
            };
            let df = list.len() as f64;
            let idf = (1.0 + (total - df + 0.5) / (df + 0.5)).ln();
            for &(doc, tf) in list {
                let tf = f64::from(tf);
                let norm = 1.0 - b + b * f64::from(self.lengths[doc as usize]) / self.average.max(1.0);
                *scores.entry(doc).or_default() += idf * tf * (k1 + 1.0) / (tf + k1 * norm);
            }
        }

        let mut ranked: Vec<(usize, f64)> = scores.into_iter().map(|(doc, score)| (doc as usize, score)).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked.truncate(limit);
        ranked
    }
}

pub fn snippet(text: &str) -> String {
    match text.char_indices().nth(SNIPPET_CHARS) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_shared_vectors() {
        let vectors: Value = serde_json::from_str(include_str!("../../../contracts/search-vectors.json")).unwrap();

        for vector in vectors.as_array().unwrap() {
            let text = vector["text"].as_str().unwrap();
            let expected: Vec<String> = serde_json::from_value(vector["tokens"].clone()).unwrap();
            assert_eq!(tokens(text), expected, "{text}");
            let buckets: Vec<u32> = expected.iter().map(|term| bucket(term)).collect();
            assert_eq!(json!(buckets), vector["buckets"], "{text}");
        }
    }

    #[test]
    fn in_memory_index_ranks_rare_shared_terms_first() {
        let index = Index::new([
            "o empregador deve recolher o tributo",
            "é vedado ao Município instituir tributo sobre templos",
            "compete à União instituir impostos",
        ]);
        let ranked = index.search("vedado instituir tributo templos", 10);

        assert_eq!(ranked[0].0, 1);
        assert_eq!(ranked.len(), 3);
        assert!(index.search("inexistente", 10).is_empty());
    }

    #[test]
    fn drops_terms_present_in_most_documents() {
        let doc = |text: &str| SearchDoc {
            norm_id: "n".into(),
            path: "art:1".into(),
            label: "Art. 1º".into(),
            norm_title: "Lei".into(),
            snippet: snippet(text),
            fields: vec![(text.into(), 1)],
        };
        let docs: Vec<SearchDoc> = ["tributo comum", "comum", "comum", "comum"]
            .into_iter()
            .map(doc)
            .collect();
        let assets = build(&docs);
        let all: String = assets
            .iter()
            .filter(|(path, _)| path.starts_with("search/p/"))
            .map(|(_, value)| value.to_string())
            .collect();

        assert!(all.contains("\"tributo\":[0,1,2]"));
        assert!(!all.contains("\"comum\""));
        assert_eq!(assets[0].1["dropped_terms"], 1);
    }
}
