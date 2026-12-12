//! HTML legislation parser following the Brazilian drafting convention (Art., §, incisos, alíneas, itens).
//! Struck text is former wording, never the current text. Anything unclassified becomes a diagnostic.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use encoding_rs::{Encoding, UTF_8};
use lexbrasil_domain::norm::ProvisionPath;
use regex::Regex;
use scraper::{Html, Node, Selector};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Main,
    Transitional,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// "(Redação dada pela …)", "(Revogado pela …)" and similar annotations.
    Editorial,
    /// Struck-through text: an earlier wording kept for history.
    FormerWording,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParsedProvision {
    pub part: Part,
    pub path: ProvisionPath,
    pub label: String,
    pub text: String,
    pub notes: Vec<Note>,
    /// Index of the source block (`p`/`h*` element) in document order.
    pub block: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub block: Option<usize>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParsedDocument {
    pub title: Option<String>,
    pub encoding: String,
    pub provisions: Vec<ParsedProvision>,
    pub diagnostics: Vec<Diagnostic>,
}

static META_CHARSET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<meta[^>]+charset\s*=\s*["']?([A-Za-z0-9_:.-]+)"#).unwrap());
static ART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Art(?:\.|igo)?\s*(\d+|(?i:[úu]nico))\s*[º°o]?(?:\s*-\s*([A-Z]))?\s*\.?\s+(.*)$").unwrap()
});
/// "Artigo 2º" alone in a block, its caput in the next one (old decree-laws).
static ARTICLE_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Artigo\s*(?:\d+|(?i:[úu]nico)|([IVXLCDM]+))\s*[º°o]?(?:\s*-\s*[A-Z])?\s*\.?$").unwrap()
});
static PAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^§\s*(\d+)\s*[º°o]?(?:\s*-\s*([A-Z]))?\s*\.?\s+(.*)$").unwrap());
static PAR_UNICO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^Parágrafo\s+único\s*\.?\s*[-–—]?\s*(.*)$").unwrap());
static INC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([IVXLCDM]+)(?:\s*-\s*([A-Z]))?\s*[-–—]\s*(.*)$").unwrap());
static ALI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([a-z])\)\s*(.*)$").unwrap());
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\.\s+(.*)$").unwrap());
static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(TÍTULO|CAPÍTULO|SEÇÃO|SUBSEÇÃO|LIVRO|PARTE)\b").unwrap());
static TRANSITIONAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(ATO DAS )?DISPOSIÇÕES\b.*\bTRANSITÓRIAS\b").unwrap());
static EDITORIAL_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    // Planalto style "(Redação dada pela …)" and Câmara style "(Inciso acrescido pela …)", "(“Caput” do artigo com redação dada …)".
    Regex::new(
        r#"\((?:(?:Redação dada|Incluíd[oa]|Acrescid[oa]|Revogad[oa]|Renumerad[oa]|Vide|Regulamento|Retificad[oa] no DOU)[^()]*|[“"]?(?:Caput|Artigo|Parágrafo|Inciso|Alínea|Item|Capítulo|Seção|Subseção|Título|Livro|Parte|Anexo|Expressão|Primitiv[oa]|Denominação|Ementa)[”"]?\b[^()]*?(?:acrescid|redação|revogad|renumerad|transformad|incluíd|suprimid|vigência)[^()]*)\)"#,
    )
    .unwrap()
});
static SIGNATURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Brasília,\s*(?:em\s+)?\d").unwrap());
static CONTINUATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^(?:Pena\s*[-–—:]|[“"‘])"#).unwrap());
/// A provision whose whole text is a veto or repeal marker carries no wording in force.
static NO_WORDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\((?:VETAD[OA]|Revogad[oa])\b[^()]*\)[.;]?$").unwrap());

/// Decodes and parses one HTML document. `declared_charset` comes from the HTTP `Content-Type`, when known.
pub fn parse_html(bytes: &[u8], declared_charset: Option<&str>) -> ParsedDocument {
    let mut diagnostics = Vec::new();
    let (text, encoding) = decode(bytes, declared_charset, &mut diagnostics);
    let document = Html::parse_document(&text);

    let title = document
        .select(&Selector::parse("title").unwrap())
        .next()
        .map(|title| normalize(&title.text().collect::<String>()))
        .filter(|title| !title.is_empty());

    let mut parser = Parser {
        diagnostics,
        ..Parser::default()
    };
    let blocks = Selector::parse("p, h1, h2, h3, h4, h5, h6").unwrap();

    for (index, block) in document.select(&blocks).enumerate() {
        let (current, struck) = block_text(block);
        parser.block(index, &normalize(&current), &normalize(&struck));
    }

    parser.finish(title, encoding)
}

/// Parses a consolidated current-wording text served by legis.senado.leg.br (`/norma/{id}/publicacao/{binary}`).
/// Only the compilation inside `div.tela` is read, not the site around it; vetoed or repealed markers are dropped.
pub fn parse_compiled(bytes: &[u8]) -> ParsedDocument {
    // The page embeds a second <body>, so an HTML5 parser re-parents the text out of `div.tela`: cut the raw bytes.
    let page = String::from_utf8_lossy(bytes);
    let start = page.find(r#"class="tela""#);
    let end = start.and_then(|start| page[start..].find(r#"class="sf-wrapper""#).map(|end| start + end));
    let mut document = parse_html(
        page[start.unwrap_or(0)..end.unwrap_or(page.len())].as_bytes(),
        Some("utf-8"),
    );
    if start.is_none() || end.is_none() {
        document.diagnostics.push(Diagnostic {
            block: None,
            message: "limites da compilação não encontrados na página; lida a página inteira".into(),
        });
    }
    let dropped = document.provisions.len();
    document
        .provisions
        .retain(|provision| !NO_WORDING.is_match(&provision.text));
    let dropped = dropped - document.provisions.len();
    if dropped > 0 {
        document.diagnostics.push(Diagnostic {
            block: None,
            message: format!("{dropped} dispositivo(s) só com marca de veto ou revogação, fora do texto vigente"),
        });
    }
    document
}

fn decode(bytes: &[u8], declared: Option<&str>, diagnostics: &mut Vec<Diagnostic>) -> (String, String) {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]);
    let label = declared
        .map(str::to_owned)
        .or_else(|| META_CHARSET.captures(&head).map(|caps| caps[1].to_owned()));

    let encoding = match &label {
        Some(label) => Encoding::for_label(label.as_bytes()).unwrap_or_else(|| {
            diagnostics.push(Diagnostic {
                block: None,
                message: format!("charset desconhecido `{label}`; usando UTF-8"),
            });
            UTF_8
        }),
        None => UTF_8,
    };

    let (text, used, had_errors) = encoding.decode(bytes);

    if had_errors {
        diagnostics.push(Diagnostic {
            block: None,
            message: format!("bytes inválidos para {}; substituídos por U+FFFD", used.name()),
        });
    }

    (text.into_owned(), used.name().to_owned())
}

/// Splits a block's text into current and struck parts, skipping script-like elements.
fn block_text(block: scraper::ElementRef<'_>) -> (String, String) {
    let (mut current, mut struck) = (String::new(), String::new());

    for node in block.descendants() {
        let Node::Text(text) = node.value() else { continue };
        let tags: Vec<&str> = node
            .ancestors()
            .filter_map(|ancestor| ancestor.value().as_element().map(|element| element.name()))
            .collect();

        if tags
            .iter()
            .any(|tag| matches!(*tag, "script" | "style" | "noscript" | "template"))
        {
            continue;
        }

        if tags.iter().any(|tag| matches!(*tag, "strike" | "s" | "del")) {
            struck.push_str(text);
            struck.push(' ');
        } else {
            current.push_str(text);
        }
    }

    (current, struck)
}

/// `XIV` → 14; `None` for anything that is not a well-formed roman numeral.
fn arabic(roman: &str) -> Option<u32> {
    let value = |c| match c {
        'I' => Some(1),
        'V' => Some(5),
        'X' => Some(10),
        'L' => Some(50),
        'C' => Some(100),
        'D' => Some(500),
        'M' => Some(1000),
        _ => None,
    };
    let digits: Vec<u32> = roman.chars().map(value).collect::<Option<_>>()?;
    let total = digits
        .iter()
        .enumerate()
        .fold(0i64, |total, (i, &digit)| match digits.get(i + 1) {
            Some(&next) if next > digit => total - i64::from(digit),
            _ => total + i64::from(digit),
        });
    let total = u32::try_from(total).ok().filter(|&total| total > 0)?;

    (crate::normas::roman(total) == roman).then_some(total)
}

pub(crate) fn normalize(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '\u{a0}')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Default)]
struct Parser {
    part: Option<Part>,
    article: Option<ProvisionPath>,
    paragraph: Option<ProvisionPath>,
    item_parent: Option<ProvisionPath>,
    alinea: Option<ProvisionPath>,
    provisions: Vec<ParsedProvision>,
    former: BTreeMap<(Part, String), Vec<String>>,
    diagnostics: Vec<Diagnostic>,
    after_heading: bool,
    article_heading: Option<String>,
    /// Past the closing "Brasília, …" line: signatures and the rest are not provisions.
    ended: bool,
}

struct Classified {
    path: ProvisionPath,
    label: String,
    body: String,
    level: Level,
}

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Article,
    Paragraph,
    Inciso,
    Alinea,
    Item,
}

