//! Temporary command-surface metadata for resource-first Weaver commands.
//!
//! This adapter captures Weaver-owned semantic command metadata until the
//! reusable `OrthoConfig` command-contract machinery is available. Keep generic
//! CLI policy out of this module; it only records Weaver resource paths,
//! capabilities, selector forms, and the legacy daemon operation used during
//! the 0.1.0 command reset.
//!
//! Removal policy: replace `CommandSurfaceRecord` with `OrthoConfig` 6.1
//! recursive command metadata and `OrthoConfig` 7.2.7 generic
//! capability/provenance metadata once those contracts can carry the
//! Weaver-specific fields below. The compact-context build consumes the pilot
//! record through `crate::compact_metadata`. ADR 0007 records the same policy
//! for reviewers.

/// A public selector form accepted by a command-surface record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectorForm {
    /// Editor-style `--uri` plus `--position` selection.
    Position,
}

/// Whether the command can mutate the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mutability {
    /// Read-only commands observe code and do not propose edits.
    ReadOnly,
}

/// Whether a command completes synchronously or submits recoverable work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AsyncClass {
    /// The command completes in the foreground without job-ledger recovery.
    Synchronous,
}

/// How Weaver should choose implementation providers for a capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProviderPolicy {
    /// Let Weaver choose the provider through deterministic capability routing.
    Auto,
}

/// Metadata for one resource-first command.
///
/// Temporary adapter: replaced by `OrthoConfig` 6.1 command metadata plus
/// `OrthoConfig` 7.2.7 capability/provenance metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandSurfaceRecord {
    /// Canonical resource path segments, such as `["definitions"]`.
    pub(crate) resource_path: &'static [&'static str],
    /// Verb applied to the resource, such as `"get"`.
    pub(crate) verb: &'static str,
    /// Stable capability identifier, such as `"definition.get"`.
    pub(crate) capability_id: &'static str,
    /// Selector forms the command accepts.
    pub(crate) selector_forms: &'static [SelectorForm],
    /// Schema identifier for successful responses.
    pub(crate) output_schema: &'static str,
    /// Schema identifier for error responses.
    pub(crate) error_schema: &'static str,
    /// Whether the command can mutate the workspace.
    pub(crate) mutability: Mutability,
    /// Whether the command completes synchronously or submits recoverable work.
    pub(crate) async_class: AsyncClass,
    /// How Weaver selects an implementation provider.
    pub(crate) provider_policy: ProviderPolicy,
    /// Legacy daemon capability domain, such as `"observe"`.
    pub(crate) daemon_domain: &'static str,
    /// Legacy daemon operation name, such as `"get-definition"`.
    pub(crate) daemon_operation: &'static str,
    /// Example invocations shown in help and documentation.
    pub(crate) examples: &'static [&'static str],
    /// Skill identifiers that document the command's workflow.
    pub(crate) skill_refs: &'static [&'static str],
}

/// Selector forms shared by the pilot read-only records.
const POSITION_SELECTOR: &[SelectorForm] = &[SelectorForm::Position];

/// Command-surface record for `weaver definitions get`.
pub(crate) const DEFINITIONS_GET: CommandSurfaceRecord = CommandSurfaceRecord {
    resource_path: &["definitions"],
    verb: "get",
    capability_id: "definition.get",
    selector_forms: POSITION_SELECTOR,
    output_schema: "weaver.definition.locations.v1",
    error_schema: "weaver.error.v1",
    mutability: Mutability::ReadOnly,
    async_class: AsyncClass::Synchronous,
    provider_policy: ProviderPolicy::Auto,
    daemon_domain: "observe",
    daemon_operation: "get-definition",
    examples: &["weaver definitions get --uri file:///src/main.rs --position 10:5"],
    skill_refs: &["code-reading-loop"],
};

/// The one read-only record with a structured invocation.
///
/// The compact agent-context build starts from this record: its key must
/// resolve to exactly one command path, and its capability data and skill
/// identifiers are checked against that path.
pub(crate) const PILOT_COMMAND: &CommandSurfaceRecord = &DEFINITIONS_GET;

/// Pilot read-only records owned by the local adapter.
///
/// Temporary adapter: replaced by generated `OrthoConfig` 6.1 metadata once the
/// same records can feed routing, context, and skills. Only [`DEFINITIONS_GET`]
/// has a structured clap invocation; [`REFERENCES_LIST`] is metadata-only and
/// therefore contributes no command path to the compact context.
pub(crate) const READ_ONLY_COMMANDS: &[CommandSurfaceRecord] = &[DEFINITIONS_GET, REFERENCES_LIST];

/// Metadata-only sibling that proves the read command family can grow without
/// a second adapter shape.
pub(crate) const REFERENCES_LIST: CommandSurfaceRecord = CommandSurfaceRecord {
    resource_path: &["references"],
    verb: "list",
    capability_id: "references.list",
    selector_forms: POSITION_SELECTOR,
    output_schema: "weaver.reference.locations.v1",
    error_schema: "weaver.error.v1",
    mutability: Mutability::ReadOnly,
    async_class: AsyncClass::Synchronous,
    provider_policy: ProviderPolicy::Auto,
    daemon_domain: "observe",
    daemon_operation: "find-references",
    examples: &["weaver references list --uri file:///src/main.rs --position 10:5"],
    skill_refs: &["code-reading-loop"],
};

/// Finds a read-only resource command by canonical path and verb.
///
/// Temporary adapter: replaced by the `OrthoConfig` 6.1 generated command
/// registry lookup.
pub(crate) fn find_read_only_command(
    resource_path: &[&str],
    verb: &str,
) -> Option<&'static CommandSurfaceRecord> {
    READ_ONLY_COMMANDS
        .iter()
        .find(|record| record.resource_path == resource_path && record.verb == verb)
}

#[cfg(test)]
mod tests {
    //! Unit tests for the temporary command-surface metadata adapter.

    use super::*;

    #[test]
    fn pilot_records_cover_definition_and_reference_capabilities() {
        let capabilities: Vec<&str> = READ_ONLY_COMMANDS
            .iter()
            .map(|record| record.capability_id)
            .collect();

        assert_eq!(capabilities, vec!["definition.get", "references.list"]);
    }

    #[test]
    fn definitions_record_maps_to_existing_daemon_operation() {
        assert_eq!(DEFINITIONS_GET.resource_path, ["definitions"]);
        assert_eq!(DEFINITIONS_GET.verb, "get");
        assert_eq!(DEFINITIONS_GET.selector_forms, [SelectorForm::Position]);
        assert_eq!(DEFINITIONS_GET.daemon_domain, "observe");
        assert_eq!(DEFINITIONS_GET.daemon_operation, "get-definition");
        assert_eq!(DEFINITIONS_GET.mutability, Mutability::ReadOnly);
        assert_eq!(DEFINITIONS_GET.provider_policy, ProviderPolicy::Auto);
    }

    #[test]
    fn lookup_returns_the_record_for_a_known_key_and_none_otherwise() {
        assert_eq!(
            find_read_only_command(&["definitions"], "get").map(|record| record.capability_id),
            Some("definition.get")
        );
        assert!(find_read_only_command(&["graphs"], "render").is_none());
    }
}
