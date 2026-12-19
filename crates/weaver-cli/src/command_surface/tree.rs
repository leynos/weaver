//! Defines Weaver's canonical, framework-independent command-surface tree.
//!
//! [`crate::command_ir`] projects this tree into recursive `DocMetadata`, while
//! runtime help applies that metadata to Clap and `build.rs` reuses the same
//! path for manual-page generation. Keeping these consumers rooted here makes
//! command paths, arguments, and localisation identifiers agree across every
//! rendered documentation surface.

/// The kind of value a command argument accepts.
///
/// Each variant is added by the milestone that first gives it a consumer, so
/// no kind exists before a flag uses it. `EP-M4` adds an integer width and
/// `EP-M5` an enumeration with possible values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ValueKind {
    /// A required string value, written `--flag <PLACEHOLDER>`.
    #[default]
    String,
    /// A boolean whose value may be omitted, written `--flag[=<BOOL>]`.
    ///
    /// A bare flag means `true`; an attached `=false` overrides a lower layer
    /// that enabled the setting.
    OptionalBool,
    /// A bounded unsigned integer, written `--flag <PLACEHOLDER>`.
    Integer,
    /// A closed set of values, written `--flag <PLACEHOLDER>`.
    Enum {
        /// The accepted spellings, in display order.
        variants: &'static [&'static str],
    },
}

/// One argument accepted by a command-surface node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandArgument {
    /// Long flag name without its leading dashes.
    pub(crate) long: &'static str,
    /// Placeholder displayed for a value-taking flag.
    pub(crate) value_name: Option<&'static str>,
    /// The kind of value the flag accepts.
    pub(crate) value_kind: ValueKind,
    /// Default value, when the flag has one.
    pub(crate) default: Option<&'static str>,
    /// Whether the runtime parser requires this flag.
    pub(crate) required: bool,
    /// Fluent identifier describing the argument.
    pub(crate) help_id: &'static str,
    /// English fallback describing the argument.
    pub(crate) help: &'static str,
}

/// Describes how the runtime parser reaches a command node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CommandSemantics {
    /// A structured clap subcommand.
    Structured,
    /// The legacy free-text domain and operation passthrough.
    DaemonPassthrough {
        /// Legacy domain and operation spellings accepted by the daemon.
        domains: &'static [DomainOperations],
    },
}

/// Operations accepted beneath one legacy daemon domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomainOperations {
    /// Domain spelling accepted by the runtime parser.
    pub domain: &'static str,
    /// Fluent identifier describing the domain.
    pub summary_id: &'static str,
    /// English fallback describing the domain.
    pub summary: &'static str,
    /// Operations accepted within this domain, in display order.
    pub operations: &'static [&'static str],
}

/// Renderer declaration attached to a command node.
///
/// Kept as a small `Copy` discriminant so the command tree stays a
/// framework-independent `const`; `command_ir` translates it into
/// `OrthoConfig` documentation-IR renderer metadata.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RendererKind {
    /// The node declares no renderer metadata.
    #[default]
    Undeclared,
    /// The localized human renderer for `definitions get`.
    DefinitionsGetHuman,
}

/// One node in Weaver's canonical command surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandNode {
    /// Resource path, excluding the action verb.
    pub(crate) resource_path: &'static [&'static str],
    /// Canonical command label or action verb.
    pub(crate) verb: &'static str,
    /// Fluent identifier describing the node.
    pub(crate) summary_id: &'static str,
    /// English fallback describing the node.
    pub(crate) summary: &'static str,
    /// Arguments accepted by the node.
    pub(crate) arguments: &'static [CommandArgument],
    /// Runtime parsing model for the node.
    pub(crate) semantics: CommandSemantics,
    /// Presentation renderer the node declares.
    pub(crate) renderer: RendererKind,
    /// Nested command nodes in display order.
    pub(crate) children: &'static [Self],
}

/// Arguments accepted by `definitions get`.
const DEFINITIONS_GET_ARGUMENTS: &[CommandArgument] = &[
    CommandArgument {
        long: "uri",
        value_name: Some("URI"),
        value_kind: ValueKind::String,
        default: None,
        required: true,
        help_id: "weaver-command-definitions-get-uri",
        help: "The document URI containing the reference position",
    },
    CommandArgument {
        long: "position",
        value_name: Some("LINE:COLUMN"),
        value_kind: ValueKind::String,
        default: None,
        required: true,
        help_id: "weaver-command-definitions-get-position",
        help: "The 1-indexed line:column position to resolve",
    },
    CommandArgument {
        long: "plain",
        value_name: Some("BOOL"),
        value_kind: ValueKind::OptionalBool,
        default: None,
        required: false,
        help_id: "weaver-command-definitions-get-plain",
        help: "Emit labelled plain text with no decoration, colour, or pager",
    },
    CommandArgument {
        long: "no-pager",
        value_name: Some("BOOL"),
        value_kind: ValueKind::OptionalBool,
        default: None,
        required: false,
        help_id: "weaver-command-definitions-get-no-pager",
        help: "Disable the pager for human output",
    },
    CommandArgument {
        long: "width",
        value_name: Some("COLUMNS"),
        value_kind: ValueKind::Integer,
        default: None,
        required: false,
        help_id: "weaver-command-definitions-get-width",
        help: "Fix the render width in terminal columns",
    },
    CommandArgument {
        long: "color",
        value_name: Some("WHEN"),
        value_kind: ValueKind::Enum {
            variants: &["auto", "always", "never"],
        },
        default: None,
        required: false,
        help_id: "weaver-command-definitions-get-color",
        help: "When colour is used for human output",
    },
];

