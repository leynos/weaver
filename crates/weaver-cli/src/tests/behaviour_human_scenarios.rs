//! Scenario bindings for the localized human renderer feature.
//!
//! Every scenario in `tests/features/weaver_cli_human_renderer.feature` is
//! bound by name, so the whole feature runs. `#[scenario(path = ...)]` without
//! `name` or `index` expands only the first scenario in the file, which
//! silently leaves the rest unexercised. The step definitions live in
//! `behaviour_human`.

use std::cell::RefCell;

use rstest_bdd_macros::scenario;

use super::support::{TestWorld, world};

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "Plain output is labelled text"
)]
fn plain_output_is_labelled_text(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "A translated catalogue changes prose but not values"
)]
fn translated_catalogue_changes_prose_not_values(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "No definitions were found"
)]
fn no_definitions_were_found(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "Source text cannot be read"
)]
fn source_text_cannot_be_read(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "The daemon reports a failure"
)]
fn daemon_reports_a_failure(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "The response ends without an exit message"
)]
fn response_ends_without_exit_message(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "A wide terminal shows a headed table and context"
)]
fn wide_terminal_shows_table_and_context(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "A narrow terminal shows labelled blocks"
)]
fn narrow_terminal_shows_labelled_blocks(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "An invalid width is rejected before connecting"
)]
fn invalid_width_is_rejected_before_connecting(source: String, world: RefCell<TestWorld>) {
    let _ = (source, world);
}

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "NO_COLOR is respected"
)]
fn no_color_is_respected(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "An explicit flag overrides NO_COLOR"
)]
fn explicit_flag_overrides_no_color(world: RefCell<TestWorld>) { let _ = world; }

#[scenario(
    path = "tests/features/weaver_cli_human_renderer.feature",
    name = "JSON output ignores presentation settings"
)]
fn json_output_ignores_presentation_settings(world: RefCell<TestWorld>) { let _ = world; }
