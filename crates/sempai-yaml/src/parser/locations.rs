//! Enrich semantic YAML locations with bounded rule-mapping ends.
//!
//! The parser consumes one result per rule after schema decoding. Explicit
//! failures end enrichment so the caller can retain semantic source spans.

use serde_saphyr::granit_parser::{self, Event, Parser};

use super::{
    EVENT_LIMIT,
    bounds::{DEPTH_LIMIT, Step, advance},
};

/// The only legal root key is `rules`. After schema decoding, depth three
/// therefore identifies rule mappings. Aliases occupy an ordinal without
/// introducing a collection. Stop on scanner disagreement and let the caller
/// retain the semantic parser's own locations for all subsequent rules.
pub(super) fn mapping_ends(yaml: &str) -> impl Iterator<Item = Result<u32, &'static str>> + '_ {
    let options = granit_parser::options! {
        block_nesting_limit: DEPTH_LIMIT,
        flow_nesting_limit: DEPTH_LIMIT,
        emit_comments: false,
    };
    Parser::new_from_str_with_options(yaml, options)
        .scan((0_usize, 0_usize, false), |(depth, count, failed), item| {
            if *failed {
                return None;
            }
            *count += 1;
            let result = if *count > EVENT_LIMIT {
                Err("location event budget exhausted")
            } else {
                item.map_err(|_| "location scanner disagreed")
            };
            let (event, span) = match result {
                Ok(item) => item,
                Err(error) => {
                    *failed = true;
                    return Some(Err(error));
                }
            };
            let (step, mark) = match event {
                Event::MappingStart(..) | Event::SequenceStart(..) => (Step::Open, span.start),
                Event::MappingEnd | Event::SequenceEnd => (Step::Close, span.start),
                Event::Alias(_) | Event::Scalar(..) => (Step::Leaf, span.end),
                _ => return Some(Ok(None)),
            };
            let Some((next, complete)) = advance(*depth, step) else {
                *failed = true;
                return Some(Err("location nesting is invalid"));
            };
            *depth = next;
            if !complete {
                return Some(Ok(None));
            }
            let end = mark
                .byte_offset()
                .and_then(|offset| u32::try_from(offset).ok());
            match end {
                Some(end) => Some(Ok(Some(end))),
                None => {
                    *failed = true;
                    Some(Err("location offset is not representable"))
                }
            }
        })
        .filter_map(Result::transpose)
        .fuse()
}

#[cfg(test)]
mod tests {
    //! Pin cursor ordering and explicit failure before semantic fallback.

    #[test]
    fn flow_rules_and_aliases_preserve_ordinals() {
        let yaml = "rules: [&a {id: first}, *a, {id: last}]";
        let ends = super::mapping_ends(yaml)
            .collect::<Result<Vec<_>, _>>()
            .expect("valid mappings and alias");
        assert_eq!(ends.len(), 3, "alias occupies one rule ordinal");
        assert!(ends.windows(2).all(|pair| pair.first() < pair.get(1)));
    }

    #[test]
    fn scanner_failure_is_explicit_and_terminal() {
        let mut ends = super::mapping_ends("rules: [{id: first}, {]");
        assert!(ends.next().expect("first mapping").is_ok());
        assert!(ends.next().expect("scanner error").is_err());
        assert!(ends.next().is_none(), "failure terminates the cursor");
    }
}