impl Parser {
    fn block(&mut self, index: usize, current: &str, struck: &str) {
        if current.is_empty() {
            if !struck.is_empty() {
                self.former_wording(index, struck);
            }
            return;
        }

        if let Some(caps) = ARTICLE_HEADING.captures(current) {
            // A few old decree-laws number the heading in roman ("Artigo I"): the path takes the arabic number.
            let heading = match caps.get(1).and_then(|roman| arabic(roman.as_str())) {
                Some(number) => format!("Artigo {number}"),
                None => current.to_owned(),
            };
            self.article_heading = Some(heading);
            return;
        }
        let joined;
        let current = match self.article_heading.take() {
            Some(heading) => {
                joined = format!("{heading} {current}");
                joined.as_str()
            }
            None => current,
        };

        if TRANSITIONAL.is_match(current) {
            self.part = Some(Part::Transitional);
            self.reset();
            return;
        }

        let after_heading = std::mem::replace(&mut self.after_heading, false);
        if HEADING.is_match(current) {
            self.after_heading = true;
            return;
        }

        if self.ended {
            return;
        }
        if SIGNATURE.is_match(current) && self.part.is_some() {
            self.ended = true;
            return;
        }

        let Some(classified) = self.classify(index, current) else {
            if self.part.is_some() && CONTINUATION.is_match(current) && !self.provisions.is_empty() {
                self.continue_last(current);
            } else if self.part.is_some() && !after_heading && !EDITORIAL_NOTE.is_match(current.trim_start()) {
                // "CAPÍTULO II" and its name often come in separate blocks; the name is not a provision.
                self.diagnostic(index, format!("bloco não classificado: «{}»", excerpt(current)));
            }
            return;
        };

        let part = *self.part.get_or_insert(Part::Main);
        self.advance(&classified);

        if self
            .provisions
            .iter()
            .any(|provision| provision.part == part && provision.path == classified.path)
        {
            self.diagnostic(index, format!("dispositivo duplicado `{}` ignorado", classified.path));
            return;
        }

        let (text, mut notes) = split_notes(&classified.body);
        if !struck.is_empty() {
            notes.push(Note {
                kind: NoteKind::FormerWording,
                text: struck.to_owned(),
            });
        }
        if let Some(earlier) = self.former.remove(&(part, classified.path.to_string())) {
            notes.extend(earlier.into_iter().map(|text| Note {
                kind: NoteKind::FormerWording,
                text,
            }));
        }

        self.provisions.push(ParsedProvision {
            part,
            path: classified.path,
            label: classified.label,
            text,
            notes,
            block: index,
        });
    }

