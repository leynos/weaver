//! Bounded location cursor for the mapping ends absent from `Spanned<T>`.

use serde_saphyr::granit_parser::{self, Event, Parser};

use super::{
    EVENT_LIMIT,
    bounds::{DEPTH_LIMIT, Step, advance},
};

/// The only legal root key is `rules`. After schema decoding, depth three
/// therefore identifies rule mappings. Aliases occupy an ordinal without
/// introducing a collection. Stop on scanner disagreement and let the caller
/// retain the semantic parser's own locations for all subsequent rules.
pub(super) fn mapping_ends(yaml: &str) -> impl Iterator<Item = u32> + '_ {
    let options = granit_parser::options! {
        block_nesting_limit: DEPTH_LIMIT,
        flow_nesting_limit: DEPTH_LIMIT,
        emit_comments: false,
    };
    Parser::new_from_str_with_options(yaml, options)
        .take(EVENT_LIMIT)
        .map_while(Result::ok)
        .scan(0_usize, |depth, (event, span)| {
            let (step, mark) = match event {
                Event::MappingStart(..) | Event::SequenceStart(..) => (Step::Open, span.start),
                Event::MappingEnd | Event::SequenceEnd => (Step::Close, span.start),
                Event::Alias(_) | Event::Scalar(..) => (Step::Leaf, span.end),
                _ => return Some(None),
            };
            let (next, complete) = advance(*depth, step)?;
            *depth = next;
            if !complete {
                return Some(None);
            }
            Some(Some(u32::try_from(mark.byte_offset()?).ok()?))
        })
        .flatten()
        .fuse()
}
