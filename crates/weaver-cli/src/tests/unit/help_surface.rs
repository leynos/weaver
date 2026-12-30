//! Command-surface parity checks between clap, the command tree, and docs.

use crate::{
    command_tree::{self, CommandArgument, CommandNode, CommandSemantics, ValueKind},
    help,
};

#[test]
fn projected_structured_surface_appears_in_the_shared_help_and_manpage_command() {
    assert_command_surface(
        &help::try_command().expect("built-in help command should construct"),
        command_tree::root(),
    );
}

#[test]
fn command_ir_structured_surface_coverage_appears_in_rendered_help_and_manpage()
-> anyhow::Result<()> {
    let rendered_help = help::try_command()
        .expect("built-in help command should construct")
        .render_long_help()
        .to_string();
    let rendered_manpage = normalise_manpage(&generated_manpage()?);

    let rendered_surfaces = RenderedSurfaces {
        help: RenderedDocument {
            name: "help",
            content: &rendered_help,
        },
        manpage: RenderedDocument {
            name: "manpage",
            content: &rendered_manpage,
        },
    };
    assert_rendered_surface(command_tree::root(), &rendered_surfaces);
    Ok(())
}

/// Renders the manual page from the same augmented command as the build script.
fn generated_manpage() -> anyhow::Result<String> {
    use anyhow::Context;

    let mut manpage = Vec::new();
    let command = help::try_command().context("construct the augmented help command")?;
    clap_mangen::Man::new(command)
        .render(&mut manpage)
        .context("render manual page from the augmented help command")?;
    String::from_utf8(manpage).context("decode rendered manual page as UTF-8")
}

/// Removes troff escapes that would otherwise hide command and flag tokens.
fn normalise_manpage(manpage: &str) -> String {
    manpage
        .replace("\\fB", "")
        .replace("\\fI", "")
        .replace("\\fR", "")
        .replace("\\-", "-")
}

/// Recursively checks each structured command path and long flag in both surfaces.
fn assert_rendered_surface(node: &CommandNode, rendered_surfaces: &RenderedSurfaces<'_>) {
    assert_node_surface(node, rendered_surfaces);
    for child in node.children {
        assert_rendered_surface(child, rendered_surfaces);
    }
}

/// Asserts a structured node's own command path and long flags are rendered.
fn assert_node_surface(node: &CommandNode, rendered_surfaces: &RenderedSurfaces<'_>) {
    if let CommandSemantics::Structured = node.semantics {
        rendered_surfaces.assert_token(&SurfaceToken {
            value: &command_path(node),
            kind: "command path",
        });
        assert_long_flags(node, rendered_surfaces);
    }
}

/// Asserts every long flag the node declares appears in both surfaces.
fn assert_long_flags(node: &CommandNode, rendered_surfaces: &RenderedSurfaces<'_>) {
    for argument in node.arguments {
        let flag = format!("--{}", argument.long);
        rendered_surfaces.assert_token(&SurfaceToken {
            value: &flag,
            kind: "long flag",
        });
    }
}

/// Returns the displayed command path for one structured command-tree node.
fn command_path(node: &CommandNode) -> String {
    let mut segments = node.resource_path.to_vec();
    if segments.last().copied() != Some(node.verb) {
        segments.push(node.verb);
    }
    segments.join(" ")
}
/// Identifies characters that would turn a token match into a substring match.
fn is_token_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}
fn assert_command_surface(command: &clap::Command, node: &CommandNode) {
    assert_eq!(command.get_name(), node.verb);
    for child in node.children {
        if let CommandSemantics::Structured = child.semantics {
            let Some(subcommand) = command
                .get_subcommands()
                .find(|candidate| candidate.get_name() == child.verb)
            else {
                panic!(
                    "command {:?} is missing projected child {:?}",
                    node.verb, child.verb
                );
            };
            assert_argument_parity(subcommand, child);
            assert_command_surface(subcommand, child);
        }
    }
}

/// Clap argument actions that describe the automatic help and version flags.
const fn is_builtin_help_action(action: &clap::ArgAction) -> bool {
    matches!(
        action,
        clap::ArgAction::Help
            | clap::ArgAction::HelpShort
            | clap::ArgAction::HelpLong
            | clap::ArgAction::Version
    )
}

/// Asserts clap and the command tree agree about every argument, both ways.
///
/// Global arguments belong to the root configuration surface, not to a
/// subcommand, and help/version are added by clap itself, so both are
/// excluded. Arity, requiredness, value placeholder, and the presence of an
/// optional value must match exactly.
fn assert_argument_parity(command: &clap::Command, node: &CommandNode) {
    let clap_arguments = projected_clap_arguments(command);

    for argument in node.arguments {
        let Some((_, clap_argument)) = clap_arguments
            .iter()
            .find(|(long, _)| *long == argument.long)
        else {
            panic!(
                "command {:?} is missing projected --{}",
                node.verb, argument.long
            );
        };
        assert_argument_matches(node, argument, clap_argument);
    }

    for (long, _) in &clap_arguments {
        assert!(
            node.arguments.iter().any(|argument| argument.long == *long),
            "command {:?} exposes clap argument --{long} that the tree omits",
            node.verb,
        );
    }
}

