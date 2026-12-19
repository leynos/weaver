//! Projects Weaver's command surface into `OrthoConfig` documentation metadata.

use ortho_config::docs::{
    CliMetadata,
    DefaultValue,
    DocMetadata,
    FieldMetadata,
    HeadingIds,
    ORTHO_DOCS_IR_VERSION,
    SectionsMetadata,
    ValueType,
};

use crate::command_tree::{CommandArgument, CommandNode, CommandSemantics, ValueKind};

mod renderer;

/// Maximum supported command-tree depth.
pub(crate) const MAX_COMMAND_DEPTH: usize = 8;

/// How a projected node spells its command name.
///
/// The documentation IR serves two readers with one shape. Human help and the
/// manual page need the resource-and-verb label (`definitions get`) as a single
/// display name. Agent context needs the token a caller actually types after
/// the parent command (`get`), because the upstream bridge appends each child's
/// `app_name` to the inherited path. Selecting the spelling here keeps both
/// readers on one traversal, so depth, field and passthrough policy cannot
/// drift between them.
///
/// There is one constructor. The library calls it with `false` from [`project`]
/// to keep display labels, and the build-time compact consumer calls it with
/// `true`. Because both the constructor and the flag are read in every
/// compilation, no spelling is unreachable and no dead-code suppression is
/// needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CommandNameStyle {
    /// Whether each node contributes its local invocation token only.
    is_invocation: bool,
}

impl CommandNameStyle {
    /// Builds a style that either projects display labels or invocation tokens.
    pub(crate) const fn new(is_invocation: bool) -> Self { Self { is_invocation } }
}

/// Failure to project a command-surface tree.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ProjectionError {
    /// The tree exceeds the bounded recursive representation Weaver supports.
    #[error("command tree exceeds the maximum depth of {max_depth}")]
    DepthExceeded {
        /// Largest supported depth, counting the root as depth zero.
        max_depth: usize,
    },
}

/// Projects Weaver's command tree into the `OrthoConfig` documentation IR.
pub(crate) fn project(root: &CommandNode) -> Result<DocMetadata, ProjectionError> {
    project_with_style(root, CommandNameStyle::new(false))
}

/// Projects Weaver's command tree using the requested command-name spelling.
///
/// See [`CommandNameStyle`] for why the spelling is a projection parameter
/// rather than a second traversal.
pub(crate) fn project_with_style(
    root: &CommandNode,
    style: CommandNameStyle,
) -> Result<DocMetadata, ProjectionError> {
    project_node(root, 0, style)
}

/// Projects one tree node after confirming its depth is within Weaver's bound.
fn project_node(
    node: &CommandNode,
    depth: usize,
    style: CommandNameStyle,
) -> Result<DocMetadata, ProjectionError> {
    if depth > MAX_COMMAND_DEPTH {
        return Err(ProjectionError::DepthExceeded {
            max_depth: MAX_COMMAND_DEPTH,
        });
    }

    Ok(DocMetadata {
        ir_version: ORTHO_DOCS_IR_VERSION.to_owned(),
        app_name: command_name(node, style),
        bin_name: (depth == 0).then(|| node.verb.to_owned()),
        about_id: node.summary_id.to_owned(),
        synopsis_id: None,
        sections: sections_metadata(),
        fields: node.arguments.iter().map(field_metadata).collect(),
        subcommands: project_children(node, depth, style)?,
        behaviour: None,
        renderer: renderer::metadata(node.renderer),
        output: None,
        profiles: None,
        windows: None,
    })
}

/// Joins a node's resource path and verb into its metadata command name.
fn command_name(node: &CommandNode, style: CommandNameStyle) -> String {
    if style.is_invocation {
        node.verb.to_owned()
    } else {
        display_name(node)
    }
}

/// Builds the resource-and-verb label human help and manual pages show.
fn display_name(node: &CommandNode) -> String {
    let mut segments = node.resource_path.to_vec();
    if segments.last().copied() != Some(node.verb) {
        segments.push(node.verb);
    }
    segments.join(" ")
}

