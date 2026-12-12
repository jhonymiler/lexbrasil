use laravel::config::Section;
use laravel::time::ExactDuration;

/// External verifiers run by the analysis pipeline, always inside the sandbox.
#[derive(Debug, Clone, Section)]
pub struct Toolchain {
    #[env("Z3_BIN", default = "z3")]
    pub z3: String,
    #[env("LEAN_BIN", default = "lean")]
    pub lean: String,
    #[env("SOLVER_TIMEOUT", seconds, default = 30)]
    pub solver_timeout: ExactDuration,
    #[env("PROOF_TIMEOUT", seconds, default = 120)]
    pub proof_timeout: ExactDuration,
    /// Address-space data limit for sandboxed tools, in MiB.
    #[env("SANDBOX_DATA_MB", default = 6144)]
    pub data_mb: u64,
}
