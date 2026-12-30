//! CLI argument definitions for the Weaver toolchain.
//!
//! This module defines the command-line interface structure used by
//! both the runtime parser and the build script for manpage generation.

use clap::{Args, Parser, Subcommand, ValueEnum};
use weaver_config::{ColorChoice, OutputColumns};

/// Output format selection for domain command responses.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub enum OutputFormat {
    /// Selects `human` for terminal output and `json` for redirected output.
    #[default]
    Auto,
    /// Always render human-readable output.
    Human,
    /// Always emit raw JSON payloads from the daemon.
    Json,
}

/// Command-line interface for the Weaver semantic code tool.
#[derive(Parser, Debug)]
#[command(
    name = "weaver",
    version,
    disable_help_subcommand = true,
    subcommand_negates_reqs = true,
    about = concat!(
        "Semantic code intelligence tool for observing, ",
        "acting on, and verifying code",
    ),
    long_about = concat!(
        "Semantic code intelligence tool for observing, ",
        "acting on, and verifying code.\n",
        "\n",
        "Quick start:\n",
        "\n",
        "  weaver definitions get \\\n",
        "    --uri file:///src/main.rs --position 10:5\n",
        "  weaver act apply-patch < changes.patch\n",
        "  weaver daemon status\n",
        "\n",
        "Configuration flags such as --config-path and --daemon-socket\n",
        "must appear before the command domain.",
    ),
)]
pub(crate) struct Cli {
    /// Prints the negotiated capability matrix and exits.
    #[arg(long)]
    pub(crate) capabilities: bool,
    /// Controls how daemon output is rendered.
    #[arg(long, value_enum, default_value_t = OutputFormat::Auto)]
    pub(crate) output: OutputFormat,
    /// Structured subcommands (for example `daemon start`).
    #[command(subcommand)]
    pub(crate) command: Option<CliCommand>,
    /// The command domain (for example `observe`).
    #[arg(value_name = "DOMAIN")]
    pub(crate) domain: Option<String>,
    /// The command operation (for example `get-definition`).
    #[arg(value_name = "OPERATION")]
    pub(crate) operation: Option<String>,
    /// Additional arguments passed to the daemon.
    #[arg(
        value_name = "ARG",
        num_args = 0..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub(crate) arguments: Vec<String>,
}

/// Structured subcommands for the Weaver CLI.
#[derive(Subcommand, Debug, Clone)]
pub(crate) enum CliCommand {
    /// Query symbol definitions.
    Definitions {
        /// The definition operation to perform.
        #[command(subcommand)]
        action: DefinitionsAction,
    },
    /// Runs daemon lifecycle commands.
    Daemon {
        /// The lifecycle action to perform.
        #[command(subcommand)]
        action: DaemonAction,
    },
}

/// Resource-first definition commands.
#[derive(Subcommand, Debug, Clone)]
pub(crate) enum DefinitionsAction {
    /// Returns the definition location for a source position.
    Get(DefinitionGetArgs),
}

/// Arguments for `weaver definitions get`.
#[derive(Args, Debug, Clone, PartialEq, Eq)]
pub(crate) struct DefinitionGetArgs {
    /// The document URI containing the reference position.
    #[arg(long)]
    pub(crate) uri: String,
    /// The 1-indexed line:column position to resolve.
    #[arg(long)]
    pub(crate) position: String,
    /// The presentation flags shared by human-rendered commands.
    #[command(flatten)]
    pub(crate) render: HumanRenderArgs,
}

/// Presentation flags shared by commands with a human renderer.
///
/// A separate `Args` type so a later resource command flattens the same surface
/// without restating it. Every value is optional, so "not supplied" stays
/// distinct from a supplied default: an absent flag is no override, and the
/// file or environment layer decides.
#[derive(Args, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HumanRenderArgs {
    /// Emit labelled plain text with no decoration, colour, or pager.
    ///
    /// Wins over every other presentation setting. Supply `--plain=false` to
    /// override a configuration file that enabled it.
    #[arg(
        long,
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        value_parser = weaver_config::parse_boolean_setting
    )]
    pub(crate) plain: Option<bool>,
    /// Disable the pager for human output.
    ///
    /// Paging requires terminals on standard input, output, and error, so this
    /// flag only removes the pager. Supply `--no-pager=false` to override a
    /// configuration file that disabled it.
    #[arg(
        long = "no-pager",
        id = "no-pager",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        value_parser = weaver_config::parse_boolean_setting
    )]
    pub(crate) no_pager: Option<bool>,
    /// Fix the render width in terminal columns.
    ///
    /// Accepted values are 20 to 65535. When omitted, the width comes from
    /// the configuration layers, then the terminal, then `COLUMNS`.
    #[arg(long, value_name = "COLUMNS")]
    pub(crate) width: Option<OutputColumns>,
    /// When colour is used for human output.
    ///
    /// `auto` follows the terminal, `NO_COLOR`, and `TERM`. `always` forces
    /// colour unless `--plain` is set, and works outside a terminal too.
    /// `never` removes colour.
    #[arg(
        long,
        value_name = "WHEN",
        value_parser = weaver_config::ColorChoiceParser
    )]
    pub(crate) color: Option<ColorChoice>,
}

/// Daemon lifecycle actions.
#[derive(Subcommand, Debug, Clone, Copy)]
pub(crate) enum DaemonAction {
    /// Starts the daemon and waits for readiness.
    Start,
    /// Stops the daemon gracefully.
    Stop,
    /// Prints daemon health information.
    Status,
}
