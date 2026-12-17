//! Failure types for the build-time compact-context consumer.
//!
//! Each variant names the boundary that refused the build: projection, the
//! upstream bridge, pilot resolution, serialization, or skill validation. None
//! of them is recoverable at build time, so they exist to produce a clear
//! diagnostic rather than to be matched by a caller. Writing the artefact is
//! not a variant: it happens after this module's checks succeed, through the
//! shared capability-based writer, and its I/O error propagates as the build
//! script's own error.

use cargo_orthohelp::skill_validation::CommandSurfaceError;
use ortho_config::OrthoError;
use thiserror::Error;

use crate::command_ir::ProjectionError;

/// A failure while producing or checking the compact context.
#[derive(Debug, Error)]
pub(crate) enum CompactContextError {
    /// The command tree could not be projected.
    #[error("failed to project the command tree for agent context: {0}")]
    Project(#[from] ProjectionError),
    /// The upstream bridge rejected the projected metadata.
    #[error("failed to bridge documentation metadata into agent context: {0}")]
    Bridge(#[from] std::sync::Arc<OrthoError>),
    /// The pilot record was missing or ambiguous.
    #[error("{count} read-only records declare the pilot `{resource} {verb}`")]
    PilotRecord {
        /// Space-joined resource path of the pilot.
        resource: String,
        /// Verb of the pilot.
        verb: String,
        /// Number of matching records.
        count: usize,
    },
    /// The compact document could not be serialized.
    #[error("failed to serialize the compact agent context: {source}")]
    Serialize {
        /// Underlying serialization failure.
        #[source]
        source: ortho_config::serde_json::Error,
    },
    /// The pilot command path could not be found in the context.
    #[error("the compact context does not declare the pilot command `{resource} {verb}`")]
    PilotPathMissing {
        /// Space-joined resource path of the pilot.
        resource: String,
        /// Verb of the pilot.
        verb: String,
    },
    /// More than one command path matches the pilot.
    #[error("{count} command paths match the pilot `{resource} {verb}`; the pilot is ambiguous")]
    PilotPathAmbiguous {
        /// Space-joined resource path of the pilot.
        resource: String,
        /// Verb of the pilot.
        verb: String,
        /// Number of matching paths.
        count: usize,
    },
    /// The skill claims could not be checked against the command surface.
    #[error("failed to validate skill claims against the command surface: {0}")]
    Surface(#[from] CommandSurfaceError),
    /// Skill validation reported a broken claim or incomplete coverage.
    #[error("skill validation failed: {message}")]
    SkillValidation {
        /// Finding codes and coverage counts, without argument values.
        message: String,
    },
    /// A declared manifest is not one of the pilot record's skills.
    #[error("manifest `{id}` is not declared by the pilot record's skill references {declared:?}")]
    UndeclaredSkillLink {
        /// Identifier of the offending manifest.
        id: String,
        /// Skill identifiers the pilot record declares.
        declared: Vec<String>,
    },
    /// A pilot-skill manifest does not cite the pilot command path.
    #[error("manifest `{id}` does not cite the pilot command path `{path}`")]
    PilotPathNotCited {
        /// Identifier of the offending manifest.
        id: String,
        /// Space-joined pilot command path.
        path: String,
    },
}