/// Collects clap's named non-global, non-builtin arguments for parity checks.
fn projected_clap_arguments(command: &clap::Command) -> Vec<(&str, &clap::Arg)> {
    command
        .get_arguments()
        .filter(|argument| !argument.is_global_set())
        .filter(|argument| !is_builtin_help_action(argument.get_action()))
        .filter_map(|argument| argument.get_long().map(|long| (long, argument)))
        .collect()
}

/// Asserts one projected argument agrees with its clap declaration.
fn assert_argument_matches(
    node: &CommandNode,
    argument: &CommandArgument,
    clap_argument: &clap::Arg,
) {
    assert_eq!(
        clap_argument.is_required_set(),
        argument.required,
        "command {:?} --{} requiredness",
        node.verb,
        argument.long,
    );
    let expected_value_name = argument.value_name;
    let actual_value_name = clap_argument
        .get_value_names()
        .and_then(|names| names.first().map(clap::builder::Str::as_str));
    assert_eq!(
        actual_value_name, expected_value_name,
        "command {:?} --{} value placeholder",
        node.verb, argument.long,
    );
    // Clap leaves `num_args` unset for an argument that takes one value,
    // inserting the default range only when the command is built; the parity
    // check therefore reads an absent range as `(1, 1)`.
    let actual_range = clap_argument
        .get_num_args()
        .map_or((1, 1), |range| (range.min_values(), range.max_values()));
    let expected_range = expected_arity(argument.value_kind);
    assert_eq!(
        actual_range, expected_range,
        "command {:?} --{} arity",
        node.verb, argument.long,
    );
    assert_enum_values(node, argument, clap_argument);
}

/// Returns the expected `(min, max)` arity for one argument kind.
const fn expected_arity(value_kind: ValueKind) -> (usize, usize) {
    match value_kind {
        ValueKind::OptionalBool => (0, 1),
        ValueKind::String | ValueKind::Integer | ValueKind::Enum { .. } => (1, 1),
    }
}

/// Asserts a closed enum argument declares the same accepted values in clap.
fn assert_enum_values(node: &CommandNode, argument: &CommandArgument, clap_argument: &clap::Arg) {
    let ValueKind::Enum { variants } = argument.value_kind else {
        return;
    };
    let possible_values = clap_argument.get_possible_values();
    let actual_variants: Vec<&str> = possible_values
        .iter()
        .map(clap::builder::PossibleValue::get_name)
        .collect();
    assert_eq!(
        actual_variants,
        variants.to_vec(),
        "command {:?} --{} accepted values",
        node.verb,
        argument.long,
    );
}

#[test]
fn whole_token_matching_rejects_partial_command_paths_and_flags() {
    let command_path = RenderedDocument {
        name: "test",
        content: "definitions getter",
    };
    assert!(!command_path.contains_whole_token(&SurfaceToken {
        value: "definitions get",
        kind: "command path",
    }));

    let flag = RenderedDocument {
        name: "test",
        content: "--uri-value",
    };
    assert!(!flag.contains_whole_token(&SurfaceToken {
        value: "--uri",
        kind: "long flag",
    }));
}

/// The rendered documentation surfaces that must expose command metadata.
struct RenderedSurfaces<'surface> {
    help: RenderedDocument<'surface>,
    manpage: RenderedDocument<'surface>,
}

/// A rendered documentation surface with its human-readable identity.
struct RenderedDocument<'document> {
    name: &'static str,
    content: &'document str,
}

/// A command metadata token and its role in rendered documentation.
struct SurfaceToken<'token> {
    value: &'token str,
    kind: &'static str,
}

impl RenderedDocument<'_> {
    /// Asserts that one metadata token is present as a whole token.
    fn assert_contains(&self, token: &SurfaceToken<'_>) {
        assert!(
            self.contains_whole_token(token),
            "{} is missing {} {:?}",
            self.name,
            token.kind,
            token.value,
        );
    }

    /// Reports whether a token is delimited from adjacent command-token characters.
    fn contains_whole_token(&self, token: &SurfaceToken<'_>) -> bool {
        self.content.match_indices(token.value).any(|(index, _)| {
            // `get` rather than slicing: the indices come from `match_indices`
            // and so are char boundaries, but making that explicit keeps the
            // check free of an unprovable panic.
            let before = self
                .content
                .get(..index)
                .and_then(|prefix| prefix.chars().next_back());
            let after = self
                .content
                .get(index + token.value.len()..)
                .and_then(|suffix| suffix.chars().next());
            before.is_none_or(|character| !is_token_character(character))
                && after.is_none_or(|character| !is_token_character(character))
        })
    }
}
impl RenderedSurfaces<'_> {
    /// Asserts that a token appears whole in each rendered documentation surface.
    fn assert_token(&self, token: &SurfaceToken<'_>) {
        self.help.assert_contains(token);
        self.manpage.assert_contains(token);
    }
}