/// Child nodes of the `definitions` command.
const DEFINITIONS_CHILDREN: &[CommandNode] = &[CommandNode {
    resource_path: &["definitions"],
    verb: "get",
    summary_id: "weaver-command-definitions-get",
    summary: "Returns the definition location for a source position",
    arguments: DEFINITIONS_GET_ARGUMENTS,
    semantics: CommandSemantics::Structured,
    renderer: RendererKind::DefinitionsGetHuman,
    children: &[],
}];

/// Child nodes of the `daemon` command.
const DAEMON_CHILDREN: &[CommandNode] = &[
    CommandNode {
        resource_path: &["daemon"],
        verb: "start",
        summary_id: "weaver-command-daemon-start",
        summary: "Starts the daemon and waits for readiness",
        arguments: &[],
        semantics: CommandSemantics::Structured,
        renderer: RendererKind::Undeclared,
        children: &[],
    },
    CommandNode {
        resource_path: &["daemon"],
        verb: "stop",
        summary_id: "weaver-command-daemon-stop",
        summary: "Stops the daemon gracefully",
        arguments: &[],
        semantics: CommandSemantics::Structured,
        renderer: RendererKind::Undeclared,
        children: &[],
    },
    CommandNode {
        resource_path: &["daemon"],
        verb: "status",
        summary_id: "weaver-command-daemon-status",
        summary: "Prints daemon health information",
        arguments: &[],
        semantics: CommandSemantics::Structured,
        renderer: RendererKind::Undeclared,
        children: &[],
    },
];

/// Operations accepted by the `observe` domain.
const OBSERVE_OPERATIONS: &[&str] = &[
    "get-definition",
    "find-references",
    "grep",
    "diagnostics",
    "call-hierarchy",
    "get-card",
    "graph-slice",
];

/// Operations accepted by the `act` domain.
const ACT_OPERATIONS: &[&str] = &[
    "rename-symbol",
    "apply-edits",
    "apply-patch",
    "apply-rewrite",
    "refactor",
];

/// Operations accepted by the `verify` domain.
const VERIFY_OPERATIONS: &[&str] = &["diagnostics", "syntax"];

/// Legacy domain and operation pairings accepted at the root.
const DOMAIN_OPERATIONS: &[DomainOperations] = &[
    DomainOperations {
        domain: "observe",
        summary_id: "weaver-command-domain-observe",
        summary: "Query code structure and relationships",
        operations: OBSERVE_OPERATIONS,
    },
    DomainOperations {
        domain: "act",
        summary_id: "weaver-command-domain-act",
        summary: "Perform code modifications",
        operations: ACT_OPERATIONS,
    },
    DomainOperations {
        domain: "verify",
        summary_id: "weaver-command-domain-verify",
        summary: "Validate code correctness",
        operations: VERIFY_OPERATIONS,
    },
];

/// Top-level command nodes in display order.
/// Root of Weaver's command surface.
const ROOT_CHILDREN: &[CommandNode] = &[
    CommandNode {
        resource_path: &["definitions"],
        verb: "definitions",
        summary_id: "weaver-command-definitions",
        summary: "Query symbol definitions",
        arguments: &[],
        semantics: CommandSemantics::Structured,
        renderer: RendererKind::Undeclared,
        children: DEFINITIONS_CHILDREN,
    },
    CommandNode {
        resource_path: &["daemon"],
        verb: "daemon",
        summary_id: "weaver-command-daemon",
        summary: "Runs daemon lifecycle commands",
        arguments: &[],
        semantics: CommandSemantics::Structured,
        renderer: RendererKind::Undeclared,
        children: DAEMON_CHILDREN,
    },
    CommandNode {
        resource_path: &[],
        verb: "domain-operation",
        summary_id: "weaver-command-domain-operation",
        summary: "Passes a legacy domain and operation to the daemon",
        arguments: &[],
        semantics: CommandSemantics::DaemonPassthrough {
            domains: DOMAIN_OPERATIONS,
        },
        renderer: RendererKind::Undeclared,
        children: &[],
    },
];

/// Root of Weaver's command surface.
const ROOT: CommandNode = CommandNode {
    resource_path: &[],
    verb: "weaver",
    summary_id: "weaver-command-root",
    summary: "Semantic code intelligence tool for observing, acting on, and verifying code",
    arguments: &[],
    semantics: CommandSemantics::Structured,
    renderer: RendererKind::Undeclared,
    children: ROOT_CHILDREN,
};

/// Returns the canonical root of Weaver's command surface.
pub(crate) const fn root() -> &'static CommandNode { &ROOT }

/// Returns the canonical legacy domain-operation catalogue.
#[must_use]
pub const fn domain_operations() -> &'static [DomainOperations] { DOMAIN_OPERATIONS }
