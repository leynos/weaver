//! Snapshot tests for the `weaver-syntax` end-to-end suite.
//!
//! These tests use `insta` to validate stable, user-facing outputs.

use std::{collections::BTreeMap, path::Path};

use insta::{assert_debug_snapshot, assert_snapshot};
use weaver_syntax::{SupportedLanguage, SyntaxError, TreeSitterSyntacticLock};

use super::{parse_and_compile, parse_source};

#[test]
fn snapshot_parse_errors_rust() {
    let result = parse_source(SupportedLanguage::Rust, "fn broken() {\n    let x = \n}")
        .expect("broken source should still parse");

    let errors: Vec<_> = result.errors().iter().map(|e| e.message.clone()).collect();
    assert_snapshot!(format!("{errors:?}"));
}

#[test]
fn snapshot_validation_failure_format() {
    let lock = TreeSitterSyntacticLock::new();
    let failures = lock
        .validate_file(Path::new("test.rs"), "fn broken() {")
        .expect("validation should run");

    let formatted: Vec<_> = failures.iter().map(ToString::to_string).collect();
    assert_snapshot!(format!("{formatted:?}"));
}

#[test]
fn snapshot_language_detection() {
    let extensions = ["rs", "py", "pyi", "ts", "tsx", "json", "md", "toml"];
    let results: Vec<_> = extensions
        .iter()
        .map(|ext| {
            let lang = SupportedLanguage::from_extension(ext);
            format!("{ext}: {lang:?}")
        })
        .collect();

    assert_snapshot!(results.join("\n"));
}

#[test]
fn snapshot_pattern_match_captures_across_languages() -> Result<(), SyntaxError> {
    /// Preserve capture order by name across hash seeds.
    fn snapshots_for(
        language: SupportedLanguage,
        source: &str,
        pattern: &str,
    ) -> Result<Vec<BTreeMap<String, String>>, SyntaxError> {
        let (parsed, compiled_pattern) = parse_and_compile(language, source, pattern)?;

        Ok(compiled_pattern
            .find_all(&parsed)
            .into_iter()
            .map(|m| {
                m.captures()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.text().to_owned()))
                    .collect()
            })
            .collect())
    }

    let rust = snapshots_for(
        SupportedLanguage::Rust,
        "fn main() { let a = 1; let b = 2; }\nfn other() {}",
        "fn $NAME() { $$$BODY }",
    )?;
    let python = snapshots_for(
        SupportedLanguage::Python,
        "def greet(name):\n    print(name)\n\ndef other():\n    pass\n",
        "def $NAME($$$ARGS):\n    $$$BODY",
    )?;
    let typescript = snapshots_for(
        SupportedLanguage::TypeScript,
        "function greet(name: string): void { console.log(name); }\nfunction other(): void {}",
        "function $NAME($$$ARGS): void { $$$BODY }",
    )?;

    assert_debug_snapshot!((rust, python, typescript));
    Ok(())
}

#[test]
fn snapshot_rewrite_result_includes_replacement_count() {
    let (rule, rewriter) =
        super::setup_let_to_const_rewriter().expect("rewrite rule should compile");
    let result = rewriter
        .apply(&rule, "fn main() { let a = 1; let b = 2; }")
        .expect("rewrite should apply");

    assert_debug_snapshot!((result.num_replacements(), result.output().to_owned()));
}
