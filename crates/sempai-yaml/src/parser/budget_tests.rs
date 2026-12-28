//! Exercise the selected native accounting units against small rule files.

use std::{cell::RefCell, rc::Rc};

use serde_saphyr::budget::BudgetReport;

use super::{RawRuleFile, parser_options};

/// Moving one ceiling around actual measured use isolates that ceiling from
/// the others, including those unreachable under the source byte limit.
#[test]
fn native_limits_refuse_only_excess_work() {
    let yaml = r#"rules: [&rule {id: demo, pattern: "foo\nbar"}, *rule, *rule]"#;
    let reports = Rc::new(RefCell::new(Vec::new()));
    let output = Rc::clone(&reports);
    let monitored = parser_options().with_budget_report(move |report| {
        output.borrow_mut().push(report.clone());
    });
    let _rules = serde_saphyr::from_str_with_options::<RawRuleFile>(yaml, monitored)
        .expect("anchored rule file should fit");
    let captured = reports.borrow();
    assert_eq!(captured.len(), 1, "one semantic decode per source");
    let measured: &BudgetReport = captured.first().expect("parser reported its work");

    /// Check the independently measured usage at each side of its threshold.
    macro_rules! boundary {
        ($field:ident, $usage:ident) => {{
            let used = measured.$usage;
            assert!(used > 0, "exercise {}", stringify!($field));
            for limit in [used - 1, used, used + 1] {
                let mut options = parser_options();
                options.budget.as_mut().expect("explicit budget").$field = limit;
                let parsed = serde_saphyr::from_str_with_options::<RawRuleFile>(yaml, options);
                assert_eq!(
                    parsed.is_ok(),
                    limit >= used,
                    "{} at {limit} for {used} units",
                    stringify!($field)
                );
            }
        }};
    }
    boundary!(max_depth, max_depth);
    boundary!(max_events, events);
    boundary!(max_nodes, nodes);
    boundary!(max_total_scalar_bytes, total_scalar_bytes);
    boundary!(max_anchors, anchors);
    boundary!(max_aliases, aliases);
    boundary!(max_recorded_anchor_events, recorded_anchor_events);
    boundary!(max_recorded_anchor_bytes, recorded_anchor_bytes);
    boundary!(max_documents, documents);
}
