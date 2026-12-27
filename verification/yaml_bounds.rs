//! Kani entry point for the production YAML admission and range decisions.

#[path = "../crates/sempai-yaml/src/parser/bounds.rs"]
mod bounds;

/// No assumption is made about offsets supplied by the parser.
#[kani::proof]
fn checked_yaml_range() {
    let start: u32 = kani::any();
    let len: u32 = kani::any();
    let size: u32 = kani::any();
    let end = bounds::checked_end(start, len, size);
    let valid = u64::from(start) + u64::from(len) <= u64::from(size);
    assert_eq!(end.is_some(), valid);
    if let Some(value) = end {
        assert!(start <= value && value <= size);
    }
}

/// Byte admission is inclusive and cannot narrow an oversized source.
#[kani::proof]
fn admission() {
    let bytes: usize = kani::any();
    let size = bounds::admitted_size(bytes);
    assert_eq!(size.is_some(), bytes <= 4_194_304);
    if let Some(value) = size {
        assert_eq!(value as usize, bytes);
    }
}

/// Over arbitrary nesting, only a leaf in the sequence or a collection
/// returning to the sequence can consume a rule ordinal.
#[kani::proof]
fn ordinal_step() {
    use bounds::Step;
    let depth: usize = kani::any();
    kani::assume(depth <= bounds::DEPTH_LIMIT);
    let step = match kani::any::<u8>() {
        0 => Step::Open,
        1 => Step::Close,
        _ => Step::Leaf,
    };
    let outcome = bounds::advance(depth, step);
    let invalid = matches!(step, Step::Open) && depth == bounds::DEPTH_LIMIT
        || matches!(step, Step::Close) && depth == 0;
    assert_eq!(outcome.is_none(), invalid);
    if let Some((next, complete)) = outcome {
        assert!(next <= bounds::DEPTH_LIMIT);
        assert_eq!(
            complete,
            matches!((depth, step), (2, Step::Leaf) | (3, Step::Close))
        );
    }
}
