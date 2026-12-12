use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel::db;

use crate::services::sandbox::Sandbox;

/// Check the research toolchain: the database, and Z3 and Lean run inside the sandbox.
#[command("lexbrasil:doctor")]
async fn doctor(console: &mut Console, sandbox: Inject<Sandbox>) -> laravel::Result<u8> {
    let snapshots = db::query!("SELECT COUNT(*) FROM snapshots")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    console.line(format!("database: ok ({snapshots} snapshots)"));

    let base = laravel::config().app.base_path.clone();
    let toolchain = &sandbox.toolchain;
    let mut failures = 0;

    for (name, program, cwd) in [
        ("z3", &toolchain.z3, base.clone()),
        ("lean", &toolchain.lean, base.join("proofs")),
    ] {
        match sandbox
            .run(program, &["--version"], &cwd, None, toolchain.solver_timeout)
            .await
        {
            Ok(result) if result.successful() => console.line(format!("{name}: {}", result.output().trim())),
            Ok(result) => {
                failures += 1;
                console.error(format!(
                    "{name}: exit {:?}: {}",
                    result.exit_code(),
                    result.error_output().trim()
                ));
            }
            Err(error) => {
                failures += 1;
                console.error(format!("{name}: {error}"));
            }
        }
    }

    Ok(u8::from(failures > 0))
}
