//! The pure presentation policy.
//!
//! Resolves plain mode, width, glyphs, colour, progress, and paging from the
//! layered presentation settings and the probed terminal facts, with no I/O;
//! `presentation/mod.rs` and the config crate feed it.
//!
//! [`resolve`] turns the layered settings and probed host facts into a
//! [`Policy`]. It is total and pure: no environment lookup, descriptor query,
//! or output happens here, which is what lets the policy be checked by
//! exhaustive enumeration.
//!
//! Later milestones extend the same function with styling, paging, and
//! progress, keeping every decision in one place.
//!
//! ```text
//! let policy = resolve(settings, &facts, ResolvedOutputFormat::Human);
//! assert_eq!(policy.width, Width::Bounded(100));
//! ```

use weaver_config::{
    ColorChoice,
    MIN_OUTPUT_COLUMNS,
    OutputColumns,
    PresentationConfig,
    PresentationOverrides,
};

use super::HostFacts;
use crate::ResolvedOutputFormat;

/// Width used when a terminal is interactive but reports no usable size.
const DEFAULT_COLUMNS: u16 = 80;

/// The resolved output width.
///
/// `Bounded` always lies in `20..=65535`; `Unbounded` is produced when plain
/// output was requested or standard output is not a terminal.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Width {
    /// No line-width bound applies.
    Unbounded,
    /// Every output line fits in this many columns.
    Bounded(u16),
}

impl Width {
    /// Returns the column bound, or `None` when width is unbounded.
    pub(crate) fn limit(self) -> Option<usize> { self.columns().map(usize::from) }

    /// Returns the column count, or `None` when width is unbounded.
    pub(crate) const fn columns(self) -> Option<u16> {
        match self {
            Self::Unbounded => None,
            Self::Bounded(columns) => Some(columns),
        }
    }
}

/// How colour behaves after merging the configuration layers.
///
/// A lower layer's `always` is not a forcing choice: a file may come from an
/// untrusted repository, so only the command-line flag produces [`Self::Forced`]
/// (D4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ColorMode {
    /// Colour follows the output terminal, `NO_COLOR`, and `TERM`.
    Auto,
    /// Styling is forced by `--color always` on the command line.
    Forced,
    /// Styling is disabled.
    Never,
}

/// How progress appears on standard error while waiting for the daemon.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum ProgressMode {
    /// No progress is shown: machine output or standard error not a terminal.
    None,
    /// One static line, when animation would be unsafe or invisible.
    Static,
    /// A redrawn spinner line on a capable, known-width terminal.
    Animated,
}

/// Layered presentation settings with command-line overrides applied.
///
/// Built from a loaded [`PresentationConfig`] and the flag overrides, so a
/// supplied command-line value wins even if the caller passes a config that
/// was not yet merged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RenderSettings {
    /// Whether plain output was selected.
    plain: bool,
    /// Whether paging was disabled.
    no_pager: bool,
    /// The explicit width, when one was supplied.
    width: Option<OutputColumns>,
    /// The resolved colour mode.
    color: ColorMode,
}

impl RenderSettings {
    /// Builds settings from a configuration and its flag overrides.
    ///
    /// # Examples
    ///
    /// ```text
    /// let settings = RenderSettings::new(&config, overrides);
    /// assert!(settings.is_plain() || !settings.is_plain());
    /// ```
    pub(crate) fn new(config: &PresentationConfig, overrides: PresentationOverrides) -> Self {
        Self {
            plain: overrides.plain.unwrap_or(config.plain),
            no_pager: overrides.no_pager.unwrap_or(config.no_pager),
            width: overrides.width.or(config.width),
            color: resolve_color_mode(config, overrides),
        }
    }

    /// Reports whether plain output was selected.
    #[cfg(test)]
    pub(crate) const fn is_plain(self) -> bool { self.plain }

    /// Reports whether paging was disabled.
    #[cfg(test)]
    pub(crate) const fn is_no_pager(self) -> bool { self.no_pager }

    /// Returns the explicit width, when one was selected.
    #[cfg(test)]
    pub(crate) const fn width(self) -> Option<OutputColumns> { self.width }

    /// Returns the resolved colour mode.
    #[cfg(test)]
    pub(crate) const fn color(self) -> ColorMode { self.color }
}

/// Resolves the colour mode from the loaded configuration and flag overrides.
///
/// Only a command-line `--color always` forces colour; an `always` from a file
/// or the environment behaves as `auto`, and `auto` from the command line
/// clears a lower layer's `never`.
const fn resolve_color_mode(
    config: &PresentationConfig,
    overrides: PresentationOverrides,
) -> ColorMode {
    match overrides.color {
        Some(ColorChoice::Always) => ColorMode::Forced,
        Some(ColorChoice::Never) => ColorMode::Never,
        Some(ColorChoice::Auto) => ColorMode::Auto,
        None => match config.color {
            ColorChoice::Never => ColorMode::Never,
            ColorChoice::Auto | ColorChoice::Always => ColorMode::Auto,
        },
    }
}

