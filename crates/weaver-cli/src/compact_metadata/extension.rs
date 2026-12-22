//! Typed pairing of the generic compact document with Weaver's pilot record.
//!
//! Weaver's capability, provider policy and skill identifiers live on
//! [`CommandSurfaceRecord`], not on `ortho_config::AgentContext`. Pairing the
//! two keeps the generic schema intact: a consumer reads both from one value,
//! and no Weaver field is ever flattened into the emitted JSON.

use ortho_config::AgentContext;
#[cfg(test)]
use ortho_config::SkillManifest;

use super::{CompactContextError, PACKAGE_NAME};
use crate::command_surface::CommandSurfaceRecord;

/// Upstream compact document paired with Weaver's pilot capability record.
///
/// The pairing is deliberate. Capability, provider policy and skill identifiers
/// live on [`CommandSurfaceRecord`], while [`AgentContext`] carries only the
/// generic schema. A consumer reads both from this value, so a Weaver field can
/// never be flattened into the upstream JSON and the generic document stays
/// valid for any other reader.
#[derive(Debug)]
pub(crate) struct WeaverCommandExtension<'a> {
    /// The bridged, generic compact document.
    context: AgentContext,
    /// The pilot record whose path the document must declare.
    record: &'a CommandSurfaceRecord,
}

impl<'a> WeaverCommandExtension<'a> {
    /// Pairs a bridged context with the pilot record it extends.
    pub(super) const fn new(context: AgentContext, record: &'a CommandSurfaceRecord) -> Self {
        Self { context, record }
    }

    /// Returns the generic compact document.
    pub(crate) const fn context(&self) -> &AgentContext { &self.context }

    /// Returns the pilot record this extension attaches.
    ///
    /// Production reads it to decide which skills may declare a link; tests
    /// read it to prove the capability stays outside the generic document.
    pub(crate) const fn record(&self) -> &CommandSurfaceRecord { self.record }

    /// Returns every invocation path the document declares.
    ///
    /// Order follows the upstream document, which the bridge sorts by path.
    #[cfg(test)]
    pub(crate) fn command_paths(&self) -> Vec<Vec<String>> {
        self.context
            .commands
            .iter()
            .map(|command| command.path.clone())
            .collect()
    }

    /// Returns the unique invocation path of the pilot command.
    ///
    /// # Errors
    ///
    /// Returns [`CompactContextError::PilotPathMissing`] when no command path
    /// matches and [`CompactContextError::PilotPathAmbiguous`] when more than
    /// one does. First-match lookup is rejected here so a duplicated path fails
    /// the build rather than silently binding the pilot to one of them.
    pub(crate) fn pilot_path(&self) -> Result<Vec<String>, CompactContextError> {
        let expected = self.pilot_path_key();
        let mut matches = self
            .context
            .commands
            .iter()
            .filter(|command| command.path == expected);
        let Some(command) = matches.next() else {
            return Err(self.path_problem());
        };
        let count = matches.count().saturating_add(1);
        if count > 1 {
            return Err(self.ambiguous_path_problem(count));
        }
        Ok(command.path.clone())
    }

    /// Returns the exact path the pilot record must occupy.
    ///
    /// The binary name is part of the key. Matching only the resource-and-verb
    /// suffix would accept `weaver daemon definitions get` as the pilot when
    /// the root `weaver definitions get` was missing, binding the capability to
    /// a command the caller never invokes that way.
    fn pilot_path_key(&self) -> Vec<String> {
        std::iter::once(PACKAGE_NAME.to_owned())
            .chain(
                self.record
                    .resource_path
                    .iter()
                    .map(|segment| (*segment).to_owned()),
            )
            .chain(std::iter::once(self.record.verb.to_owned()))
            .collect()
    }

    /// Builds the missing-path error naming the pilot record's key.
    fn path_problem(&self) -> CompactContextError {
        CompactContextError::PilotPathMissing {
            resource: self.record.resource_path.join(" "),
            verb: self.record.verb.to_owned(),
        }
    }

    /// Builds the ambiguous-path error naming the pilot record's key.
    fn ambiguous_path_problem(&self, count: usize) -> CompactContextError {
        CompactContextError::PilotPathAmbiguous {
            resource: self.record.resource_path.join(" "),
            verb: self.record.verb.to_owned(),
            count,
        }
    }

    /// Attaches an explicit skill declaration.
    ///
    /// Production builds call this with an empty vector. Tests supply a
    /// populated manifest to exercise the linked route; promoting a test
    /// manifest to the shipped document would publish a link the repository
    /// does not declare.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_skill_manifests(mut self, manifests: Vec<SkillManifest>) -> Self {
        self.context.skill_manifests = manifests;
        self
    }

    /// Replaces the command list with copies of the pilot entry at `paths`.
    ///
    /// Test-only: builds contexts whose path set differs from the real tree,
    /// for example only a deeper path sharing the pilot's suffix, or both the
    /// pilot path and that deeper path. The pilot key is resolved before the
    /// replacement so the template is always available.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_command_paths(mut self, paths: Vec<Vec<String>>) -> Self {
        let key = self.pilot_path_key();
        let template = self
            .context
            .commands
            .iter()
            .find(|command| command.path == key)
            .cloned();
        if let Some(pilot_template) = template {
            self.context.commands = paths
                .into_iter()
                .map(|path| {
                    let mut command = pilot_template.clone();
                    command.path = path;
                    command
                })
                .collect();
        }
        self
    }

    /// Duplicates the pilot's command entry, simulating an ambiguous surface.
    ///
    /// Production builds a tree with unique paths, so this control is the only
    /// way to prove the ambiguity guard fires: without it, the count check
    /// could be dropped and every real test would still pass.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_duplicated_pilot_command(mut self) -> Self {
        // Resolve the key and the clone before the push. Holding the iterator
        // across the mutation would borrow `self.context` both ways.
        let key = self.pilot_path_key();
        let pilot = self
            .context
            .commands
            .iter()
            .find(|command| command.path == key)
            .cloned();
        if let Some(duplicate) = pilot {
            self.context.commands.push(duplicate);
        }
        self
    }
}