    /// "Pena – …" lines and quoted amending text belong to the provision above them.
    fn continue_last(&mut self, text: &str) {
        let (text, notes) = split_notes(text);
        let last = self.provisions.last_mut().expect("checked by the caller");
        last.text = format!("{}\n{text}", last.text);
        last.notes.extend(notes);
    }

    /// A fully struck block: attach it to the provision with the same address, before or after it.
    fn former_wording(&mut self, index: usize, struck: &str) {
        let Some(classified) = self.classify(index, struck) else {
            self.diagnostic(
                index,
                format!("texto riscado sem dispositivo identificável: «{}»", excerpt(struck)),
            );
            return;
        };

        let part = self.part.unwrap_or(Part::Main);
        let wording = struck.to_owned();

        match self
            .provisions
            .iter_mut()
            .find(|provision| provision.part == part && provision.path == classified.path)
        {
            Some(provision) => provision.notes.push(Note {
                kind: NoteKind::FormerWording,
                text: wording,
            }),
            None => self
                .former
                .entry((part, classified.path.to_string()))
                .or_default()
                .push(wording),
        }
    }

    fn classify(&mut self, index: usize, text: &str) -> Option<Classified> {
        let numbered = |caps: &regex::Captures<'_>| match caps.get(2) {
            Some(letter) => format!("{}-{}", &caps[1], letter.as_str()),
            None => caps[1].to_owned(),
        };
        let label_of =
            |caps: &regex::Captures<'_>, body: usize| text[..caps.get(body).unwrap().start()].trim().to_owned();

