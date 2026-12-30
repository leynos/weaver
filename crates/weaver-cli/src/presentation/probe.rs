//! Facts about the process environment and terminal descriptors.
//!
//! `HostFacts` probes terminal descriptors, `TERM`, `COLUMNS`, and `NO_COLOR`
//! through injectable `Env` and `StreamProbe` traits for the pure policy in
//! `presentation/policy.rs`; the CLI and tests supply the real or fake probes.
//!
//! [`HostFacts::probe`] turns the environment and the descriptor answers into
//! the immutable facts the presentation policy consumes. Normalization happens
//! once, here, so the policy never has to interpret a raw environment variable
//! or a zero-sized terminal.
//!
//! ```text
//! let facts = HostFacts::probe(&environment, &streams);
//! let width = facts.stdout_columns();
//! ```

use mockable::Env;

use super::pager_command;
use crate::terminal::{StandardStream, StreamProbe};

/// Locale variables consulted for UTF-8 support, highest precedence first.
const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_CTYPE", "LANG"];

/// Facts the presentation policy needs for the current invocation.
///
/// The type is opaque outside this crate. Callers obtain it from
/// [`HostFacts::probe`] in `main` or the binary-level tests, or from
/// [`HostFacts::non_interactive`] where no terminal exists.
///
/// Each fact is added by the milestone whose policy reads it: the output
/// terminal state and width here, colour facts when colour is rendered,
/// standard error when progress is rendered, and input, rows, and pager facts
/// when paging arrives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "probed host facts are independent booleans by nature"
)]
pub struct HostFacts {
    /// Whether standard input is attached to a terminal.
    pub(super) in_tty: bool,
    /// Whether standard output is attached to a terminal.
    pub(super) out_tty: bool,
    /// Columns reported by standard output's own descriptor, when valid.
    pub(super) out_columns: Option<u16>,
    /// Rows reported by standard output's own descriptor, when valid.
    pub(super) out_rows: Option<u16>,
    /// Columns reported by the `COLUMNS` environment variable, when valid.
    pub(super) env_columns: Option<u16>,
    /// Whether `TERM` marks a terminal that cannot handle control sequences.
    pub(super) dumb: bool,
    /// Whether the selected locale advertises UTF-8.
    pub(super) utf8: bool,
    /// Whether `NO_COLOR` is set to a non-empty value.
    pub(super) no_color: bool,
    /// Whether standard error is attached to a terminal.
    pub(super) err_tty: bool,
    /// Columns reported by standard error's own descriptor, when valid.
    pub(super) err_columns: Option<u16>,
    /// Whether a pager command resolved from `PAGER` would run.
    pub(super) pager_present: bool,
}

impl HostFacts {
    /// Probes the environment and standard streams for terminal facts.
    ///
    /// A terminal size with a zero column or row is discarded, as is a
    /// `COLUMNS` value that is not a positive `u16`. Only standard output's
    /// descriptor supplies `HostFacts::stdout_columns`; the other streams
    /// answer only for themselves.
    ///
    /// # Examples
    ///
    /// ```text
    /// let facts = HostFacts::probe(&environment, &streams);
    /// assert_eq!(facts.stdout_columns(), Some(100));
    /// ```
    #[must_use]
    pub fn probe(environment: &impl Env, streams: &impl StreamProbe) -> Self {
        let in_tty = streams.is_terminal(StandardStream::Input);
        let out_tty = streams.is_terminal(StandardStream::Output);
        let out_size = streams
            .size(StandardStream::Output)
            .filter(|(columns, rows)| *columns > 0 && *rows > 0);
        let out_columns = out_size.map(|(columns, _)| columns);
        let out_rows = out_size.map(|(_, rows)| rows);
        let env_columns = environment
            .string("COLUMNS")
            .and_then(|raw| raw.parse::<u16>().ok())
            .filter(|columns| *columns > 0);
        let err_tty = streams.is_terminal(StandardStream::Error);
        let err_columns = streams
            .size(StandardStream::Error)
            .filter(|(columns, rows)| *columns > 0 && *rows > 0)
            .map(|(columns, _)| columns);
        let pager_present =
            pager_command::resolve(environment.string("PAGER").as_deref()).is_some();
        Self {
            in_tty,
            out_tty,
            out_columns,
            out_rows,
            env_columns,
            dumb: term_is_dumb(environment.string("TERM").as_deref()),
            utf8: locale_is_utf8(environment),
            no_color: no_color_is_set(environment),
            err_tty,
            err_columns,
            pager_present,
        }
    }

