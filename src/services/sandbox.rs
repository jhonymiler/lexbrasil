use std::ffi::OsString;
use std::path::Path;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::process::{Process, ProcessResult};
use laravel::time::ExactDuration;

use crate::config::toolchain::Toolchain;

/// Runs verifier binaries without network, inherited secrets or unbounded memory (C07).
#[derive(Debug, Clone)]
pub struct Sandbox {
    pub toolchain: Toolchain,
}

#[singleton]
async fn sandbox(toolchain: Section<Toolchain>) -> laravel::Result<Sandbox> {
    Ok(Sandbox {
        toolchain: Toolchain::clone(&toolchain),
    })
}

impl Sandbox {
    /// `unshare -rn` drops the network; `prlimit` caps memory; the framework kills the process group on timeout...
    pub async fn run(
        &self,
        program: &str,
        args: &[&str],
        cwd: &Path,
        input: Option<&str>,
        timeout: ExactDuration,
    ) -> laravel::Result<ProcessResult> {
        let data_limit = format!("--data={}", self.toolchain.data_mb * 1024 * 1024);
        let mut command: Vec<OsString> = ["unshare", "-rn", "prlimit", &data_limit, program]
            .map(OsString::from)
            .into();
        command.extend(args.iter().map(OsString::from));

        let mut process = Process::new(command)
            .path(cwd)
            .timeout(timeout)
            .without_inheriting_env()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", std::env::var_os("HOME").unwrap_or_default());

        if let Some(input) = input {
            process = process.input(input);
        }

        process.run().await
    }
}
