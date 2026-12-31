//! Exercise the actual coordinate conversion with symbolic u32 coordinates.

#[path = "../../crates/weaver-syntax/src/scalar_position.rs"]
mod scalar_position;

/// The first line has two UTF-8 bytes followed by a line terminator.
#[kani::proof]
#[kani::unwind(6)]
fn admitted_offsets_are_boundaries() {
    let source = "é\nx";
    let line: u32 = kani::any();
    let column: u32 = kani::any();
    let result = scalar_position::scalar_position_offset(source, line, column);
    let expected = match (line, column) {
        (1, 1) => Some(0),
        (1, 2) => Some(2),
        (2, 1) => Some(3),
        (2, 2) => Some(4),
        _ => None,
    };
    assert!(result.ok() == expected);
    if let Ok(offset) = result {
        assert!(offset <= source.len() && source.is_char_boundary(offset));
    }
}
