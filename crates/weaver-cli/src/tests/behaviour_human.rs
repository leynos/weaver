//! BDD step definitions for the localized human renderer feature.
//!
//! The feature is `tests/features/weaver_cli_human_renderer.feature`. These
//! steps arrange the fake daemon payload and the host facts a scenario needs,
//! and then drive the CLI in-process through [`TestWorld::run`].

use std::cell::RefCell;

use anyhow::{Context, Result, bail, ensure};
use rstest_bdd_macros::{given, scenario, then, when};
use serde_json::json;
use unicode_width::UnicodeWidthStr;

use super::support::*;

/// Source fixture with line 2 as a definition target and line 3 as its
/// neighbour.
const HUMAN_SOURCE: &str = "fn main() {\n    let value = 1;\n    value\n}\n";

/// The stderr payload the failing daemon emits.
const DAEMON_FAILURE: &str = "daemon failure";

/// Builds the daemon payload from `(uri, line, column)` triples.
fn definitions_payload(definitions: &[(&str, u32, u32)]) -> Result<String> {
    let values: Vec<serde_json::Value> = definitions
        .iter()
        .map(|(uri, line, column)| json!({"uri": uri, "line": line, "column": column}))
        .collect();
    Ok(serde_json::to_string(&values)?)
}

/// Stores a two-definition payload in the world without starting a daemon.
fn prepare_two_definitions(world: &RefCell<TestWorld>) -> Result<()> {
    world
        .borrow_mut()
        .create_source_file("human_fixture.rs", HUMAN_SOURCE)?;
    let uri = world.borrow().source_uri()?.to_owned();
    let payload = definitions_payload(&[(&uri, 2, 5), (&uri, 3, 1)])?;
    let lines = daemon_lines_for_stdout(&payload)?;
    world.borrow_mut().pending_daemon_lines = Some(lines);
    Ok(())
}

#[given("a fake daemon prepared with two definitions")]
fn given_prepared_two_definitions(world: &RefCell<TestWorld>) -> Result<()> {
    prepare_two_definitions(world)
}

#[given("standard output is a terminal")]
fn given_terminal(world: &RefCell<TestWorld>) { world.borrow_mut().stdout_is_terminal = true; }

#[given("standard output is a terminal {columns} columns wide")]
fn given_terminal_columns(world: &RefCell<TestWorld>, columns: String) -> Result<()> {
    let width = columns.trim_matches('"').parse::<u16>()?;
    let mut state = world.borrow_mut();
    state.stdout_is_terminal = true;
    state.terminal_columns = Some(width);
    Ok(())
}

#[given("the pseudo-locale localizer is injected")]
fn given_pseudo_locale(world: &RefCell<TestWorld>) { world.borrow_mut().pseudo_locale = true; }

#[given("the fake daemon emits no definitions")]
fn given_no_definitions(world: &RefCell<TestWorld>) -> Result<()> {
    let lines = daemon_lines_for_stdout("[]")?;
    world.borrow_mut().pending_daemon_lines = Some(lines);
    Ok(())
}

#[given("the first definition names a missing file")]
fn given_missing_first_definition(world: &RefCell<TestWorld>) -> Result<()> {
    let uri = world.borrow().source_uri()?.to_owned();
    let payload =
        definitions_payload(&[("file:///nonexistent/human_missing.rs", 1, 1), (&uri, 2, 5)])?;
    let lines = daemon_lines_for_stdout(&payload)?;
    world.borrow_mut().pending_daemon_lines = Some(lines);
    Ok(())
}

#[given("the fake daemon emits an error with status {status}")]
fn given_daemon_error(world: &RefCell<TestWorld>, status: String) -> Result<()> {
    let code = status.trim_matches('"').parse::<i32>()?;
    let payload = format!("{DAEMON_FAILURE}\n");
    let lines = daemon_lines_for_stderr(&payload, code)?;
    world.borrow_mut().pending_daemon_lines = Some(lines);
    Ok(())
}