        let (level, segment, caps, body) = if let Some(caps) = ART.captures(text) {
            let number = match caps[1].starts_with(|c: char| c.is_ascii_digit()) {
                true => numbered(&caps),
                false => "unico".to_owned(),
            };
            (Level::Article, ("art", number), caps, 3)
        } else if let Some(caps) = PAR_UNICO.captures(text) {
            (Level::Paragraph, ("par", "unico".to_owned()), caps, 1)
        } else if let Some(caps) = PAR.captures(text) {
            (Level::Paragraph, ("par", numbered(&caps)), caps, 3)
        } else if let Some(caps) = INC.captures(text) {
            (Level::Inciso, ("inc", numbered(&caps)), caps, 3)
        } else if let Some(caps) = ALI.captures(text) {
            (Level::Alinea, ("ali", caps[1].to_owned()), caps, 2)
        } else {
            let caps = ITEM.captures(text)?;
            (Level::Item, ("item", caps[1].to_owned()), caps, 2)
        };

        let parent = match level {
            Level::Article => None,
            Level::Paragraph => self.article.clone(),
            Level::Inciso => self.paragraph.clone().or_else(|| self.article.clone()),
            // Alíneas hang from incisos; some laws put them right under a paragraph or the caput.
            Level::Alinea => self
                .item_parent
                .clone()
                .or_else(|| self.paragraph.clone())
                .or_else(|| self.article.clone()),
            Level::Item => self.alinea.clone(),
        };

        let path = match (level, parent) {
            (Level::Article, _) => ProvisionPath::parse(&format!("art:{}", segment.1)),
            (_, Some(parent)) => parent.child(segment.0, &segment.1),
            (_, None) => {
                self.diagnostic(
                    index,
                    format!("dispositivo sem dispositivo superior: «{}»", excerpt(text)),
                );
                return None;
            }
        };

        match path {
            Ok(path) => Some(Classified {
                path,
                label: label_of(&caps, body),
                body: caps[body].to_owned(),
                level,
            }),
            Err(error) => {
                self.diagnostic(index, error);
                None
            }
        }
    }

    fn advance(&mut self, classified: &Classified) {
        let path = Some(classified.path.clone());

        match classified.level {
            Level::Article => {
                self.reset();
                self.article = path;
            }
            Level::Paragraph => {
                self.paragraph = path;
                self.item_parent = None;
                self.alinea = None;
            }
            Level::Inciso => {
                self.item_parent = path;
                self.alinea = None;
            }
            Level::Alinea => self.alinea = path,
            Level::Item => {}
        }
    }

    fn reset(&mut self) {
        self.article = None;
        self.paragraph = None;
        self.item_parent = None;
        self.alinea = None;
    }

    fn diagnostic(&mut self, index: usize, message: String) {
        self.diagnostics.push(Diagnostic {
            block: Some(index),
            message,
        });
    }

    fn finish(mut self, title: Option<String>, encoding: String) -> ParsedDocument {
        for ((_, path), _) in std::mem::take(&mut self.former) {
            self.diagnostics.push(Diagnostic {
                block: None,
                message: format!("`{path}` aparece apenas em texto riscado (sem redação vigente)"),
            });
        }

        ParsedDocument {
            title,
            encoding,
            provisions: self.provisions,
            diagnostics: self.diagnostics,
        }
    }
}

fn split_notes(body: &str) -> (String, Vec<Note>) {
    let notes = EDITORIAL_NOTE
        .find_iter(body)
        .map(|found| Note {
            kind: NoteKind::Editorial,
            text: found.as_str().to_owned(),
        })
        .collect();

    (normalize(&EDITORIAL_NOTE.replace_all(body, " ")), notes)
}

