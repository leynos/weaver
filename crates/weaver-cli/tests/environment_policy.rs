//! Verify workspace environment-read policy without accessing process state.
//!
//! Clippy must fulfill one expectation per forbidden reader. Rust compilation
//! keeps each reader inside an uncalled closure, so normal tests stay isolated.
//! The parsed configuration checks pin the production deny and its four paths.

#![cfg_attr(clippy, deny(unfulfilled_lint_expectations))]

#[test]
fn workspace_denies_ambient_environment_reads() {
    let workspace: toml::Value =
        toml::from_str(include_str!("../../../Cargo.toml")).expect("parse workspace manifest");
    assert_eq!(
        ["workspace", "lints", "clippy", "disallowed_methods"]
            .iter()
            .try_fold(&workspace, |node, key| node.get(key))
            .and_then(toml::Value::as_str),
        Some("deny"),
        "ambient reads must fail the workspace lint gate"
    );
    let configuration: toml::Value =
        toml::from_str(include_str!("../../../clippy.toml")).expect("parse Clippy configuration");
    let methods = configuration
        .get("disallowed-methods")
        .and_then(toml::Value::as_array)
        .expect("disallowed-methods must be an array");
    for path in [
        "std::env::var",
        "std::env::var_os",
        "std::env::vars",
        "std::env::vars_os",
    ] {
        assert!(
            methods
                .iter()
                .any(|entry| entry.get("path").and_then(toml::Value::as_str) == Some(path)),
            "Clippy must forbid {path}"
        );
    }
}

// Keep these cases separate so each expectation must be fulfilled by its own
// call. The closures are deliberately never invoked, including under Clippy.
#[test]
#[expect(clippy::disallowed_methods, reason = "negative control for var")]
fn ambient_var_is_rejected() {
    let reader: fn() -> _ = || std::env::var("WEAVER_POLICY_TEST");
    std::hint::black_box(reader);
}

#[test]
#[expect(clippy::disallowed_methods, reason = "negative control for var_os")]
fn ambient_var_os_is_rejected() {
    let reader: fn() -> _ = || std::env::var_os("WEAVER_POLICY_TEST");
    std::hint::black_box(reader);
}

#[test]
#[expect(clippy::disallowed_methods, reason = "negative control for vars")]
fn ambient_vars_is_rejected() {
    let reader: fn() -> _ = || std::env::vars().collect::<Vec<_>>();
    std::hint::black_box(reader);
}

#[test]
#[expect(clippy::disallowed_methods, reason = "negative control for vars_os")]
fn ambient_vars_os_is_rejected() {
    let reader: fn() -> _ = || std::env::vars_os().collect::<Vec<_>>();
    std::hint::black_box(reader);
}

#[test]
fn injected_reader_is_accepted() {
    use mockable::{Env, MockEnv};

    let mut environment = MockEnv::new();
    environment
        .expect_os_string()
        .withf(|key| key == "WEAVER_POLICY_TEST")
        .times(1)
        .returning(|_| Some("injected".into()));
    assert_eq!(
        environment.os_string("WEAVER_POLICY_TEST"),
        Some("injected".into())
    );
}
