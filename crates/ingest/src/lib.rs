//! Source parsers: raw bytes in, structured provisions and diagnostics out. No network or storage here.

pub mod html;
pub mod normas;
pub mod senado;

pub use html::{Diagnostic, Note, NoteKind, ParsedDocument, ParsedProvision, Part, parse_compiled, parse_html};
pub use normas::{NormasDocument, NormasProvision, NormasVersion, is_unknown_urn, parse_normas};
pub use senado::{CompiledText, ListedNorm, compiled_text, compiled_url, detail_urn, parse_list, urn_for};