#[given("the fake daemon emits a definition and closes")]
fn given_definition_then_close(world: &RefCell<TestWorld>) -> Result<()> {
    let uri = world.borrow().source_uri()?.to_owned();
    let payload = definitions_payload(&[(&uri, 2, 5)])?;
    let mut lines = daemon_lines_for_stdout(&payload)?;
    // Drop the exit record so the daemon closes without sending one.
    lines.pop();
    world.borrow_mut().pending_daemon_lines = Some(lines);
    Ok(())
}

#[given("the fake daemon is expected to stay idle")]
fn given_idle_daemon(world: &RefCell<TestWorld>) {
    let mut state = world.borrow_mut();
    state.pending_daemon_lines = None;
    state.idle_daemon = true;
}

#[given("NO_COLOR is set")]
fn given_no_color(world: &RefCell<TestWorld>) {
    world
        .borrow_mut()
        .environment
        .insert(String::from("NO_COLOR"), String::from("1"));
}

#[when("the operator supplies width {width} through {source}")]
fn when_width_through_source(
    world: &RefCell<TestWorld>,
    width: String,
    source: String,
) -> Result<()> {
    let width_value = width.trim_matches('"');
    let source_value = source.trim_matches('"');
    let uri = world.borrow().source_uri()?.to_owned();
    let base = format!("--output human definitions get --uri {uri} --position 10:5");
    let config_dir = tempfile::tempdir()?;
    let command = match source_value {
        "--width" => format!("{base} --width {width_value}"),
        "WEAVER_WIDTH" => {
            world
                .borrow_mut()
                .environment
                .insert(String::from("WEAVER_WIDTH"), width_value.to_owned());
            base
        }
        "the file's path" => {
            let path = config_dir.path().join("weaver.toml");
            write_test_file(&path, format!("width = {width_value}\n").as_bytes())?;
            {
                let mut state = world.borrow_mut();
                state.last_config_file = Some(path.display().to_string());
                state.config_temp_dir = Some(config_dir);
            }
            format!("--config-path {} {base}", path.display())
        }
        other => bail!("unsupported width source {other:?}"),
    };
    world.borrow_mut().run(&command)
}

#[then("stdout is ASCII and contains no escape character")]
fn then_ascii_without_escape(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    ensure!(stdout.is_ascii(), "stdout must be ASCII: {stdout:?}");
    ensure!(
        !stdout.contains('\u{1b}'),
        "stdout must not contain an escape character: {stdout:?}"
    );
    Ok(())
}

#[then("stdout contains the pseudo-localized line label")]
fn then_pseudo_line_label(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    ensure!(
        stdout.contains("translated:weaver-render-line-label"),
        "the pseudo-locale must supply the line label: {stdout:?}"
    );
    Ok(())
}

#[then("stdout contains the unmodified definition path")]
fn then_unmodified_path(world: &RefCell<TestWorld>) -> Result<()> {
    let state = world.borrow();
    let path = state
        .source_path
        .as_ref()
        .context("source fixture path missing")?
        .display()
        .to_string();
    let stdout = state.stdout_text()?;
    ensure!(
        stdout.contains(&path),
        "the definition path must be unmodified: expected {path:?} in {stdout:?}"
    );
    Ok(())
}

#[then("stdout contains a localized note for that definition")]
fn then_localized_note(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    ensure!(
        stdout.contains("note: the source file could not be read"),
        "a localized note must explain the missing source: {stdout:?}"
    );
    Ok(())
}

#[then("stderr contains the daemon message on its own line")]
fn then_daemon_message_line(world: &RefCell<TestWorld>) -> Result<()> {
    let stderr = world.borrow().stderr_text()?;
    ensure!(
        stderr.lines().any(|line| line == DAEMON_FAILURE),
        "stderr must carry the daemon message on its own line: {stderr:?}"
    );
    Ok(())
}

