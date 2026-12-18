//! Building the compact context and resolving the pilot command.
//!
//! The pipeline is projection, bridge, pilot resolution, and serialization.
//! Each step consumes the previous one's typed result, so no partial document
//! can be written: generation fails before anything is serialized.

use cargo_orthohelp::agent_context::bridge_ir_to_agent_context;
use ortho_config::AgentContext;

use super::{
    CompactContextError,
    PACKAGE_NAME,
    check::check_skill_links,
    extension::WeaverCommandExtension,
};
use crate::{
    command_ir::{self, CommandNameStyle},
    command_surface::{
        CommandSurfaceRecord,
        PILOT_COMMAND,
        READ_ONLY_COMMANDS,
        find_read_only_command,
    },
    command_tree,
};

/// Builds the shipped compact context bytes from the real command tree.
///
/// The shipped document carries an empty `skill_manifests`, because Weaver
/// declares no downstream manifest: the repository ships one skill that names
/// legacy daemon commands, and claiming it here would assert a link the skills
/// do not honour. Tests exercise the populated route separately.
///
/// # Errors
///
/// Returns [`CompactContextError`] when projection, bridging, pilot lookup or
/// skill checking fails. No partial document escapes.
pub(crate) fn build() -> Result<Vec<u8>, CompactContextError> {
    // Reject a duplicated or absent pilot record before anything is built, so
    // the capability and skill checks below can never bind to an arbitrary
    // record.
    let pilot = unique_pilot_record()?;
    let extension = build_extension(pilot)?;
    let report = check_skill_links(&extension, &[])?;
    tracing::debug!(
        commands = extension.context().commands.len(),
        manifests = extension.context().skill_manifests.len(),
        capability = pilot.capability_id,
        provider_policy = ?pilot.provider_policy,
        references = report.coverage.command_references,
        resolved = report.coverage.resolved_command_references,
        "validated compact agent context",
    );
    serialize_context(extension.context())
}

/// Builds the compact context for an explicit pilot record.
///
/// # Errors
///
/// As [`build`], minus serialization.
pub(crate) fn build_extension(
    record: &CommandSurfaceRecord,
) -> Result<WeaverCommandExtension<'_>, CompactContextError> {
    let metadata =
        command_ir::project_with_style(command_tree::root(), CommandNameStyle::new(true))?;
    let context = bridge_ir_to_agent_context(&metadata, PACKAGE_NAME, None)?;
    let extension = WeaverCommandExtension::new(context, record);
    // Resolve the pilot path once, so a missing or duplicated path fails before
    // a skill claim is judged against a surface it does not belong to.
    extension.pilot_path()?;
    Ok(extension)
}

/// Serializes a compact context document to stable JSON bytes.
///
/// # Errors
///
/// Returns [`ortho_config::serde_json::Error`] wrapped in [`CompactContextError`] when
/// serialization fails.
pub(crate) fn serialize_context(context: &AgentContext) -> Result<Vec<u8>, CompactContextError> {
    let mut bytes = ortho_config::serde_json::to_vec_pretty(context).map_err(serialize_error)?;
    // A trailing newline keeps the artefact diff-friendly if it is ever
    // inspected, and matches the other generated text this build writes.
    bytes.push(b'\n');
    Ok(bytes)
}

/// Wraps a serialization failure in the module's error type.
const fn serialize_error(source: ortho_config::serde_json::Error) -> CompactContextError {
    CompactContextError::Serialize { source }
}

/// Resolves the pilot record from an explicit registry and lookup.
///
/// Production passes the static registry and the runtime lookup, so the build
/// remains bound to whatever runtime routing resolves: if a future registry
/// entry for the same key carries different capability or skill data, the
/// compact claim and runtime routing cannot diverge. Tests pass synthetic
/// registries to prove the count guard rejects absent and duplicated entries.
///
/// # Errors
///
/// Returns [`CompactContextError::PilotRecord`] when `records` does not hold
/// exactly one record matching the pilot key or `lookup` resolves none.
pub(crate) fn unique_pilot_record_from<'a, F>(
    records: &'a [CommandSurfaceRecord],
    lookup: F,
) -> Result<&'a CommandSurfaceRecord, CompactContextError>
where
    F: Fn(&[&str], &str) -> Option<&'a CommandSurfaceRecord>,
{
    let matching = records.iter().filter(|record| is_pilot_key(record)).count();
    let resolved = lookup(PILOT_COMMAND.resource_path, PILOT_COMMAND.verb);
    if matching == 1
        && let Some(record) = resolved
    {
        return Ok(record);
    }
    Err(CompactContextError::PilotRecord {
        resource: PILOT_COMMAND.resource_path.join(" "),
        verb: PILOT_COMMAND.verb.to_owned(),
        count: matching,
    })
}

/// Reports whether a registry entry declares the pilot key.
fn is_pilot_key(record: &CommandSurfaceRecord) -> bool {
    record.resource_path == PILOT_COMMAND.resource_path && record.verb == PILOT_COMMAND.verb
}

/// Resolves the pilot record from the static registry and runtime lookup.
///
/// A first-match lookup would hide a second record declaring the same key, so
/// the count is established before the record is accepted. The check runs at
/// build time, where a duplicated key can still be corrected; the same guard
/// backs the capability accessor below, so the capability can never bind to an
/// arbitrary record.
///
/// # Errors
///
/// Returns [`CompactContextError::PilotRecord`] when no record matches or more
/// than one does.
pub(crate) fn unique_pilot_record() -> Result<&'static CommandSurfaceRecord, CompactContextError> {
    unique_pilot_record_from(READ_ONLY_COMMANDS, |resource_path, verb| {
        find_read_only_command(resource_path, verb)
    })
}

/// Returns the capability identifier attached to the pilot command.
///
/// Test-only: the build reads the capability straight from the record, and a
/// test asserts the same fact without reaching into its layout.
///
/// # Errors
///
/// Returns [`CompactContextError::PilotRecord`] when the pilot is not unique.
#[cfg(test)]
pub(crate) fn pilot_capability() -> Result<&'static str, CompactContextError> {
    unique_pilot_record().map(|record| record.capability_id)
}

/// Returns the manifests the pilot record's own skills can justify.
///
/// A record that names only skill identifiers contributes no manifest: the
/// upstream schema models manifests with a path and version, and inventing
/// either would publish a link the repository does not declare.
#[cfg(test)]
pub(crate) const fn declared_manifests() -> [ortho_config::SkillManifest; 0] { [] }
