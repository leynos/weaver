//! Pure resolution of the pager command from the `PAGER` setting.
//!
//! D6 resolves the pager to `PAGER`, or `less` when `PAGER` is unset, split on
//! ASCII whitespace without quoting and run without a shell. An empty, blank,
//! or `cat` command disables paging. Keeping the parse here lets both the
//! policy probe and the process adapter agree on when a pager is present.

/// Program used when `PAGER` is unset.
const DEFAULT_PROGRAM: &str = "less";

/// A resolved pager program and its arguments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PagerCommand {
    /// The executable name or path to run.
    pub(crate) program: String,
    /// Arguments after the program, in order.
    pub(crate) arguments: Vec<String>,
    /// Whether the program is the implicit `less` default.
    pub(crate) is_default: bool,
}

/// Resolves `PAGER` to a pager command, or `None` when paging is disabled.
///
/// # Examples
///
/// ```text
/// assert_eq!(resolve(None).map(|pager| pager.program), Some("less".to_owned()));
/// assert!(resolve(Some("")).is_none());
/// assert!(resolve(Some("cat -n")).is_none());
/// ```
pub(crate) fn resolve(raw: Option<&str>) -> Option<PagerCommand> {
    match raw {
        None => Some(PagerCommand {
            program: DEFAULT_PROGRAM.to_owned(),
            arguments: Vec::new(),
            is_default: true,
        }),
        Some(value) => {
            let mut tokens = value.split_ascii_whitespace();
            let program = tokens.next()?;
            if program == "cat" {
                return None;
            }
            Some(PagerCommand {
                program: program.to_owned(),
                arguments: tokens.map(str::to_owned).collect(),
                is_default: false,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for pager command resolution.

    use super::resolve;

    #[test]
    fn unset_pager_defaults_to_less() {
        let command = resolve(None).expect("unset resolves to the default");
        assert_eq!(command.program, "less");
        assert_eq!(command.arguments, Vec::<String>::new());
        assert!(command.is_default);
    }

    #[test]
    fn empty_and_blank_values_disable_paging() {
        assert!(resolve(Some("")).is_none());
        assert!(resolve(Some("   \t ")).is_none());
    }

    #[test]
    fn cat_disables_paging() {
        assert!(resolve(Some("cat")).is_none());
        assert!(resolve(Some("cat -n")).is_none());
    }

    #[test]
    fn ascii_whitespace_splits_program_and_arguments_without_quoting() {
        let command = resolve(Some("  /usr/bin/less   -FRX  file  ")).expect("pager resolves");
        assert_eq!(command.program, "/usr/bin/less");
        assert_eq!(command.arguments, vec!["-FRX", "file"]);
        assert!(!command.is_default);
    }
}
