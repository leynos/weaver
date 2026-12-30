//! Presentation policy: host facts and the renderer's resolved choices.
//!
//! The module is pure. [`HostFacts::probe`] receives an environment and a
//! stream probe, and [`resolve`] maps the layered settings and those facts to
//! a [`Policy`]. Nothing here writes to a stream or reads the process
//! environment directly, so the same inputs always produce the same policy.
//!
//! ```text
//! let facts = HostFacts::non_interactive();
//! let policy = resolve(settings, &facts, ResolvedOutputFormat::Human);
//! assert!(!policy.unicode);
//! ```
//!
//! Re-exports `resolve`, `Policy`, `HostFacts`, the `ProgressWriter` and its
//! injected `Clock`, and the pager command for `runner.rs`, `daemon_output`,
//! and `output/`.

pub(crate) mod pager_command;
mod policy;
mod probe;
pub(crate) mod progress;

#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod probe_tests;
#[cfg(test)]
mod progress_tests;

#[cfg(test)]
pub(crate) use self::policy::Width;
pub use self::probe::HostFacts;
pub(crate) use self::{
    policy::{Policy, ProgressMode, RenderSettings, resolve},
    progress::{ProgressState, ProgressWriter, READ_TIMEOUT, SystemClock},
};
