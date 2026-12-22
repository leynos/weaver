//! Scenario state and production runs for the compact-metadata behaviour tests.
//!
//! Scenarios exercise the production builder or the skill checker used by the build
//! script. Negative cases record the specific refusal and leave the produced
//! document unset, so a scenario proves that no successful output exists.

use anyhow::{Result, bail};
use cargo_orthohelp::{
    policy::PolicyMode,
    skill_validation::{
        CommandContract,
        EffectiveCommandSurface,
        EffectiveOption,
        ExampleExtraction,
        NormalizedExample,
        OptionUse,
        ResolvedAgentPolicy,
        SkillValidationReport,
        ValidationStatus,
    },
};
use ortho_config::{AgentContext, SkillCommandRef, SkillManifest};

use super::artefact::{read_artefact, read_artefact_bytes};
use crate::{
    command_surface::{CommandSurfaceRecord, PILOT_COMMAND},
    compact_metadata::{
        CompactContextError,
        PILOT_SKILL_ID,
        WeaverCommandExtension,
        build,
        build_extension,
        check_skill_links,
        check_skill_links_with_policy,
        serialize_context,
    },
};

/// Which pilot record a scenario asks the builder to use.
#[derive(Clone, Copy, Default)]
pub(crate) enum RecordChoice {
    /// The real pilot record from the command-surface registry.
    #[default]
    Pilot,
    /// A record naming a command the tree does not contain.
    Missing,
    /// The real pilot record with a replaced capability identifier.
    ChangedCapability,
}

/// Which normalized example a scenario supplies to the checker.
#[derive(Clone, Copy, Default)]
pub(crate) enum ExampleChoice {
    /// No example claims.
    #[default]
    None,
    /// An example bound to a missing command reference ordinal.
    UnboundReference,
    /// An example whose extraction is unsupported.
    UnsupportedExtraction,
}

/// Which policy a scenario asks the checker to use.
#[derive(Clone, Copy, Default)]
pub(crate) enum PolicyChoice {
    /// Production's structural policy.
    #[default]
    Off,
    /// Deny findings against an explicit off-policy surface.
    DenyOffPolicy,
}

/// Mutable state shared through the rstest-bdd world fixture.
#[derive(Default)]
pub(crate) struct ClaimsWorld {
    /// Parsed shipped artefact, when a scenario reads it.
    pub(crate) artefact: Option<AgentContext>,
    /// Raw shipped artefact bytes, when a scenario reads them.
    pub(crate) artefact_bytes: Option<Vec<u8>>,
    /// Pilot record choice.
    pub(crate) record: RecordChoice,
    /// Whether the declaration omits manifests entirely.
    pub(crate) absent_manifests: bool,
    /// Flag claims on the declaration.
    pub(crate) flags: Vec<String>,
    /// Optional path override for the declaration.
    pub(crate) path: Option<Vec<String>>,
    /// Optional manifest identifier override.
    pub(crate) manifest_id: Option<String>,
    /// Whether two declarations share one identifier.
    pub(crate) duplicate_id: bool,
    /// Example choice.
    pub(crate) example: ExampleChoice,
    /// Policy choice.
    pub(crate) policy: PolicyChoice,
    /// Refusal from the last check or build.
    pub(crate) refusal: Option<CompactContextError>,
    /// Status from a successful check.
    pub(crate) status: Option<ValidationStatus>,
    /// Resolved command-reference count from a successful check.
    pub(crate) resolved: usize,
    /// Document produced by a successful check or build, if any.
    pub(crate) document: Option<Vec<u8>>,
    /// Baseline document for the capability isolation control.
    pub(crate) baseline_document: Option<Vec<u8>>,
    /// Altered-record document for the capability isolation control.
    pub(crate) altered_document: Option<Vec<u8>>,
    /// Whether the baseline and altered records carried different capabilities.
    pub(crate) capability_changed: bool,
}

impl ClaimsWorld {
    /// Loads the shipped artefact and its raw bytes into this world.
    pub(crate) fn load_artefact(&mut self) -> Result<()> {
        self.artefact_bytes = Some(read_artefact_bytes()?);
        self.artefact = Some(read_artefact()?);
        Ok(())
    }

