//! Build script: generate a minimal weaverd man page for packaging.

use mockable::{DefaultEnv, Env};
use weaver_build_util::{manual_date_from_env, out_dir_from_env, write_generated_file};

/// Environment variables whose change must re-run this script.
const RERUN_VARIABLES: [&str; 4] = [
    "CARGO_PKG_VERSION",
    "CARGO_PKG_NAME",
    "CARGO_BIN_NAME",
    "SOURCE_DATE_EPOCH",
];

/// Values substituted into the man page template.
struct ManPageFields<'a> {
    /// Binary name shown in the title and synopsis.
    binary_name: &'a str,
    /// Package version shown in the footer.
    version: &'a str,
    /// ISO date shown in the header.
    date: &'a str,
}

/// Tells Cargo which environment variables invalidate this script's output.
fn emit_rerun_directives() {
    for variable in RERUN_VARIABLES {
        println!("cargo:rerun-if-env-changed={variable}");
    }
}

/// Forwards each collected warning to Cargo.
fn emit_warnings(warnings: Vec<String>) {
    for warning in warnings {
        println!("cargo:warning={warning}");
    }
}

/// Picks the binary name Cargo reports, falling back to `weaverd`.
fn binary_name(env: &impl Env) -> String {
    env.string("CARGO_BIN_NAME")
        .or_else(|| env.string("CARGO_PKG_NAME"))
        .unwrap_or_else(|| "weaverd".into())
}

/// Reads the package version, which Cargo always supplies to build scripts.
fn package_version(env: &impl Env) -> Result<String, &'static str> {
    env.string("CARGO_PKG_VERSION")
        .ok_or("CARGO_PKG_VERSION must be set by Cargo; cannot render manual page without it.")
}

/// Renders the man page text for `fields`.
fn render_man_page(fields: &ManPageFields<'_>) -> String {
    let ManPageFields {
        binary_name,
        version,
        date,
    } = fields;
    let title = binary_name.to_uppercase();
    format!(
        concat!(
            ".TH \"{title}\" \"1\" \"{date}\" \"{binary_name} {version}\" \"Weaver Daemon\"\n",
            ".SH NAME\n",
            "{binary_name} \\- Weaver daemon\n",
            ".SH SYNOPSIS\n",
            ".B {binary_name}\n",
            ".SH DESCRIPTION\n",
            "Weaverd runs the Weaver background service that accepts JSONL commands and\n",
            "coordinates language tooling.\n",
        ),
        title = title,
        date = date,
        binary_name = binary_name,
        version = version
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    emit_rerun_directives();

    // All environment reads in this build script go through one injected
    // reader, so the workspace's ban on ambient `std::env` access applies to
    // build scripts as well as runtime code.
    let env = DefaultEnv;

    let binary_name = binary_name(&env);
    let version = package_version(&env)?;
    let mut warnings = Vec::new();
    let date = manual_date_from_env(&env, &mut warnings);
    let man_page = render_man_page(&ManPageFields {
        binary_name: &binary_name,
        version: &version,
        date: &date,
    });
    let page_name = format!("{binary_name}.1");

    let supplied_dir = out_dir_from_env(&env, &mut warnings);
    emit_warnings(warnings);
    let out_dir =
        supplied_dir.ok_or("Cargo must provide a UTF-8 OUT_DIR for the daemon manual page.")?;
    write_generated_file(man_page.as_bytes(), &out_dir, &page_name)?;

    Ok(())
}