fn excerpt(text: &str) -> String {
    text.chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>Norma  Sintética</title></head><body>
        <p>NORMA SINTÉTICA Nº 1</p>
        <p>CAPÍTULO I</p>
        <p>Art. 1º Se X, divulgar. (Redação dada pela Norma Sintética nº 2)</p>
        <p>Parágrafo único. Não se aplica em caso de exceção.</p>
        <p>Art. 2º São deveres:</p>
        <p>I - manter registro;</p>
        <p>II - publicar relatório:</p>
        <p>a) anual;</p>
        <p>1. com sumário.</p>
        <p>§ 1º Os deveres do caput incluem:</p>
        <p>I - guardar cópias.</p>
        <p><strike>Art. 3º Redação antiga.</strike></p>
        <p>Art. 3º Redação nova.<script>alert("x")</script></p>
        <p>Art. 4º Texto com <s>trecho removido</s> e trecho mantido.</p>
        <p>texto solto sem rótulo</p>
        <p>Art. 4º Duplicado.</p>
        <p>ATO DAS DISPOSIÇÕES SINTÉTICAS TRANSITÓRIAS</p>
        <p>Art. 1º Disposição transitória.</p>
    </body></html>"#;

    fn paths(document: &ParsedDocument) -> Vec<(Part, &str)> {
        document
            .provisions
            .iter()
            .map(|provision| (provision.part, provision.path.as_str()))
            .collect()
    }

    #[test]
    fn builds_the_provision_hierarchy() {
        let document = parse_html(DOC.as_bytes(), None);

        assert_eq!(document.title.as_deref(), Some("Norma Sintética"));
        assert_eq!(
            paths(&document),
            vec![
                (Part::Main, "art:1"),
                (Part::Main, "art:1/par:unico"),
                (Part::Main, "art:2"),
                (Part::Main, "art:2/inc:I"),
                (Part::Main, "art:2/inc:II"),
                (Part::Main, "art:2/inc:II/ali:a"),
                (Part::Main, "art:2/inc:II/ali:a/item:1"),
                (Part::Main, "art:2/par:1"),
                (Part::Main, "art:2/par:1/inc:I"),
                (Part::Main, "art:3"),
                (Part::Main, "art:4"),
                (Part::Transitional, "art:1"),
            ]
        );
    }

    #[test]
    fn separates_labels_notes_and_former_wording() {
        let document = parse_html(DOC.as_bytes(), None);
        let art1 = &document.provisions[0];
        let art3 = document
            .provisions
            .iter()
            .find(|provision| provision.path.as_str() == "art:3")
            .unwrap();
        let art4 = document
            .provisions
            .iter()
            .find(|provision| provision.path.as_str() == "art:4")
            .unwrap();

        assert_eq!(art1.label, "Art. 1º");
        assert_eq!(art1.text, "Se X, divulgar.");
        assert_eq!(
            art1.notes,
            vec![Note {
                kind: NoteKind::Editorial,
                text: "(Redação dada pela Norma Sintética nº 2)".into()
            }]
        );
        assert_eq!(art3.text, "Redação nova.", "script content is never text");
        assert_eq!(
            art3.notes,
            vec![Note {
                kind: NoteKind::FormerWording,
                text: "Art. 3º Redação antiga.".into()
            }]
        );
        assert_eq!(art4.text, "Texto com e trecho mantido.");
        assert_eq!(
            art4.notes[0],
            Note {
                kind: NoteKind::FormerWording,
                text: "trecho removido".into()
            }
        );
    }

    #[test]
    fn reports_what_it_cannot_classify() {
        let messages: Vec<String> = parse_html(DOC.as_bytes(), None)
            .diagnostics
            .into_iter()
            .map(|d| d.message)
            .collect();

        assert!(
            messages
                .iter()
                .any(|message| message.contains("texto solto sem rótulo")),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|message| message.contains("duplicado `art:4`")),
            "{messages:?}"
        );
    }

    #[test]
    fn joins_an_article_heading_to_the_caput_below_it() {
        let html = "<p>Artigo 1º</p><p>Fica proibido o uso.</p><p>§ 1º Salvo licença.</p><p>Artigo II</p><p>Revogam-se as disposições em contrário.</p><p>Art 3º Sem ponto.</p>";
        let document = parse_html(html.as_bytes(), Some("utf-8"));

        assert_eq!(
            paths(&document),
            vec![
                (Part::Main, "art:1"),
                (Part::Main, "art:1/par:1"),
                (Part::Main, "art:2"),
                (Part::Main, "art:3")
            ]
        );
        assert_eq!(document.provisions[0].label, "Artigo 1º");
        assert_eq!(document.provisions[2].label, "Artigo 2");
        assert_eq!((arabic("XIV"), arabic("IIII"), arabic("IC")), (Some(14), None, None));
        assert_eq!(document.provisions[0].text, "Fica proibido o uso.");

        let sole = parse_html(
            "<p>Artigo único. É instituído o Dia Nacional.</p>".as_bytes(),
            Some("utf-8"),
        );
        assert_eq!(paths(&sole), vec![(Part::Main, "art:unico")]);
        assert_eq!(sole.provisions[0].text, "É instituído o Dia Nacional.");
    }

    #[test]
    fn decodes_legacy_encodings() {
        let html = "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=iso-8859-1\"></head><body><p>Art. 1º Exceção à regra.</p></body></html>";
        let (latin1, _, _) = encoding_rs::WINDOWS_1252.encode(html);

        let document = parse_html(&latin1, None);

        assert_eq!(document.encoding, "windows-1252");
        assert_eq!(document.provisions[0].text, "Exceção à regra.");
        assert!(document.diagnostics.is_empty());
    }

    #[test]
    fn invalid_utf8_is_reported_not_hidden() {
        let document = parse_html(b"<p>Art. 1\xba Texto.</p>", Some("utf-8"));

        assert!(document.diagnostics.iter().any(|d| d.message.contains("U+FFFD")));
    }

    #[test]
    fn markup_inside_text_stays_text() {
        let document = parse_html(
            "<p>Art. 1º Use &lt;script&gt;alert(1)&lt;/script&gt; <img src=x onerror=alert(1)>como texto.</p>"
                .as_bytes(),
            None,
        );

        assert_eq!(document.provisions[0].text, "Use <script>alert(1)</script> como texto.");
    }
}

