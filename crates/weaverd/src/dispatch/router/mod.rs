//! Domain and operation routing for command dispatch.
//!
//! This module routes incoming requests to the appropriate domain handler based
//! on the command descriptor. Each domain (`observe`, `act`, `verify`) has its
//! own set of supported operations. Unknown domains or operations are rejected
//! with structured errors.

use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use tracing::debug;

use super::{
    act,
    errors::DispatchError,
    observe,
    request::CommandRequest,
    response::ResponseWriter,
    workspace::WorkspaceBoundary,
};
use crate::{backends::FusionBackends, semantic_provider::SemanticBackendProvider};

/// Tracing target for dispatch operations.
pub(crate) const DISPATCH_TARGET: &str = concat!(env!("CARGO_PKG_NAME"), "::dispatch");

/// Known command domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// Query commands for inspecting the codebase.
    Observe,
    /// Modification commands for changing the codebase.
    Act,
    /// Verification commands for checking codebase integrity.
    Verify,
}

impl Domain {
    /// Parses a domain string (case-insensitive).
    ///
    /// # Errors
    ///
    /// Returns `DispatchError::UnknownDomain` if the value does not match any
    /// known domain.
    pub fn parse(value: &str) -> Result<Self, DispatchError> {
        match value.to_ascii_lowercase().as_str() {
            "observe" => Ok(Self::Observe),
            "act" => Ok(Self::Act),
            "verify" => Ok(Self::Verify),
            _ => Err(DispatchError::unknown_domain(value)),
        }
    }

    /// Returns the canonical string representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::Act => "act",
            Self::Verify => "verify",
        }
    }
}

/// Result of routing and dispatching a command.
pub struct DispatchResult {
    /// Exit status to return to the client.
    pub status: i32,
}

impl DispatchResult {
    /// Creates a successful result (status 0).
    pub const fn success() -> Self { Self { status: 0 } }

    /// Creates a result with the given status code.
    pub const fn with_status(status: i32) -> Self { Self { status } }
}

/// Context for routing operations within a domain.
pub struct DomainRoutingContext {
    /// Canonical name of the domain this context routes.
    pub(crate) domain: &'static str,
    /// Every operation the domain recognizes, in catalogue order.
    pub(crate) known_operations: &'static [&'static str],
}

impl DomainRoutingContext {
    /// Routing context for the `observe` domain.
    const OBSERVE: Self = Self {
        domain: "observe",
        known_operations: &[
            "get-definition",
            "find-references",
            "grep",
            "diagnostics",
            "call-hierarchy",
            "get-card",
            "graph-slice",
        ],
    };

    /// Routing context for the `act` domain.
    const ACT: Self = Self {
        domain: "act",
        known_operations: &[
            "rename-symbol",
            "apply-edits",
            "apply-patch",
            "apply-rewrite",
            "refactor",
        ],
    };

    /// Routing context for the `verify` domain.
    const VERIFY: Self = Self {
        domain: "verify",
        known_operations: &["diagnostics", "syntax"],
    };
}

/// Returns the daemon's domain-to-operation routing catalogue.
#[cfg(feature = "test-support")]
pub(crate) const fn routing_catalogue() -> [(&'static str, &'static [&'static str]); 3] {
    [
        (
            DomainRoutingContext::OBSERVE.domain,
            DomainRoutingContext::OBSERVE.known_operations,
        ),
        (
            DomainRoutingContext::ACT.domain,
            DomainRoutingContext::ACT.known_operations,
        ),
        (
            DomainRoutingContext::VERIFY.domain,
            DomainRoutingContext::VERIFY.known_operations,
        ),
    ]
}

/// Routes commands to domain handlers.
///
/// The router parses the domain from the request, validates the operation, and
/// delegates to the appropriate handler. MVP handlers return "not implemented"
/// responses for all known operations.
pub struct DomainRouter {
    /// Workspace boundary captured when the router was created.
    workspace: WorkspaceBoundary,
    /// Runtime used to execute refactor plugin operations.
    refactor_runtime: Arc<dyn act::refactor::RefactorPluginRuntime + Send + Sync>,
}

impl std::fmt::Debug for DomainRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DomainRouter")
            .field("workspace_root", &self.workspace.root())
            .finish_non_exhaustive()
    }
}

impl DomainRouter {
    /// Creates a new domain router with the workspace root.
    ///
    /// The root is canonicalised and opened as a directory capability once,
    /// here, so later requests validate against and read from the directory the
    /// daemon actually started in.
    ///
    /// # Errors
    ///
    /// Returns [`DispatchError::InvalidArguments`] if `workspace_root` is not
    /// an absolute path or cannot be opened as a directory. Dispatch handlers
    /// resolve workspace-relative files against this root and rely on the
    /// resulting paths to construct canonical file URIs.
    pub fn new(workspace_root: PathBuf) -> Result<Self, DispatchError> {
        Ok(Self {
            workspace: open_workspace(workspace_root)?,
            refactor_runtime: act::refactor::default_runtime(),
        })
    }

