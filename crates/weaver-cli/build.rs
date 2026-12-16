//! Build script: generate the CLI manual page into target/generated-man/<target>/<profile> for
//! release packaging.

use camino::Utf8PathBuf;
use clap_mangen::Man;
use mockable::{DefaultEnv, Env};
use weaver_build_util::{manual_date_from_env, out_dir_for_target_profile, write_man_page};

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
    println!("cargo:rerun-if-changed=src/locales/en-US/messages.ftl");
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
    let out_dir_env = env
        .path_buf("OUT_DIR")
        .and_then(|path| Utf8PathBuf::from_path_buf(path).ok());
    let out_dir = out_dir_for_target_profile(&target, &profile, out_dir_env.as_deref());
    write_man_page(&buf, &out_dir, &page_name)?;

    // Generate and check the compact agent context before the manual page is
    // published, so a broken skill claim fails the build rather than shipping
    // metadata the commands do not honour. The bytes are built and validated
    // first, so a failed check leaves no artefact behind.
    let context_path = compact_context_path(out_dir_env.as_deref())
        .ok_or("OUT_DIR must be set by Cargo; cannot write the compact agent context.")?;
    let bytes = compact_metadata::build()?;
    write_artefact(context_path.as_std_path(), &bytes)?;
    println!("cargo:rustc-env={AGENT_CONTEXT_ENV}={context_path}");

    Ok(())
}

/// Writes the validated compact-context bytes, creating any missing directory.
fn write_artefact(path: &std::path::Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Resolves the private compact-context artefact path under `OUT_DIR`.
///
/// The artefact stays inside the build output. It is published to tests only
/// through a `cargo:rustc-env` path, never embedded in the shipped binary.
fn compact_context_path(out_dir: Option<&camino::Utf8Path>) -> Option<Utf8PathBuf> {
    out_dir.map(|directory| directory.join(AGENT_CONTEXT_FILE))
}