    /// Returns facts for a process with no terminal attached.
    ///
    /// Tests and callers that render without a terminal use this: no stream is
    /// a terminal, no size is known, and control sequences are never emitted.
    ///
    /// # Examples
    ///
    /// ```text
    /// let facts = HostFacts::non_interactive();
    /// assert!(!facts.stdout_is_terminal());
    /// ```
    #[must_use]
    pub const fn non_interactive() -> Self {
        Self {
            in_tty: false,
            out_tty: false,
            out_columns: None,
            out_rows: None,
            env_columns: None,
            dumb: true,
            utf8: false,
            no_color: false,
            err_tty: false,
            err_columns: None,
            pager_present: false,
        }
    }

    /// Reports whether standard input is attached to a terminal.
    pub(crate) const fn stdin_is_terminal(&self) -> bool { self.in_tty }

    /// Reports whether standard output is attached to a terminal.
    pub(crate) const fn stdout_is_terminal(&self) -> bool { self.out_tty }

    /// Returns the terminal columns reported by standard output's descriptor.
    pub(crate) const fn stdout_columns(&self) -> Option<u16> { self.out_columns }

    /// Returns the terminal rows reported by standard output's descriptor.
    pub(crate) const fn stdout_rows(&self) -> Option<u16> { self.out_rows }

    /// Returns the columns supplied by the `COLUMNS` environment variable.
    pub(crate) const fn columns_from_env(&self) -> Option<u16> { self.env_columns }

    /// Reports whether the terminal is marked as dump-only.
    pub(crate) const fn is_dumb(&self) -> bool { self.dumb }

    /// Reports whether the selected locale advertises UTF-8.
    pub(crate) const fn is_utf8(&self) -> bool { self.utf8 }

    /// Reports whether colour is disabled by a non-empty `NO_COLOR`.
    pub(crate) const fn is_no_color(&self) -> bool { self.no_color }

    /// Reports whether standard error is attached to a terminal.
    pub(crate) const fn stderr_is_terminal(&self) -> bool { self.err_tty }

    /// Returns the terminal columns reported by standard error's descriptor.
    pub(crate) const fn stderr_columns(&self) -> Option<u16> { self.err_columns }

    /// Reports whether a pager command resolved from `PAGER` would run.
    pub(crate) const fn has_pager(&self) -> bool { self.pager_present }
}

/// Reports whether `term` marks a terminal that cannot handle control
/// sequences.
///
/// An absent or empty `TERM` cannot be trusted to understand escapes, so it is
/// treated as dumb rather than assuming a capable terminal.
pub(super) fn term_is_dumb(term: Option<&str>) -> bool {
    match term {
        None | Some("") => true,
        Some(value) => value.eq_ignore_ascii_case("dumb"),
    }
}

/// Reports whether `NO_COLOR` is present and non-empty.
///
/// The `NO_COLOR` convention states that an empty value counts as unset, so an
/// empty `NO_COLOR` leaves colour available.
fn no_color_is_set(environment: &impl Env) -> bool {
    environment
        .string("NO_COLOR")
        .is_some_and(|value| !value.is_empty())
}

/// Reports whether the locale variables advertise UTF-8.
///
/// The highest-precedence non-empty variable is authoritative: an empty
/// `LC_ALL` leaves `LC_CTYPE` in charge, and an empty `LANG` leaves the locale
/// as the C locale.
fn locale_is_utf8(environment: &impl Env) -> bool {
    for variable in LOCALE_VARIABLES {
        if let Some(value) = environment.string(variable)
            && !value.is_empty()
        {
            let lowered = value.to_ascii_lowercase();
            return lowered.contains("utf-8") || lowered.contains("utf8");
        }
    }
    false
}
