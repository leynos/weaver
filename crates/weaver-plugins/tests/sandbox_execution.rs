//! Exercise public plugin admission and sandbox execution in isolated workers.
//!
//! Reuse the sandbox suite's libtest-compatible runner so Nextest can discover
//! and select cases. Each Linux case starts single-threaded at `/`.

#[cfg(target_os = "linux")]
#[path = "sandbox_execution/cases.rs"]
mod cases;
#[cfg(target_os = "linux")]
#[path = "../../weaver-sandbox/tests/sandbox_process/runner.rs"]
mod runner;

/// Run each public-boundary case in a fresh Linux worker.
#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode { runner::main() }

/// Birdcage supports Linux only.
#[cfg(not(target_os = "linux"))]
fn main() {}
