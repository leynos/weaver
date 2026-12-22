//! Unit tests for the report-completeness guards in `check.rs`.
//!
//! The validator can return `Complete` with counts that disagree with the
//! supplied claims, for example if a future version stopped counting a
//! reference it skipped. Each guard in `is_complete_report` is therefore
//! exercised directly by varying one count at a time and checking that
//! `ensure_complete` refuses the report and names the disagreeing figure.

use cargo_orthohelp::{
    policy::{PolicyMode, PolicySeverity},
    skill_validation::{
        CommandContract,
        Coverage,
        EffectiveCommandSurface,
        EffectiveOption,
        ExampleExtraction,
        FindingCategory,
        ManifestClaims,
        NormalizedExample,
        ResolvedAgentPolicy,
        SkillValidationInput,
        SkillValidationReport,
        ValidationFinding,
        ValidationStatus,
        codes,
    },
};
use ortho_config::SkillCommandRef;
use rstest::rstest;

use super::{
    CompactContextError,
    PILOT_SKILL_ID,
    check_skill_links_with_policy,
    ensure_complete,
    is_complete_report,
    support::{linked_claiming, pilot_path},
};

/// Input carrying one manifest that cites the pilot once with one flag.
fn one_claim_input() -> SkillValidationInput {
    SkillValidationInput {
        manifests: vec![ManifestClaims {
            id: PILOT_SKILL_ID.to_owned(),
            commands: vec![SkillCommandRef {
                path: ["weaver", "definitions", "get"]
                    .iter()
                    .map(|segment| (*segment).to_owned())
                    .collect(),
                flags: vec!["uri".to_owned()],
            }],
        }],
        examples: Vec::new(),
    }
}

/// Input with one checked example accompanying the single claim.
fn input_with_one_example() -> SkillValidationInput {
    let mut input = one_claim_input();
    input.examples.push(NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path: ["weaver", "definitions", "get"]
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect(),
        options: Vec::new(),
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Checked,
    });
    input
}

/// A clean report whose counts agree with [`one_claim_input`].
const fn complete_report() -> SkillValidationReport {
    SkillValidationReport {
        findings: Vec::new(),
        coverage: Coverage {
            command_references: 1,
            resolved_command_references: 1,
            examples_checked: 0,
            examples_unchecked: 0,
            examples_bound: 0,
        },
        status: ValidationStatus::Complete,
    }
}

/// A finding carrying only the fields the summary renders.
fn a_finding() -> ValidationFinding {
    ValidationFinding {
        category: FindingCategory::Structural,
        code: codes::UNKNOWN_FLAG.to_owned(),
        severity: PolicySeverity::Deny,
        manifest_id: PILOT_SKILL_ID.to_owned(),
        source_ordinal: 1,
        command_path: vec![
            "weaver".to_owned(),
            "definitions".to_owned(),
            "get".to_owned(),
        ],
        option: Some("unknown-flag".to_owned()),
        message: "flag is not an effective option".to_owned(),
    }
}

/// Unwraps the skill-validation message from a refused report.
fn refusal(report: &SkillValidationReport, input: &SkillValidationInput) -> String {
    let error = ensure_complete(report, input).expect_err("a disagreeing report must be refused");
    let CompactContextError::SkillValidation { message } = error else {
        panic!("expected a skill validation failure, got {error:?}");
    };
    message
}

#[test]
fn a_clean_complete_report_is_accepted() {
    let input = one_claim_input();
    let report = complete_report();

    assert!(is_complete_report(&report, 1, 0), "the baseline must pass");
    ensure_complete(&report, &input).expect("the baseline report must be accepted");
}

#[rstest]
#[case::fewer_references(0, 0, "references=0/1")]
#[case::more_references(2, 2, "references=2/1")]
#[case::fewer_resolved(1, 0, "references=0/1")]
fn command_reference_count_disagreement_is_refused(
    #[case] declared: usize,
    #[case] resolved: usize,
    #[case] fragment: &str,
) {
    let input = one_claim_input();
    let mut report = complete_report();
    report.coverage.command_references = declared;
    report.coverage.resolved_command_references = resolved;

    assert!(
        !is_complete_report(&report, 1, 0),
        "the guard must reject {fragment}"
    );
    let message = refusal(&report, &input);
    assert!(
        message.contains(fragment),
        "the diagnostic must name {fragment}: {message}"
    );
}

#[rstest]
#[case::excess_binding(false, 1, "bound=1/0")]
#[case::unbound_supplied(true, 0, "bound=0/1")]
fn an_example_binding_disagreement_is_refused(
    #[case] supplies_example: bool,
    #[case] bound: usize,
    #[case] fragment: &str,
) {
    let input = if supplies_example {
        input_with_one_example()
    } else {
        one_claim_input()
    };
    let mut report = complete_report();
    report.coverage.examples_checked = 1;
    report.coverage.examples_bound = bound;

    assert!(
        !is_complete_report(&report, 1, input.examples.len()),
        "the guard must reject {fragment}"
    );
    let message = refusal(&report, &input);
    assert!(
        message.contains(fragment),
        "the diagnostic must name the disagreement: {message}"
    );
}

#[test]
fn a_partial_status_is_refused_even_when_counts_agree() {
    let input = one_claim_input();
    let mut report = complete_report();
    report.status = ValidationStatus::Partial;

    assert!(!is_complete_report(&report, 1, 0));
    let message = refusal(&report, &input);
    assert!(message.contains("status=Partial"), "{message}");
}

#[test]
fn a_finding_is_refused_even_when_status_and_counts_agree() {
    let input = one_claim_input();
    let mut report = complete_report();
    report.findings.push(a_finding());

    assert!(!is_complete_report(&report, 1, 0));
    let message = refusal(&report, &input);
    assert!(
        message.contains("skill.unknown_flag"),
        "the diagnostic must keep the finding code: {message}"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "a root-only configuration flag must not appear on a command surface")]
fn a_surface_offering_a_root_only_flag_trips_the_debug_assertion() {
    // The shipped surface never offers a root-only flag as a command option.
    // This control constructs one explicitly, proving the assertion that keeps
    // `ROOT_ONLY_CONFIG_FLAGS` honest is live rather than dead prose.
    let linked = linked_claiming(&["config-path"])
        .expect("the linked claim fixture must build for the debug-assertion control");
    let path = pilot_path(&linked).expect("the pilot path must resolve");
    let surface = EffectiveCommandSurface {
        commands: vec![CommandContract {
            path,
            options: vec![EffectiveOption {
                long: "config-path".to_owned(),
                value_type: Some("string".to_owned()),
                is_global: true,
            }],
            canonical_verb: None,
        }],
    };
    let policy = ResolvedAgentPolicy {
        mode: PolicyMode::Off,
        exceptions: Vec::new(),
    };

    check_skill_links_with_policy(&linked, &[], &surface, &policy)
        .expect("the debug assertion must fire before validation returns");
}
