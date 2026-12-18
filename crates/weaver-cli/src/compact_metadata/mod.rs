//! Weaver's build-time consumer of the compact agent context and skill links.
//!
//! The module turns Weaver's command tree into the upstream
//! `ortho_config::AgentContext` document, checks the pilot capability record
//! and its skill claims against that document, and hands the validated bytes to
//! the build script. It is compiled into the build script and, through the
//! library's test build, into the unit tests; no runtime code can reach it, so
//! the compact metadata stays a build artefact rather than a new public surface.
//!
//! Two properties are load-bearing:
//!
//! - Command paths are the *invocation* paths a caller types (`weaver definitions get`), not the
//!   display labels human help shows (`definitions get`).
//!   [`CommandNameStyle::new(true)`](crate::command_ir::CommandNameStyle::new) supplies the token.
//! - Weaver's capability and skill fields never enter the upstream wire shape.
//!   [`WeaverCommandExtension`] pairs the upstream document with the borrowed pilot record, and
//!   [`check_skill_links`] reads that pair instead of merging Weaver fields into `AgentContext`.
//!
//! The work is split by responsibility: [`build`] owns projection, bridging,
//! pilot resolution and serialization; [`check`] owns skill validation;
//! [`errors`] owns the failure vocabulary; [`extension`] owns the typed pairing.

pub(crate) mod check;
pub(crate) mod errors;
pub(crate) mod extension;

mod build;

pub(crate) use build::build;
// The build script only needs `build`. Everything else is reached by the unit
// tests, which also compile this module but exercise its parts directly.
#[cfg(test)]
pub(crate) use build::{
    build_extension,
    declared_manifests,
    pilot_capability,
    serialize_context,
    unique_pilot_record,
};
#[cfg(test)]
pub(crate) use check::check_skill_links;
pub(crate) use errors::CompactContextError;
#[cfg(test)]
pub(crate) use extension::WeaverCommandExtension;

/// Package name published in the compact context and its document kind.
pub(crate) const PACKAGE_NAME: &str = "weaver";

/// Configuration flags the CLI resolves only *before* the command tokens.
///
/// These are not clap options. `split_config_arguments` lifts them out of the
/// argument list ahead of parsing, and the help text says so: "Config flags
/// must appear before the command domain or structured subcommand to take
/// effect". A claim that names one on `weaver definitions get` therefore names
/// something the CLI would ignore there.
///
/// They are recorded here because the CLI's own help documents the ordering
/// restriction, but they must *not* be passed as global options to the upstream
/// validator: it adds every global to every command regardless of level, which
/// would make a claim naming one on the pilot validate despite the CLI ignoring
/// it there. The list is the single record of the restriction, asserted by the
/// projection tests.
pub(crate) const ROOT_ONLY_CONFIG_FLAGS: &[&str] = &[
    "config-path",
    "daemon-socket",
    "log-filter",
    "log-format",
    "capability-overrides",
    "locale",
];

/// Opaque identifier of the skill the pilot record names.
///
/// The real build ships no manifest declaration, so this identifier documents
/// the link the record asserts without publishing a manifest it cannot supply
/// a path and version for. Tests use it to inject a populated declaration.
#[cfg(test)]
pub(crate) const PILOT_SKILL_ID: &str = "code-reading-loop";

#[cfg(test)]
mod support;

#[cfg(test)]
#[path = "projection_tests.rs"]
mod projection_tests;

#[cfg(test)]
#[path = "claim_tests.rs"]
mod claim_tests;

#[cfg(test)]
#[path = "property_tests.rs"]
mod property_tests;

#[cfg(test)]
#[path = "behaviour_tests.rs"]
mod behaviour_tests;

#[cfg(test)]
#[path = "control_tests.rs"]
mod control_tests;
