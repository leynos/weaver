//! Unit tests for CLI domain discoverability guidance helpers.

use anyhow::{Result, ensure};
use ortho_config::FluentLocalizer;
use rstest::rstest;

use crate::{
    discoverability::{
        KnownDomain,
        bounded_levenshtein,
        suggestion_for_unknown_domain,
        write_missing_operation_guidance,
        write_unknown_domain_guidance,
    },
    localizer::try_build_localizer,
};

#[rstest]
#[case("observe", "observe", Some(0))]
#[case("obsrve", "observe", Some(1))]
#[case("obsve", "observe", Some(2))]
#[case("bogus", "observe", None)]
fn bounded_levenshtein_respects_threshold(
    #[case] left: &str,
    #[case] right: &str,
    #[case] expected: Option<usize>,
) {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    assert_eq!(bounded_levenshtein(&left_chars, &right_chars, 2), expected);
}

#[rstest]
#[case("obsrve", Some(KnownDomain::Observe))]
#[case("bogus", None)]
#[case("obsve", Some(KnownDomain::Observe))]
fn suggestion_for_unknown_domain_cases(#[case] input: &str, #[case] expected: Option<KnownDomain>) {
    assert_eq!(suggestion_for_unknown_domain(input), expected);
}

fn fluent_localizer() -> Result<FluentLocalizer> { Ok(try_build_localizer()?) }

fn assert_single_error_prefix(output: &str) -> Result<()> {
    ensure!(
        output.contains("error: "),
        "output should contain an error prefix"
    );
    ensure!(
        !output.contains("error: error:"),
        "output should not contain a duplicated error prefix: {output}"
    );
    Ok(())
}

fn assert_three_part_guidance(
    output: &str,
    error_text: &str,
    alternatives_text: &str,
    next_command: &str,
) -> Result<()> {
    assert_single_error_prefix(output)?;
    let Some(error_pos) = output.find(error_text) else {
        anyhow::bail!("expected error text: {error_text:?}\noutput:\n{output}");
    };
    let Some(alternatives_pos) = output.find(alternatives_text) else {
        anyhow::bail!("expected alternatives text: {alternatives_text:?}\noutput:\n{output}");
    };
    let next_command_line = format!("Next command:\n  {next_command}");
    let Some(next_command_pos) = output.find(&next_command_line) else {
        anyhow::bail!(
            "expected exact Next command block: {next_command_line:?}\noutput:\n{output}"
        );
    };

    ensure!(
        error_pos < alternatives_pos,
        "error line must precede alternatives block: {output}"
    );
    ensure!(
        alternatives_pos < next_command_pos,
        "alternatives block must precede Next command: {output}"
    );
    Ok(())
}

#[test]
fn fluent_missing_operation_guidance_has_single_error_prefix() {
    let localizer = fluent_localizer().expect("embedded Fluent catalogue must parse");
    let mut buffer = Vec::new();

    let emitted = write_missing_operation_guidance(&mut buffer, &localizer, KnownDomain::Observe)
        .expect("guidance write must succeed");

    assert!(emitted, "known domain should emit guidance");
    let output = String::from_utf8(buffer).expect("guidance must be valid UTF-8");
    assert_three_part_guidance(
        &output,
        "error: operation required for domain 'observe'",
        "Available operations:\n  get-definition",
        "weaver observe get-definition --help",
    )
    .expect("missing-operation guidance must have three parts");
}

#[test]
fn fluent_unknown_domain_guidance_has_single_error_prefix() {
    let localizer = fluent_localizer().expect("embedded Fluent catalogue must parse");
    let mut buffer = Vec::new();

    let emitted = write_unknown_domain_guidance(&mut buffer, &localizer, "unknown-domain")
        .expect("guidance write must succeed");

    assert!(emitted, "unknown domain should emit guidance");
    let output = String::from_utf8(buffer).expect("guidance must be valid UTF-8");
    assert_three_part_guidance(
        &output,
        "error: unknown domain 'unknown-domain'",
        "Valid domains: observe, act, verify",
        "weaver --help",
    )
    .expect("unknown-domain guidance must have three parts");
}

/// Disabling Fluent isolation must not rewrite the caller's value: isolation
/// controls supplied in a domain stay in the rendered guidance.
#[test]
fn unknown_domain_guidance_neutralizes_isolation_controls_in_the_supplied_value() -> Result<()> {
    // EP-M2 makes every human sink neutral. Fluent's FIRST STRONG ISOLATE and
    // POP DIRECTIONAL ISOLATE are format scalars, so a value carrying them is
    // shown as its code points rather than passed through. This supersedes the
    // earlier verbatim-preservation contract: an invisible control must not
    // reach a terminal, however it arrived.
    let localizer = fluent_localizer()?;
    let domain = "unknown\u{2068}domain\u{2069}";
    let mut buffer = Vec::new();

    let emitted = write_unknown_domain_guidance(&mut buffer, &localizer, domain)?;

    ensure!(emitted, "unknown domain should emit guidance");
    let output = String::from_utf8(buffer)?;
    ensure!(
        output.contains("error: unknown domain 'unknown<U+2068>domain<U+2069>'"),
        "the isolation controls must be neutralized into visible code points: {output:?}"
    );
    ensure!(
        !output.contains('\u{2068}') && !output.contains('\u{2069}'),
        "no isolation control may reach the terminal: {output:?}"
    );
    Ok(())
}

#[test]
fn fluent_unknown_domain_guidance_uses_unique_suggestion_when_available() {
    let localizer = fluent_localizer().expect("embedded Fluent catalogue must parse");
    let mut buffer = Vec::new();

    let emitted = write_unknown_domain_guidance(&mut buffer, &localizer, "obsrve")
        .expect("guidance write must succeed");

    assert!(emitted, "unknown domain should emit guidance");
    let output = String::from_utf8(buffer).expect("guidance must be valid UTF-8");
    assert!(
        output.contains("Did you mean 'observe'?"),
        "unique suggestion should be rendered: {output}"
    );
    assert_three_part_guidance(
        &output,
        "error: unknown domain 'obsrve'",
        "Did you mean 'observe'?",
        "weaver observe get-definition --help",
    )
    .expect("suggested-domain guidance must have three parts");
}
