//! LexBrasil domain core: norm identity, versions, the typed IR and finding states.
//! Pure Rust: no HTTP, LLM, database or file system (AGENTS.md).

pub mod date;
pub mod finding;
pub mod hash;
pub mod ir;
pub mod norm;

pub use date::Date;