/// Everything the renderer may vary for one invocation.
///
/// Each field is decided here and nowhere else: the renderer reads the policy
/// rather than consulting settings or host facts itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent policy decisions are booleans by nature"
)]
pub(crate) struct Policy {
    /// Whether the plain, labelled layout is used.
    pub(crate) plain: bool,
    /// Whether the Unicode glyph set is used; `false` selects ASCII.
    pub(crate) unicode: bool,
    /// The resolved output width.
    pub(crate) width: Width,
    /// Whether SGR styling is emitted.
    pub(crate) styled: bool,
    /// How progress is shown on standard error while waiting.
    pub(crate) progress: ProgressMode,
    /// Whether the collected document may be handed to a pager.
    pub(crate) may_page: bool,
}

/// Resolves the presentation policy from settings, host facts, and format.
///
/// The rules are the ones stated in the `ExecPlan`: plain wins over glyphs and
/// width selection; Unicode glyphs require a non-dumb UTF-8 terminal; and an
/// explicit width wins over a detected one, while plain or redirected output
/// is unbounded unless a width was given explicitly.
///
/// # Examples
///
/// ```text
/// let policy = resolve(settings, &HostFacts::non_interactive(), format);
/// assert!(!policy.unicode);
/// assert_eq!(policy.width, Width::Unbounded);
/// ```
pub(crate) fn resolve(
    settings: RenderSettings,
    facts: &HostFacts,
    format: ResolvedOutputFormat,
) -> Policy {
    let unicode =
        !settings.plain && facts.stdout_is_terminal() && facts.is_utf8() && !facts.is_dumb();
    let styled = !settings.plain && resolve_styled(settings, facts);
    Policy {
        plain: settings.plain,
        unicode,
        width: resolve_width(settings, facts),
        styled,
        progress: resolve_progress(settings, facts, format),
        may_page: resolve_may_page(settings, facts, format),
    }
}

/// Resolves the paging clause of `INV-POLICY`.
///
/// Paging needs all three streams to be terminals, a usable `TERM`, known
/// terminal rows, an enabled pager, and a non-plain human layout. Colour does
/// not influence eligibility.
const fn resolve_may_page(
    settings: RenderSettings,
    facts: &HostFacts,
    format: ResolvedOutputFormat,
) -> bool {
    matches!(format, ResolvedOutputFormat::Human)
        && paging_enabled(settings)
        && paging_terminals_ready(facts)
        && paging_dimensions_ready(facts)
}

/// Reports whether the settings permit paging.
const fn paging_enabled(settings: RenderSettings) -> bool { !settings.plain && !settings.no_pager }

/// Reports whether all three streams are interactive terminals with a usable
/// `TERM`.
const fn paging_terminals_ready(facts: &HostFacts) -> bool {
    facts.stdin_is_terminal()
        && facts.stdout_is_terminal()
        && facts.stderr_is_terminal()
        && !facts.is_dumb()
}

/// Reports whether a pager and a positive terminal height are available.
const fn paging_dimensions_ready(facts: &HostFacts) -> bool {
    facts.has_pager() && matches!(facts.stdout_rows(), Some(rows) if rows > 0)
}

/// Resolves the progress clause of `INV-POLICY`.
///
/// Progress needs a terminal on standard error and is suppressed in machine
/// mode. Animation additionally needs a capable terminal, non-plain output, and
/// a known width; anything else falls back to one static line.
fn resolve_progress(
    settings: RenderSettings,
    facts: &HostFacts,
    format: ResolvedOutputFormat,
) -> ProgressMode {
    if format == ResolvedOutputFormat::Json || !facts.stderr_is_terminal() {
        return ProgressMode::None;
    }
    if can_animate(settings, facts) {
        ProgressMode::Animated
    } else {
        ProgressMode::Static
    }
}

/// Reports whether progress may animate on this terminal.
const fn can_animate(settings: RenderSettings, facts: &HostFacts) -> bool {
    !settings.plain && !facts.is_dumb() && facts.stderr_columns().is_some()
}

/// Resolves the styling clause of `INV-POLICY`.
///
/// Forced styling ignores the terminal, `NO_COLOR`, and `TERM`; automatic
/// styling needs all three (`out_tty`, no `NO_COLOR`, usable `TERM`).
const fn resolve_styled(settings: RenderSettings, facts: &HostFacts) -> bool {
    match settings.color {
        ColorMode::Forced => true,
        ColorMode::Never => false,
        ColorMode::Auto => facts.stdout_is_terminal() && !facts.is_no_color() && !facts.is_dumb(),
    }
}

/// Resolves the output width according to `INV-SIZE`.
fn resolve_width(settings: RenderSettings, facts: &HostFacts) -> Width {
    if let Some(explicit) = settings.width {
        return Width::Bounded(explicit.get());
    }
    if settings.plain || !facts.stdout_is_terminal() {
        return Width::Unbounded;
    }
    let detected = facts.stdout_columns().or_else(|| facts.columns_from_env());
    Width::Bounded(detected.map_or(DEFAULT_COLUMNS, |columns| columns.max(MIN_OUTPUT_COLUMNS)))
}
