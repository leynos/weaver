//! Configuration loading helpers for the Weaver CLI.
//!
//! The logic here filters CLI arguments destined for `ortho-config` so the
//! loader only receives supported flags while the main runtime can operate on
//! the remaining command tokens.

use std::{
    ffi::{OsStr, OsString},
    sync::Arc,
};

use weaver_config::{Config, PresentationConfig, PresentationOverrides};

use crate::AppError;

/// Source of loaded configuration for one CLI invocation.
pub(crate) trait ConfigLoader {
    /// Loads configuration for the CLI.
    ///
    /// # Flag Ordering
    ///
    /// Configuration flags (listed in `CONFIG_CLI_FLAGS`) must appear before any
    /// command tokens. Configuration flags appearing after positional arguments
    /// will be treated as command arguments and passed to the daemon rather than
    /// configuring the CLI.
    fn load(&self, args: &[OsString]) -> Result<Config, AppError>;

    /// Loads presentation settings for one human-rendered operation.
    ///
    /// The settings layer through the same files and environment as [`load`],
    /// but are read only when human output is selected, so a bad presentation
    /// value cannot stop `weaver daemon start` or `weaver --capabilities`.
    ///
    /// [`load`]: ConfigLoader::load
    ///
    /// # Errors
    ///
    /// Returns [`AppError::LoadPresentation`] when a layer cannot be read or a
    /// value fails validation, naming the setting and the layer that supplied
    /// it.
    fn load_presentation(
        &self,
        _args: &[OsString],
        overrides: PresentationOverrides,
    ) -> Result<PresentationConfig, AppError> {
        // A loader that has no presentation sources reports the default plus
        // any command-line override, which keeps every existing test loader
        // compiling without a stub. The production loader overrides this.
        let mut config = PresentationConfig::default();
        config.apply_overrides(&overrides);
        Ok(config)
    }
}

/// Loads configuration through `ortho-config`.
pub(crate) struct OrthoConfigLoader;

/// What the argument splitter should do with one leading flag token.
#[derive(Debug, Clone, Copy)]
enum FlagAction {
    /// Keep the flag as configuration input.
    Include {
        /// Whether the following token supplies the flag's value.
        needs_value: bool,
    },
    /// Stop scanning; the token belongs to the command.
    Skip,
}

impl ConfigLoader for OrthoConfigLoader {
    fn load(&self, args: &[OsString]) -> Result<Config, AppError> {
        Config::load_from_iter(args.iter().cloned()).map_err(AppError::LoadConfiguration)
    }

    fn load_presentation(
        &self,
        args: &[OsString],
        overrides: PresentationOverrides,
    ) -> Result<PresentationConfig, AppError> {
        // The derived loader owns file and environment discovery, but it must
        // see only the arguments its own parser accepts. The program name and
        // `--config-path` are shared with `Config`; every other configuration
        // flag belongs to the shared schema and would be rejected here, so it
        // is filtered out rather than passed through.
        let presentation_arguments = config_path_arguments(args);
        // The CLI flags are applied last, matching the documented precedence
        // where a supplied flag wins over a file. An absent flag leaves the
        // base untouched.
        PresentationConfig::load_layered(
            presentation_arguments,
            Arc::new(ortho_config::ProcessEnv),
            &overrides,
        )
        .map_err(AppError::LoadPresentation)
    }
}

impl OrthoConfigLoader {
    /// Classifies one leading token as configuration input or command content.
    fn process_config_flag(argument: &OsStr) -> FlagAction {
        let argument_text = argument.to_string_lossy();
        if !argument_text.starts_with("--") {
            return FlagAction::Skip;
        }

        let mut flag_parts = argument_text.splitn(2, '=');
        let Some(flag) = flag_parts.next() else {
            return FlagAction::Skip;
        };
        let has_inline_value = flag_parts.next().is_some();

        if super::CONFIG_CLI_FLAGS.contains(&flag) {
            return FlagAction::Include {
                needs_value: !has_inline_value,
            };
        }

        FlagAction::Skip
    }
}

/// The leading arguments consumed as configuration plus the command offset.
pub(crate) struct ConfigArgumentSplit {
    /// Arguments handed to the configuration loader, including the program name.
    pub(crate) config_arguments: Vec<OsString>,
    /// Index in the original argv where command parsing should resume.
    pub(crate) command_start: usize,
}

/// Separates leading configuration flags from the command arguments.
///
/// Configuration flags appearing after positional arguments are treated as
/// command content, so the split stops at the first non-flag token.
pub(crate) fn split_config_arguments(args: &[OsString]) -> ConfigArgumentSplit {
    let Some(first) = args.first() else {
        return ConfigArgumentSplit {
            config_arguments: Vec::new(),
            command_start: 0,
        };
    };

    let mut filtered: Vec<OsString> = vec![first.clone()];

    let mut command_start = 1usize;
    let mut index = 1usize;
    let mut pending_values = 0usize;

    while let Some(argument) = args.get(index) {
        if pending_values > 0 {
            filtered.push(argument.clone());
            pending_values -= 1;
            index += 1;
            command_start = index;
            continue;
        }

        match OrthoConfigLoader::process_config_flag(argument.as_os_str()) {
            FlagAction::Include { needs_value } => {
                filtered.push(argument.clone());
                index += 1;
                command_start = index;
                if needs_value {
                    pending_values = 1;
                }
            }
            FlagAction::Skip => {
                break;
            }
        }
    }

    ConfigArgumentSplit {
        config_arguments: filtered,
        command_start,
    }
}

