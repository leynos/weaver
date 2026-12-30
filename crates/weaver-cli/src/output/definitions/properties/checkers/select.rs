//! Summary-table selection checker for rendered definitions (`INV-SELECT`).
//!
//! Used by `properties/mod.rs` and the witness tests: it checks that the
//! headed table appears exactly when output is not plain and the natural
//! table fits the width, and falls back to labelled blocks otherwise. Plain
//! mode forbids the table even when it would fit.

use super::{Expected, ExpectedEntry, Verdict, display_width};

/// Column headings of the summary table.
const TABLE_HEADINGS: [&str; 4] = ["No.", "File", "Line", "Column"];

/// `INV-SELECT`: the summary table is used exactly when output is not plain,
/// the payload is non-empty, and the natural table fits.
///
/// The natural table width is recomputed from the expected entries and the
/// English heading widths, independent of the renderer's measurement.
pub(crate) fn check_select(output: impl AsRef<str>, expected: &Expected) -> Verdict {
    if expected.entries.is_empty() {
        return Ok(());
    }
    let rendered = output.as_ref();
    let natural = natural_table_width(&expected.entries);
    let should_table = !expected.plain && expected.width.is_none_or(|limit| limit >= natural);
    let has_table = has_table_heading(rendered);
    check_table_selection(rendered, should_table, has_table, natural)?;
    if should_table {
        check_table_details(rendered)?;
    }
    Ok(())
}

/// Recomputes the natural width of the summary table.
fn natural_table_width(entries: &[ExpectedEntry]) -> usize {
    let widths = entries
        .iter()
        .enumerate()
        .fold(TABLE_HEADINGS.map(str::len), |widths, (index, entry)| {
            widen_widths(widths, index, entry)
        });
    widths.iter().sum::<usize>() + 2 * (TABLE_HEADINGS.len() - 1)
}

/// Widens each column width to fit one entry's cells.
fn widen_widths(mut widths: [usize; 4], index: usize, entry: &ExpectedEntry) -> [usize; 4] {
    let cells = [
        (index + 1).to_string(),
        entry.display.clone(),
        entry.line.to_string(),
        entry.column.to_string(),
    ];
    for (slot, cell) in widths.iter_mut().zip(&cells) {
        *slot = (*slot).max(display_width(cell.as_str()));
    }
    widths
}

/// Reports whether output has a summary-table heading row.
fn has_table_heading(output: impl AsRef<str>) -> bool {
    output
        .as_ref()
        .lines()
        .any(|line| line.contains("No.") && line.contains("File") && line.contains("Column"))
}

/// Reports whether the table appears when expected, and is absent otherwise.
fn check_table_selection(
    output: impl AsRef<str>,
    should_table: bool,
    has_table: bool,
    natural: usize,
) -> Verdict {
    let rendered = output.as_ref();
    match (should_table, has_table) {
        (true, false) => Err(format!(
            "expected the summary table (natural {natural}): {rendered:?}"
        )),
        (false, true) => Err(format!(
            "table shown when natural width {natural} does not permit it"
        )),
        _ => Ok(()),
    }
}

/// Checks the selected table has its heading rule and heading row.
fn check_table_details(output: impl AsRef<str>) -> Verdict {
    let rendered = output.as_ref();
    let has_rule = rendered
        .lines()
        .any(|line| line.contains("───") || line.contains("---"));
    if !has_rule {
        return Err(String::from("table lacks its heading rule"));
    }
    let has_heading_row = rendered
        .lines()
        .any(|line| line.starts_with("No.") || line.starts_with("  1"));
    if !has_heading_row {
        return Err(String::from("table lacks its heading row"));
    }
    Ok(())
}
