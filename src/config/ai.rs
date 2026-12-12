use laravel::config::Section;
use laravel::time::ExactDuration;

/// OpenAI-compatible chat provider of the investigation agents (ADR-005). The default is the local Claude Code
/// gateway; point it at OpenRouter or any compatible API with env vars only. No `Debug`: the key must not leak.
#[derive(Clone, Section)]
pub struct Ai {
    #[env("LEXBRASIL_AI_BASE_URL", default = "http://127.0.0.1:8787/v1")]
    pub base_url: String,
    #[env("LEXBRASIL_AI_API_KEY", default = "")]
    pub api_key: String,
    #[env("LEXBRASIL_AI_MODEL", default = "sonnet")]
    pub model: String,
    /// Per request; an agent turn with tools may take minutes on the gateway.
    #[env("LEXBRASIL_AI_TIMEOUT", seconds, default = 600)]
    pub timeout: ExactDuration,
    /// Model calls per agent before it must answer (C07: bounded cost).
    #[env("LEXBRASIL_AI_MAX_TURNS", default = 10)]
    pub max_turns: u32,
}