    /// Creates a domain router with a custom refactor runtime.
    ///
    /// # Errors
    ///
    /// Returns [`DispatchError::InvalidArguments`] if `workspace_root` is not
    /// an absolute path or cannot be opened as a directory.
    #[cfg(test)]
    #[expect(
        dead_code,
        reason = "builder for test-injected runtimes; used by future tests"
    )]
    pub fn with_runtime(
        workspace_root: PathBuf,
        runtime: Arc<dyn act::refactor::RefactorPluginRuntime + Send + Sync>,
    ) -> Result<Self, DispatchError> {
        Ok(Self {
            workspace: open_workspace(workspace_root)?,
            refactor_runtime: runtime,
        })
    }

    /// Routes a command request to the appropriate domain handler.
    ///
    /// # Errors
    ///
    /// Returns an error if the domain or operation is unknown.
    pub fn route<W: Write>(
        &self,
        request: &CommandRequest,
        writer: &mut ResponseWriter<W>,
        backends: &mut FusionBackends<SemanticBackendProvider>,
    ) -> Result<DispatchResult, DispatchError> {
        let domain = Domain::parse(request.domain())?;

        debug!(
            target: DISPATCH_TARGET,
            domain = domain.as_str(),
            operation = request.operation(),
            "routing command"
        );

        match domain {
            Domain::Observe => self.route_observe(request, writer, backends),
            Domain::Act => self.route_act(request, writer, backends),
            Domain::Verify => Self::route_verify(request, writer),
        }
    }

    /// Routes an `observe` request to its handler.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation is unknown or its handler fails.
    fn route_observe<W: Write>(
        &self,
        request: &CommandRequest,
        writer: &mut ResponseWriter<W>,
        backends: &mut FusionBackends<SemanticBackendProvider>,
    ) -> Result<DispatchResult, DispatchError> {
        let operation = request.operation().to_ascii_lowercase();
        match operation.as_str() {
            "get-definition" => observe::get_definition::handle(request, writer, backends),
            "get-card" => observe::get_card::handle(request, writer, backends),
            "graph-slice" => {
                observe::graph_slice::handle(request, writer, backends, &self.workspace)
            }
            _ => Self::route_fallback(&DomainRoutingContext::OBSERVE, operation.as_str(), writer),
        }
    }

    /// Routes an `act` request to its handler.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation is unknown or its handler fails.
    fn route_act<W: Write>(
        &self,
        request: &CommandRequest,
        writer: &mut ResponseWriter<W>,
        backends: &mut FusionBackends<SemanticBackendProvider>,
    ) -> Result<DispatchResult, DispatchError> {
        let operation = request.operation().to_ascii_lowercase();
        match operation.as_str() {
            "apply-patch" => {
                act::apply_patch::handle(request, writer, backends, self.workspace.root())
            }
            "refactor" => act::refactor::handle(
                request,
                writer,
                act::refactor::RefactorContext {
                    backends,
                    workspace_root: self.workspace.root(),
                    runtime: self.refactor_runtime.as_ref(),
                },
            ),
            _ => Self::route_fallback(&DomainRoutingContext::ACT, operation.as_str(), writer),
        }
    }

    /// Routes a `verify` request, which currently delegates to the fallback.
    ///
    /// # Errors
    ///
    /// Returns an error if the operation is unknown.
    fn route_verify<W: Write>(
        request: &CommandRequest,
        writer: &mut ResponseWriter<W>,
    ) -> Result<DispatchResult, DispatchError> {
        let operation = request.operation().to_ascii_lowercase();
        Self::route_fallback(&DomainRoutingContext::VERIFY, operation.as_str(), writer)
    }

    /// Handles routing fallbacks for known-but-unimplemented and unknown operations.
    fn route_fallback<W: Write>(
        routing: &DomainRoutingContext,
        operation: &str,
        writer: &mut ResponseWriter<W>,
    ) -> Result<DispatchResult, DispatchError> {
        if routing.known_operations.contains(&operation) {
            Self::write_not_implemented(writer, routing.domain, operation)
        } else {
            Err(DispatchError::unknown_operation(
                routing.domain,
                operation.to_owned(),
                routing.known_operations,
            ))
        }
    }

    /// Emits the "operation not yet implemented" notice for a known operation.
    ///
    /// # Errors
    ///
    /// Returns an error if writing the notice fails.
    fn write_not_implemented<W: Write>(
        writer: &mut ResponseWriter<W>,
        domain: &str,
        operation: &str,
    ) -> Result<DispatchResult, DispatchError> {
        writer.write_stderr(format!(
            "{domain} {operation}: operation not yet implemented\n"
        ))?;
        Ok(DispatchResult::with_status(1))
    }
}

/// Rejects workspace roots that are not absolute paths.
///
/// # Errors
///
/// Returns [`DispatchError::InvalidArguments`] if `workspace_root` is relative.
fn validate_absolute_workspace_root(workspace_root: &Path) -> Result<(), DispatchError> {
    if workspace_root.is_absolute() {
        Ok(())
    } else {
        Err(DispatchError::invalid_arguments(format!(
            "workspace_root must be an absolute path, got '{}'",
            workspace_root.display()
        )))
    }
}

/// Validates and opens the workspace boundary for a router.
///
/// # Errors
///
/// Returns [`DispatchError::InvalidArguments`] when the root is relative or
/// cannot be opened as a directory.
fn open_workspace(workspace_root: PathBuf) -> Result<WorkspaceBoundary, DispatchError> {
    validate_absolute_workspace_root(workspace_root.as_path())?;
    WorkspaceBoundary::open(workspace_root).map_err(|error| {
        DispatchError::invalid_arguments(format!(
            "workspace root must be an existing directory: {error}"
        ))
    })
}

#[cfg(test)]
mod tests;