#[then("stdout contains a heading naming file, line, and column")]
fn then_table_heading(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    ensure!(
        stdout.lines().any(|line| {
            line.contains("File") && line.contains("Line") && line.contains("Column")
        }),
        "the summary table must have a heading naming file, line, and column: {stdout:?}"
    );
    Ok(())
}

/// Removes SGR sequences (`ESC [ ... m`) from `text`.
fn strip_sgr(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\u{1b}' {
            output.push(character);
            continue;
        }
        if characters.peek() != Some(&'[') {
            output.push(character);
            continue;
        }
        characters.next();
        skip_until_terminator(&mut characters);
    }
    output
}

/// Consumes SGR parameters up to and including their `m` terminator.
fn skip_until_terminator<I: Iterator<Item = char>>(characters: &mut std::iter::Peekable<I>) {
    for next in characters.by_ref() {
        if next == 'm' {
            break;
        }
    }
}

#[then("stdout contains no escape character")]
fn then_no_escape(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    ensure!(
        !stdout.contains('\u{1b}'),
        "stdout must not contain an escape character: {stdout:?}"
    );
    Ok(())
}

#[then("stdout contains a colour sequence")]
fn then_colour_sequence(world: &RefCell<TestWorld>) -> Result<()> {
    let stdout = world.borrow().stdout_text()?;
    let sequences = ["\u{1b}[1m", "\u{1b}[1;36m", "\u{1b}[1;32m", "\u{1b}[33m"];
    ensure!(
        sequences.iter().any(|sequence| stdout.contains(sequence)),
        "stdout must carry a colour sequence: {stdout:?}"
    );
    Ok(())
}

#[then("stdout is the daemon payload unchanged")]
fn then_payload_unchanged(world: &RefCell<TestWorld>) -> Result<()> {
    let state = world.borrow();
    let uri = state.source_uri()?;
    let expected = definitions_payload(&[(uri, 2, 5), (uri, 3, 1)])?;
    let stdout = state.stdout_text()?;
    ensure!(
        stdout == expected,
        "machine output must equal the daemon payload: expected {expected:?}, got {stdout:?}"
    );
    Ok(())
}

#[then("no stdout line is wider than {columns} columns")]
fn then_width_bound(world: &RefCell<TestWorld>, columns: String) -> Result<()> {
    let limit = columns.trim_matches('"').parse::<usize>()?;
    let stdout = world.borrow().stdout_text()?;
    for line in strip_sgr(&stdout).lines() {
        let width = UnicodeWidthStr::width(line);
        ensure!(
            width <= limit,
            "line width {width} exceeds {limit} columns: {line:?}"
        );
    }
    Ok(())
}

#[then("stderr names {source} and the accepted range")]
fn then_stderr_names_source(world: &RefCell<TestWorld>, source: String) -> Result<()> {
    let source_value = source.trim_matches('"');
    let expected = match source_value {
        "--width" => String::from("--width"),
        "WEAVER_WIDTH" => String::from("WEAVER_WIDTH"),
        "the file's path" => world
            .borrow()
            .last_config_file
            .clone()
            .context("configuration file path was not recorded")?,
        other => bail!("unsupported width source {other:?}"),
    };
    let stderr = world.borrow().stderr_text()?;
    ensure!(
        stderr.contains(&expected),
        "stderr must name {expected:?}: {stderr:?}"
    );
    ensure!(
        stderr.contains("20") && stderr.contains("65535"),
        "stderr must state the accepted range: {stderr:?}"
    );
    // The width source must be named in the error message itself.
    ensure!(
        stderr.contains("width"),
        "stderr must name the width setting: {stderr:?}"
    );
    Ok(())
}

#[then("the fake daemon stayed idle")]
fn then_daemon_idle(world: &RefCell<TestWorld>) -> Result<()> {
    world.borrow().assert_no_daemon_requests()
}

#[scenario(path = "tests/features/weaver_cli_human_renderer.feature")]
fn weaver_cli_human_renderer(world: RefCell<TestWorld>) { let _ = world; }
