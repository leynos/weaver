//! Independent tests for the command-name spelling selection.
//!
//! The projection serves two readers with one traversal. These tests pin the
//! invocation spelling on its own terms, so a regression in the display label
//! and a regression in the machine path fail separately.

use super::super::{CommandNameStyle, project_with_style};
use crate::command_tree;

#[test]
fn invocation_style_uses_the_local_verb_as_the_command_name() {
    let metadata = project_with_style(command_tree::root(), CommandNameStyle::new(true))
        .expect("the built-in command tree should be bounded");
    let definitions = metadata
        .subcommands
        .first()
        .expect("projection must expose the definitions command");

    assert_eq!(definitions.app_name, "definitions");
    assert_eq!(
        definitions
            .subcommands
            .first()
            .expect("definitions get must be projected")
            .app_name,
        "get",
        "invocation style must emit the local token, not the display label",
    );
}