/// Returns the program name plus every `--config-path` occurrence in `args`.
///
/// `PresentationConfig` shares discovery with `Config`, but only
/// `--config-path` is common to both derived parsers. Passing the shared
/// schema's other flags would make the presentation parser reject the whole
/// command line, so they are filtered out.
pub(crate) fn config_path_arguments(args: &[OsString]) -> Vec<OsString> {
    let mut filtered: Vec<OsString> = Vec::new();
    if let Some(program) = args.first() {
        filtered.push(program.clone());
    }

    let mut index = 1usize;
    let mut pending_value = false;
    while let Some(argument) = args.get(index) {
        if pending_value {
            filtered.push(argument.clone());
            pending_value = false;
            index += 1;
            continue;
        }
        let text = argument.to_string_lossy();
        let (flag, has_inline_value) = match text.split_once('=') {
            Some((flag, _)) => (flag, true),
            None => (text.as_ref(), false),
        };
        if flag == "--config-path" {
            filtered.push(argument.clone());
            pending_value = !has_inline_value;
        }
        index += 1;
    }

    filtered
}

/// Builds the argv handed to `clap`: the program name plus command tokens.
///
/// Configuration flags are dropped so `clap` only sees the command surface.
pub(crate) fn prepare_cli_arguments(
    args: &[OsString],
    split: &ConfigArgumentSplit,
) -> Vec<OsString> {
    let mut cli_arguments: Vec<OsString> = Vec::new();
    if let Some(first) = args.first() {
        cli_arguments.push(first.clone());
    }
    if let Some(command_arguments) = args.get(split.command_start..) {
        cli_arguments.extend(command_arguments.iter().cloned());
    }
    cli_arguments
}

#[cfg(test)]
mod tests {
    //! Unit tests for configuration loading and CLI argument processing.

    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn inline_value_flags_do_not_need_follow_up_value() {
        let result = OrthoConfigLoader::process_config_flag(OsStr::new("--log-filter=debug"));
        match result {
            FlagAction::Include { needs_value } => assert!(!needs_value),
            FlagAction::Skip => panic!("expected include for known inline flag"),
        }
    }

    #[test]
    fn separate_value_flags_consume_following_argument() {
        let result = OrthoConfigLoader::process_config_flag(OsStr::new("--log-filter"));
        match result {
            FlagAction::Include { needs_value } => assert!(needs_value),
            FlagAction::Skip => panic!("expected include for known separated flag"),
        }
    }

    #[test]
    fn non_flag_arguments_signal_stop() {
        let result = OrthoConfigLoader::process_config_flag(OsStr::new("observe"));
        assert!(matches!(result, FlagAction::Skip), "should skip");
    }

    #[test]
    fn unknown_flags_are_skipped() {
        let result = OrthoConfigLoader::process_config_flag(OsStr::new("--unknown"));
        assert!(matches!(result, FlagAction::Skip), "should skip");
    }
}

#[cfg(test)]
mod ordering_invariant {
    //! Property tests for the configuration flag ordering contract.

    use std::ffi::OsString;

    use proptest::prelude::*;

    use crate::config::split_config_arguments;

    const CONFIG_FLAGS: &[&str] = &[
        "--config-path",
        "--daemon-socket",
        "--log-filter",
        "--log-format",
        "--capability-overrides",
        "--locale",
    ];

    proptest! {
        #[test]
        fn pre_domain_config_flags_end_up_in_config_arguments(
            flag_idx in 0usize..CONFIG_FLAGS.len(),
            value in "[a-zA-Z0-9/._-]{1,20}",
            domain in prop_oneof![Just("observe"), Just("act"), Just("daemon")],
            operation in "[a-z-]{1,12}",
        ) {
            // The generated range excludes `CONFIG_FLAGS.len()`, so the default
            // fallback is never taken; it keeps the lookup panic-free.
            let flag = CONFIG_FLAGS.get(flag_idx).copied().unwrap_or_default();
            let args: Vec<OsString> = vec![
                OsString::from("weaver"),
                OsString::from(flag),
                OsString::from(&value),
                OsString::from(domain),
                OsString::from(&operation),
            ];
            let split = split_config_arguments(&args);
            let config_str: Vec<String> = split.config_arguments
                .iter()
                .map(|s| s.to_string_lossy().into_owned())
                .collect();
            prop_assert!(
                config_str.iter().any(|entry| entry == flag),
                "pre-domain flag {flag:?} not in config_arguments: {config_str:?}"
            );
        }

        #[test]
        fn post_domain_config_flags_do_not_end_up_in_config_arguments(
            flag_idx in 0usize..CONFIG_FLAGS.len(),
            value in "[a-zA-Z0-9/._-]{1,20}",
            domain in prop_oneof![Just("observe"), Just("act"), Just("daemon")],
            operation in "[a-z-]{1,12}",
        ) {
            // The generated range excludes `CONFIG_FLAGS.len()`, so the default
            // fallback is never taken; it keeps the lookup panic-free.
            let flag = CONFIG_FLAGS.get(flag_idx).copied().unwrap_or_default();
            let args: Vec<OsString> = vec![
                OsString::from("weaver"),
                OsString::from(domain),
                OsString::from(&operation),
                OsString::from(flag),
                OsString::from(&value),
            ];
            let split = split_config_arguments(&args);
            let config_str: Vec<String> = split.config_arguments
                .iter()
                .map(|s| s.to_string_lossy().into_owned())
                .collect();
            prop_assert!(
                !config_str.iter().any(|entry| entry == flag),
                "post-domain flag {flag:?} must NOT be in config_arguments: {config_str:?}"
            );
        }
    }
}
