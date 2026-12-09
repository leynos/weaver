//! Localization support for the Weaver CLI.
//!
//! Constructs a Fluent-backed localizer from embedded resources so
//! user-facing text can be translated without code changes.  Falls back
//! to [`NoOpLocalizer`] (hardcoded English) when the Fluent pipeline
//! fails.

#[cfg(test)]
use std::io::Write;

use ortho_config::{FluentLocalizer, FluentLocalizerError, Localizer, NoOpLocalizer, langid};

/// Embedded en-US Fluent catalogue for the Weaver CLI.
pub(crate) static WEAVER_EN_US: &str = include_str!("../locales/en-US/messages.ftl");

pub(crate) mod bare_help {
    //! Bare-help message definitions used by actionable guidance and tests.
    //!
    //! The fallback values must match `locales/en-US/messages.ftl`; the
    //! `fluent_and_fallback_outputs_are_identical` test guards against drift.

    /// Fluent key and English fallback for the missing-domain error.
    pub(crate) const COMMAND_DOMAIN_REQUIRED: (&str, &str) = (
        "weaver-bare-help-command-domain-required",
        "command domain must be provided",
    );
    /// Fluent key and English fallback for the usage line.
    pub(crate) const USAGE: (&str, &str) = (
        "weaver-bare-help-usage",
        "Usage: weaver <DOMAIN> <OPERATION> [ARG]...",
    );
    /// Fluent key and English fallback for the domain list heading.
    pub(crate) const HEADER: (&str, &str) = ("weaver-bare-help-header", "Domains:");
    /// Fluent key and English fallback for the `observe` domain description.
    pub(crate) const OBSERVE: (&str, &str) = (
        "weaver-bare-help-domain-observe",
        "observe   Query code structure and relationships",
    );
    /// Fluent key and English fallback for the `act` domain description.
    pub(crate) const ACT: (&str, &str) = (
        "weaver-bare-help-domain-act",
        "act       Perform code modifications",
    );
    /// Fluent key and English fallback for the `verify` domain description.
    pub(crate) const VERIFY: (&str, &str) = (
        "weaver-bare-help-domain-verify",
        "verify    Validate code correctness",
    );
    // Kept for backwards compatibility; new code uses actionable guidance.
    #[cfg(test)]
    pub(crate) const POINTER: (&str, &str) = (
        "weaver-bare-help-pointer",
        "Run 'weaver --help' for more information.",
    );
}

/// Resolves a single help message through the localizer.
#[cfg(test)]
fn msg(localizer: &dyn Localizer, entry: &(&str, &str)) -> String {
    localizer.message(entry.0, None, entry.1)
}

/// Builds the application localizer.
///
/// This is the single construction path for CLI runtime localization. New
/// user-facing output must resolve messages through the returned localizer
/// rather than building another [`FluentLocalizer`], so every message keeps
/// the same locale, fallback, and text-cleanliness rules.
///
/// Fluent's bidirectional isolation is disabled for the en-US catalogue. The
/// invisible U+2068 and U+2069 marks it inserts around interpolated values
/// break ASCII-only output, snapshots, and `grep`. Mixed-direction values
/// embedded in English diagnostics therefore lose that protection, which is
/// accepted for en-US. A future right-to-left localizer must keep isolation
/// enabled. Values supplied by callers are preserved verbatim, including any
/// isolation controls they already contain. Falls back to [`NoOpLocalizer`]
/// on error so the CLI never crashes due to a localization failure.
///
/// # Examples
///
/// ```rust,ignore
/// let loc = build_localizer();
/// let msg = loc.message("weaver-bare-help-usage", None, "fallback");
/// ```
pub(crate) fn build_localizer() -> Box<dyn Localizer> {
    match try_build_localizer() {
        Ok(localizer) => Box::new(localizer),
        Err(_) => Box::new(NoOpLocalizer),
    }
}

/// Builds the Fluent localizer, surfacing catalogue construction errors.
///
/// Tests use this constructor instead of [`build_localizer`] so a malformed
/// catalogue fails the test rather than silently falling back to hardcoded
/// English. The constructor applies the en-US isolation policy; a future
/// right-to-left constructor must leave Fluent isolation enabled.
///
/// # Errors
///
/// Returns [`FluentLocalizerError`] when the embedded catalogue fails to
/// parse or registers conflicting identifiers.
///
/// # Examples
///
/// ```rust,ignore
/// let loc = try_build_localizer().expect("embedded catalogue must parse");
/// let msg = loc.message("weaver-bare-help-usage", None, "fallback");
/// ```
pub(crate) fn try_build_localizer() -> Result<FluentLocalizer, FluentLocalizerError> {
    FluentLocalizer::builder(langid!("en-US"))
        .with_use_isolating(false)
        .with_consumer_resources([WEAVER_EN_US])
        .try_build()
}