#[cfg(test)]
mod compiled_tests {
    use super::*;

    /// Real sample: Lei 8.078/1990 (CDC), Câmara compilation served by legis.senado.leg.br, captured 09/12/2026.
    #[test]
    fn parses_the_camara_compilation_of_the_consumer_code() {
        let document = parse_compiled(include_bytes!("../tests/data/senado-compilacao-lei-8078.html"));
        let at = |path: &str| document.provisions.iter().find(|p| p.path.as_str() == path);

        assert_eq!(
            document
                .diagnostics
                .iter()
                .map(|d| d.message.as_str())
                .collect::<Vec<_>>(),
            ["44 dispositivo(s) só com marca de veto ou revogação, fora do texto vigente"]
        );
        assert_eq!(document.provisions.len(), 432);
        assert!(
            at("art:1")
                .unwrap()
                .text
                .starts_with("O presente código estabelece normas de proteção")
        );
        assert_eq!(
            at("art:2/par:unico").unwrap().text,
            "Equipara-se a consumidor a coletividade de pessoas, ainda que indetermináveis, que haja intervindo nas relações de consumo."
        );
        let inciso = at("art:6/inc:XIII").unwrap();
        assert!(!inciso.text.contains("acrescido"));
        assert_eq!(
            inciso.notes[0].text,
            "(Inciso acrescido pela Lei nº 14.181, de 1º/7/2021)"
        );
        assert!(
            at("art:63")
                .unwrap()
                .text
                .ends_with("\nPena - Detenção de seis meses a dois anos e multa.")
        );
        assert_eq!(
            at("art:79/par:unico/ali:a").unwrap().text,
            "reduzida até a metade de seu valor mínimo;"
        );
        assert!(
            at("art:117")
                .unwrap()
                .text
                .contains("\n\"Art. 21. Aplicam-se à defesa dos direitos")
        );
        assert!(
            at("art:108").is_none() && at("art:109").is_none(),
            "vetoed articles carry no wording"
        );
        assert!(at("art:119").is_some());
        let vetoed: Vec<_> = document
            .provisions
            .iter()
            .filter(|p| p.text.starts_with("(VETADO"))
            .map(|p| (p.path.to_string(), p.text.clone()))
            .collect();
        assert!(vetoed.is_empty(), "{vetoed:?}");
    }
}
