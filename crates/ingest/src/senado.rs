//! Senado Federal open data (legis.senado.leg.br/dadosabertos): the federal norm inventory.

use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};

use crate::html::normalize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedNorm {
    /// Senado's document id (`/dadosabertos/legislacao/{id}`).
    pub id: String,
    /// Senado type sigla (`LEI-n`, `LCP`, `EMC-n`, …).
    pub kind: String,
    pub number: String,
    /// Reissue (`reedicao`) of a pre-2001 provisional measure, part of its URN (`2200-2`); empty otherwise.
    #[serde(default)]
    pub reissue: String,
    pub name: String,
    pub summary: String,
    /// `YYYY-MM-DD`, from `dd/mm/aaaa`.
    pub signed_on: Option<String>,
    pub nickname: String,
}

/// Parses `/legislacao/lista` XML. Missing fields stay empty rather than dropping the document.
pub fn parse_list(bytes: &[u8]) -> Vec<ListedNorm> {
    let document = Html::parse_document(&String::from_utf8_lossy(bytes));
    let documents = Selector::parse("documento").unwrap();

    document
        .select(&documents)
        .map(|element| {
            let field = |name: &str| child_text(element, name);
            ListedNorm {
                id: element.value().attr("id").unwrap_or_default().to_owned(),
                kind: field("tipo"),
                number: field("numero"),
                reissue: field("reedicao"),
                name: field("normanome"),
                summary: field("ementa"),
                signed_on: iso_date(&field("dataassinatura")),
                nickname: field("apelido"),
            }
        })
        .collect()
}

/// The normas.leg.br URN in a `/legislacao/{id}` detail (`<urlDocumento>…?urn=…</urlDocumento>`).
pub fn detail_urn(bytes: &[u8]) -> Option<String> {
    let document = Html::parse_document(&String::from_utf8_lossy(bytes));
    let url = child_text(document.root_element(), "urldocumento");

    url.split_once("urn=").map(|(_, urn)| urn.to_owned())
}

/// The LexML URN normas.leg.br uses for a listed norm, when its type has a known URN form.
pub fn urn_for(norm: &ListedNorm) -> Option<String> {
    let kind = match norm.kind.as_str() {
        "LEI-n" => "lei",
        "LCP" => "lei.complementar",
        "EMC-n" => "emenda.constitucional",
        "EMR" => "emenda.constitucional.revisao",
        "DEL" => "decreto.lei",
        "MPV-cs" | "MPV-ss" => "medida.provisoria",
        "DEC-n" => "decreto",
        "DLG" => "decreto.legislativo",
        _ => return None,
    };
    let number: String = norm.number.chars().filter(char::is_ascii_digit).collect();
    let number = number.trim_start_matches('0');
    let signed = norm.signed_on.as_deref()?;
    let reissue = match norm.reissue.trim_start_matches('0') {
        "" => String::new(),
        reissue => format!("-{reissue}"),
    };

    (!number.is_empty()).then(|| format!("urn:lex:br:federal:{kind}:{signed};{number}{reissue}"))
}

/// A consolidated current-wording text ("compilação monovigente") a `/legislacao/{id}` detail links to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledText {
    /// Publication type: `ATMVA` (Senado) or `ATMVACD` (Câmara dos Deputados).
    pub kind: String,
    /// Served as HTML at [`compiled_url`].
    pub binary: String,
    /// The compilation's own `dataAtualizacao`, as given.
    pub updated_at: Option<String>,
}

/// Picks the monovigente compilation of a detail, preferring the Senado's own over the Câmara's.
pub fn compiled_text(bytes: &[u8]) -> Option<CompiledText> {
    let document = Html::parse_document(&String::from_utf8_lossy(bytes));
    let publications = Selector::parse("publicacao").unwrap();
    let mut found: Vec<CompiledText> = document
        .select(&publications)
        .filter(|publication| child_text(*publication, "temtexto") == "S")
        .map(|publication| CompiledText {
            kind: child_text(publication, "tipo"),
            binary: child_text(publication, "idbinario"),
            updated_at: Some(child_text(publication, "dataatualizacao")).filter(|date| !date.is_empty()),
        })
        .filter(|text| matches!(text.kind.as_str(), "ATMVA" | "ATMVACD") && !text.binary.is_empty())
        .collect();
    found.sort_by_key(|text| text.kind != "ATMVA");
    found.into_iter().next()
}

pub fn compiled_url(senado_id: &str, binary: &str) -> String {
    format!("https://legis.senado.leg.br/norma/{senado_id}/publicacao/{binary}")
}

fn child_text(element: ElementRef<'_>, name: &str) -> String {
    let selector = Selector::parse(name).unwrap();

    element
        .select(&selector)
        .next()
        .map(|child| normalize(&child.text().collect::<String>()))
        .unwrap_or_default()
}

fn iso_date(text: &str) -> Option<String> {
    let mut parts = text.split('/');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);

    (day.len() == 2 && month.len() == 2 && year.len() == 4).then(|| format!("{year}-{month}-{day}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_real_list_and_builds_urns() {
        let norms = parse_list(include_bytes!("../tests/data/senado-lista-lei-2024.xml"));

        assert_eq!(norms.len(), 291);
        let first = &norms[0];
        assert_eq!(first.id, "40035193");
        assert_eq!(first.kind, "LEI-n");
        assert_eq!(first.signed_on.as_deref(), Some("2024-12-30"));
        assert!(first.summary.starts_with("Altera a Lei nº 11.977"));
        assert_eq!(urn_for(first).unwrap(), "urn:lex:br:federal:lei:2024-12-30;15081");
    }

    #[test]
    fn finds_the_compiled_text_of_a_real_detail() {
        let compiled = compiled_text(include_bytes!("../tests/data/senado-detalhe-lei-8078.xml")).unwrap();

        assert_eq!(compiled.kind, "ATMVACD");
        assert_eq!(compiled.binary, "34619932");
        assert_eq!(compiled.updated_at.as_deref(), Some("2026-09-28T12:44:48Z"));
        assert_eq!(
            compiled_url("549954", &compiled.binary),
            "https://legis.senado.leg.br/norma/549954/publicacao/34619932"
        );
        assert_eq!(
            compiled_text(b"<DetalheDocumento><publicacao><tipo>PUB</tipo></publicacao></DetalheDocumento>"),
            None
        );
    }

    #[test]
    fn keeps_the_reissue_of_a_provisional_measure_in_its_urn() {
        let xml = b"<documentos><documento id=\"559102\"><tipo>MPV-cs</tipo><numero>2200</numero><reedicao>2</reedicao><dataassinatura>24/08/2001</dataassinatura></documento><documento id=\"1\"><tipo>MPV-ss</tipo><numero>1345</numero><dataassinatura>24/03/2026</dataassinatura></documento></documentos>";
        let norms = parse_list(xml);

        assert_eq!(
            urn_for(&norms[0]).unwrap(),
            "urn:lex:br:federal:medida.provisoria:2001-08-24;2200-2"
        );
        assert_eq!(
            urn_for(&norms[1]).unwrap(),
            "urn:lex:br:federal:medida.provisoria:2026-03-24;1345"
        );
    }

    #[test]
    fn reads_the_document_urn_of_a_detail() {
        let xml = b"<DetalheDocumento><documento><identificacao><urlDocumento>https://normas.leg.br/?urn=urn:lex:br:federal:lei:1990-09-11;8078</urlDocumento></identificacao></documento></DetalheDocumento>";

        assert_eq!(detail_urn(xml).unwrap(), "urn:lex:br:federal:lei:1990-09-11;8078");
    }
}
