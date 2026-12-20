//! Downstream compile-time usage of the `weaver-config` public API.
//!
//! The migration to OrthoConfig v0.12.0 changes the generated metadata and the
//! derive that supplies `Config`. This fixture keeps the caller-facing surface
//! compiling from outside the crate: the default configuration, the accessors
//! that read it, the capability matrix built from directives, the help lookup
//! the CLI help surfaces rely on, and the generated localization and
//! documentation metadata that `weaver-cli` renders. It also asserts that the
//! optional `renderer`, `output`, and `profile_field` slots stay absent on
//! `Config`'s own metadata, since `Config` declares none of those capabilities;
//! the CLI's command tree declares a renderer separately.

use ortho_config::{ArgLocalizationIds, OrthoConfig, OrthoConfigDocs, OrthoConfigLocalization};
use weaver_config::{
    CapabilityDirective,
    CapabilityMatrix,
    CapabilityOverride,
    ColorChoice,
    Config,
    LogFormat,
    OutputColumns,
    PresentationConfig,
    PresentationOverrides,
    config_field_help,
    default_socket_endpoint,
    parse_boolean_setting,
};

fn main() {
    let config = Config::default();

    let _socket = config.daemon_socket();
    let _filter = config.log_filter();
    let _format: LogFormat = config.log_format();
    let _locale = config.locale();
    let matrix: CapabilityMatrix = config.capability_matrix();
    assert!(matrix.languages.is_empty());

    let directive = CapabilityDirective::new("rust", "observe.rename", CapabilityOverride::Deny);
    let _override = matrix.override_for("rust", "observe.rename");
    let _directive = directive;

    let defaults_socket = default_socket_endpoint();
    assert_eq!(&defaults_socket, config.daemon_socket());

    assert_eq!(
        config_field_help("weaver-args-locale-help"),
        "Selects the operator-facing locale"
    );

    // The loader signature is part of the contract; loading is allowed to fail
    // when no configuration source is present, so only compilation is asserted.
    let _loaded = Config::load_from_iter(["weaver"]);
    let _trait_loaded: ortho_config::OrthoResult<Config> =
        <Config as OrthoConfig>::load_from_iter(["weaver"]);

    generated_metadata_surface();
    presentation_api_surface();
}

/// Compiles and exercises the presentation settings surface consumed by
/// `weaver-cli`: defaults, accessors, overrides, and boolean parsing.
fn presentation_api_surface() {
    let mut config = PresentationConfig::default();
    assert!(!config.is_plain());
    assert!(!config.is_no_pager());
    assert_eq!(config.width(), None);
    assert_eq!(config.color(), ColorChoice::Auto);

    let width = OutputColumns::new(100).expect("100 columns is valid");
    let overrides = PresentationOverrides {
        plain: Some(true),
        no_pager: Some(true),
        width: Some(width),
        color: Some(ColorChoice::Never),
    };
    config.apply_overrides(&overrides);
    assert!(config.is_plain());
    assert!(config.is_no_pager());
    assert_eq!(config.width(), Some(width));
    assert_eq!(config.color(), ColorChoice::Never);

    assert_eq!(parse_boolean_setting("true"), Ok(true));
    assert_eq!(parse_boolean_setting("0"), Ok(false));
    assert!(parse_boolean_setting("maybe").is_err());

    presentation_metadata_surface();
}

/// Compiles the derived localization and documentation metadata for
/// `PresentationConfig`.
fn presentation_metadata_surface() {
    let _localization_base: &'static str = PresentationConfig::LOCALIZATION_BASE;
    let _about_id: &'static str = PresentationConfig::ABOUT_ID;
    let _usage_id: &'static str = PresentationConfig::USAGE_ID;
    let arg_ids: &'static [ArgLocalizationIds] = PresentationConfig::ARG_IDS;
    assert!(
        arg_ids.iter().all(|ids| !ids.help_id.is_empty()),
        "every derived presentation arg id names a help message"
    );

    let metadata = PresentationConfig::get_doc_metadata();
    assert!(!metadata.ir_version.is_empty());
    assert!(!metadata.fields.is_empty());
    assert!(metadata.renderer.is_none());
    assert!(metadata.output.is_none());
    for field in &metadata.fields {
        let _name: &str = &field.name;
        let _help_id: &str = &field.help_id;
        let _required: bool = field.required;
        let _long: Option<&str> = field.cli.as_ref().and_then(|cli| cli.long.as_deref());
        let _hidden: bool = field.cli.as_ref().is_some_and(|cli| cli.hide_in_help);
        assert!(field.profile_field.is_none());
    }
    for expected in ["plain", "no_pager", "width", "color"] {
        assert!(
            metadata.fields.iter().any(|field| field.name == expected),
            "presentation metadata must describe {expected}"
        );
    }

    let _mounted = PresentationConfig::get_doc_metadata_for_path(&[String::from("weaver")]);
}

/// Compiles the generated localization identifiers and documentation metadata
/// that `weaver-cli` renders, including the field access its help path
/// performs. A derive or metadata change must be visible here, not only in
/// in-crate runtime assertions.
fn generated_metadata_surface() {
    let _localization_base: &'static str = Config::LOCALIZATION_BASE;
    let _about_id: &'static str = Config::ABOUT_ID;
    let _usage_id: &'static str = Config::USAGE_ID;
    let arg_ids: &'static [ArgLocalizationIds] = Config::ARG_IDS;
    assert!(arg_ids.iter().any(|ids| ids.name == "locale"));
    assert!(arg_ids.iter().all(|ids| !ids.help_id.is_empty()));

    let metadata = Config::get_doc_metadata();
    assert!(!metadata.ir_version.is_empty());
    assert!(!metadata.fields.is_empty());
    assert!(metadata.renderer.is_none());
    assert!(metadata.output.is_none());
    for field in &metadata.fields {
        let _name: &str = &field.name;
        let _help_id: &str = &field.help_id;
        let _required: bool = field.required;
        let _long: Option<&str> = field.cli.as_ref().and_then(|cli| cli.long.as_deref());
        let _hidden: bool = field.cli.as_ref().is_some_and(|cli| cli.hide_in_help);
        assert!(field.profile_field.is_none());
    }

    let _mounted = Config::get_doc_metadata_for_path(&[String::from("weaver")]);
}
