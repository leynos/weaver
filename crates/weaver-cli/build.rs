//! Build script: generate the CLI manual page for release packaging and the
//! checked compact agent context for the build and its tests.
//!
//! The manual page is written to `target/generated-man/<target>/<profile>`.
//! The compact context is validated first and written privately under
//! `OUT_DIR`; its path reaches tests through `cargo:rustc-env`, never the
//! shipped binary.

use camino::Utf8PathBuf;
use clap_mangen::Man;
use mockable::{DefaultEnv, Env};
use weaver_build_util::{manual_date_from_env, out_dir_for_target_profile, write_generated_file};

#[path = "src/cli.rs"]
mod cli;
// The build script cannot depend on its own library, so it includes the same
// pure command metadata modules used by runtime help. Keep this list bounded.
#[path = "src/command_ir/mod.rs"]
mod command_ir;
#[path = "src/command_surface/mod.rs"]
mod command_surface;
#[path = "src/command_surface/tree.rs"]
mod command_tree;
#[path = "src/compact_metadata/mod.rs"]
mod compact_metadata;
#[path = "src/help.rs"]
mod help;

/// File name of the compact agent-context artefact under `OUT_DIR`.
const AGENT_CONTEXT_FILE: &str = "agent-context.json";

/// Compile-time variable naming the generated compact context for tests.
///
/// Tests cannot read a build script's `OUT_DIR` directly, so the path is
/// published with `cargo:rustc-env`. It names a private artefact: nothing in
/// the shipped binary references it.
const AGENT_CONTEXT_ENV: &str = "WEAVER_AGENT_CONTEXT_PATH";

/// Generates the package manual page from the shared augmented help command.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Reference the runtime help writer so the build script fails to compile
    // if its signature changes, without executing it at build time.
    const _: fn(&[std::ffi::OsString], &mut Vec<u8>) -> Result<(), help::HelpWriteError> =
        help::write_help_for_args::<Vec<u8>>;

    // Regenerate the manual page when the CLI or metadata changes.
    println!("cargo:rerun-if-changed=src/cli.rs");
    println!("cargo:rerun-if-changed=src/command_surface/mod.rs");
    println!("cargo:rerun-if-changed=src/command_surface/tree.rs");
    println!("cargo:rerun-if-changed=src/command_ir/mod.rs");
    println!("cargo:rerun-if-changed=src/compact_metadata/mod.rs");
    println!("cargo:rerun-if-changed=src/help.rs");
    println!("cargo:rerun-if-changed=src/help_metadata.rs");
    // The catalogue lives beside `src/`, not inside it: `include_str!` in
    // `localizer.rs` resolves `../locales/en-US/messages.ftl`, so the watched
    // path must match or an edited catalogue silently keeps the stale manual
    // page.
    println!("cargo:rerun-if-changed=locales/en-US/messages.ftl");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_NAME");
    println!("cargo:rerun-if-env-changed=CARGO_BIN_NAME");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_DESCRIPTION");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_AUTHORS");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-env-changed=TARGET");
    println!("cargo:rerun-if-env-changed=PROFILE");

    // All environment reads in this build script go through one injected
    // reader, so the workspace's ban on ambient `std::env` access applies to
    // build scripts as well as runtime code.
    let env = DefaultEnv;

    let out_dir_env = env
        .path_buf("OUT_DIR")
        .and_then(|path| Utf8PathBuf::from_path_buf(path).ok());

    // Validate the compact agent context *before* manual generation or any
    // output write. A broken skill claim must fail the build without depending
    // on help rendering and without leaving a refreshed manual page or context
    // artefact behind: a failed build's outputs would otherwise be mistaken for
    // the one the checks approved.
    //
    // The artefact is written privately under the build output with the neutral
    // capability-based generated-file writer, because build scripts may not call
    // `std::fs` directly. Its path reaches tests only through `cargo:rustc-env`,
    // never the shipped binary.
    let build_out_dir = out_dir_env
        .as_deref()
        .ok_or("OUT_DIR must be set by Cargo; cannot write the compact agent context.")?;
    let context_bytes = compact_metadata::build()?;

    // The top-level page documents the entire command interface.
    let cmd = help::try_command()?;
    let default_name = cmd
        .get_bin_name()
        .unwrap_or_else(|| cmd.get_name())
        .to_owned();
    let binary_name = env.string("CARGO_BIN_NAME").unwrap_or(default_name);

    let version = env
        .string("CARGO_PKG_VERSION")
        .ok_or("CARGO_PKG_VERSION must be set by Cargo; cannot render manual page without it.")?;

    let mut warnings = Vec::new();
    let date = manual_date_from_env(&env, &mut warnings);
    for warning in warnings {
        println!("cargo:warning={warning}");
    }

    let man = Man::new(cmd)
        .section("1")
        .source(format!("{binary_name} {version}"))
        .date(date);
    let mut buf = Vec::new();
    man.render(&mut buf)?;
    let page_name = format!("{binary_name}.1");

    // Packagers expect man pages under target/generated-man/<target>/<profile>.
    // Man page generation is pure file output, so it works during cross-compilation.
    let target = env
        .string("TARGET")
        .unwrap_or_else(|| "unknown-target".into());
    let profile = env
        .string("PROFILE")
        .unwrap_or_else(|| "unknown-profile".into());
    let out_dir = out_dir_for_target_profile(&target, &profile, out_dir_env.as_deref());

    write_generated_file(&buf, &out_dir, &page_name)?;
    let context_path = write_generated_file(&context_bytes, build_out_dir, AGENT_CONTEXT_FILE)?;
    println!("cargo:rustc-env={AGENT_CONTEXT_ENV}={context_path}");

    Ok(())
}