    /// Runs the declaration check this world describes against production code.
    pub(crate) fn run(&mut self) -> Result<()> {
        self.clear_outcome();
        if matches!(self.record, RecordChoice::Missing) {
            return self.run_missing_pilot();
        }
        if matches!(self.record, RecordChoice::ChangedCapability) {
            return self.run_changed_capability();
        }
        let extension = build_extension(PILOT_COMMAND)?;
        let linked = self.declared_extension(extension)?;
        let examples = self.examples(&linked)?;
        match self.check(&linked, &examples) {
            Ok(report) => self.accept_report(&linked, &report)?,
            Err(error) => self.refusal = Some(error),
        }
        Ok(())
    }

    /// Runs the real build function and records its document or refusal.
    pub(crate) fn run_build(&mut self) {
        self.clear_outcome();
        match build() {
            Ok(bytes) => self.document = Some(bytes),
            Err(error) => self.refusal = Some(error),
        }
    }

    /// Returns the refusal code or diagnostic summary a negative step asserts.
    pub(crate) fn refusal_code(&self) -> Result<String> {
        let Some(error) = &self.refusal else {
            bail!("the check was expected to fail");
        };
        match error {
            CompactContextError::SkillValidation { message } => Ok(message.clone()),
            CompactContextError::PilotPathNotCited { .. } => Ok("pilot.path.not_cited".to_owned()),
            CompactContextError::UndeclaredSkillLink { .. } => Ok("manifest.undeclared".to_owned()),
            other => bail!("unexpected refusal kind: {other}"),
        }
    }

    /// Returns the validation diagnostic summary, if the refusal was one.
    pub(crate) fn validation_message(&self) -> Result<&str> {
        match &self.refusal {
            Some(CompactContextError::SkillValidation { message }) => Ok(message),
            other => bail!("expected a skill validation failure, got {other:?}"),
        }
    }

    /// Resets outcome fields before running a scenario step.
    fn clear_outcome(&mut self) {
        self.refusal = None;
        self.status = None;
        self.resolved = 0;
        self.document = None;
        self.baseline_document = None;
        self.altered_document = None;
        self.capability_changed = false;
    }

