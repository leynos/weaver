//! Exercise the rule parser and compiler against independently assembled sources.

use proptest::prelude::*;
use rstest::rstest;
use sempai::{DiagnosticCode, Engine, EngineConfig};
use sempai_yaml::parse_rule_file;

proptest! {
    #[test]
    fn rule_locations_follow_their_own_mapping(
        messages in prop::collection::vec("[a-zé🚀]{1,16}", 1..10),
        crlf in any::<bool>(),
    ) {
        let newline = if crlf { "\r\n" } else { "\n" };
        let mut yaml = format!("# 一{newline}rules:{newline}");
        let mut expected = Vec::new();
        for (index, message) in messages.iter().enumerate() {
            yaml.push_str("  - ");
            let start = yaml.len();
            let mapping = format!(
                "{{id: r{index}, message: '{message}', languages: [rust], severity: ERROR, pattern: foo"
            );
            yaml.push_str(&mapping);
            expected.push((start, yaml.len()));
            yaml.push('}');
            yaml.push_str(newline);
        }
        let file = parse_rule_file(&yaml, Some("file:///rules.yml"))
            .expect("generated mappings are valid");
        prop_assert_eq!(file.rules().len(), expected.len());
        for (rule, (start, end)) in file.rules().iter().zip(expected) {
            let span = rule.rule_span().expect("provide the rule mapping");
            prop_assert_eq!(span.uri(), Some("file:///rules.yml"));
            prop_assert_eq!(span.start() as usize, start);
            prop_assert_eq!(span.end() as usize, end);
        }
        let engine = Engine::new(EngineConfig::default());
        let plans = engine.compile_yaml(&yaml).expect("generated rules compile");
        prop_assert_eq!(plans.len(), messages.len());
        yaml.push_str("  - {");
        prop_assert!(parse_rule_file(&yaml, None).is_err());
        prop_assert!(engine.compile_yaml(&yaml).is_err());
    }
}

#[rstest]
#[case::below(4_194_303, true)]
#[case::exact(4_194_304, true)]
#[case::above(4_194_305, false)]
fn admission_counts_utf8_bytes(#[case] bytes: usize, #[case] accepted: bool) {
    let mut yaml = String::from("rules: []\n#é");
    yaml.push_str(&"a".repeat(bytes - yaml.len()));
    let parsed = parse_rule_file(&yaml, None);
    assert_eq!(parsed.is_ok(), accepted, "parser admission at {bytes}");
    let compiled = Engine::new(EngineConfig::default()).compile_yaml(&yaml);
    assert_eq!(compiled.is_ok(), accepted, "compiler admission at {bytes}");
    if let Err(report) = parsed {
        assert_eq!(
            report.diagnostics().first().map(sempai::Diagnostic::code),
            Some(DiagnosticCode::ESempaiYamlParse),
            "admission must retain the syntax code"
        );
    }
}

#[test]
fn an_alias_does_not_shift_the_next_missing_field() {
    let mut yaml = String::from(concat!(
        "rules:\n  - &a {id: first, message: demo, languages: [rust], ",
        "severity: ERROR, pattern: foo}\n  - *a\n  - "
    ));
    let expected = yaml.len();
    yaml.push_str("{pattern: bar}\n");
    let report = parse_rule_file(&yaml, Some("rules.yml")).expect_err("missing id");
    let diagnostic = report
        .diagnostics()
        .first()
        .expect("missing-field diagnostic");
    assert!(
        diagnostic.message().contains("missing required field `id`"),
        "expected missing id: {diagnostic:?}"
    );
    let span = diagnostic
        .primary_span()
        .expect("missing field blames the mapping");
    assert_eq!(span.start() as usize, expected, "blame the final rule");
    assert_eq!(span.uri(), Some("rules.yml"), "retain the source URI");
}

#[test]
fn production_anchor_budget_reaches_both_public_entrypoints() {
    for (anchors, accepted) in [(1024, true), (1025, false)] {
        let mut yaml = String::from("rules:\n");
        for index in 0..anchors {
            yaml.push_str(&format!(
                "  - &a{index} {{id: r{index}, message: demo, languages: [rust], severity: ERROR, \
                 pattern: foo}}\n"
            ));
        }
        let parsed = parse_rule_file(&yaml, Some("rules.yml"));
        let compiled = Engine::new(EngineConfig::default()).compile_yaml(&yaml);
        assert_eq!(
            parsed.is_ok(),
            accepted,
            "parser anchor budget at {anchors}"
        );
        assert_eq!(
            compiled.is_ok(),
            accepted,
            "compiler anchor budget at {anchors}"
        );
        if !accepted {
            for report in [
                parsed.expect_err("parser budget"),
                compiled.expect_err("compiler budget"),
            ] {
                assert_eq!(
                    report.diagnostics().first().map(sempai::Diagnostic::code),
                    Some(DiagnosticCode::ESempaiYamlParse)
                );
            }
        }
    }
}
