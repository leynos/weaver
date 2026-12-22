//! Skill-link checking against the effective command surface.
//!
//! A claim is only judged after the pilot resolves and the declaration names a
//! skill the record lists. The validator then compares every declared path and
//! flag with the options a caller can really pass, and the report must be
//! complete: an empty pass that validated nothing is indistinguishable from a
//! clean one otherwise.

use cargo_orthohelp::{
    policy::PolicyMode,
    skill_validation::{
        EffectiveCommandSurface,
        ManifestClaims,
        NormalizedExample,
        ResolvedAgentPolicy,
        SkillValidationInput,
        SkillValidationReport,
        ValidationStatus,
        validate,
    },
};

use super::{CompactContextError, ROOT_ONLY_CONFIG_FLAGS, extension::WeaverCommandExtension};

/// Checks the pilot capability and every declared skill claim.
///
/// The check runs the upstream validator against the *effective* surface built
/// from the same context, so a claim is judged against the options a caller can
/// really pass. Any structural finding, or anything short of complete coverage,
/// fails the build: an empty report that silently validated nothing is
/// indistinguishable from a clean one otherwise.
///
/// `examples` supplies normalized example claims. The shipped build passes an
/// empty slice; the validator never executes them either way.
///
/// # Errors
///
/// Returns [`CompactContextError::Surface`] for an ambiguous surface and
/// [`CompactContextError::SkillValidation`] for findings or partial coverage.
pub(crate) fn check_skill_links(
    extension: &WeaverCommandExtension<'_>,
    examples: &[NormalizedExample],
) -> Result<SkillValidationReport, CompactContextError> {
    // Resolving the path here proves the pilot exists before the surface is
    // built; the surface itself carries every command, not only the pilot.
    let path = extension.pilot_path()?;
    check_declared_links(extension, &path)?;
    // The CLI has no flag that applies at every level: its configuration flags
    // are split off before parsing and honoured only ahead of the command
    // tokens. Declaring no global keeps the surface honest, so a claim naming a
    // root-only flag on the pilot is reported rather than validated.
    let surface = EffectiveCommandSurface::from_agent_context(extension.context(), &[]);
    let policy = ResolvedAgentPolicy {
        mode: PolicyMode::Off,
        exceptions: Vec::new(),
    };
    run_validation(extension, examples, &surface, &policy)
}

/// Runs validation against an injected surface and policy.
///
/// Test-only: production builds the surface from the context and runs with
/// [`PolicyMode::Off`]. Behavioural scenarios pass an explicit off-policy
/// surface with [`PolicyMode::Deny`] to exercise the policy finding path.
///
/// # Errors
///
/// As [`check_skill_links`].
#[cfg(test)]
pub(crate) fn check_skill_links_with_policy(
    extension: &WeaverCommandExtension<'_>,
    examples: &[NormalizedExample],
    surface: &EffectiveCommandSurface,
    policy: &ResolvedAgentPolicy,
) -> Result<SkillValidationReport, CompactContextError> {
    let path = extension.pilot_path()?;
    check_declared_links(extension, &path)?;
    run_validation(extension, examples, surface, policy)
}

/// Validates the declared claims against `surface` under `policy`.
///
/// # Errors
///
/// Returns [`CompactContextError::Surface`] for an ambiguous surface and
/// [`CompactContextError::SkillValidation`] for findings or partial coverage.
fn run_validation(
    extension: &WeaverCommandExtension<'_>,
    examples: &[NormalizedExample],
    surface: &EffectiveCommandSurface,
    policy: &ResolvedAgentPolicy,
) -> Result<SkillValidationReport, CompactContextError> {
    let manifests = claims_for(extension);
    let input = SkillValidationInput {
        manifests,
        examples: examples.to_vec(),
    };
    debug_assert!(
        !surface_offers_root_only_flags(surface),
        "a root-only configuration flag must not appear on a command surface",
    );
    let report = validate(&input, surface, policy)?;
    ensure_complete(&report, &input)?;
    Ok(report)
}