    /// Applies the declaration this world describes to the shipped extension.
    fn declared_extension(
        &self,
        extension: WeaverCommandExtension<'static>,
    ) -> Result<WeaverCommandExtension<'static>> {
        if self.absent_manifests {
            return Ok(extension.with_skill_manifests(Vec::new()));
        }
        let path = self.declaration_path(&extension)?;
        let manifests = self.declaration_manifests(&path);
        Ok(extension.with_skill_manifests(manifests))
    }

    /// Resolves the path a declaration cites.
    fn declaration_path(&self, extension: &WeaverCommandExtension<'_>) -> Result<Vec<String>> {
        if let Some(path) = &self.path {
            return Ok(path.clone());
        }
        Ok(extension.pilot_path()?)
    }

    /// Builds the one or two manifests this world's declaration describes.
    fn declaration_manifests(&self, path: &[String]) -> Vec<SkillManifest> {
        let id = self.manifest_id.as_deref().unwrap_or(PILOT_SKILL_ID);
        let flags: Vec<&str> = self.flags.iter().map(String::as_str).collect();
        let manifest = manifest_claiming(id, path, &flags);
        if self.duplicate_id {
            return vec![manifest.clone(), manifest];
        }
        vec![manifest]
    }

    /// Builds the normalized examples this world's declaration supplies.
    fn examples(&self, extension: &WeaverCommandExtension<'_>) -> Result<Vec<NormalizedExample>> {
        if matches!(self.example, ExampleChoice::None) {
            return Ok(Vec::new());
        }
        let path = extension.pilot_path()?;
        if matches!(self.example, ExampleChoice::UnboundReference) {
            return Ok(vec![unbound_example(path)]);
        }
        Ok(vec![unsupported_example(path)])
    }

    /// Runs the checker with the policy this world selects.
    fn check(
        &self,
        extension: &WeaverCommandExtension<'_>,
        examples: &[NormalizedExample],
    ) -> Result<SkillValidationReport, CompactContextError> {
        if matches!(self.policy, PolicyChoice::DenyOffPolicy) {
            return Self::check_denied(extension, examples);
        }
        check_skill_links(extension, examples)
    }

    /// Runs the checker against an explicit off-policy surface under `Deny`.
    fn check_denied(
        extension: &WeaverCommandExtension<'_>,
        examples: &[NormalizedExample],
    ) -> Result<SkillValidationReport, CompactContextError> {
        let path = extension.pilot_path()?;
        let surface = surface_with_off_policy_verb(&path);
        let policy = ResolvedAgentPolicy {
            mode: PolicyMode::Deny,
            exceptions: Vec::new(),
        };
        check_skill_links_with_policy(extension, examples, &surface, &policy)
    }

    /// Records a successful validation and serializes its document.
    fn accept_report(
        &mut self,
        extension: &WeaverCommandExtension<'_>,
        report: &SkillValidationReport,
    ) -> Result<()> {
        self.status = Some(report.status);
        self.resolved = report.coverage.resolved_command_references;
        self.document = Some(serialize_context(extension.context())?);
        Ok(())
    }

    /// Runs the absent-pilot negative control.
    fn run_missing_pilot(&mut self) -> Result<()> {
        const ABSENT: CommandSurfaceRecord = CommandSurfaceRecord {
            resource_path: &["graphs"],
            verb: "render",
            ..*PILOT_COMMAND
        };
        match build_extension(&ABSENT) {
            Ok(_) => bail!("an absent pilot path must be rejected"),
            Err(error) => self.refusal = Some(error),
        }
        Ok(())
    }

    /// Runs the changed-capability control against both records.
    fn run_changed_capability(&mut self) -> Result<()> {
        let changed = CommandSurfaceRecord {
            capability_id: "definition.list",
            ..*PILOT_COMMAND
        };
        let baseline = build_extension(PILOT_COMMAND)?;
        let altered = build_extension(&changed)?;
        self.capability_changed = baseline.record().capability_id != altered.record().capability_id;
        self.baseline_document = Some(serialize_context(baseline.context())?);
        self.altered_document = Some(serialize_context(altered.context())?);
        Ok(())
    }
}

/// Builds a manifest citing `path` and claiming `flags`.
fn manifest_claiming(id: &str, path: &[String], flags: &[&str]) -> SkillManifest {
    SkillManifest {
        id: id.to_owned(),
        path: format!("fixtures/definition/{id}/SKILL.md").into(),
        manifest_schema_version: "v1".to_owned(),
        commands: vec![SkillCommandRef {
            path: path.to_vec(),
            flags: flags.iter().map(|flag| (*flag).to_owned()).collect(),
        }],
    }
}

/// Builds an example bound to an ordinal that names no declared reference.
fn unbound_example(path: Vec<String>) -> NormalizedExample {
    NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 2,
        path,
        options: vec![uri_option()],
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Checked,
    }
}

/// Returns one option use for the pilot's `uri` flag.
fn uri_option() -> OptionUse {
    OptionUse {
        name: "uri".to_owned(),
        value: Some("file:///src/main.rs".to_owned()),
        source_ordinal: 1,
    }
}

/// Builds an example whose extraction the validator cannot check.
fn unsupported_example(path: Vec<String>) -> NormalizedExample {
    NormalizedExample {
        manifest_id: PILOT_SKILL_ID.to_owned(),
        command_reference_ordinal: 1,
        path,
        options: Vec::new(),
        positionals: Vec::new(),
        source_ordinal: 1,
        extraction: ExampleExtraction::Unsupported,
    }
}

/// Builds an explicit surface whose pilot path carries an off-policy verb.
fn surface_with_off_policy_verb(path: &[String]) -> EffectiveCommandSurface {
    EffectiveCommandSurface {
        commands: vec![CommandContract {
            path: path.to_vec(),
            options: vec![EffectiveOption {
                long: "uri".to_owned(),
                value_type: Some("string".to_owned()),
                is_global: false,
            }],
            canonical_verb: Some("info".to_owned()),
        }],
    }
}
