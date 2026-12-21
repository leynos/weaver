//! Validation of presentation settings before layers are merged.
//!
//! Every file, profile, and environment layer is checked before merging, so a
//! rejected value is reported with the setting it names, the values it
//! accepts, and the layer or file that supplied it, even when a higher layer
//! would have overridden it (D21).

use ortho_config::{
    MergeLayer,
    MergeProvenance,
    serde_json::{Map, Value},
};

use super::{
    PresentationError,
    boolean::{ACCEPTED_BOOL_VALUES, parse_boolean_value},
    color::{ACCEPTED_COLOR_VALUES, parse_color_value},
    columns::{ACCEPTED_WIDTH_VALUES, OutputColumns},
};

/// Prefix of the environment variables that carry presentation settings.
const ENV_PREFIX: &str = "WEAVER_";

/// Boolean presentation keys checked before merging.
const BOOLEAN_KEYS: [&str; 2] = ["plain", "no_pager"];

/// Validates every file, profile, and environment layer before merging.
pub(super) fn validate_layers(layers: &[MergeLayer<'_>]) -> Result<(), PresentationError> {
    for layer in layers {
        validate_layer(layer)?;
    }
    Ok(())
}

/// Validates the presentation keys carried by one merge layer.
fn validate_layer(layer: &MergeLayer<'_>) -> Result<(), PresentationError> {
    let (MergeProvenance::File | MergeProvenance::Profile | MergeProvenance::Environment) =
        layer.provenance()
    else {
        return Ok(());
    };
    let Some(object) = layer.value().as_object() else {
        return Ok(());
    };
    match first_invalid(object) {
        Some((setting, accepted, value)) => Err(invalid_setting(layer, setting, accepted, value)),
        None => Ok(()),
    }
}

/// Returns the first rejected presentation setting in `object`.
fn first_invalid(object: &Map<String, Value>) -> Option<(&'static str, &'static str, &Value)> {
    for key in BOOLEAN_KEYS {
        if let Some(value) = object.get(key)
            && parse_boolean_value(value).is_none()
        {
            return Some((key, ACCEPTED_BOOL_VALUES, value));
        }
    }
    if let Some(value) = object.get("width")
        && parse_width_value(value).is_none()
    {
        return Some(("width", ACCEPTED_WIDTH_VALUES, value));
    }
    if let Some(value) = object.get("color")
        && parse_color_value(value).is_none()
    {
        return Some(("color", ACCEPTED_COLOR_VALUES, value));
    }
    None
}

/// Builds an invalid-setting error naming `layer` and `setting`.
fn invalid_setting(
    layer: &MergeLayer<'_>,
    setting: &'static str,
    accepted: &'static str,
    value: &Value,
) -> PresentationError {
    PresentationError::InvalidSetting {
        setting,
        value: render_value(value),
        accepted,
        origin: describe_layer(layer, setting),
    }
}

/// Describes the layer that supplied `setting`, naming the file or variable.
fn describe_layer(layer: &MergeLayer<'_>, setting: &str) -> String {
    match layer.provenance() {
        MergeProvenance::File => describe_file("configuration file", layer.path()),
        MergeProvenance::Profile => describe_file("profile", layer.path()),
        MergeProvenance::Environment => {
            format!(
                "environment variable {ENV_PREFIX}{}",
                setting.to_ascii_uppercase()
            )
        }
        MergeProvenance::Defaults => String::from("the defaults layer"),
        MergeProvenance::Cli => format!("command-line flag --{setting}"),
        // `MergeProvenance` is non-exhaustive; an unknown future layer is
        // named generically rather than silently attributed to another one.
        _ => String::from("an unrecognised configuration layer"),
    }
}

/// Formats a file layer description, appending the path when one is known.
fn describe_file(kind: &str, path: Option<&camino::Utf8Path>) -> String {
    path.map_or_else(|| String::from(kind), |known| format!("{kind} '{known}'"))
}

/// Renders a rejected JSON value for an error message.
fn render_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Parses a JSON layer value as an output width.
fn parse_width_value(value: &Value) -> Option<OutputColumns> {
    match value {
        Value::Number(number) => {
            let parsed = number.as_u64()?;
            let columns = u16::try_from(parsed).ok()?;
            OutputColumns::new(columns).ok()
        }
        Value::String(text) => text.parse::<OutputColumns>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for layer validation helpers.

    use std::borrow::Cow;

    use ortho_config::serde_json::json;

    use super::*;

    #[test]
    fn width_values_parse_from_numbers_and_strings_but_not_other_types() {
        assert_eq!(
            parse_width_value(&json!(100)).map(OutputColumns::get),
            Some(100)
        );
        assert_eq!(
            parse_width_value(&json!("100")).map(OutputColumns::get),
            Some(100)
        );
        assert!(parse_width_value(&json!(19)).is_none());
        assert!(parse_width_value(&json!(70_000)).is_none());
        assert!(parse_width_value(&json!(-1)).is_none());
        assert!(parse_width_value(&json!(true)).is_none());
        assert!(parse_width_value(&json!(null)).is_none());
    }

    #[test]
    fn render_value_shows_strings_without_quotes_and_other_types_as_json() {
        assert_eq!(render_value(&json!("5")), "5");
        assert_eq!(render_value(&json!(5)), "5");
        assert_eq!(render_value(&json!(true)), "true");
    }

    #[test]
    fn describe_file_appends_a_known_path() {
        assert_eq!(
            describe_file("configuration file", None),
            "configuration file"
        );
        let path = camino::Utf8Path::new("/tmp/weaver.toml");
        assert_eq!(
            describe_file("configuration file", Some(path)),
            "configuration file '/tmp/weaver.toml'"
        );
    }

    #[test]
    fn boolean_and_width_layers_are_checked_for_rejected_values() {
        let layer = MergeLayer::environment(Cow::Owned(json!({"plain": "maybe"})));
        let error = validate_layer(&layer).expect_err("invalid plain must fail");
        let message = error.to_string();
        assert!(message.contains("plain"));
        assert!(message.contains("WEAVER_PLAIN"));
        assert!(message.contains("true, false, 1, or 0"));

        let no_pager_layer = MergeLayer::environment(Cow::Owned(json!({"no_pager": "maybe"})));
        let no_pager_message = validate_layer(&no_pager_layer)
            .expect_err("invalid no_pager must fail")
            .to_string();
        assert!(no_pager_message.contains("no_pager"));
        assert!(no_pager_message.contains("WEAVER_NO_PAGER"));

        let width_layer = MergeLayer::file(
            Cow::Owned(json!({"width": 5})),
            Some(camino::Utf8PathBuf::from("/tmp/weaver.toml")),
        );
        let width_message = validate_layer(&width_layer)
            .expect_err("invalid width must fail")
            .to_string();
        assert!(width_message.contains("/tmp/weaver.toml"));
        assert!(width_message.contains("width"));
        assert!(width_message.contains("20 and 65535"));
    }

    #[test]
    fn valid_layers_and_non_presentation_layers_are_accepted() {
        let layer = MergeLayer::environment(Cow::Owned(json!({
            "plain": 1,
            "no_pager": 0,
            "width": 80,
            "daemon_socket": "tcp://localhost:1"
        })));
        assert!(validate_layer(&layer).is_ok());

        let defaults = MergeLayer::defaults(Cow::Owned(json!({"plain": "maybe"})));
        assert!(
            validate_layer(&defaults).is_ok(),
            "defaults are produced by typed Rust, not validated as user input"
        );
    }
}