/// Checks that every declared manifest is a skill the pilot record names.
///
/// The record is the authority on which skills document the pilot. A manifest
/// whose ID the record does not list would be a linked claim the pilot never
/// authorised, so it fails the build rather than being validated and shipped.
///
/// A declared pilot-skill manifest must also cite the pilot path: a link whose
/// commands point elsewhere documents some other command, not this one.
///
/// # Errors
///
/// Returns [`CompactContextError::UndeclaredSkillLink`] or
/// [`CompactContextError::PilotPathNotCited`] when a declaration is not backed
/// by the record.
fn check_declared_links(
    extension: &WeaverCommandExtension<'_>,
    pilot_path: &[String],
) -> Result<(), CompactContextError> {
    let declared = extension.record().skill_refs;
    for manifest in &extension.context().skill_manifests {
        if !declared.contains(&manifest.id.as_str()) {
            return Err(CompactContextError::UndeclaredSkillLink {
                id: manifest.id.clone(),
                declared: declared.iter().map(|id| (*id).to_owned()).collect(),
            });
        }
        if !manifest
            .commands
            .iter()
            .any(|command| command.path == pilot_path)
        {
            return Err(CompactContextError::PilotPathNotCited {
                id: manifest.id.clone(),
                path: pilot_path.join(" "),
            });
        }
    }
    Ok(())
}

/// Builds the manifest claims a declaration implies.
///
/// A record with only skill identifiers yields no claim, so the shipped build
/// reports zero references. A populated declaration yields one claim per
/// manifest and every command it declares, so a wrong path or an unknown flag
/// is reported rather than skipped.
fn claims_for(extension: &WeaverCommandExtension<'_>) -> Vec<ManifestClaims> {
    extension
        .context()
        .skill_manifests
        .iter()
        .map(|manifest| ManifestClaims {
            id: manifest.id.clone(),
            commands: manifest.commands.clone(),
        })
        .collect()
}

/// Reports whether any command on the surface offers a root-only flag.
///
/// The CLI resolves those flags only ahead of the command tokens, so a surface
/// that offered them on a command would admit a claim the CLI ignores. This is
/// the consumer-side guard that keeps [`ROOT_ONLY_CONFIG_FLAGS`] honest: the
/// list is the record of the restriction, and this function is what proves the
/// surface still honours it.
fn surface_offers_root_only_flags(surface: &EffectiveCommandSurface) -> bool {
    surface.commands.iter().any(|command| {
        command
            .options
            .iter()
            .any(|option| ROOT_ONLY_CONFIG_FLAGS.contains(&option.long.as_str()))
    })
}

/// Fails unless the report carries no findings and complete coverage.
///
/// The status alone is not enough. A report can read `Complete` while the
/// counts disagree — for example if a future validator stopped counting a
/// reference it silently skipped — so the supplied claim count is compared
/// with the resolved and bound totals independently.
pub(crate) fn ensure_complete(
    report: &SkillValidationReport,
    supplied: &SkillValidationInput,
) -> Result<(), CompactContextError> {
    let expected_references: usize = supplied
        .manifests
        .iter()
        .map(|manifest| manifest.commands.len())
        .sum();
    if is_complete_report(report, expected_references, supplied.examples.len()) {
        return Ok(());
    }
    Err(CompactContextError::SkillValidation {
        message: summarize_report(report, expected_references, supplied.examples.len()),
    })
}

/// Reports whether a report is clean and its counts agree with the claims.
///
/// Early-return guards keep each condition within the lint's branch limit
/// while naming every check it performs: no findings, complete status,
/// matching reference counts, and every supplied example bound.
pub(crate) fn is_complete_report(
    report: &SkillValidationReport,
    expected_references: usize,
    supplied_examples: usize,
) -> bool {
    if !report.findings.is_empty() {
        return false;
    }
    if report.status != ValidationStatus::Complete {
        return false;
    }
    let coverage = report.coverage;
    if coverage.command_references != expected_references {
        return false;
    }
    if coverage.resolved_command_references != coverage.command_references {
        return false;
    }
    coverage.examples_bound == supplied_examples
}

/// Summarizes a report without quoting argument values or filesystem paths.
///
/// Each finding is named by its manifest ID, source ordinal and stable code, so
/// a broken claim can be located without the argument value or file path that
/// produced it.
fn summarize_report(
    report: &SkillValidationReport,
    expected_references: usize,
    supplied_examples: usize,
) -> String {
    let findings = report
        .findings
        .iter()
        .map(|finding| {
            format!(
                "{}#{}:{}",
                finding.manifest_id, finding.source_ordinal, finding.code
            )
        })
        .collect::<Vec<_>>();
    let coverage = report.coverage;
    format!(
        "status={:?} findings=[{}] references={}/{} examples={}/{} bound={}/{}",
        report.status,
        findings.join(", "),
        coverage.resolved_command_references,
        expected_references,
        coverage.examples_checked,
        supplied_examples,
        coverage.examples_bound,
        supplied_examples,
    )
}