/// Writes the bare-invocation help block to `writer`.
///
/// Each line is resolved through the localizer with a hardcoded English
/// fallback, so the output is correct even without Fluent resources.
///
/// # Errors
///
/// Returns [`std::io::Error`] if writing to the underlying stream fails.
///
/// # Examples
///
/// ```rust,ignore
/// let loc = ortho_config::NoOpLocalizer;
/// let mut buf = Vec::new();
/// write_bare_help(&mut buf, &loc).expect("write bare help");
/// assert!(String::from_utf8(buf).expect("valid UTF-8").contains("Usage:"));
/// ```
#[cfg(test)]
pub(crate) fn write_bare_help<W: Write>(
    writer: &mut W,
    localizer: &dyn Localizer,
) -> std::io::Result<()> {
    use bare_help::{ACT, HEADER, OBSERVE, POINTER, USAGE, VERIFY};
    let usage = msg(localizer, &USAGE);
    let header = msg(localizer, &HEADER);
    let observe = msg(localizer, &OBSERVE);
    let act = msg(localizer, &ACT);
    let verify = msg(localizer, &VERIFY);
    let pointer = msg(localizer, &POINTER);
    write!(
        writer,
        "{usage}\n\n{header}\n  {observe}\n  {act}\n  {verify}\n\n{pointer}\n",
    )
}

#[cfg(test)]
mod tests {
    //! Tests for the runtime localizer's isolation settings.

    use ortho_config::{FluentLocalizer, LocalizationArgs, Localizer, langid};
    use proptest::prelude::*;

    use super::{WEAVER_EN_US, try_build_localizer};

    /// Asserts that `text` contains neither Fluent isolation control.
    fn assert_has_no_bidi_isolates(text: &str) {
        assert!(
            !text.contains('\u{2068}'),
            "text must not contain FIRST STRONG ISOLATE: {text:?}"
        );
        assert!(
            !text.contains('\u{2069}'),
            "text must not contain POP DIRECTIONAL ISOLATE: {text:?}"
        );
    }

    /// Builds an isolation-enabled localizer to prove the regression
    /// assertions are sensitive to the production setting.
    #[must_use]
    fn isolation_enabled_localizer() -> FluentLocalizer {
        FluentLocalizer::builder(langid!("en-US"))
            .with_consumer_resources([WEAVER_EN_US])
            .try_build()
            .expect("embedded Fluent catalogue must parse")
    }

    /// The consumer catalogue must not wrap interpolated values in Fluent's
    /// invisible isolation marks: they break ASCII-only output, snapshot
    /// comparisons, and `grep`.
    #[test]
    fn interpolated_consumer_message_for_en_us_contains_no_bidi_isolation_marks() {
        let localizer = try_build_localizer().expect("embedded Fluent catalogue must parse");
        let mut args = LocalizationArgs::new();
        args.insert("domain", "unknown-domain".into());

        let rendered = localizer
            .lookup("weaver-domain-guidance-unknown-domain-error", Some(&args))
            .expect("embedded catalogue must resolve the interpolated message");

        assert_eq!(
            rendered, "unknown domain 'unknown-domain'",
            "runtime localizer must render the raw message without isolation marks"
        );
        assert_has_no_bidi_isolates(&rendered);
    }

    /// Disabling isolation must also cover interpolated messages from the
    /// embedded default catalogue, including clap diagnostics.
    #[test]
    fn interpolated_embedded_default_message_contains_no_bidi_isolation_marks() {
        let localizer = try_build_localizer().expect("embedded Fluent catalogue must parse");
        let mut args = LocalizationArgs::new();
        args.insert("binary", "weaver".into());

        let rendered = localizer
            .lookup("cli-usage", Some(&args))
            .expect("embedded default catalogue must resolve cli-usage");

        assert_eq!(
            rendered, "Usage: weaver [OPTIONS] <COMMAND>",
            "embedded defaults must render without isolation marks"
        );
        assert_has_no_bidi_isolates(&rendered);
    }

    /// Without the isolation setting, Fluent inserts the marks. This guards
    /// the regression assertions above from becoming vacuous.
    #[test]
    fn isolation_marks_appear_when_the_setting_is_not_disabled() {
        let localizer = isolation_enabled_localizer();
        let mut args = LocalizationArgs::new();
        args.insert("domain", "unknown-domain".into());

        let rendered = localizer
            .lookup("weaver-domain-guidance-unknown-domain-error", Some(&args))
            .expect("embedded catalogue must resolve the interpolated message");

        assert!(
            rendered.contains('\u{2068}') && rendered.contains('\u{2069}'),
            "isolation must wrap interpolated values without the setting: {rendered:?}"
        );
    }

    proptest! {
        #[test]
        fn consumer_message_renders_any_domain_value_verbatim(value in any::<String>()) {
            let localizer = try_build_localizer().expect("embedded Fluent catalogue must parse");
            let mut args = LocalizationArgs::new();
            args.insert("domain", value.as_str().into());

            let rendered = localizer
                .lookup("weaver-domain-guidance-unknown-domain-error", Some(&args))
                .expect("embedded catalogue must resolve the interpolated message");

            prop_assert_eq!(rendered, format!("unknown domain '{value}'"));
        }

        #[test]
        fn embedded_default_message_renders_any_binary_value_verbatim(value in any::<String>()) {
            let localizer = try_build_localizer().expect("embedded Fluent catalogue must parse");
            let mut args = LocalizationArgs::new();
            args.insert("binary", value.as_str().into());

            let rendered = localizer
                .lookup("cli-usage", Some(&args))
                .expect("embedded default catalogue must resolve cli-usage");

            prop_assert_eq!(rendered, format!("Usage: {value} [OPTIONS] <COMMAND>"));
        }
    }
}
