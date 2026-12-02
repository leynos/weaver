# OrthoConfig imported-document errata

The [OrthoConfig user's guide](ortho-config-users-guide.md) and the v0.11.0 and
v0.12.0 migration guides are byte-for-byte copies of the published v0.12.0
documents. Their text is not edited locally. This page records corrections that
Weaver readers should apply, and the
[v0.12.0 migration ExecPlan](execplans/issue-479-migrate-from-ortho-config-v0-10-0-to-v0-12-0.md)
records the upstream-relative link mapping.

## Configuration errors must exit non-zero

The `main` example in the user's guide, in its "recover from missing required
values" material, handles `OrthoError::MissingRequiredValues` with
`std::process::exit(2)`, but its fallback arm only prints the error:

```rust
other => eprintln!("configuration error: {other}"),
```

That fallback returns from `main` with status zero, so a script or supervisor
can mistake a failed configuration load for success. When adapting the example,
return the error or exit non-zero:

```rust
other => {
    eprintln!("configuration error: {other}");
    std::process::exit(1);
}
```

Weaver's own binaries already exit non-zero and its failure paths are covered by
`crates/weaver-cli/tests/main_entry.rs`; this erratum concerns only the
upstream documentation example.