/// Recursively projects children that represent structured clap subcommands.
fn project_children(
    node: &CommandNode,
    depth: usize,
    style: CommandNameStyle,
) -> Result<Vec<DocMetadata>, ProjectionError> {
    match node.semantics {
        CommandSemantics::Structured => node
            .children
            .iter()
            .filter(|child| matches!(child.semantics, CommandSemantics::Structured))
            .map(|child| project_node(child, depth + 1, style))
            .collect(),
        CommandSemantics::DaemonPassthrough { .. } => Ok(Vec::new()),
    }
}

/// The clap-facing value shape derived from an argument's declared kind.
struct FieldValue {
    /// The projected semantic value type, absent when the argument takes none.
    value: Option<ValueType>,
    /// The placeholder shown for the argument's value.
    value_name: Option<String>,
    /// Whether the argument consumes a value token at all.
    takes_value: bool,
    /// Whether the value token may be omitted.
    value_optional: bool,
    /// Values accepted by a closed choice argument.
    possible_values: Vec<String>,
}

/// Derives the value shape for one command-tree argument.
fn field_value(argument: &CommandArgument) -> FieldValue {
    match argument.value_kind {
        ValueKind::String => FieldValue {
            value: argument.value_name.map(|_| ValueType::String),
            value_name: argument.value_name.map(str::to_owned),
            takes_value: argument.value_name.is_some(),
            value_optional: false,
            possible_values: Vec::new(),
        },
        ValueKind::OptionalBool => FieldValue {
            value: Some(ValueType::Bool),
            value_name: Some(String::from("BOOL")),
            takes_value: true,
            value_optional: true,
            possible_values: vec![String::from("true"), String::from("false")],
        },
        ValueKind::Integer => FieldValue {
            value: Some(ValueType::Integer {
                bits: 16,
                signed: false,
            }),
            value_name: argument.value_name.map(str::to_owned),
            takes_value: argument.value_name.is_some(),
            value_optional: false,
            possible_values: Vec::new(),
        },
        ValueKind::Enum { variants } => FieldValue {
            value: Some(ValueType::Enum {
                variants: variants
                    .iter()
                    .map(|variant| (*variant).to_owned())
                    .collect(),
            }),
            value_name: argument.value_name.map(str::to_owned),
            takes_value: argument.value_name.is_some(),
            value_optional: false,
            possible_values: variants
                .iter()
                .map(|variant| (*variant).to_owned())
                .collect(),
        },
    }
}
/// Projects one command-tree argument into `OrthoConfig` field metadata.
pub(crate) fn field_metadata(argument: &CommandArgument) -> FieldMetadata {
    let shape = field_value(argument);
    FieldMetadata {
        name: argument.long.to_owned(),
        help_id: argument.help_id.to_owned(),
        long_help_id: None,
        value: shape.value,
        default: argument.default.map(|display| DefaultValue {
            display: display.to_owned(),
        }),
        required: argument.required,
        deprecated: None,
        cli: Some(CliMetadata {
            long: Some(argument.long.to_owned()),
            short: None,
            value_name: shape.value_name,
            multiple: false,
            takes_value: shape.takes_value,
            value_optional: shape.value_optional,
            possible_values: shape.possible_values,
            hide_in_help: false,
        }),
        env: None,
        file: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
        profile_field: None,
    }
}

/// Creates the shared localized section headings for projected command nodes.
fn sections_metadata() -> SectionsMetadata {
    SectionsMetadata {
        headings_ids: HeadingIds {
            name: "weaver-doc-heading-name".to_owned(),
            synopsis: "weaver-doc-heading-synopsis".to_owned(),
            description: "weaver-doc-heading-description".to_owned(),
            options: "weaver-doc-heading-options".to_owned(),
            environment: "weaver-doc-heading-environment".to_owned(),
            files: "weaver-doc-heading-files".to_owned(),
            precedence: "weaver-doc-heading-precedence".to_owned(),
            exit_status: "weaver-doc-heading-exit-status".to_owned(),
            examples: "weaver-doc-heading-examples".to_owned(),
            see_also: "weaver-doc-heading-see-also".to_owned(),
            commands: Some("weaver-doc-heading-commands".to_owned()),
        },
        discovery: None,
        precedence: None,
        examples: Vec::new(),
        links: Vec::new(),
        notes: Vec::new(),
    }
}
