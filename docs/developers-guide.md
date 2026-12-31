# Weaver developer's guide

This guide documents internal development concerns: toolchain baselines,
configuration framework internals, and implementation details that contributors
need but operators do not. For user-facing behaviour see the
[user's guide](users-guide.md).

## 1 Spelling policy

`make spelling` is the canonical en-GB-oxendict gate. It runs the shared
[`typos-config-builder`](https://github.com/leynos/typos-config-builder) gate,
which regenerates `typos.toml`, enforces the shared `[phrases.corrections]`
policy, and then runs Typos over tracked Markdown. `make markdownlint` depends
on this gate, and CI invokes `make spelling` in its sole spelling step.
`TYPOS_CONFIG_BUILDER_VERSION` in the Makefile pins the builder locally and in
CI.

`typos.toml` is generated output. The gate regenerates it on every run from the
live shared estate dictionary and Weaver's narrow overlay in
`typos.local.toml`, so a word added to the shared dictionary needs no change
here. Because the dictionary is live, `typos.toml` must never be drift checked
in continuous integration. Add narrow repository-specific identifier, API,
proper-name, or fixture exceptions to `typos.local.toml`; hand-editing
`typos.toml` is not supported and any edits are overwritten on the next run.

The shared `[phrases.corrections]` table covers punctuation-separated forms
that Typos tokenizes as independent valid words. The builder's phrase stage
scans tracked UTF-8 text with the merged file exclusions and ignore spans, and
runs before Typos. Correct genuine maintained prose when it reports a phrase.
Use inline or fenced code only for literal API, identifier, fixture, or
quoted-source spelling that must remain unchanged.

## 2 Workspace baseline

The workspace targets `ortho_config` v0.12.0 and Rust 1.90. The `weaver-config`
library retains a Rust 1.89 minimum: its runtime dependency graph passes a Rust
1.89.0 check. Its test targets use the internal `weaver-test-macros` package,
which follows the workspace's Rust 1.90 floor. The workspace floor follows
`tree-sitter` 0.27.1, which requires Rust 1.90. Test-only `serial_test` 4.0.1
requires Rust 1.93.1; `rust-toolchain.toml` pins a dated nightly for repository
builds and full-suite tests.

## 3 The build standard

Development builds follow the estate's Rust build standard, which
`.cargo/config.toml` sets and Cargo auto-discovers, so a bare `cargo build`
gets it:

- LLVM is the development-profile codegen backend. Cranelift is a recorded
  exception, because the suite aborts under it (see
  [3.1 The Cranelift codegen backend exception](#31-the-cranelift-codegen-backend-exception)).
- Every `rustflags` source enables the parallel `rustc` frontend with
  `-Zthreads=8`.
- The `cfg(target_os = "linux")` source also links with `mold`. macOS and
  Windows keep their platform linker.

Cargo applies a single `rustflags` source rather than merging them, and an
assigned `RUSTFLAGS` replaces every source. So each source repeats the frontend
flag, and the Makefile restates both flags through `STANDARD_RUSTFLAGS` for the
targets that assign `RUSTFLAGS` (`test`, the `lint` rustdoc and Clippy commands,
`typecheck`, and `build`; the Whitaker command in `lint` assigns only
`-D warnings`), adding them to any `RUSTFLAGS` the recipe inherits (setup-rust
exports one in CI) rather than replacing it. `make release` assigns the
inherited `RUSTFLAGS`, which is empty when the caller exports none, and so adds
neither standard flag (it does not remove one the caller exports); a bare
`cargo build --release` still reads the configuration and takes both, because
Cargo does not select `rustflags` by profile, so release artefacts come from
`make release` or CI, whose coverage and release actions run under their own
`RUSTFLAGS`. The Makefile adds `mold` only when both the host and the
compilation target are Linux. Make reads the target from `CARGO_BUILD_TARGET`
(unset names the host, `host-tuple` is the host's own triple, and an Android
triple is not Linux for `mold`). A `--target` passed through `TEST_FLAGS`,
`CARGO_FLAGS` or `CLIPPY_FLAGS` is invisible to Make, so set
`CARGO_BUILD_TARGET` as well when cross-compiling. A local Linux build needs
`mold` on the `PATH` and a GCC driver of 12.1 or newer (or select clang with
`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang`); an empty `RUSTFLAGS`
skips the linker flag. The CI job installs `mold` before the boundary manifest
gate, which composes the same flags onto its `RUSTFLAGS`, and `make lint`.
`tests/workflow_contracts/build_standard_test.py` holds the configuration and
the Makefile recipes to this, `build_standard_ci_test.py` holds the install
order (including the coverage lane, which `coverage-main.yml:coverage-upload`
satisfies with `setup-rust`'s `install-mold: 'true'` input before
`generate-coverage`, because the trybuild cases link scratch crates with
`mold`) and the boundary gate's composed flags, and
`build_standard_warnings_test.py` holds the default warning policy, and
`build_standard_target_test.py` checks the target selection against
`CARGO_BUILD_TARGET`. Every dry run starts from `build_standard_env.py`'s
controlled environment, which removes the caller's exported targets, flag sets
and Make options, and `build_standard_env_test.py` holds each helper to it.

### 3.1 The Cranelift codegen backend exception

The Concordat `rust-build-defaults` rule makes Cranelift the development
default only where the repository's own suite passes under it. Weaver's does
not, so it records an exception, and `.cargo/config.toml` carries no
`codegen-backend` key (`tests/workflow_contracts/build_footprint_test.py`
refuses one).

Re-measured on `nightly-2026-11-06` (7 November 2026) with the same command
under the Cranelift development default: 1,588 of 1,602 tests ran before
nextest's 900 s global timeout, 49 failed and one timed out, so the exception
stands. The 34 Python graph-slice snapshot cases in that count fail under LLVM
too on a host with `pyrefly` installed (as this one is), so they are not
evidence about the backend. The fuller account below was measured on
`nightly-2026-10-27` (31 October 2026), with
`cargo nextest run --workspace --all-targets --all-features --no-fail-fast`
under the Cranelift development default: 1,564 tests ran and 48 failed, all
with the same abort, `llvm.x86.sse2.pmulhu.w is not yet supported` (SIGABRT,
from `rustc_codegen_cranelift` issue 171). The failing tests are every
`observe graph-slice` test that builds the graph-slice code path:

- `weaver-cards`: `tests::graph_slice_behaviour::graph_slice_schema_behaviour`
  and seven `tests::graph_slice_snapshot_tests::snapshot_*` tests;
- `weaverd`: six `dispatch::observe::graph_slice::tests::*` tests;
- `weaver-e2e`: the 34 `graph_slice_snapshots` cases that run the
  Cranelift-built `weaver` binary.

The same suite under LLVM fails only the 18 Python graph-slice snapshot cases
on a machine where `pyrefly` is installed (the snapshots expect it absent), so
the backend is the cause. Re-measure on the next toolchain bump: remove the
exception and restore the key only if the whole suite passes under Cranelift.

### 3.2 The development-build footprint

The Concordat `rust-dev-build-footprint` rule holds the size of a development
`target` directory down, and `tests/workflow_contracts/build_footprint_test.py`
holds the configuration to it:

- `[profile.dev]` in the root `Cargo.toml` sets `incremental = false` (DF-001)
  and `debug = 0` (DF-002). CI never reads incremental caches or debug data.
- `[unstable] embed-metadata = false` in `.cargo/config.toml` (DF-003) is the
  native Cargo key for the dated nightly pins from 2026-07-31. Never use raw
  `rustc` metadata flags; they broke build scripts. A pin older than that date
  would need `no-embed-metadata = true` instead.

Debug data is off, so a debugger sees no variables in a development build. Set
`CARGO_PROFILE_DEV_DEBUG=2` for a debugging session, and `make release` or a
`--release` build for anything that ships.

### 3.3 Tests that start a compiler

The `weaver-e2e` binary support builds `weaver` with `cargo build --frozen`:
the committed `Cargo.lock` and the dependency cache are required, so the nested
build neither resolves nor reaches the index while it holds the package-cache
lock. The CI job runs `cargo fetch --locked` after `setup-rust` and before the
boundary manifest gate, lint and the coverage run, which fails the job if the
lock and the cache disagree (the earlier formatting step runs `cargo fmt`,
which does not touch the lock). Run `cargo fetch --locked` once before running
the e2e tests offline.

Some tests start a child `cargo` or `rustc` of their own: the `weaver-docs-gate`
`load_manifest` binary runs the renderer example through `cargo`; the
`compile_time` binaries (`weaver-config`, `weaver-docs-gate`, `weaver-plugins`
and `weaverd`, each with its own warm-up script) build fixtures; and
`crates/weaver-cli/tests/compact_build_gate/main.rs` copies the workspace under
`target/tmp` and runs `cargo check --locked --offline -p weaver-cli` in a fresh
isolated `CARGO_TARGET_DIR`. Run beside each other they contend for Cargo's
package-cache and build-directory locks, and a cold build then looks like a
hang. `.config/nextest.toml` therefore puts those binaries in the
`nested-cargo-builds` test group, which runs one test at a time, and gives them
a longer allowance than the default:

- The default profile warns after 60 seconds and terminates a test after 180
  seconds (three periods), and the whole run after 35 minutes. Every coverage
  step sets `cargo-wait-timeout` explicitly: 3,100 seconds on the test-running
  steps, sized above the 35-minute whole-run timeout plus nextest's 10-second
  grace period, a 60-second safety margin, a 600-second cold build and a
  300-second report phase (3,070 seconds required), and 1,800 seconds on the
  build-only warm-up. The coverage jobs' 50- and 75-minute ceilings sit above
  their watchdog windows, the recorded outside work or allowance, and the
  shared-actions fifteen-minute safety margin, so nextest or the watchdog
  reports an overrun before the job is cancelled.
- The `nested-cargo-builds` group terminates after 600 seconds (five 120-second
  periods). On CI the slowest trybuild and renderer tests took 26, 39 and 85
  seconds; an instrumented from-scratch build is slower. `compact_build_gate`
  has its own override in the same group with fifteen 120-second periods (1,800
  seconds): it took 93.5 seconds on CI with a warm compiler cache and 1,408
  seconds locally under shared admission contention. Only the build-gate test
  uses `verify_skill_refusals` and `builder_with_claim` to replace empty inputs
  in the copied builder. It checks refusal before either output and restores
  the source for a clean build. The test bounds all nested checks and setup
  with a 29-minute deadline inside that allowance and uses a dedicated process
  group per Unix command. The build-gate runner creates commands through
  `process_tree::nested_command` so its watchdog can kill the group when
  nextest terminates the test and closes the control pipe. On other platforms
  the runner stops the direct child. Output waits are bounded on all platforms.

The end-to-end binaries can also run `cargo build` to find the `weaver` binary,
but only when it is missing and at most once per process, so they stay in the
default pool. nextest runs each case in its own process, so on a clean tree a
narrowed run such as `cargo nextest run -p weaver-e2e` could start several
fallback builds that contend for Cargo's locks. Build the binary first with
`cargo build -p weaver-cli --bin weaver`; the workspace-wide `make test` run
builds it with the other targets before any test starts.
`tests/workflow_contracts/nextest_config_test.py` reads the file with `tomllib`
and checks the group, the override and the timeouts; it starts no `cargo`. The
Concordat `nested-cargo-nextest` rule (NC-004, NC-005) holds the same property
from outside. A new test binary that starts a compiler needs an entry in the
override's `filter`, which puts it in the serial group. If its nested or
trybuild build directory survives across invocations, it also needs a warm-up:

- Add a `[scripts.setup.warm-…]` script that runs it with
  `cargo test --frozen --all-features -p <package> --test <binary>`, and a
  `[[profile.default.scripts]]` rule whose `filter` selects that binary with
  `binary_id(=<package>::<binary>)`, which the Concordat reader can follow
  where it cannot follow an intersection. The script pays for the nested or
  trybuild build once, before any selected test starts, so the timed body finds
  it built.
- `compact_build_gate` is the exception: every execution creates and removes
  its own fresh isolated target, so a warm-up execution cannot prepare the
  timed run's target and would only repeat the cold build. It therefore has no
  setup script; its 1,800-second override allowance bounds its cold build
  directly.

Each warm-up script has its own allowance of 300 seconds per period and
terminates after three periods. A test in a warm-up that fails makes its script
fail, and nextest then runs none of the tests that script serves and reports
the failing test's own output. Each rule selects one binary, so a run that
selects only some of these tests warms only those, and an unrelated failing
binary cannot stop them. The isolation is between binaries, not between test
cases: `cargo test --test <binary>` runs every non-ignored case in its binary,
so a failing case in a binary blocks a run filtered to another case of the same
binary. Every script uses `--frozen`, so it never resolves or touches the
registry; run `cargo fetch --locked` first on a clean tree. The `weaver-binary`
script builds `weaver` with the flags of `make test`, and must keep them in
step with it, or it overwrites `target/debug/weaver` with a binary that lacks
the features the snapshots need.

## 4 Workspace lint policy

The workspace lint tables include Rust and Clippy rules, but Cargo applies them
to a package only when its manifest opts in with

```toml
[lints]
workspace = true
```

That setting brings in the full workspace Clippy policy, including
`clippy::missing_docs_in_private_items`, and the Rust rules, including
`missing_docs`. A member without the opt-in is silently exempt from all of it,
so the opt-in is the whole enforcement mechanism.

Every workspace member carries the opt-in.
`crates/weaver-cli/tests/missing_docs_policy.rs` reads each member manifest,
checks that the workspace table still denies `missing_docs`, and uses
`trybuild` fixtures to pin the accepted and rejected `missing_docs`
diagnostics. The list of manifests mirrors the workspace `members` array, so
adding a member means adding it to that test as well.

Do not reintroduce a crate-local `[lints.rust]` or `[lints.clippy]` table in a
member manifest. Cargo refuses to combine one with the opt-in, and a member
that drops the opt-in to keep a local table falls outside the policy entirely.

### 4.1 Effective level of each table entry

Cargo passes table entries to the compiler as command-line flags, so a `deny`
in the table behaves exactly like `-D <lint>` and a later `-D warnings` cannot
relax it. Two entries deserve a note because their enforcement is easy to
misread:

- `clippy::disallowed_methods` denies the methods listed under
  `disallowed-methods` in `clippy.toml`, which names
  `std::env::{set_var, remove_var, set_current_dir}`. The lint is
  warn-by-default once that list exists, but the explicit `deny` is what pins
  the policy here, so deleting the list and the table entry has to be a
  deliberate act.
- `clippy::missing_assert_message` denies `assert!`, `assert_eq!` and
  `debug_assert*` calls that carry no message. It applies to test bodies too,
  so a new assertion needs a message wherever it lives, not only in production
  code.

Cognitive complexity is no longer a Clippy table entry. `dylint.toml` opts in
to the experimental `macro_aware_cognitive_complexity` lint at
`max_complexity = 9`, which skips the branching a macro generated; Clippy's
`cognitive_complexity` cannot see inside one. Whitaker loads it through
`make lint`, so the ceiling still binds every target.

### 4.2 `unsafe_code` is `deny`, not §13's `forbid`

The training baseline specifies `unsafe_code = "forbid"`. Weaver uses `deny`,
with one item-scoped, reasoned `#[expect(unsafe_code)]` in
`crates/weaver-sandbox/src/env_guard.rs`.

The reason is a dependency limitation, not a preference. `birdcage` 0.8.1
strips the parent process environment before forking and exposes only
`restrict_env_variables`; it has no per-child environment API, so the sandbox's
guard can only undo the stripping by mutating its own process environment.
`set_var` and `remove_var` are unsafe on this toolchain because a process-wide
mutation races concurrent readers. `forbid` cannot be overridden by an
`#[expect]`, so `forbid` would forbid the workspace from building its sandbox
at all.

`deny` keeps the rule enforceable everywhere else: any new `unsafe` block fails
`make lint`, and the single exception is visible in the file it applies to,
with its reason. Every other crate in the workspace is `unsafe`-free, and
`crates/weaver-cli`'s descriptor transfer, signal delivery and effective-UID
probes use safe APIs (`socket2`, `rustix`) rather than raw `libc` calls. If a
future `birdcage` release accepts a per-child environment, the exception can be
deleted and this section reduced to `forbid`.

### 4.3 Pinning `const` on public accessors

Cargo cannot express "this accessor must stay a `const fn`", so the crates that
promise it pin the property with a compile-time witness: a `const fn` wrapper
whose body calls the accessor. Rust rejects a non-`const` call from inside a
`const fn` body, so the wrapper stops compiling the moment the accessor loses
`const`. The wrappers are exercised from an ordinary test, because the
workspace's warnings-as-errors gate rejects dead code.

- `crates/weaver-config/tests/const_api.rs` covers `Config`'s accessors.
- `crates/weaver-sandbox/tests/const_api.rs` covers `SandboxProfile` and
  `NetworkPolicy`.
- `crates/weaver-lsp-host/tests/const_api.rs` covers the public
  `weaver-lsp-host` accessors.
- `crates/weaver-lsp-host/src/tests/const_api.rs` covers the items only the
  crate can name: the `pub(crate)` `LspHostError` constructors and the private
  `CapabilitySummary` fields. An integration test cannot call either.

Prefer this witness over a `trybuild` fixture when the property is const-ness
alone. A fixture costs a nested `cargo` build that must be serialized against
the other compiler-starting tests, and it asserts on rendered diagnostics that
move with the compiler; the witness costs one line and fails on the same edit.

`weaver-sandbox` splits its remaining tests by what they need.
`crates/weaver-sandbox/src/unit_tests.rs` holds the cases that neither spawn a
process nor read the environment (profile policy and the spawn preflight, using
the `cfg(test)` thread-counter hook).
`crates/weaver-sandbox/tests/sandbox_process.rs` holds the process-level cases.
`Sandbox::spawn` needs a single-threaded process and `birdcage` rewrites that
process's environment, so the target has its own `main` (`harness = false`) and
runs each case in a child copy of the binary, started at `/` with
`Command::env` and `Command::current_dir`.

The target holds no case that runs a dynamically linked program (`cat` or
`env`) inside the sandbox, because no host available to the project can run
one: on a merged-`/usr` host the new root lacks the `/lib64` interpreter
symlink, so `execve` fails with ENOENT, and on a host that forbids unprivileged
user namespaces (hosted Ubuntu images) every sandboxed start fails with EPERM.
Real exec coverage belongs with the runtime-mapping and runner-routing work.
The environment restoration case spawns `/bin/true` but does not check whether
it executes successfully: it passes only when the spawn call succeeded and the
environment came back unchanged, and it fails with "restoration was not
verified" when `birdcage` cannot activate (a denied namespace, say), because
the runner has no outcome between pass and fail.

### 4.4 Environment access and injection seams

Process environment reads go through an injected `mockable::Env` reader, never
through `std::env` directly. The workspace's eventual ban on ambient
environment access can only be enforced once every call-site takes its reader
as a parameter, so the seam is what makes the lint policy expressible at all.

**Ownership boundary.** A function that needs an environment value takes
`env: &impl Env` and reads what it needs. Composition boundaries — `main`,
`run_daemon`, `default_runtime`, the lifecycle controller and the build scripts
— construct `mockable::DefaultEnv` once and pass a reference down. Nothing
below a composition boundary reaches for the process environment itself.

**Accessor choice follows the data shape, not convenience.**

| Accessor    | Returns                    | Use when                                                                             |
| ----------- | -------------------------- | ------------------------------------------------------------------------------------ |
| `string`    | `Option<String>`           | the value must be UTF-8, and absence and non-Unicode are the same answer             |
| `os_string` | `Option<OsString>`         | a path or binary name that must survive non-Unicode values, such as `WEAVERD_BIN`    |
| `path_buf`  | `Option<PathBuf>`          | the value is a path and nothing else                                                 |
| `raw`       | `Result<String, VarError>` | absence and non-Unicode must stay distinguishable, as in `weaverd`'s `OUT_DIR` probe |

Choosing `string` for a value that is legitimately an OS string silently
discards a non-Unicode value and falls back to a default; choosing `raw` where
`string` suffices adds a match for no benefit.

**Tests inject instead of mutating.** Use `mockable::MockEnv` with `expect_*`
and `returning` to fix one outcome per test, rather than reading the ambient
environment and accepting either branch. `MockEnv` lives behind the crate's
`mock` feature, so it belongs in `dev-dependencies`. Direct
`std::env::{set_var, remove_var, set_current_dir}` in tests is forbidden: it
mutates shared process state and races other tests in the same binary. The
three methods are listed under `disallowed-methods` in `clippy.toml`, so
`make lint` rejects a call; pass a directory in, or use `Command::env` and
`Command::current_dir` to confine a change to a child process.

**Build scripts follow the same rule.** `weaver-cli/build.rs`,
`weaverd/build.rs` and `weaver-build-util` take their reader as a parameter for
the same reason; a ban that exempted build scripts would leave the largest
ambient reads in the tree untouched.

The one deliberate exception is `crates/weaver-sandbox/src/env_guard.rs`, which
snapshots and restores the parent environment around `birdcage`'s own
environment stripping. It calls `unsafe { env::set_var / env::remove_var }`
because `birdcage` 0.8.1 mutates the parent process environment before forking
and offers no per-child environment API. Any replacement for that guard has to
change the sandbox API, not the call-site. Its two calls carry item-scoped
`#[expect(clippy::disallowed_methods, reason = ...)]` and
`#[expect(unsafe_code, reason = ...)]` attributes — see §4.2 for why the
workspace denies rather than forbids `unsafe_code` — so any other call, and any
other `unsafe` block, still fails the lint.

The process-level sandbox tests no longer sit near that exception:
`crates/weaver-sandbox/tests/sandbox_process.rs` runs each case in a child copy
of the binary, so `Command::env` and `Command::current_dir` replace every
`set_var` the old undeclared `src/tests/` tree used. The guard's two calls are
the only process-wide environment mutations left in the workspace.

## 5 Workflow pins and Dependabot

Dependabot checks both ecosystems (`github-actions` and `cargo`) daily. The
schedule does not guarantee a pull request each day: cooldown settings can
delay eligible updates, and the limit of five open pull requests can defer
additional version-update pull requests. Within each ecosystem, one catch-all
group covers minor and patch updates. Major updates arrive in their own pull
requests unless they match an unrestricted group, such as the Cargo
`rstest-bdd` group or the GitHub Actions `shared-actions` group, which can
group them. The `rstest-bdd` crates release in lockstep and one bumped alone
does not build, so the `cargo` entry also has a narrow `rstest-bdd` group,
which must precede the catch-all because Dependabot uses the first group that
matches. The `github-actions` entry also has a narrow `shared-actions` group
(`leynos/shared-actions*`, no `update-types`) ahead of its catch-all: a bump of
a shared-actions pin moves one commit SHA to another and has no semver level,
so the typed catch-all never takes it. Keep the schedule, the single catch-all
group and these two exceptions when changing `.github/dependabot.yml`.

Dependabot owns the upgrade of GitHub Actions and reusable workflows, including
calls into `leynos/shared-actions`. Contract tests that assert a caller's exact
commit SHA create a lockstep dependency: every time Dependabot opens a bump PR,
the test fails until a human edits the pinned constant to match. That defeats
the purpose of automated dependency updates and turns a routine bump into a
manual chore.

Contract tests may still verify the *shape* of a reusable-workflow caller. They
must not verify the specific SHA value.

- Do assert the workflow references the correct reusable workflow path.
- Do assert the ref is pinned to a full 40-character commit SHA, not a
  mutable branch such as `main` or `rolling`.
- Do assert the expected `on:` triggers, least-privilege `permissions:`, and
  the inputs the caller relies on.
- Do not hard-code the current SHA value as an expected string. Match it with
  a pattern instead.
- Do not fail a test purely because Dependabot bumped the pinned SHA.

```python
import re

SHA_RE = re.compile(r"^[0-9a-f]{40}$")

def test_uses_pinned_full_sha(caller_step):
    ref = caller_step["uses"].split("@")[-1]
    assert SHA_RE.match(ref), f"expected a 40-hex commit SHA, got {ref!r}"
```

If a workflow's behaviour genuinely depends on a feature only present from a
particular commit onwards, express that as a comment or a changelog note, not
as a test assertion on the SHA string.

## 6 Mutation-testing workflow contract tests

This repository runs scheduled, informational mutation testing through a thin
caller workflow,
[`.github/workflows/mutation-testing.yml`](../.github/workflows/mutation-testing.yml),
which delegates to the shared reusable workflow
`leynos/shared-actions/.github/workflows/mutation-cargo.yml`. The heavy lifting
— running `cargo-mutants`, sharding, and summarizing survivors — lives in
`shared-actions`; this repository carries only declarative configuration. The
run is **informational only**: it never gates a pull request. Survivors are
reported through the job summary and downloadable artefacts so they can be
triaged into tests, not enforced as a blocking check.

The workflow runs in two modes. A **daily schedule** fires a change-scoped run
that mutates only the source files touched within the detection window, so
quiet days are cheap no-ops. A **manual dispatch** (the Actions "Run workflow"
control) mutates the whole workspace, fanned out across shards; select a branch
in that control to exercise a feature branch.

The caller passes a small set of configuration inputs, each carrying intent:

- `paths` — comma-separated change-detection path prefixes used to match files
  under those directories; here `crates/`, because every workspace crate lives
  under that directory and there is no root `src/`.
- `exclude-globs` — test infrastructure whose surviving mutants are noise
  rather than genuine test gaps: the end-to-end harness crate (`weaver-e2e`),
  the proc-macro fixture helpers (`weaver-test-macros`), and the feature-gated
  `test_support` modules in `sempai-core` and `weaver-plugins`.
- `extra-args` — `--all-features --test-workspace=true`, so the mutation run
  matches the CI baseline (`make test` runs `--all-features` across the whole
  workspace): feature-gated code is exercised, and each crate's mutants also
  face the dependent crates' tests, avoiding false survivors in crates that are
  only covered by a sibling crate's suite.

The `uses:` reference pins the shared workflow to a full 40-character commit
SHA rather than a branch or tag, so a force-push upstream cannot silently
change what runs here. The contract test asserts only that the pin is a full
commit SHA, not a particular value, so Dependabot bumps it automatically
without any accompanying test edit, per the shape-only policy described above.

When a scheduled run fails, the `report-failure` job opens an issue that links
to the run. Later scheduled failures add a comment to that issue while it stays
open; once it is closed, the next failure opens a new one. Manual runs do not
report. Survivors do not fail the run, so an issue means that the run itself
broke, for example in the unmutated baseline.

Because the caller is configuration rather than code, a contract test in
`tests/workflow_contracts/mutation_testing_test.py` pins the shape it must
uphold, failing the pull request when the caller drifts — repointing the pin at
a branch, widening the token scope, or dropping a configuration input — rather
than letting the breakage surface only in a scheduled run. Run it locally with
`make test-workflow-contracts`. The test validates:

- the `uses:` reference targets `mutation-cargo.yml` pinned to a full commit
  SHA;
- the `with:` block is exactly the expected configuration (the workspace
  path, scaffolding excludes, and feature-baseline arguments above);
- job permissions are least-privilege (`contents: read`, `id-token: write`)
  and the workflow-level default token scope is empty;
- `concurrency` serializes runs per ref without cancelling one in progress;
  and
- the triggers keep the daily schedule and a plain `workflow_dispatch` with
  no legacy branch input.

## 7 GitHub Actions runner placement

Each lane sits where the kind of work decides. Every Linux lane runs on
Ubicloud, at a size its own workload decides, with three exceptions:
`coverage-main.yml`'s `coverage-upload` and `mutation-testing.yml`'s
`report-failure`, which are GitHub-hosted, and the release dry run, which runs
the `metadata` job and both Linux legs on `ubuntu-latest` for every trigger
except a tag push. What else stays GitHub-hosted is the macOS build, which
needs hardware Ubicloud do not offer, and the FreeBSD leg, which is switched
off and so has nothing to measure; there, public-repository minutes are free.

The dry run moved to hosted runners because this repository is public, so
hosted minutes are free, and the queue tail risk is accepted. A tag push keeps
`ubicloud-standard-2`, and both Linux legs keep the cross build, so the dry run
still rehearses the tag build. The measurements in 7.1 are the basis for the
earlier placement of those lanes on Ubicloud.

| Workflow                | Job                 | Trigger                | Runner                                                    | Ceiling  |
| ----------------------- | ------------------- | ---------------------- | --------------------------------------------------------- | -------- |
| `ci.yml`                | `build-test`        | pull request, dispatch | `ubicloud-standard-4`                                     | 75 min   |
| `coverage-main.yml`     | `coverage-upload`   | push, dispatch         | `ubuntu-latest`                                           | 75 min   |
| `coverage-main.yml`     | `coverage-baseline` | push, dispatch         | `ubicloud-standard-2`                                     | 15 min   |
| `coverage-main.yml`     | `coverage-warmup`   | push, dispatch         | `ubicloud-standard-2`                                     | 50 min   |
| `release.yml`           | `metadata`          | tag push, dry run      | tag push: `ubicloud-standard-2`; dry run: `ubuntu-latest` | 10 min   |
| `release.yml`           | `release`           | tag push               | `ubicloud-standard-2`                                     | 15 min   |
| `release.yml`           | `build-linux`       | tag push, dry run      | tag push: `ubicloud-standard-2`; dry run: `ubuntu-latest` | callee's |
| `release.yml`           | `build-freebsd`     | tag push, dry run      | `ubuntu-latest`                                           | callee's |
| `release.yml`           | `build-macos`       | tag push, dry run      | `macos-15`                                                | callee's |
| `build-and-package.yml` | `build`             | called                 | caller's choice                                           | 30 min   |

*Table 1: Where each lane runs, and what bounds it.*

`mutation-testing.yml`, `dependabot-automerge.yml`, and `release-dry-run.yml`
declare no runner and pass none, so their callees place them.

### 7.1 Why these lanes, and what the measurements were

Queue against work, from the last green run of each workflow on 2026-09-16:

| Lane                  | Queue  | Work  |
| --------------------- | ------ | ----- |
| `build-test`          | 435 s  | 938 s |
| `coverage-upload`     | 691 s  | 174 s |
| `metadata`            | 96 s   | 14 s  |
| `build-linux` amd64   | 1782 s | 198 s |
| `build-linux` arm64   | 1442 s | 219 s |
| `build-macos` x86\_64 | 656 s  | 343 s |
| `build-macos` arm64   | 176 s  | 305 s |

*Table 2: What each lane waited, and what it then did.*

The release build matrix is the surprise in that table, and it is easy to miss
from the workflow's name: `release-dry-run.yml` calls `release.yml` on every
pull request, so those jobs are pull-request lanes. The two Linux legs waited
half an hour and twenty-four minutes to do about three and a half minutes of
work each, which was the largest single block of developer waiting in the
repository.

`build-macos` stays on `macos-15` because a macOS build needs a macOS runner
and Ubicloud offer none. `build-freebsd` stays on `ubuntu-latest` for a
different reason: it is switched off by the `ENABLE_FREEBSD_RELEASE_BUILDS`
repository variable and has never run, so there is nothing to measure, nothing
to speed up, and no way to observe that a move worked. Moving it would be a
change to dead code. It stays where it is, so staying put reads as a decision,
and it moves when somebody re-enables the leg and can watch it run.

### 7.2 Sizes

`ubicloud-standard-4` for anything that compiles the workspace on the critical
path, and `ubicloud-standard-2` for the rest, including the `build-linux`
release builds on a tag push, which are short. A dry run builds both Linux legs
on `ubuntu-latest` instead, and no job in it waits on them (the `release` job
needs them only on a tag push). Ubicloud's four vCPU are 1.5 to 2 times slower
than a GitHub public runner's four for Rust compilation, measured on wireframe,
so two vCPU would roughly triple a lane that already takes a quarter of an hour.

`coverage-main.yml` is split three ways. `coverage-upload`, which measures and
uploads, is GitHub-hosted (four vCPU, no compiler cache), because its whole
cost is compiling and running the suite and Ubicloud minutes are the scarce
ones. `coverage-baseline` saves the ratchet baseline on Ubicloud, where
`ci.yml`'s ratchet reads it: the hosted job sets `publish-baseline: never` and
hands the figure over as an artefact. `coverage-warmup` compiles the
instrumented tests build-only on `ubicloud-standard-2`, so main's Ubicloud
compiler cache stays warm for pull requests. The paragraphs below describe the
trybuild margin, which held on the smaller shape and holds a fortiori on the
hosted four vCPU.

What the ratchet fails depends on the baseline. With a baseline above the 85%
floor, a pull request fails only when coverage falls below 85%, and a drop of
more than one point warns. A baseline at or below 85% is ratcheted: coverage
more than one point under it fails the pull request.

On a cache miss, the publisher reads the committed baseline at the workflow
commit through the GitHub API using `contents: read`. It needs no checkout. A
failed CodeScene upload still blocks publication. The shared
[CV-005 wiring decision](https://github.com/leynos/shared-actions/issues/681)
requires the upload to consume the report in the job that generated it.

The measuring lane was the one compile-heavy lane on the smaller shape, and
that was a computed margin rather than an oversight. The workspace has four
trybuild cases which spawn their own cargo builds:
`public_api_contracts_compile` in `weaver-config` and in `weaver-docs-gate`, and
`test_support_exports_compile_downstream` in `weaver-plugins` and in
`weaverd`. The two older cases took 20.5 and 25.4 seconds of a 50.3-second
suite on four vCPU. nextest terminates a test after three 60-second periods by
default, and those cases then sat under half that kill. An instrumented
trybuild build grows with the downstream crate's dependency tree rather than
with the fixture. On 2026-10-31 the `weaver-config` case exceeded the default
kill on the developer lane once the fixture grew to cover the generated
metadata: its instrumented build alone took almost two minutes, and the fixture
then ran past the remaining budget. `.config/nextest.toml` therefore allows
five 120-second periods for the `compile_time` binaries alone. That budget fits
a from-scratch instrumented build and still terminates a hung test inside the
job timeout. The `weaverd` case instruments the largest dependency tree of the
four, so it is the one to watch if that budget is ever tightened. It is not a
general deadline increase: the remedy for a slow lane stays
`ubicloud-standard-4`, not a longer deadline for every test. Nobody waits on
the main coverage lane, which is why a slower runner was acceptable there.

### 7.3 The fork fallback

A pull request from a fork cannot obtain an Ubicloud runner, so every lane that
meets forks falls back to a GitHub-hosted runner for forks and for pull
requests Dependabot opened, and for nothing else. The release dry run is the
exception: it runs hosted for every trigger except a tag push, so it needs no
fork guard (see the end of this section). Hosted minutes cost nothing on a
public repository and Dependabot opens many pull requests, which therefore
build cold on the hosted pool. The guard tests the pull request's author, not
`github.actor`, because the actor is whoever triggered the run, so a person
pushing to a Dependabot branch would flip the runner:

```yaml
runs-on: >-
  ${{ (github.event.pull_request.head.repo.fork
  || github.event.pull_request.user.login == 'dependabot[bot]')
  && 'ubuntu-latest' || 'ubicloud-standard-4' }}
```

The shared build job takes its runner from its caller's `runner` input. For the
Linux legs, `release.yml` fills that input with an expression that chooses on
the event, not with the fork guard shown here, which `ci.yml` carries.

The continuation line sits at the same indent as the line above it. A
more-indented continuation in a folded scalar keeps its line break, putting a
newline inside the expression; GitHub evaluates the broken value and the job
runs, so a green run is not evidence that the scalar is well-formed.

One lane carries it: `ci.yml`'s `build-test`. `release.yml`'s `metadata` and
`build-linux` used to carry it, because the dry run puts them on pull requests.
They now choose on the event instead: a tag push, the real release, takes
`ubicloud-standard-2`, and every other trigger runs hosted, both Linux legs on
`ubuntu-latest` with the same cross build, so the dry run still rehearses the
tag build. The dry-run jobs are not required checks. `release.yml`'s `release`
job needs no guard, because it is gated on `should_publish` and is skipped on
every dry run, and `coverage-upload` does not, because neither push nor
dispatch carries a pull request. A constant guard would read as a decision
nobody made.

For `build-linux` the expression goes in the caller's `with:` block rather than
on a `runs-on` line, because `build-and-package.yml` takes its runner as a
`workflow_call` input.

### 7.4 Ceilings

A per-minute runner bills until something stops it, so GitHub's six-hour
default is the expensive failure mode. A ceiling close to the measured work is
the other one, because it cancels the run at the moment an overrun becomes
interesting and discards the log that would explain it.

Most ceilings above are measured. The three jobs that run `generate-coverage`
add their cargo watchdog windows, the recorded outside work or allowance and
the shared-actions fifteen-minute margin, as section 3.3 records. The `release`
job is a judgement because it is skipped on every dry run, and says so in the
workflow.

The three release build legs carry no ceiling of their own, and cannot: GitHub
rejects `timeout-minutes` on a job with `uses:`. What bounds them is
`build-and-package.yml`'s own ceiling, one number for all three platforms
because there is one job there and not three, sized for the slowest leg.

### 7.5 No placement contract

Runner labels are not pinned by a test. A table of per-job labels and a
totality test over it only restated the workflow, and failed on every
deliberate change. What stays checked is behaviour: `.github/actionlint.yaml`
registers every non-hosted label the workflows use, and actionlint rejects an
unknown label written as a literal `runs-on` value or supplied by a matrix
value in the same job. It does not see a label passed through an expression
such as a reusable-workflow `runner` input, so a new label of that kind must be
registered by hand.

## 8 Where CodeScene may appear

The CodeScene command-line tool is installed from a URL at job time and is not
pinned to a version this repository chose: the shared action selects the
archive from a committed manifest and verifies its digest, so the artefact is
pinned, but what that artefact talks to is not. The tool calls CodeScene's API
and refuses to run when the answer changes shape, and that has happened twice.
Its output format moved, and more recently thirteen projects stopped returning
a gates configuration at all, so the changed-line gate fails with "received
project-config isn't valid" for a reason no change in the repository could have
caused.

So the tool runs in exactly one place: `coverage-main.yml`, on push to main or
on manual dispatch. A failure there delays a coverage report. It cannot block a
merge.

A pull-request lane may still generate coverage, because the ratchet is
repository-owned and runs offline with no network dependency. What it may not
do is any of these six, each of which fails the shared CV-005 contract library,
run by `make test-workflow-contracts`:

| Forbidden in a pull-request lane               | Why it is read                                     |
| ---------------------------------------------- | -------------------------------------------------- |
| a step or job whose `uses:` names CodeScene    | the obvious form                                   |
| a `run:` step invoking `cs-coverage`           | the same hazard with no action to notice           |
| `CS_ACCESS_TOKEN` at any scope                 | a lane holding the token is one line from using it |
| `codescene.io` anywhere                        | `curl` needs neither the action nor the tool       |
| `secrets: inherit` on any call                 | forwards the token unnamed, and every other secret |
| a call to this repository's workflow by `@ref` | runs a revision the contract has not read          |

*Table 3: What the shared CV-005 contract refuses in a pull-request lane.*

The third row is what makes the shared contract worth having. Deleting the step
but leaving the token in the job environment looks clean in a diff and leaves
the hazard in place, so the whole document is walked for the name rather than
the three scopes that are meant to carry it: a `run` body, an action input, an
`env` value under any key and a named `secrets:` forwarding are all found. The
fifth row closes the one route the walk cannot see, since `secrets: inherit`
names nothing, so it is refused wherever it points, including at a workflow in
this repository: a called workflow has `GITHUB_TOKEN` without being forwarded
it, and `release-dry-run.yml` forwards no secret.

The shared CV-005 contract also guards the other direction. Without it the rule
could be satisfied by deleting coverage reporting altogether, which is
compliance by amputation, so the publisher is asserted to exist, to have
exactly its reviewed triggers, not to be startable by a pull request, and to
state `mode: upload` rather than inherit it. The trigger set is compared whole:
a `pull_request` added beside `push` would make the publisher a pull-request
lane, and any other addition or removal changes what it is for unreviewed.
Stating the mode means the publisher cannot quietly become the pull-request
check gate.

The shared contract asserts two further properties of the publisher, both of
which fail silently rather than loudly.

The upload step's condition names `github.ref == 'refs/heads/main'` as well as
the token. `workflow_dispatch` can be run from any branch, and CodeScene
accepts an upload for the analysed branch whatever the payload came from, so
without the ref test a dispatch from a feature branch publishes that branch's
coverage as the trunk's and drags the ratchet baseline with it. The comparison
is to the full ref, not a suffix: a branch named `not-main` ends in `main`.

The token is bound in no `env` anywhere in `coverage-main.yml`. A step with id
`codescene-token` runs exactly one command, with no `if:`:

```sh
echo "available=${{ secrets.CS_ACCESS_TOKEN != '' }}" >> "$GITHUB_OUTPUT"
```

The expression is evaluated to `true` or `false` before the shell runs, so the
step writes the answer without holding the token, and the upload's condition,
`steps.codescene-token.outputs.available == 'true' && github.ref == 'refs/heads/main'`,
reads that output. The upload passes
`access-token: ${{ secrets.CS_ACCESS_TOKEN }}` directly: the uploader is a
composite action that hands its step's `env` to nested artefact and cache
steps, and a job-scoped token would be readable by the tests that generate
coverage, which a dispatch can run from any branch before the ref guard is
reached. The earlier shape, a guard on `env.CS_ACCESS_TOKEN != ''`, passes with
its binding deleted, and the upload then skips forever with nothing failing.
The shared contract pins the command, its lack of a condition and of an `env`,
its position before the upload, and the input, and refuses the token in any
`env` on the job.

Dependabot's automerge merges with the workflow's `GITHUB_TOKEN`, and a push
made that way starts no workflow, so an automerged dependency bump never runs
the publisher: a known exception, tracked in shared-actions issue #518. A
dispatch that replaces a pending push run in the concurrency group uploads the
dispatched commit's coverage, which leaves the baseline one commit behind the
trunk until the next push; the same issue tracks it.

The publisher declares a concurrency group keyed on the ref alone,
`coverage-main-${{ github.ref }}`, with `cancel-in-progress: false`; the
contract compares the group whole, so naming the event in it fails. Without a
group, two pushes in quick succession upload at once and the baseline is set by
whichever finishes last. With one, runs in the group never overlap, and a newer
trigger replaces an older pending run. That is all the group promises: GitHub
does not promise to start runs in trigger order, so no ordering of uploads by
commit is claimed. A manual "Re-run jobs" keeps its original `run_id`, so it
republishes that commit's coverage but replaces no baseline saved under a
run-keyed cache key. Cancelling would instead abandon a running upload and its
baseline write.

The upload condition is compared whole rather than searched for parts. A
containment test accepts this expression, which holds both halves and is true
on every branch, so it would pass the one expression it exists to refuse:

```yaml
if: (github.ref == 'refs/heads/main' || true) && (env.CS_ACCESS_TOKEN != '' || true)
```

Appending `|| github.event_name == 'workflow_dispatch'` is the same defeat in
another form: every conjunct is still present and all of them become optional.
The equality comparison refuses both, so no conjunct-splitting rule is needed.
The publisher's `push.branches` is pinned to `main` for a related reason: the
step's ref guard would still refuse the upload from elsewhere, but an
unrestricted trigger burns a runner on every branch push and leaves the two
protections disagreeing about what the workflow is for.

### 8.1 What must remain

Everything above forbids something, so all of it is satisfied by a repository
that measures no coverage at all. The shared contract says what must stay:
`ci.yml` is still started by `pull_request` and still runs `generate-coverage`
with `with-ratchet` and `publish-artefact: 'false'` (the ratchet reads the
report; nothing else does). That is where a reviewer's number comes from once
the CodeScene step is gone.

It also requires that step to carry no `if:` at all. Presence is not
reachability: `if: false` leaves the step in the file, where every other check
still sees it, and runs it never. A condition here would be a way to switch the
ratchet off while the diff looks untouched. If one is ever wanted, it is pinned
in the shared contract by value.

### 8.2 The pull-request lane is a closure, not a list

The prohibitions apply to every workflow a pull request can reach, not only to
those carrying a pull-request trigger. `release-dry-run.yml` is triggered by
`pull_request` and calls `release.yml`, which calls `build-and-package.yml`.
Reading only the roots would leave both outside every assertion while a pull
request still runs them.

The shared contract therefore follows `jobs.<id>.uses`, transitively, with a
visited set so that two reusable workflows calling each other cannot hang it. A
call is local when it resolves to a file directly under `.github/workflows/`
once its prefix is stripped. That is matched by shape rather than by a list of
spellings, with two prefixes stripped: `./`, the documented form, and `$/`.
Accepting a spelling GitHub might refuse only widens the set the prohibitions
run over; missing one GitHub accepts hides a workflow from all of them.

A local call with a ref, such as `./.github/workflows/release.yml@main` or
`$/.github/workflows/release.yml@main`, is not valid syntax: GitHub rejects it,
and it runs at no ref. The contract refuses it rather than reading it as local.
A qualified call to this repository's workflows
(`leynos/weaver/.github/workflows/release.yml@main`) is valid and runs at the
named ref, not at the pull request's head, so the file the closure would read
is not the file that runs, and the named revision could hold a CodeScene step
every clause passes over; it is refused rather than followed. No workflow here
uses the form; one that needs this repository's workflow calls it with `./`.
For the same reason `secrets: inherit` into such a call is refused like any
other.

References to other repositories are not followed: their content is not in this
tree. That is why `secrets: inherit` into one is refused outright rather than
traced.

A workflow declaring only `workflow_call` is the case this exists for. It has
no pull-request trigger, so a trigger-only reading never opens it, yet a
pull-request job that calls it with `secrets: inherit` hands it the token.

`pull_request_target`, `merge_group`, `workflow_run`, `pull_request_review`,
`pull_request_review_comment` and `issue_comment` count as pull-request
triggers here. `pull_request_target` runs on a pull request with write
permissions, which makes it more dangerous than `pull_request`, not less.
`merge_group` runs the checks a pull request needs to leave the merge queue, so
a red one blocks the merge. `workflow_run` runs after a pull-request workflow,
with the repository's secrets. A review, a review comment or a comment on the
pull request each start a workflow for it. `workflow_dispatch` does not count:
a dispatch is not a pull request, which is why the publisher may carry one.

### 8.3 How the readings are proved

`make test-workflow-contracts` runs `cv005-contracts check`, the shared
contract library in `leynos/shared-actions` (`packages/cv005-contracts`), from
a full commit named by `CV005_CONTRACTS_REF` in the Makefile, and then the
pytest contracts in `tests/workflow_contracts/`. A fix to the CodeScene rules
is therefore a pin bump. The target needs `uv`, which fetches the Python 3.13
the library runs under. The repository's only parameter is `repository` in
`.github/cv005.toml`. The library's own suite proves each rule refuses the
shape it exists to refuse, so this repository keeps no copy of the closure over
local calls, the secret and host readers, the call-by-`@ref` classifier or the
publisher's clauses. What stays here is `workflow_loader.py`, which loads every
workflow through a strict `SafeLoader` that refuses a duplicated mapping key,
because PyYAML otherwise keeps the last `runs-on` or `env` and says nothing,
and reads a `.YML` extension like `.yml`; the concurrency readers and their
tests read through it.

[`cv005_wiring_test.py`](../tests/workflow_contracts/cv005_wiring_test.py)
holds the local wiring: the pin is a full commit, the target runs the pinned
checker with `check --repository .` under Python 3.13, `.github/cv005.toml`
names this repository, `make all` includes the target, and CI runs it. The
decision is recorded in
[ADR 0013](adrs/adr-0013-adopt-the-shared-cv005-contract-library.md).

## 9 Cancelling superseded pull-request runs

Every push to a pull request starts a fresh run of each gate. The run already
in flight is answering a question about a commit nobody will merge, and left
alone it holds a runner until it finishes, so the branch pays twice for one
answer. Every workflow a pull request can start therefore carries a concurrency
block:

```yaml
concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
```

When there is no pull request the group falls back to `github.run_id`, so two
pushes to `main` or two dispatches never share a group. A shared ref group
would let a third run replace a still-pending second one, and that commit would
never get CI; two trunk runs overlapping is the cheaper risk, because
compiler-cache writes are content-addressed and a cache save of an existing key
is refused harmlessly (estate rule "PR-lane concurrency fallback").

Two halves matter, and each fails in a way nothing else would notice.

- **The group keys on the pull request.** A group built from
  `github.run_id` alone is unique to one run, so it matches no predecessor and
  cancels nothing while reading exactly like a concurrency control. A constant
  group is the opposite failure: every open pull request shares one queue, and
  the first push anywhere cancels the gates running everywhere else.
- **Cancellation is conditioned on the event.** A literal
  `cancel-in-progress: true` reads as the stricter setting and is a regression.
  A push to `main`, a schedule, and a dispatch have no successor waiting, and
  the run on `main` writes the warm cache and records the coverage that no
  later run repeats.

`pull_request_target` workflows are out of scope. They run against the base
repository to carry a token, and the one here, `dependabot-automerge.yml`,
merges Dependabot pull requests rather than building, so cancelling it
mid-flight is a hazard with no minutes to win.

### 9.1 The pull-request workflows

`ci.yml` and `release-dry-run.yml` carry the block above. The dry run calls
`release.yml` through `workflow_call`, and a called workflow evaluates its own
`release-${{ github.ref }}` group in the caller's context, where `github.ref` is
`refs/pull/<n>/merge`; the caller's block makes the superseded dry run itself
cancellable rather than leaving that to the callee.

## 10 The Ubicloud cache proxy

Ubicloud runs a cache proxy on the runner's private network, and the runner
exposes its URL and token to action steps only. A `run:` step, such as the one
that starts the sccache server, never sees them.
`export-ubicloud-cache-credentials` reads them where they are visible and
republishes them through the job environment.

It also clears `ACTIONS_CACHE_SERVICE_V2`. sccache's GitHub Actions backend
reads that variable to select the v2 cache service, and Ubicloud's proxy serves
v1, so leaving the runner's value in place sends every write to an endpoint the
proxy does not implement.

Omitting the step does not fail anything, which is why it needs a contract.
sccache falls through to GitHub's own cache endpoint from an Ubicloud runner,
so the symptom is a slower build and metered egress that nothing reports.

Every job here that compiles on a runner which can be Ubicloud declares the
step:

| Workflow                | Job               | Why the guard is needed                                           |
| ----------------------- | ----------------- | ----------------------------------------------------------------- |
| `ci.yml`                | `build-test`      | the fork arm is GitHub-hosted                                     |
| `coverage-main.yml`     | `coverage-upload` | push and dispatch only; hosted, so no guard is needed             |
| `build-and-package.yml` | `build`           | the runner is the caller's choice, and two of five legs are macOS |

*Table 3: Where the credentials step belongs.*

Two orderings are load-bearing and both are asserted by
`tests/workflow_contracts/ci_ubicloud_cache_test.py`.

The step comes before anything that configures sccache, because sccache reads
its cache configuration when its server starts and keeps it for that server's
life. Credentials published afterwards change nothing while looking correct.

The step carries `if: runner.environment == 'self-hosted'`. The action fails
closed on a GitHub-hosted runner rather than exporting that runner's endpoint
under Ubicloud's name, so an unguarded step turns the fork arm and the macOS
legs red. `runner.environment` is the runtime fact rather than a reading of the
label, it resolves to `self-hosted` on Ubicloud, and it keeps working when a
lane's label moves.

The step's reference is a full 40-character lowercase commit SHA. The step
handles the cache token, so a movable reference such as `@main` would let a
push to shared-actions change what runs with it, and the other assertions
compare the action without its reference.

Six ways to break this were applied alone and reverted: dropping the step from
each of the three lanes, widening the guard to always, swapping it for a label
test, and moving the step after the Rust setup. Four more repin it to `@main`,
to a short SHA, to an upper-case SHA and to a SHA with a suffix.

## 11 CI tool installs: Whitaker and Merman

CI installs its linting and rendering tools through pinned shared actions
instead of compiling them on every run:

- **Whitaker**, Weaver's external lint engine, comes from the
  `install-whitaker` action, pinned to a full commit SHA in
  `.github/workflows/ci.yml`. Its `cranelift: true` input provisions the
  backend Whitaker's own lint build uses; Weaver's development profile builds
  with LLVM. The action installs a digest-verified prebuilt installer and
  rolling lint suite, and fails in `ci-mode` rather than falling back to a
  source build. The suite follows Whitaker's default branch tip; the action
  revision and installer version are pinned, but the suite itself is not.
  `tests/workflow_contracts/tool_install_test.py` holds the caller to an
  installer release that can refuse that fallback (`--no-source-fallback`
  arrived in 0.2.9) and to the inputs that keep `ci-mode` on without pinning
  the suite.

  Whitaker also gates cognitive complexity. Clippy's `cognitive_complexity`
  scores code after macro expansion, so it counts branching a macro generated,
  and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
  `macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
  CodeScene's ceiling. `dylint.toml` opts in with
  `[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a
  finding by extracting named helpers, never by raising the threshold.
- **Merman**, the Mermaid renderer used by `make nixie`, comes from
  `install-nixie`. The action verifies Merman 0.7.0's release archive against
  its pinned checksum and installs Nixie 1.1.0 on Python 3.14, which that
  release requires.

Until September 2026 both tools were compiled on every run.
`cargo install merman-cli` built Merman from crates.io, a median 2.6 minutes,
and the former Whitaker step built its installer, cloned the source and
compiled the lint suite with Cranelift, a median 1.9 minutes: about a third of
`build-test`'s 13-minute median on a paid runner.

Prebuilt Whitaker libraries are published for the rolling suite tip. A new
Whitaker lint can therefore fail `make lint` without a Weaver change; the fix
belongs in the code it flags or upstream in Whitaker, rather than in a pinned
suite revision.

`tests/workflow_contracts/tool_install_test.py` prevents source installs from
returning: no workflow may run `cargo install` or clone Whitaker, and the
`build-test` job must provision Merman before `make nixie`. The separate
`whitaker_provisioning_test.py` contract holds the current Whitaker action,
Cranelift input and ordering in place.

The source-build matchers collapse only Bash backslash-newline pairs before
matching, preserving ordinary newlines as command boundaries. Bounded
Hypothesis properties compare both detectors with a reference model.

`make test-workflow-contracts` runs the shared CV-005 check and invokes
`pytest tests/workflow_contracts -q` through the vendored `scripts/uv_gate.py`
helper (`UV_GATE`, overridable), with `pytest==9.2.0`, `pyyaml==6.0.3` and
`hypothesis==6.155.2` on Python 3.13. The helper needs `python3` 3.9 or newer,
finds `uv` on `PATH`, selects the global uv cache and runs offline first with
at most one online attempt; a `uv` that reports only `Git operation failed` for
a source missing from the cache is not retried, so warm the cache once with
`uv tool run`. There is no `UV` override. Hypothesis generates the cases used
by the source-build properties.

## 12 Adding or renaming public commands

ADR 0007 makes the 0.1.0 public command surface resource-first and generated
from OrthoConfig-backed command metadata plus Weaver-owned semantic adapters.
Do not add new public command grammar by hand in `clap`, daemon routing, manual
pages, help text, and docs independently.

The [OrthoConfig consumer boundary matrix](orthoconfig-consumer-boundary.md) is
the source of truth for command-contract roadmap tasks. Before adding,
renaming, or reclassifying a public command task, update
`docs/orthoconfig-consumer-boundary.toml` and regenerate
`docs/orthoconfig-consumer-boundary.md` with:

```sh
cargo run -p weaver-docs-gate --example render_boundary_matrix -- \
  docs/orthoconfig-consumer-boundary.toml docs/orthoconfig-consumer-boundary.md
```

Use `consumes` only when the upstream OrthoConfig contract has shipped and the
row can name the release or pinned SHA in `shipped_in`. Use `wraps` for a
temporary Weaver adapter with a concrete removal gate, `pending` for an
upstream contract that is not decided or shipped yet, and `divergent` only when
ADR 0007 records the deliberate Weaver-owned divergence.

The CI workflow runs the boundary manifest gate as a named
`Boundary manifest gate` step before the wider coverage action. A failed
invariant emits a structured message shaped as:

```text
boundary_manifest_gate failure code=<stable-code>
message: <human-readable failure>
remediation: update docs/orthoconfig-consumer-boundary.toml, regenerate
docs/orthoconfig-consumer-boundary.md, then rerun cargo test -p weaver-docs-gate
```

Treat the `remediation` line as the recovery checklist. Update the TOML source
of truth first, regenerate the Markdown matrix with the command above, and rerun
`cargo test -p weaver-docs-gate --test boundary_manifest -- --nocapture`
locally when you need the same visible failure output that CI reports.

### 12.1 `weaver-docs-gate` boundary API

The private `weaver-docs-gate` workspace member owns the generated OrthoConfig
consumer boundary matrix and the referential-integrity checks that keep
command-contract roadmap tasks classified. The crate is intentionally a
developer tool, not a runtime dependency for `weaver` or `weaverd`.

The public library API exposes the domain types used by the manifest,
validation gate, and renderer. Those types deserialize directly from TOML with
the manifest spellings used in `docs/orthoconfig-consumer-boundary.toml`; empty
optional evidence strings deserialize as absent values so the checked-in
manifest stays explicit without carrying separate DTO translation code:

- `BoundaryState` is the four-state classification vocabulary: `consumes`,
  `wraps`, `pending`, and `divergent`. Use `as_str()` when diagnostics or
  generated text need the canonical manifest spelling.
- `UpstreamRole` names the kind of OrthoConfig contract a Weaver task consumes
  or waits for, such as `renderer`, `profile`, `delivery`, or
  `execution_ledger`.
- `UpstreamRef` pairs an upstream roadmap or design reference with an
  `UpstreamRole`.
- `BoundaryTask` is one classified Weaver roadmap task row. Its optional
  evidence fields are state-specific: `shipped_in` for `consumes`,
  `removal_gate` for `wraps`, `next_review_by` for `pending`, and `adr_anchor`
  for `divergent`.
- `BoundaryManifest` is the complete source-of-truth document. Its
  `managed_tasks` registry must match the ordered `tasks` rows so new
  command-contract roadmap items fail closed until explicitly classified.
- `BoundaryError` reports path-free manifest parser failures. Match it when a
  test or developer tool reads manifest bytes from an in-memory fixture, a
  network response, or another non-filesystem source.
- `BoundaryFileError` reports filesystem adapter failures. Match it when a
  tool must distinguish a missing file, invalid path, unreadable manifest file,
  or invalid boundary schema with file context.

Use `load_manifest(reader)` when the caller already owns manifest bytes. Use
`load_manifest_file(path)` when a tool needs the crate's capability-oriented
filesystem adapter to read `docs/orthoconfig-consumer-boundary.toml`. Use
`render_matrix(&manifest)` to produce the Markdown contents for
`docs/orthoconfig-consumer-boundary.md`. The renderer escapes table cells,
groups rows by roadmap phase, and sizes columns from the escaped cell content,
so callers should pass domain values rather than preformatted Markdown rows.

`load_manifest` and `load_manifest_file` emit `tracing` events on load
attempts, successes, and failures using the
`weaver_docs_gate::boundary_manifest` target. They also increment the
`weaver_docs_gate_boundary_manifest_load_total` counter with bounded `source`
and `outcome` labels. Libraries must not install a global subscriber or metrics
recorder; callers that need diagnostics should install those at the application
or CI harness boundary. Parser and file-adapter errors include the remediation
step used by the CI gate so local developer tools and test output point at the
same recovery path. The public Rustdoc for both load functions documents these
observable side effects; downstream callers that require silent parsing should
isolate calls behind their own adapter and install no subscriber or metrics
recorder.

The docs-gate test suite also treats the matrix regeneration example as an
externally observable interface. `tests/load_manifest.rs` covers the example's
success path and argument/error paths, `tests/support/boundary_properties.rs`
covers generated date and state/evidence invariants, and
`tests/compile_time.rs` uses `trybuild` to prove downstream callers can compile
against the exported API and error trait surface.

The crate also owns the shared loader for tested documentation examples.
`load_tested_examples` parses the `<!-- tested-example: <identifier> -->`
markers required by the documentation style guide. It fails closed on an
unmarked fence, an unterminated fence, a fence without a language identifier,
an empty or malformed marker, a marker that is not followed immediately by a
fence, or a duplicate identifier. User-facing documents should load their
examples through this function from a test rather than copying the commands
into fixtures. The `weaverd` `act refactor` suite is the reference integration,
and the
[provider migration guide](weaver-act-refactor-provider-migration-guide.md) is
the reference document. Keep guide-specific paths and command parsing in the
consuming crate (`refactor_helpers/provider_migration.rs`), not in the loader,
so the loader stays project-neutral. `weaverd` takes `weaver-docs-gate` as a
path dev-dependency so its tests can load the published guide; the crate
remains a developer tool, not a runtime dependency.

When adding or renaming a public command:

1. Update the OrthoConfig-backed command metadata or the Weaver semantic
   command-surface adapter, depending on whether the change is reusable
   command-contract machinery or Weaver-specific semantic behaviour.
2. Declare the capability ID the command exposes, or reuse an existing
   capability such as `definition.get`, `references.list`, `diagnostics.list`,
   `symbol.rename`, `symbol.move`, or `patch.apply`.
3. Provide localized human message IDs, copy-pasteable examples, and the human
   renderer layout hints needed for default output, `--plain`, colour control,
   and terminal-width fallbacks.
4. Provide JSON success and error schemas. Protocol identifiers, field names,
   schema versions, enum values, capability IDs, and exit classes are stable
   and non-localized.
5. Declare selector support, mutability, async behaviour, pagination bounds,
   profile interaction, delivery support, and feedback exposure.
6. Update or regenerate documentation snippets, `context --json`
   introspection, skill-manifest references, manpage inputs, shell completions,
   and tests from the same metadata.
7. Run the drift, vocabulary, renderer, JSON, bounded-output, capability, and
   example gates before merging the command change.

Provider names are not the ordinary public workflow. Commands should expose
semantic resources and capabilities, while Rope, rust-analyzer, Sempai,
Tree-sitter, Language Server Protocol (LSP) servers, and built-in helpers stay
behind deterministic provider routing. Provider names may appear in provenance,
diagnostics, `--verbose` output, policy, and expert overrides.

Sections below that document `observe`, `act`, `verify`, or `act refactor`
describe the current prototype implementation. They are useful for maintaining
shipped code, but they do not define the 0.1.0 public command contract.

## 13 Sempai overview

Sempai is Weaver's Semgrep-compatible query engine facade. It parses rule YAML,
normalizes supported search syntax into a canonical formula model, and prepares
per-language query plans for later execution.

## 14 Sempai query pipeline (prototype archive milestone 4.1.5)

- Canonical model (`sempai_core::formula`):
  - `Formula` enum: `Atom`, `Not`, `Inside`, `Anywhere`, `And`, `Or`
  - `Atom` enum: `Pattern`, `Regex`, `TreeSitterQuery`
  - `Decorated<T>` wrapper: `where_clauses`, `as_name`, `fix`, `span`
- Normalization (`crates/sempai/src/normalize.rs`):
  - Legacy syntax: `pattern*`, `patterns`, `pattern-either`,
    `pattern-not`, `pattern-not-inside`, `pattern-not-regex`, and
    `semgrep-internal-pattern-anywhere`
  - v2 `match` syntax: `pattern`, `regex`, `all`, `any`, `not`, `inside`,
    `anywhere`, and decorated metadata propagation
  - Special handling: `r2c-internal-project-depends-on` lowers to
    `(__NONEXISTENT_NODE__) @_dependency_check`
- Semantic validation (`crates/sempai/src/semantic_check/mod.rs`):
  - `InvalidNotInOr`
  - `MissingPositiveTermInAnd`
  - Diagnostic span selection: see Section 27 for the per-diagnostic rules
- Engine wiring (`crates/sempai/src/engine.rs`):
  - Parse -> validate modes -> normalize -> validate semantics -> compile
    per-language `QueryPlan`
  - `QueryPlan::formula()` exposure for tests and integration

The Sempai implementation keeps the raw and semantic boundaries explicit:

- `crates/sempai-yaml/src/raw/mod.rs` defines the serde-facing raw YAML shapes;
  `crates/sempai-yaml/src/raw/convert.rs` converts them into validated model
  values and reports semantic diagnostics.
- `crates/sempai/src/semantic_check/mod.rs` coordinates structural formula
  validation; `crates/sempai/src/semantic_check/analysis.rs` performs the
  recursive formula-tree analysis.
- `crates/weaver-plugin-rope/src/lib.rs` owns the plugin entrypoint and
  dispatch, while `crates/weaver-plugin-rope/src/rename.rs` contains the
  focused path and patch helpers used by the rename operation.

### 14.1 Constraint boundary and validation passes

`crates/sempai/src/normalize_constraints.rs` is the serialization boundary for
rule `where` clauses. It receives raw YAML-backed JSON values from the parser
and converts them into `sempai_core::formula::Constraint` domain values so that
core formula types can remain independent of transport formats.

`sempai_core::formula::Constraint` currently has three variants:

- `MetavariableRegex`
- `MetavariablePattern`
- `Other(String)`

The `Other` variant is the only format-aware exception. It preserves unknown
constraint shapes as JSON text so adapters can round-trip unsupported input,
while any new domain variants are expected to be pure model types without
serialization-format concerns.

Engine validation runs in two stages after normalization:

- `validate_formula` checks formula-tree structure and enforces
  `MAX_FORMULA_DEPTH`.
- `validate_constraints` walks each decorated formula node to check constraint
  payload semantics; it is currently a placeholder pending execution-layer
  context, including issue `#152`.

### 14.2 Sempai test-support ownership and capture lifecycle

`crates/sempai/src/tests/engine_test_support.rs` owns the `pub(super)` engine
fixtures used by Sempai's engine and integration test modules. The helpers are
test-only and may be consumed by sibling modules under
`crates/sempai/src/tests`; they are not production adapters or a cross-crate
test API. Keep setup and diagnostic conversion in this module so BDD steps can
propagate failures without duplicating engine construction.

`crates/sempai/src/tests/tracing_tests.rs` owns `TraceCaptureState` and its
subscriber. The subscriber is installed once because `tracing`'s registry is
process-wide, while `begin_capture` serializes active captures and resets the
per-test state. Captures are limited to the current test thread; dropping the
`TraceCaptureGuard` clears the recorded spans and events. A tracing test must
hold the guard across the engine operation, inspect its snapshot before the
guard is dropped, and must not expose this state to production code or other
test crates.

## 15 Configuration framework internals

### 15.1 `ortho_config` v0.12.0 integration

`weaver_config::Config` declares its discovery policy inline through the
`#[ortho_config(discovery(...))]` attribute. The app name, dotfile, project
file, and `--config-path` flag are all defined next to the struct, so every
consumer shares the same generated loader without bespoke builders.

The `ortho_config` v0.12.0 loader preserves the stricter discovery and parsing
model adopted in earlier releases: if any discovered configuration file fails
to parse, `ConfigDiscovery::load_first` returns an aggregated `OrthoError`.
Both the CLI and daemon bubble that error to the user instead of quietly
falling back to defaults, making misconfigurations immediately visible.

A non-empty explicit selector is now a required candidate. When `--config-path`
or `WEAVER_CONFIG_PATH` names a missing, unreadable, malformed,
disabled-format, or broken-`extends` file, the load fails even when a valid
automatic candidate exists. An empty selector value selects nothing, so
automatic discovery still runs. This closes the previous fallback hole in which
a broken selected file could be silently replaced by another candidate.
`extends` chains are also bounded by `ortho_config::MAX_EXTENDS_DEPTH` (64
files per chain), and a deeper chain fails with `ExtendsDepthExceeded`.

Configuration is layered with `ortho_config`, producing the precedence order
`defaults < files < environment < CLI`. File discovery honours `--config-path`
alongside the standard XDG locations, ensuring the CLI and daemon resolve
identical results regardless of which component loads the settings.

The environment provider deep-merges sibling keys under one object. For example,
`WEAVER_DAEMON_SOCKET__TRANSPORT`, `WEAVER_DAEMON_SOCKET__HOST`, and
`WEAVER_DAEMON_SOCKET__PORT` combine into one `daemon_socket` value. Setting a
scalar parent (`WEAVER_DAEMON_SOCKET`) and a nested child at the same time is a
configuration error rather than an enumeration-order-dependent result. The same
rules apply at every depth; an unquoted, unstructured comma-separated leaf
becomes an array, while quoted and structured values keep their literal form.

Documentation IR stays at version 2.0 and agent context stays at schema version
`1`. The v0.11.0 and v0.12.0 releases add optional `renderer`, `output`, and
`profile_field` metadata slots. `weaver_config::Config` leaves them absent
(`None`) because the config schema declares no renderer contract,
structured-output declaration, or profile-field exposure. The CLI command
surface declares rendering separately: `CommandNode` in
`crates/weaver-cli/src/command_surface/tree.rs` carries a framework-independent
`RendererKind`, and `command_ir` translates it into `RendererMetadata`. For
`definitions get`, the human record is declared and the machine record stays
undeclared until roadmap 13.2.2. In documentation IR an absent slot is omitted
from the wire, so every other node still serializes without a `renderer` key
and the `output` and `profile_field` slots stay absent. Agent context has a
different rule: every command carries a `renderer` object even when it declares
nothing, while `output` is omitted when absent. The compact-context build
therefore uses the agent-context schema, not the documentation IR, and reads
`renderer` on every command rather than omitting it.

An explicit CLI value takes precedence even when it equals the clap default.
OrthoConfig derives accept an attached value for boolean fields, such as
`--force=false` in the derive fixture; the space-separated form `--force false`
is rejected. Weaver defines no `--force` option.

`Config` enables OrthoConfig's `post_merge_hook` and owns the normalization of
duplicate capability directives there. This keeps the invariant consistent for
both generated production loading and `Config::merge_from_layers` policy tests;
CLI and daemon adapters must not repeat the normalization.

### 15.1.1 Compact context and skill checks

`cargo-orthohelp` v0.12.0 is a **build and dev dependency only** of
`weaver-cli`. `cargo tree -p weaver-cli -e normal` must show no
`cargo-orthohelp` edge; the runtime binary never links it.

`crates/weaver-cli/src/compact_metadata/` is the build-time consumer. It is
included by `build.rs` with `#[path]` and by the library's test build; it is
not part of the runtime library. Its files divide by responsibility:

- `build.rs` — project with `CommandNameStyle::new(true)`, bridge, resolve the
  unique pilot record, serialize.
- `check.rs` — the declared-link rules and the upstream `validate` call.
- `extension.rs` — the private pairing of `AgentContext` with the pilot record.
- `errors.rs` — the failure vocabulary.
- `production.rs` — the production root, included by the build script and
  tests. `mod.rs` mounts it. Fixtures live in `support/mod.rs` and
  `support/assertions.rs` returns `CompactContextError::SkillValidation` for
  failed predicates instead of panicking. The unit-test modules are
  `claim_tests.rs`, `completeness_tests.rs`, `control_tests.rs`,
  `error_tests.rs`, `projection_tests.rs` and `property_tests.rs`. Keeping
  tests in `mod.rs` means a target that includes `production.rs` directly does
  not repeat them and their module paths stay stable.
- `tests/compact_metadata.rs` — the integration target. It includes
  `production.rs` by `#[path]`, reads the shipped artefact, and binds the
  `rstest-bdd` scenarios in `tests/features/compact_metadata.feature` to the
  real builder and checker with injected inputs.

The build validates the compact context before manual generation or any output
write, then writes `OUT_DIR/agent-context.json` and publishes the path through
`cargo:rustc-env=WEAVER_AGENT_CONTEXT_PATH`. `weaver_build_util`'s neutral
`write_generated_file` writer serves both the manual page and this artefact.
Regeneration is deterministic. It runs as part of any Cargo build of
`weaver-cli`; the script re-executes when `src/command_surface/mod.rs`,
`src/command_ir/mod.rs`, or `src/compact_metadata/mod.rs` changes, because each
is a registered `cargo:rerun-if-changed` input. Formatting targets such as
`make fmt` never run it, since they do not invoke the compiler.

The production check runs the upstream validator with `PolicyMode::Off` and an
empty root-global surface. The pilot flags (`uri`, `position`, `plain`,
`no-pager`, `width`, `color`) are not yet in the upstream canonical vocabulary
that policy advice enforces, and that work belongs to roadmap 12.1.4, so `Deny`
would fail on policy advice rather than on a broken claim. The CLI also
resolves its configuration flags (`config-path`, `daemon-socket`, `log-filter`,
`log-format`, `capability-overrides`, `locale`) only ahead of the command
tokens, so none is declared as a global option and a claim naming one on the
pilot is reported as an unknown flag rather than validated.
`ROOT_ONLY_CONFIG_FLAGS` records that restriction and the `debug_assert!` in
`run_validation` keeps the surface honest. `Deny` is exercised only by tests,
proving the mode is honoured without making the shipped build depend on
vocabulary it does not yet declare.

Ownership and re-use are deliberately narrow. The module has no callers outside
the build script and its tests, exports nothing from the runtime library, and
must not grow a second registry: it reads `command_surface::PILOT_COMMAND` and
`READ_ONLY_COMMANDS` rather than duplicating them. Adding a new read-only pilot
means updating that record, not this module.

### 15.2 Configuration test boundary

Configuration policy tests use `ortho_config::MergeComposer` to create owned
defaults, file, environment, and CLI layers. The helper belongs only in tests:
it exercises the `weaver-config` domain merge policy without changing the test
process environment. Binary-level tests use `assert_cmd` with `env_clear()` and
child-only `.env(...)` values to prove the real CLI environment adapter.

OrthoConfig v0.12.0's `_with_sources` loaders accept `MapEnv` and explicit file
sources for tests that exercise discovery and merging; the `_with_env` forms
accept one map for both layers. Pass `--config-path` when a test needs to
control a configuration file, and remember that a non-empty selector is now
required: a test that names a missing file must expect a failure rather than a
fallback. When a scenario exercises the no-override path, pin
`WEAVER_CONFIG_PATH` to an empty file rather than leaving the selector unset:
discovery otherwise falls through to `/etc/xdg/weaver/config.toml`, an XDG
base, or a `weaver.toml` in the working directory, so the result would depend
on the host. Direct `std::env::set_var` and `std::env::remove_var` are
forbidden in Weaver tests.

`crates/weaver-config/tests/configuration_sources.rs` pins the v0.12.0 source
contracts: fail-closed explicit selectors, empty selectors, nested environment
siblings, scalar/object conflicts, append-vector ordering, null resets, and the
bounded `extends` chain. `configuration_precedence.rs` continues to cover the
four-layer ordering, and `configuration_failfast.rs` remains the malformed-file
and missing-parent guard.

`crates/weaver-config/tests/compile_time.rs` compiles a downstream-style
fixture against the public API with `trybuild`. The OrthoConfig derive
generates much of `Config`, so a fixture keeps the default configuration, its
accessors, the capability matrix, the help lookup, the `ARG_IDS` localization
identifiers, and the `get_doc_metadata()` documentation metadata callable from
outside the crate after an upgrade changes the generated surface.

### 15.3 Dependency-graph resolution

The loader uses a dependency-graph model for layered configuration sources.
Sources are merged in precedence order: built-in defaults are overridden by
discovered files, which are overridden by environment variables, which are in
turn overridden by CLI flags. When multiple configuration files are discovered,
they are merged in the order `--config-path` first, then XDG locations in
standard search order. Later sources override earlier ones field-by-field.

### 15.4 TOML parsing semantics

All configuration inputs are parsed per TOML v1 rules. Anchors and tags are not
applicable (those are YAML concepts); TOML scalars are strongly typed and
preserve their declared type without implicit coercion. Boolean values must be
`true` or `false` (the string `"yes"` is rejected as an invalid boolean, as
shown in the user-facing error example).

### 15.5 Socket parent normalisation

`weaver-config`'s `socket::path_normalize::normalize_parent_path` folds the `.`
and `..` components of a socket directory lexically, without touching the
filesystem. A `..` pops the preceding name; at the root of an absolute path it
is dropped, and in a relative path with nothing to pop it is kept. An empty
result becomes `.`.

`socket::preparation::validate_no_path_traversal` is its only caller. It
canonicalises the parent directory, which resolves symlinks and removes `.` and
`..` components, then requires the canonical path to end with the lexically
folded parent. The check fails with `SocketPreparationError::PathTraversal`,
carrying the folded parent and the canonical path, exactly when the canonical
path does not end with the folded parent: for example, when a symlink in the
configured path leads elsewhere. The fold stays textual so that the expected
suffix does not depend on what the filesystem reports.

### 15.6 Sandbox environment restoration

`birdcage` strips the environment of the process that enters a sandbox, so
`weaver-sandbox`'s `EnvGuard` captures the variables beforehand and restores
them afterwards. `EnvGuard::restore` runs in two steps: `clear_environment`
removes every variable currently present, then `apply_snapshot` reinstates each
captured pair. Clearing first guarantees that a variable the sandbox added does
not survive the restore. The source doc comments in `env_guard.rs` describe
each step; this section records the order.

## 16 Card extraction cache internals

The `observe get-card` path is optimized around two shared resources in
`crates/weaver-cards/`:

- `CardCache`, an LRU cache of extracted `SymbolCard` values keyed by request
  identity and source revision.
- `ParserRegistry`, a pool of reusable Tree-sitter parsers keyed by
  `SupportedLanguage`.

`TreeSitterCardExtractor` composes both resources. In production the daemon
constructs one extractor and reuses it across requests so cards and parsers
stay warm across repeated lookups.

### 16.1 `CardCache` design

`CardCache` wraps `lru::LruCache<CardCacheKey, Arc<SymbolCard>>` behind a
`Mutex`. The cached payload is stored as `Arc<SymbolCard>` so a cache hit can
reuse the existing card without cloning a potentially large structure on every
lookup.

The cache also tracks:

- `hits` and `misses` counters for integration tests and operational checks.
- `in_flight`, a `HashSet<CardCacheKey>` guarded by a `Mutex`.
- `in_flight_ready`, a `Condvar` used to serialize concurrent population of the
  same key.

The in-flight set matters because multiple concurrent requests can miss the LRU
at the same time. Without a per-key population guard, each request would parse
the file and try to insert the same card independently. The current design lets
exactly one thread compute a missing card for a given `CardCacheKey`, while
other threads wait, re-check the cache, and reuse the inserted result.

Example:

```rust
use std::sync::Arc;
use weaver_cards::{CardCache, CardCacheAddress, CardCacheKey, DetailLevel};
use weaver_syntax::SupportedLanguage;

let cache = CardCache::new(128);
let key = CardCacheKey::new(
    std::path::Path::new("src/lib.rs"),
    "fn greet() {}\n",
    CardCacheAddress {
        language: SupportedLanguage::Rust,
        detail: DetailLevel::Structure,
        line: 1,
        column: 4,
    },
);

if let Some(card) = cache.get_shared(&key) {
    assert_eq!(card.symbol.name, "greet");
}
```

`CardCache::new` rejects a zero capacity. A zero-capacity cache would silently
degrade into surprising behaviour, so callers must choose an explicit positive
bound.

### 16.2 `CardCacheKey` composition

`CardCacheKey` combines the pieces of state that make one extraction result
meaningfully different from another:

- `path: PathBuf`
- `content_hash: [u8; 32]`
- `language: SupportedLanguage`
- `detail: DetailLevel`
- `line: u32`
- `column: u32`

The `content_hash` is a SHA-256 digest of the source text, not file metadata.
That keeps the key stable across timestamp-only filesystem changes while still
invalidating entries when the content changes.

`CardCacheAddress` carries the request-specific fields before key construction.
That keeps call sites explicit about which parts of a request affect cache
identity.

Example:

```rust
use weaver_cards::{CardCacheAddress, CardCacheKey, DetailLevel};
use weaver_syntax::SupportedLanguage;

let source = "def greet(name: str) -> str:\n    return f\"hi {name}\"\n";
let address = CardCacheAddress {
    language: SupportedLanguage::Python,
    detail: DetailLevel::Semantic,
    line: 1,
    column: 5,
};

let key = CardCacheKey::new(
    std::path::Path::new("/workspace/app.py"),
    source,
    address,
);

assert_eq!(key.path(), std::path::Path::new("/workspace/app.py"));
```

The path component is matched by exact `PathBuf` equality. Relative paths,
symlinked paths, and canonicalized paths do not collapse to one cache entry
unless the caller normalizes them before building the key.

### 16.3 `ParserRegistry` pooling pattern

Tree-sitter parser construction is not free, so `ParserRegistry` keeps one
`Parser` per `SupportedLanguage` in a shared map:

```rust
HashMap<SupportedLanguage, Arc<Mutex<Parser>>>
```

The first request for a language creates the parser and stores it in the map.
Later requests clone the `Arc`, lock the parser for the duration of one parse,
and reuse the same initialized parser instance.

This pattern matches the cache design:

- one shared registry per long-lived extractor
- fine-grained reuse by language
- a narrow lock scope around the actual parse call

Example:

```rust
use weaver_cards::ParserRegistry;
use weaver_syntax::SupportedLanguage;

let registry = ParserRegistry::new();

let rust_tree = registry.parse(
    SupportedLanguage::Rust,
    "fn greet(name: &str) -> String { format!(\"hi {name}\") }\n",
)?;
let python_tree = registry.parse(
    SupportedLanguage::Python,
    "def greet(name: str) -> str:\n    return f\"hi {name}\"\n",
)?;

assert!(rust_tree.root_node().is_named());
assert!(python_tree.root_node().is_named());
# Ok::<(), weaver_syntax::SyntaxError>(())
```

The registry is intentionally independent of the daemon and independent of the
Language Server Protocol (LSP). Tree-sitter extraction remains the baseline
syntax pass, while LSP enrichment is added later by `weaverd` when a request
asks for semantic detail and a backend is available.

### 16.4 Cache invalidation strategies

The cache uses two invalidation paths, each for a different event:

- `invalidate(path)` removes every cached card for that exact path.
- `invalidate_stale_revisions(path, current_hash)` removes entries for the same
  path whose content hash no longer matches the current source text.

`invalidate(path)` is the blunt tool used when the caller knows an entire
document identity is no longer valid. `invalidate_stale_revisions(...)` is the
steady-state path used during extraction: once a new card is computed, older
revisions for that path are evicted and the current revision stays cached.

Examples:

```rust
use std::path::Path;
use weaver_cards::CardCache;

let cache = CardCache::new(128);
let path = Path::new("/workspace/src/lib.rs");

cache.invalidate(path);
```

```rust
use std::path::Path;
use weaver_cards::{content_hash, CardCache};

let cache = CardCache::new(128);
let path = Path::new("/workspace/src/lib.rs");
let source = "fn greet() {}\n";

cache.invalidate_stale_revisions(path, &content_hash(source));
```

Because invalidation is exact-path based, callers that want symlink and
relative-path stability should normalize paths at the boundary where requests
enter the cacheable extraction flow.

### 16.5 `TreeSitterCardExtractor` integration

`TreeSitterCardExtractor` is the orchestrator that ties cache keys, parser
pooling, and language-specific extraction together.

The cache-aware `extract_shared(...)` flow is:

1. Detect `SupportedLanguage` from the request path.
2. Build a `CardCacheKey` from path, source, detail, and cursor position.
3. Probe the cache with `peek_shared(...)`.
4. On a hit, record a cache hit and return the shared card immediately.
5. On a miss, acquire `lock_population(&cache_key)` so only one thread fills
   that key.
6. Re-check the cache with `get_shared(...)` in case another thread won the
   race while the current thread was waiting.
7. Parse through `ParserRegistry`, build the card, invalidate stale revisions,
   and insert the new shared card into `CardCache`.

Example:

```rust
use std::sync::Arc;
use weaver_cards::{CardCache, CardExtractionInput, ParserRegistry};
use weaver_cards::TreeSitterCardExtractor;

let extractor = TreeSitterCardExtractor::with_shared_resources(
    Arc::new(CardCache::new(256)),
    Arc::new(ParserRegistry::new()),
);

let card = extractor.extract_shared(CardExtractionInput {
    path: std::path::Path::new("/workspace/src/lib.rs"),
    source: "fn greet() {}\n",
    line: 1,
    column: 4,
    detail: weaver_cards::DetailLevel::Structure,
})?;

assert_eq!(card.symbol.name, "greet");
# Ok::<(), weaver_cards::CardExtractionError>(())
```

The plain `extract(...)` method remains available for callers that want an owned
`SymbolCard`, but the daemon and other long-lived services should prefer
shared resources and `extract_shared(...)` so cache hits do not pay for extra
deep clones.

## 17 Graph-slice request parsing architecture

The `observe graph-slice` request parsing pipeline lives in
`crates/weaver-cards/src/graph_slice/` and is split across three internal
modules:

- `request.rs` — public schema types (`GraphSliceRequest`,
  `SliceDirection`, `SliceEdgeType`, `GraphSliceError`) and the
  `GraphSliceRequest::parse(&[String])` entry point.
- `parse.rs` — the `RequestBuilder` accumulator and `Flag` enum that
  drives the flag-dispatch loop.
- `parse_helpers.rs` — value-level parsing functions that validate and
  convert raw string arguments into typed values.

### 17.1 `RequestBuilder` accumulator pattern

`RequestBuilder` is a private struct with `Option<T>` fields for every flag.
The parse flow is:

1. `GraphSliceRequest::parse(args)` creates an empty `RequestBuilder`
   and iterates over `args` using a `Peekable` iterator.
2. Each `--flag` token is dispatched through
   `try_apply_known_flag(flag, iter)`, which delegates to
   `try_apply_traversal_flag`, `try_apply_budget_flag`, and
   `try_apply_detail_flag` in order.
3. Each sub-dispatcher calls `require_arg_value(iter, Flag::*)` to
   consume the next token, then passes the resulting `RawValue` to a typed
   parser (e.g. `parse_uri`, `parse_position`, `parse_u32`).
4. After all tokens are consumed, `build()` resolves defaults for
   missing fields and constructs the final `GraphSliceRequest`.

Unknown flags return `GraphSliceError::UnknownFlag`. Bare positional tokens
return `GraphSliceError::UnknownArgument`.

### 17.2 `Flag` enum

`Flag` identifies which CLI flag is being processed. It implements `Display` to
produce the `--flag-name` string for error messages and `Into<String>` for
`GraphSliceError` construction. The enum lives in `parse.rs` with
`pub(in crate::graph_slice)` visibility so `parse_helpers.rs` can reference it.

### 17.3 `parse_helpers` module

`parse_helpers.rs` contains pure parsing functions that accept a `RawValue` (a
flag–value pair) and return a typed result or `GraphSliceError`. The key
helpers are:

- `require_arg_value` — consumes the next iterator token, rejecting
  `--`-prefixed tokens as missing values.
- `parse_uri` — validates a `file://` Uniform Resource Identifier (URI) prefix.
- `parse_position` — splits `LINE:COL` and validates 1-indexed values.
- `parse_u32` — parses a non-negative integer.
- `parse_direction` — delegates to `SliceDirection::from_str`.
- `parse_edge_types` — splits a comma-separated list and parses each
  token into a `SliceEdgeType`.
- `parse_confidence` — parses a float and validates the `[0.0, 1.0]`
  range.
- `parse_detail` — delegates to `DetailLevel::from_str`.

Each helper produces a `GraphSliceError::InvalidValue` with the originating
flag name and a descriptive message on failure, so callers do not need to
format error context themselves.

## 18 Graph-slice handler architecture

The `observe graph-slice` command handler lives in
`crates/weaverd/src/dispatch/observe/graph_slice/mod.rs`. It is the sole
implementation of the stable same-file slice contract.

The handler is split across colocated submodules once a concern grows enough to
be read on its own. The card partition lives in `graph_slice/budget.rs`, the
tracing events in `graph_slice/trace.rs`, and the infrastructure boundary in
`graph_slice/adapter.rs` with its two implementations
(`graph_slice/file_adapter.rs` and `graph_slice/fusion_adapter.rs`). Each
submodule owns one concern and is tested beside it; `graph_slice/mod.rs` keeps
the control flow that composes them.

### 18.1 Entry point and adapter boundary

`handle(request, writer, backends, workspace)` is the public entry point wired
by the router. The router supplies the `WorkspaceBoundary` captured at daemon
start-up, mirroring the way `act` handlers receive the root. `handle` constructs
`FileSourceAdapter` and `FusionBackendAdapter` and delegates to the private
`handle_with_adapters(request, writer, source_adapter, backend_adapter)`; the
split keeps the router contract unchanged while moving every infrastructure
call behind an injected port.

The two ports in `graph_slice/adapter.rs` are the handler's only infrastructure
seam:

- `SourceAdapter::resolve_source` owns URI parsing, `file`-scheme validation,
  workspace-boundary validation, path conversion, and the capability-scoped
  read. `FileSourceAdapter` implements it with `url::Url` and the retained
  `WorkspaceBoundary`.
- `BackendAdapter::card_extractor` and `BackendAdapter::try_enrich_card` own
  access to the daemon's `FusionBackends<SemanticBackendProvider>`.
  `FusionBackendAdapter` implements both by cloning the provider's extractor
  and delegating enrichment to `enrich::try_lsp_enrichment`.

`SourceError` is the boundary error. `From<SourceError> for DispatchError`
converts client-attributable failures into `DispatchError::InvalidArguments`
once, because the caller is responsible for supplying a valid, readable URI
inside the workspace. A stale workspace binding and a lost workspace prefix
remain `DispatchError::Internal`, because the client cannot fix them. The
orchestration therefore names neither `std::io`, `url`, nor `FusionBackends`;
only the composition root `handle` accepts the response writer and
`FusionBackends`, because that is where the production adapters are constructed.

The ports are private to `graph_slice`. Sibling handlers (`get-card`,
`get-definition`) keep their direct backend access until a second consumer
justifies promoting them; this is a handler-local boundary, not a shared
dispatch abstraction. The decision and its reuse policy are recorded in
[ADR 0015](adrs/adr-0015-handler-local-adapter-ports-for-graph-slice.md).

`handle_with_adapters` is covered by stub-adapter tests in
`graph_slice_orchestration_tests.rs`: a stub source serves in-memory text and a
stub backend records enrichment calls, so the slice policy can be exercised
without a filesystem or a real backend. `FileSourceAdapter` has its own unit
tests in `graph_slice_file_adapter_tests.rs`; `graph_slice_boundary_tests.rs`
and `graph_slice_containment_properties.rs` cover the workspace boundary
through the adapter.

### 18.2 Same-file discovery

`discover_same_file_cards(request, source, entry_symbol_id, backend)` drives
sibling discovery:

1. `candidate_positions(source)` yields `(line, column)` pairs for the first
   non-whitespace character of each non-blank line, capped at
   `MAX_SAME_FILE_DISCOVERY_POSITIONS` to bound runtime cost.
2. `extract_same_file_card` calls the card extractor at each position,
   returning `None` for benign misses (`NoSymbolAtPosition`,
   `UnsupportedLanguage`) and `Err` for unexpected failures.
3. Candidates matching the entry symbol ID are filtered out; remaining cards
   are deduplicated by `symbol_id` using a `BTreeMap`.

### 18.3 Budget and spillover

`graph_slice/budget.rs` owns the card partition. Its
`apply_card_budget(entry_card, sibling_cards, max_cards, discovery_capped)`
splits the sorted sibling list into an included set (up to `max_cards − 1`
siblings plus the entry card) and a `SliceSpillover` frontier, and emits the
budget-truncation event next to the decision that produced it.

The sibling split is delegated to `partition_counts(sibling_count, max_cards)`,
a pure function whose contract — the two counts sum to `sibling_count`, the
included count never exceeds `max_cards − 1`, and the frontier is non-empty
exactly when capacity was exceeded — is asserted by the property tests in
`graph_slice_properties.rs`.

The `max_cards == 0` branch is only a defensive internal check; the public
request parser rejects `--max-cards 0` before dispatch, so callers cannot reach
the zero-budget `SliceSpillover` path through the CLI. It still reports every
candidate as spillover rather than panicking, because a future caller may build
the budget directly.

### 18.4 Enrichment ordering

LSP semantic enrichment is applied **after** budget truncation so that only
cards included in the response pay the enrichment cost. The entry card is
enriched before discovery; included sibling cards are enriched immediately after
`apply_card_budget` returns.

### 18.5 Source resolution and error mapping

`graph_slice/file_adapter.rs` turns the client-supplied `file://` URI into a
readable path. `FileSourceAdapter::resolve` canonicalizes the target and
compares it with the retained workspace root using `starts_with`, so symlinks
and `..` components cannot escape the workspace. This follows the §2.1.12
principle that a client path is untrusted input and must not become filesystem
authority merely because the client calls it canonical. A target outside the
root is rejected with `DispatchError::InvalidArguments` and the message
`unable to access '<filename>': path resolves outside workspace boundary`.
`display_filename` renders only the final path component, so client-facing
errors never expose the daemon's absolute directory layout.

`DomainRouter` retains a `WorkspaceBoundary`, the canonical root plus a
directory capability opened once at daemon start-up, and
`FileSourceAdapter::read` reads through that capability using the canonical
target relative to the root. The read resolves the canonical relative target
beneath the retained capability, so it stays inside the workspace even if the
namespace changes after validation. The binding is checked again immediately
before the read, so a root replacement present at that check fails the request.
It does not pin the validated file: a concurrent replacement of a directory
inside the workspace, including one after the final check, can still redirect
the read to another in-workspace file. Acquisition opens the canonical path and
the requested root and rejects a pair that names different directories.
Identity comparison uses the `same-file` crate. Identity checks open the root
as a directory capability, so a non-directory replacement such as a FIFO is
rejected without a blocking open, and `filesystem::read_to_string_beneath`
performs the capability-scoped read. Each request rechecks that the stored root
still names the retained handle; a pathname whose meaning has changed fails the
request rather than mapping into a different directory. Acquiring the
capability before requests are served means replacing the root pathname later
cannot redirect the read outside the directory the daemon started in; resolving
components relative to the handle also keeps the read inside that directory
after validation.

Extraction keeps the URI-derived path even after the boundary check. That path
is what `observe get-card` hashes into `symbol_id`, so a file reached through
an alias yields the same identifier from both operations. The canonical target
is used only for the boundary check and the capability-scoped read.

`map_extraction_error` converts `CardExtractionError` variants into structured
`GraphSliceResponse::Refusal` payloads. Failures resolving or reading the
source file — including canonicalization failures and boundary violations —
arrive as `SourceError` and are converted to `DispatchError::InvalidArguments`
at the adapter boundary, because the caller is responsible for supplying a
valid URI pointing to a readable file inside the workspace. A stale workspace
binding (`StaleWorkspace`) or a lost workspace prefix (`PrefixLoss`) is an
internal fault and becomes `DispatchError::Internal`, because the client cannot
fix it. Extraction errors that are not expressible as a refusal remain
`DispatchError::Internal`.

### 18.6 Stable card ordering

`stable_card_order` imposes a deterministic total order over `SymbolCard`
values so that slice responses are reproducible regardless of extraction order.

### 18.7 Decision-boundary logging

`graph_slice/trace.rs` owns the handler's `tracing::debug` events. It is a
private helper module for `graph_slice` only; sibling handlers keep emitting
their own events inline. Each event targets `DISPATCH_TARGET` and is emitted at
exactly one decision boundary:

- `handling graph-slice request` records the URI, line, column, entry and node
  detail levels, and the `max_cards` budget on entry to `build_response`.
  Detail levels are formatted with `Debug`, so their variant names appear in
  the field.
- `same-file discovery capped at maximum positions` fires only when
  `candidate_positions` truncates, and records the file path, the file's
  `total_lines`, the pre-truncation `total_non_blank_lines`, and the `cap`. The
  two counts answer different questions and diverge on a file padded with blank
  lines; a property test asserts the non-blank count agrees with the positions
  discovery considers.
- `budget truncation produced spillover frontier` fires only when
  `apply_card_budget` leaves a non-empty frontier, and records how many cards
  were included alongside how many candidates were left out.
- `enrichment skipped due to detail level` and `card enrichment completed`
  record the symbol ID and outcome for every card considered by
  `enrich_card_if_requested`. The skip event writes the literal `"skipped"`
  outcome; the completion event writes the `EnrichmentOutcome` variant
  (`Enriched` or `Degraded`).

`build_response` also carries a `debug` span recording the request's `uri`,
`line`, and `column`. The discovery-cap and budget-truncation events are
count-only by design, so the span is what attributes them to a request when
several slices are handled concurrently. `#[instrument]` names the span after
the function and targets the defining module rather than `DISPATCH_TARGET`.

`graph_slice/budget.rs` invokes `trace::log_budget_spillover` at the point it
decides the partition, so the event is emitted beside the decision rather than
reconstructed by the caller. The other events are called from
`graph_slice/mod.rs` at their own boundaries.

Keeping the events in one module pins field names and message text in a single
place, so a log filter or dashboard change has one edit site. The unit tests in
`graph_slice_tracing_tests.rs` assert on captured events and spans through the
shared `dispatch::trace_capture` harness rather than a bespoke subscriber;
`capture_trace` returns both, and `capture_events` is the events-only view.
Each captured event also records its enclosing span names, so
`request_span_carries_the_request_location` can assert that a decision event
really sits inside the request span rather than merely that the span exists.

## 19 E2E test support for graph-slice

The end-to-end graph-slice test harness lives in
`crates/weaver-e2e/tests/graph_slice_snapshots.rs`. Shared daemon and
transcript plumbing lives in `crates/weaver-e2e/tests/test_support/mod.rs`;
command-specific request builders live in sibling files (`graph_slice.rs`,
`get_card.rs`) so that each test binary compiles only the helpers it actually
uses. `GraphSliceRequest<'a>` and `run_graph_slice` live in
`crates/weaver-e2e/tests/test_support/graph_slice.rs`.

The in-process `TestDaemon` roots the dispatch handler at the process working
directory by default, matching production. `TestDaemon::start_in` accepts an
explicit workspace root for handlers, such as `observe graph-slice`, that
validate client-supplied paths against it. The graph-slice snapshot suite
passes the fixture `TempDir`, because its fixtures live outside the process
working directory and would otherwise be rejected by the boundary check.

### 19.1 `run_cli`

`run_cli(command, cli_args)` (`test_support/mod.rs`) is the shared primitive
that both `run_graph_slice` and `run_get_card` build on. It resolves the
`weaver` binary, executes it with `cli_args`, and captures the result as a
`Transcript`. `command` is the sanitized display form recorded in the snapshot:
callers render it themselves, with the ephemeral daemon endpoint and any
temporary fixture path already replaced by stable placeholders.

### 19.2 Resolving the `weaver` and `weaverd` binaries

`run_cli` locates the CLI binary via `resolve_or_build_weaver_binary_path()` in
`crates/weaver-e2e/tests/support/weaver_binary.rs`. The daemon harness locates
its binary through the sibling module
`crates/weaver-e2e/tests/support/weaverd_binary.rs`. Both resolvers exist
because `assert_cmd`'s usual `CARGO_BIN_EXE_*` environment lookup only works
from the crate that owns the binary (`weaver-cli` or `weaverd`); Cargo never
sets either variable when the tests run from `weaver-e2e`.

The resolution rules are shared. A private `WorkspaceBinary` value names each
target's executable stem, owning Cargo package, and Cargo-provided environment
variable; `weaver` maps to package `weaver-cli` with `CARGO_BIN_EXE_weaver`, and
`weaverd` maps to package `weaverd` with `CARGO_BIN_EXE_weaverd`. Probes run
in this order:

1. the `CARGO_BIN_EXE_*` variable, if it names an existing regular file;
2. the directory holding the running test executable, with a trailing `deps`
   segment stripped, which is the active Cargo target directory;
3. the conventional `<workspace root>/target/debug/<binary>` location.

When no candidate exists, the resolver shells out to
`cargo build -p <package> --bin <binary>`, writing artefacts into the workspace
target directory, then probes the same two filesystem candidates again. An
existence probe distinguishes "absent" from "unreadable": only
`ErrorKind::NotFound` reports the candidate as missing, while any other
metadata failure is returned as an error, so an inaccessible binary never
triggers a build that cannot fix it.

Each binary's outcome — success or failure — is memoized in its own process-wide
`OnceLock`, so the build runs at most once per test process and concurrent
test threads cannot race to spawn competing builds. This cache is per process,
not per test run: a failed build poisons every remaining test in that binary,
and the next `cargo test` invocation starts afresh. Failures name the binary,
the build's exit status when the build ran and exited non-zero, and the two
candidate paths that were checked when a successful build still left no
executable behind.

`crates/weaver-e2e/tests/test_support/daemon_harness.rs` re-exports a thin
wrapper of the same name, `resolve_or_build_weaver_binary_path`, adapting the
`Result<&'static Path, &'static str>` return type to `io::Result<PathBuf>` for
callers in that module.

### 19.3 `GraphSliceRequest`

`GraphSliceRequest<'a>` carries the parameters for one
`weaver observe graph-slice` CLI invocation: `uri`, `line`, `column`,
`entry_detail`, `node_detail`, and an optional `max_cards` budget.

### 19.4 `run_graph_slice`

`run_graph_slice(daemon, request)` invokes the CLI via the test daemon socket
and returns a `Transcript` containing `stdout` (the JSONL response envelope) and
`stderr`. It builds the real `cli_args` list first, then derives the recorded
`command` string from that same list with a private `display_command` helper,
which swaps the ephemeral daemon endpoint and fixture URI for stable
placeholders. Deriving the display form from the real arguments keeps the
snapshot's command string and the arguments actually passed to the CLI from
drifting apart.

### 19.5 `fixture_uri`

`fixture_uri(temp_dir, case)` materializes a `CardFixtureCase` source file into
`temp_dir` and returns its `file://` URI so that snapshot tests operate on a
real filesystem path.

### 19.6 `assert_named_snapshot`

`assert_named_snapshot(name, content)` wraps `insta::assert_snapshot!` with an
explicit snapshot name, storing results under
`crates/weaver-e2e/tests/snapshots/<name>.snap`.

### 19.7 Fixture batteries

`crates/weaver-e2e/src/graph_slice_fixtures/` re-exports `PYTHON_CASES` (20
entries) and `RUST_CASES` (20 entries) from the shared `card_fixtures`
catalogue. `GraphSliceFixtureCase` is a type alias for `CardFixtureCase`.

### 19.8 Snapshot test structure

`graph_slice_snapshots.rs` contains four `#[rstest]` tests:

- `graph_slice_semantic_snapshots_cover_python_and_rust_fixture_battery` —
  runs all 40 fixture cases and asserts both explicit structural fields and a
  named insta snapshot.
- `graph_slice_truncation_snapshots` — exercises the `max_cards=1` budget for
  two multi-symbol fixtures and asserts exactly one card with truncated
  spillover.
- `graph_slice_refusal_snapshots` — exercises the unsupported-language refusal
  path and asserts `refusal.reason == "unsupported_language"`.
- `graph_slice_refusal_position_out_of_range` — exercises the refusal path for
  an out-of-range position and asserts
  `refusal.reason == "position_out_of_range"`.

## 20 Public API additions in prototype archive milestone 7.2.1

### 20.1 `handle` signature — `FusionBackends` parameter

`handle(request, writer, backends)` now accepts
`&mut FusionBackends<SemanticBackendProvider>` as a third argument (wired by
the router from `BackendManager`). This parameter provides access to the card
extractor and LSP enrichment backend. It is consumed by `build_response` and
passed through to `discover_same_file_cards` and `enrich_card_if_requested`.

### 20.2 Trait derivations enabling deterministic ordering

Two enums gained `PartialOrd` and `Ord` so that `stable_card_order` can sort
cards without a custom comparator:

| Type             | Crate          | New derives         |
| ---------------- | -------------- | ------------------- |
| `CardSymbolKind` | `weaver-cards` | `PartialOrd`, `Ord` |
| `SymbolKind`     | `weaver-graph` | `PartialOrd`, `Ord` |

*Table: New derive traits for `CardSymbolKind` and `SymbolKind`*

The derived order follows Rust's default discriminant ordering (declaration
order in the `enum`). Tests in each crate's `ordering_tests` module lock this
contract.

### 20.3 `schema_version` field on `GraphSliceResponse` variants

Both `GraphSliceResponse::Success` and `GraphSliceResponse::Refusal` now carry a
`schema_version: String` field set to `"graph_slice.v1"`. All constructors
(including `not_yet_implemented`) populate this field. Cucumber contract tests
in `crates/weaver-cards/tests/features/graph_slice_schema.feature` assert its
presence.

### 20.4 `TestDaemon` API changes

`TestDaemon::join(mut self)` now takes ownership of the optional
`join_handle: Option<thread::JoinHandle<()>>`, joins the daemon thread, and
calls `std::panic::resume_unwind(payload)` if the thread panicked, preserving
the original panic payload for diagnostics. It then calls `cache_stats()` after
the thread finishes.

`join_handle` is stored as `Option<thread::JoinHandle<()>>` (previously
`thread::JoinHandle<()>`) to allow the join to consume the handle via
`Option::take`.

### 20.5 `test_support` command-specific modules

Get-card and graph-slice each have their own request builders, kept apart from
the shared `test_support/mod.rs` plumbing:

| Module                        | Types                                                   |
| ----------------------------- | ------------------------------------------------------- |
| `test_support/get_card.rs`    | `CacheTranscript`, `GetCardRequest<'a>`, `run_get_card` |
| `test_support/graph_slice.rs` | `GraphSliceRequest<'a>`, `run_graph_slice`              |

*Table: Command-specific request builders in `test_support`*

`CacheTranscript` bundles the `first` and `second` transcripts, plus
`cache_hits` and `cache_misses` counters, from a two-request caching sequence.
`GetCardRequest<'a>` carries `uri`, `line`, `column`, and `detail` for a single
`weaver observe get-card` invocation.

Both struct types are themselves `pub(crate)`, so they are only reachable from
within the `weaver-e2e` integration-test crate; only their *fields* are `pub`.
That inner `pub` lets sibling modules within the crate construct and read them
with plain struct literals, without needing accessor methods — it does not
widen visibility beyond the crate boundary set by the struct itself.

## 21 CLI help and preflight internals

### 21.1 CLI help rendering architecture

The runtime parser strips `--config-path`, `--daemon-socket`, `--log-filter`,
`--log-format`, `--capability-overrides`, and `--locale` from `argv` before it
hands control to clap. This keeps the runtime `Cli::command()` definition
strict: the base clap command describes only runtime domains, operations, and
structured subcommands, so configuration flags never appear in the parser that
handles ordinary execution.

`crates/weaver-cli/src/help.rs` provides the documentation-facing layer.
`help::command()` starts from `Cli::command()`, adds the explicit
`--config-path` argument, then iterates over
`Config::get_doc_metadata().fields` to build the remaining shared configuration
flags dynamically from `ortho_config` metadata. Each visible field becomes a
`clap::Arg` with the correct long flag and value name for the generated help
surface. The help-only parser deliberately does not attach config value
validators because runtime config parsing owns case handling and validation.

The structured command descriptions live once in
`crates/weaver-cli/src/command_surface/tree.rs`. `command_ir` projects that
tree into recursive `DocMetadata`, and `help_metadata` applies the projection
to the parser-shaped help command. Add a command or its long flags to the tree
first, add its Fluent identifiers, then update runtime parsing only where the
wire contract actually changes. Do not recreate the operation catalogue in clap
attributes, Fluent entries, or the manual-page build script.

The augmented command is used in both places that need truthful help text:

- runtime `--help` rendering, where the CLI prints help without invoking the
  configuration loader or starting the daemon;
- `clap_mangen` man page generation in `crates/weaver-cli/build.rs`, so the
  generated roff output stays aligned with the runtime help surface.

The build script directly includes `cli.rs`, `command_surface/mod.rs`,
`command_surface/tree.rs`, `command_ir/mod.rs`, `compact_metadata/mod.rs` and
`help.rs` because it cannot link its own library. When changing any of these
metadata inputs, keep the corresponding rerun entry in
`crates/weaver-cli/build.rs` so packaging regenerates the manual page from the
same projection.

The daemon routing catalogue remains private in production. The
`weaverd::test_support::routing_catalogue()` accessor, its internal re-export,
and its router definition are all compiled only with the `test-support` feature.
`crates/weaver-e2e` enables that feature in its development dependency to
compare the CLI's discoverability catalogue with daemon routing; production
dependencies must not enable it.

### 21.2 Augmented command pattern

The CLI deliberately uses two clap command shapes:

- the *runtime* command, which is strict and excludes configuration flags;
- the *help* command, which is augmented with configuration metadata for
  documentation only.

This split preserves the current runtime contract that configuration flags take
effect only when they appear before the command domain. It also avoids teaching
clap to accept post-domain configuration flags that the loader would ignore.

The augmented builder passes owned strings directly to Clap. Clap 4 accepts
owned argument IDs, long names, and value names, so help construction does not
leak process-lifetime allocations. The augmented command remains cached once
per process.

### 21.3 Preflight boundary (`crates/weaver-cli/src/preflight.rs`)

`handle_preflight` runs after `argv` splitting and before configuration
loading. At that point, the CLI has enough information to reject certain
invocations locally, without consulting the daemon or trying to load the full
configuration stack.

The preflight contract is narrow: emit actionable guidance to `stderr` when the
operator has not supplied a meaningful command shape, then return an `AppError`
that stops execution before daemon startup.

There are two preflight paths:

- bare invocation: a call with no domain, no structured subcommand, and no
  capability probe. This path emits the short domain guidance block and returns
  `AppError::BareInvocation`.
- domain guidance: a call with an unknown domain or a known domain that is
  missing its operation. This path emits contextual guidance and returns
  `AppError::PreflightGuidance`.

This boundary exists specifically to keep operator guidance local, immediate,
and side effect free.

### 21.4 `Locale` type (`crates/weaver-config/src/locale.rs`)

`Locale` is a small newtype around `ortho_config::LanguageIdentifier`. It
accepts only well-formed BCP 47 language tags, so invalid locale strings are
rejected at the shared configuration boundary instead of leaking deeper into
CLI or daemon startup.

The built-in default is `en-US`. That value is part of the current shared
configuration contract and is available from files, environment variables, and
CLI configuration flags like any other config field.

Renderer prose for `definitions get` resolves through the injected
`ortho_config::Localizer` (roadmap 13.2.1), but Weaver still does not resolve
the configured locale into the `Localizer` before clap parse errors are
formatted. Locale selection and bootstrap await OrthoConfig 11.3 and are
tracked as leynos/weaver#451; localized parse errors and command help are
carried by roadmap 13.3.3. The `Locale` configuration type exists so that the
later bootstrap can reuse the validated domain value.

Runtime diagnostics and guidance for the `en-US` catalogue are resolved through
`crates/weaver-cli/src/localizer.rs`'s `build_localizer`, which disables
Fluent's bidirectional isolation marks so Fluent does not wrap interpolated
values in them. A future right-to-left localizer must keep isolation enabled to
retain mixed-direction protection. Caller-supplied text is neutralized at the
human sink (D11 and D26), so isolation controls such as U+2068 and U+2069 reach
the terminal as visible `<U+2068>` and `<U+2069>` spellings rather than
verbatim. New localized diagnostics must reuse `try_build_localizer` or
`build_localizer` rather than construct a `FluentLocalizer` with default
isolation.

Prepared catalogues for the additional tags live under
`crates/weaver-cli/locales/<tag>/messages.ftl` and are validated by
`crates/weaver-cli/tests/localization_catalogues.rs`; they are not embedded or
selectable until the bootstrap lands. The
[localization style guide](localization-styleguide.md), [localization glossary](localization-glossary.md),
and [translator's guide](translators-guide.md) record the terminology,
register, and registration mechanics.

### 21.5 Daemon command execution glue (`crates/weaver-cli/src/runner_glue.rs`)

`runner_glue` extracts the daemon transport path from `lib.rs` so the top-level
runtime stays small enough to scan. Its two `pub(crate)` entry points are:

- **`execute_daemon_command`** — builds a `CommandRequest`, connects to the
  daemon socket (auto-starting the daemon if it is not running), writes the
  request as JSON Lines, and processes daemon response messages, returning a
  `DaemonOutcome`. The outcome carries the process exit code, whether the
  daemon reported status zero, an optional collected definitions document, and
  an optional deferred response error. Transport or IO failures before the
  response write a neutralized, human-readable error to `stderr` and return a
  failed outcome. `CliRunner::deliver_outcome` in `runner.rs` hands any
  collected document to the delivery path before surfacing the response error.

- **`build_request`** — constructs a `CommandRequest` from a
  `CommandInvocation`. For `apply-patch` operations it drains `stdin` into the
  request patch field and returns `AppError::MissingPatchInput` when the
  content is empty after trimming. It also enforces the JSON Lines request size
  cap from `weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES`; oversized stdin
  is rejected with an early request error before patch processing starts. For
  all other operations, it constructs the request without reading `stdin`.

The module keeps connection retry logic in `start_and_retry_daemon`, which
tolerates socket-bind lag after daemon startup, and `write_error_and_fail`, a
small helper that writes a display message to `stderr` and returns
`ExitCode::FAILURE`.

### 21.6 CLI BDD output expectations

`crates/weaver-cli/src/tests/behaviour.rs` keeps `OutputStream` and
`OutputCheck` private to the feature-bound CLI BDD steps. `OutputStream`
selects stdout or stderr and reads its text, while `OutputCheck` pairs that
stream with the unchanged `OutputAssertion` comparison kind before
`assert_output` reads the selected stream. The human-renderer BDD module,
`crates/weaver-cli/src/tests/behaviour_human.rs`, needs terminal facts, width,
locale injection, and styled output comparisons instead, so it asserts against
`TestWorld::stdout_text` and `TestWorld::stderr_text` directly and shares no
part of this contract. Keep both sets of helpers local until a second module
needs the exact same contract.

## 22 Test infrastructure for rename-symbol coverage

### 22.1 `test-support` feature (`weaver-plugins`)

The `weaver-plugins` crate exposes shared contract fixtures behind the
`test-support` Cargo feature. Activate it in a crate's `[dev-dependencies]` to
access:

- `RenameSymbolRequestFixture` / `RenameSymbolResponseFixture` — type aliases
  for the request and response sides of the contract.
- `rename_symbol_request_fixtures()` / `rename_symbol_response_fixtures()` —
  the canonical fixture collections consumed by plugin contract tests.
- `rename_symbol_request_fixture_named(name)` /
  `rename_symbol_response_fixture_named(name)` — look up a single named request
  or response fixture by key and return `Result<_, FixtureError>` instead of
  panicking; a miss yields `FixtureError::Missing { kind, name }`, where `kind`
  is `"request"` or `"response"`.
- `validate_rename_symbol_request_fixture(fixture)` /
  `validate_rename_symbol_response_fixture(fixture)` — run contract validation
  without panicking and return `Result<(), PluginError>` so callers can inspect
  the exact contract failure.
- `assert_rename_symbol_request_fixture_contract` /
  `assert_rename_symbol_response_fixture_contract` — assertion helpers that
  validate a fixture against the `RenameSymbolContract` and return
  `Result<(), FixtureError>`, so callers assert (and panic, if desired) at the
  test boundary rather than inside the shared helper.

`FixtureError` (re-exported as `weaver_plugins::FixtureError`) is the shared
error type for these fallible helpers. It carries three variants:
`Missing { kind, name }` for an unknown fixture name,
`UnexpectedSuccess { kind, name }` for a fixture that was expected to fail
contract validation but did not, and `ContractMismatch { message }` for a
validation failure. It derives `thiserror::Error`, so it converts cleanly into
`anyhow::Error` at a `?`-propagating test boundary.

```toml
[dev-dependencies]
weaver-plugins = { path = "../weaver-plugins", features = ["test-support"] }
```

Typical lookup and validation usage, propagating lookup failures with `?` at a
`Result`-returning test boundary:

```rust
use anyhow::Result;
use weaver_plugins::{
    rename_symbol_request_fixture_named, validate_rename_symbol_request_fixture,
};

fn fixture_satisfies_contract() -> Result<()> {
    let fixture = rename_symbol_request_fixture_named("valid_request")?;
    let result = validate_rename_symbol_request_fixture(&fixture);
    assert!(result.is_ok(), "fixture should satisfy the shared contract");
    Ok(())
}
```

Prefer `.expect("valid_request fixture should exist")` in place of `?` when the
surrounding test function does not return a `Result`.

### 22.2 `FakeDaemon` (`weaver-e2e/tests/test_support/daemon_harness.rs`)

`FakeDaemon` is a lightweight in-process TCP server used by end-to-end snapshot
tests. It binds an ephemeral port, records incoming JSON request payloads, and
writes deterministic responses so that tests run without a real daemon process.

Typical usage:

```rust
let daemon = FakeDaemon::start(1, "renamed_symbol").expect("fake daemon should start");
let endpoint = daemon.endpoint(); // pass to --daemon-socket
// … run CLI command …
let requests = daemon.requests();
daemon.join();
```

Pass `endpoint()` to the `--daemon-socket` flag of the `weaver` binary under
test. Call `join()` after the CLI exits to assert that the background thread
did not panic.

### 22.3 Request-routing helpers (`weaver-e2e/tests/test_support/refactor_routing.rs`)

`refactor_routing` provides the routing logic used inside `FakeDaemon` to
produce capability-resolution payloads:

- `request_arguments(&serde_json::Value)` — extracts the daemon request's flat
  CLI-style argument vector, for example a list containing `--refactoring`,
  `rename`, `--file`, `src/main.py`, `--position`, `1:5`, and
  `new_name=renamed_symbol`.
- `argument_value(arguments, "--file")` — returns the value paired with a flag
  from that flat argument vector, normalizing access to values such as
  `Some("src/main.py")`.
- `language_for_extension(&Path)` — maps `.py` → `"python"`, `.rs` →
  `"rust"`.
- `automatic_resolution_payload(&Path)` — builds the `stderr` JSON for
  automatic provider selection.
- `provider_mismatch_payload(&Path, RequestedProvider)` — builds the `stderr`
  JSON for an explicit-provider mismatch refusal.
- `write_refactor_response(writer, Operation, arguments, renamed_symbol)` —
  orchestrates the full response sequence (optional `stderr` stream, `stdout`
  payload, exit record).
- `write_stdout_exit(writer, payload, status)` — emits the `stdout` stream
  record and the trailing exit envelope used by `FakeDaemon`, for example
  `{"kind":"stream","stream":"stdout","data":"..."}` followed by
  `{"kind":"exit","status":0}`.
- `response_payload_for_operation(Operation, renamed_symbol)` — returns the
  per-operation `stdout` JSON payload.

The `RequestedProvider` and `Operation` enums replace stringly-typed parameters
to reduce the risk of typos in test fixtures.

Typical routing flow inside the fake daemon:

```rust
let arguments = request_arguments(&parsed_request);
let file = argument_value(&arguments, "--file").expect("refactor requests need --file");
let payload = automatic_resolution_payload(std::path::Path::new(file));
```

### 22.4 `refactor_helpers` (`weaverd/src/dispatch/act/refactor/refactor_helpers.rs`)

`refactor_helpers` is a `#[cfg(test)]` support module for the daemon-side
`act refactor` tests. It is split into small inline modules and then
re-exported at the top-level so sibling test modules can import a compact test
API instead of reaching into several implementation details.

#### 22.4.1 Sharing strategy and lint compliance

The original sharing strategy had each test file use
`#[path = "refactor_helpers.rs"]` to re-include the helper source. That made
Rust compile the same file as a separate anonymous module in each test binary
context. Helpers used by another test file, but not by the current one, then
looked unused to the compiler and produced dead-code warnings.

That shape required either a blanket `#![allow(dead_code)]` or per-item
`#[expect(dead_code)]` witnesses to keep the build green. Both approaches are
forbidden by the project lint policy: lint suppressions must not hide stale
helper boundaries, and this helper module should not need any suppression
attributes.

The current approach declares `refactor_helpers` as a proper `#[cfg(test)]`
module in the parent `mod.rs` / `lib.rs` module tree. It is compiled once, and
sibling test files import it through
`use crate::dispatch::act::refactor::refactor_helpers::...`. Because every test
sees the same named module, cross-test helper usage is visible in one compiled
module and the dead-code false positives disappear without suppression
attributes.

Future shared test-helper modules must follow the same rule: add the helper as
a named `#[cfg(test)] mod` in the parent module, and never re-include it with
`#[path]`.

The inline modules are:

- `builders` — request and backend constructors such as `command_request(...)`,
  `build_backends(...)`, `standard_rename_args_for_provider(...)`, and
  `configure_request(...)`.
- `resolutions` — pure constructors for capability-resolution envelopes,
  including `selected_resolution(...)`, `refused_resolution(...)`, and
  `rejected_candidate(...)`.
- `rollback` — runtime test doubles used by rollback-oriented tests.
- `content` — deterministic file-content and diff fixtures, including
  `original_content_for(...)`, `updated_content_for(...)`, and routed patch
  helpers such as `routed_diff_for(...)`.
- `provider_migration` — test-only adapter that loads the published
  `docs/weaver-act-refactor-provider-migration-guide.md` through
  `weaver-docs-gate`'s tested-example loader. `guide_example(...)` returns one
  marked example, `example_arguments(...)` strips the `weaver act refactor`
  prefix and returns daemon request arguments, and `argument_value(...)` reads
  a flag value for fixture setup.
- `stub_runtime` — routing and plugin-execution test double. `RoutingMode`'s
  `Python` and `Rust` variants replace the former `AutomaticPython` and
  `AutomaticRust` variants. With registry-backed routing, an omitted provider
  is refused as `NoMatchingProvider`, a different explicit provider as
  `ExplicitProviderMismatch`, and only a matching explicit provider is selected.
  `RuntimeMode` selects the plugin result: a routed diff, a direct diff, a
  runtime error, a malformed diff, or an empty success.

`RollbackRuntime` and `ExecuteResult` model the two daemon interactions that
rollback tests need to control:

- `RollbackRuntime` implements `RefactorPluginRuntime`, so tests can inject a
  predetermined resolution result and a predetermined plugin execution result
  without spawning a real plugin.
- `ExecuteResult` distinguishes between a successful plugin response
  (`ExecuteResult::Success(PluginResponse)`) and a missing-plugin failure
  (`ExecuteResult::MissingPlugin(&'static str)`), which is enough to exercise
  the rollback and error-reporting paths in `handle(...)`.

The `rollback_tests` module uses these abstractions to assert failure-path
invariants for `act refactor`: the command exits with status `1`, the target
file content remains unchanged, and stderr contains the expected refusal or
runtime error text. That module is intentionally focused on rollback semantics,
while `tests.rs`, `contract_tests.rs`, and `behaviour.rs` cover other aspects
of the refactor handler.

Typical usage pattern in daemon tests:

```rust
let runtime = selected_runtime(
    SelectedResolution {
        capability: weaver_plugins::CapabilityId::RenameSymbol,
        language: "python",
        provider: "rope",
        selection_mode: super::resolution::SelectionMode::ExplicitProvider,
        requested_provider: Some("rope"),
    },
    ExecuteResult::MissingPlugin("rope"),
);

let request = command_request(standard_rename_args_for_provider("notes.py", "rope"));
let mut backends = build_backends(&socket_path);
```

That pattern lets a test build a request, inject a deterministic runtime, and
then call `handle(...)` to assert on exit status, stderr, and any preserved
workspace content. Tests that need fixture content or diff payloads layer in the
`content` helpers instead of hand-writing patch strings.

### 22.5 `requirements` (`weaverd/src/dispatch/act/refactor/requirements.rs`)

`requirements` is the single source of truth for the operator-facing contract of
`act refactor`. It is a non-test module consumed by both the argument-parsing
layer and the test suite to keep validation, guidance text, and supported-value
lists in one place.

The module exposes seven `pub(crate)` functions. The exact signatures live in
Rustdoc; this section records each helper's contract, so the Markdown remains
readable after automated wrapping:

- `supported_provider_names() -> &'static [&'static str]` — returns the
  canonical slice of accepted provider names (e.g. `rope`, `rust-analyzer`),
  sourced from the built-in provider manifest catalogue.
- `supported_refactoring_names() -> &'static [&'static str]` — returns the
  canonical slice of accepted user-facing refactoring names (e.g. `rename`).
- `validate_provider` (`provider: &str`, `metrics: &dyn RefactorMetrics`) —
  delegates to
  `validate_supported(SupportedValueKind::Provider, provider, metrics)` and
  returns `DispatchError::InvalidArguments` with
  `act refactor does not support provider '<value>'` plus the shared guidance
  block when `provider` is not in `supported_provider_names()`.
- `validate_refactoring` (`refactoring: &str`, `metrics: &dyn RefactorMetrics`)
  — delegates to
  `validate_supported(SupportedValueKind::Refactoring, refactoring, metrics)`
  and returns `DispatchError::InvalidArguments` with
  `act refactor does not support refactoring '<value>'` plus the shared
  guidance block when `refactoring` is not in `supported_refactoring_names()`.
- `validate_supported` — private helper shared by the two public validators,
  taking a `SupportedValueKind`, the value, and `&dyn RefactorMetrics`. It
  checks `value` against `kind.supported()`, increments the matching rejection
  counter through `kind.increment_rejection(metrics)`, and emits the reject
  warning or accept debug event.
- `effective_operation(...)` — maps a user-facing refactoring name to the
  underlying plugin capability operation string (`"rename"` →
  `"rename-symbol"`), returning the same unsupported-refactoring
  `DispatchError::InvalidArguments` as `validate_refactoring(…)` for unknown
  user-facing names.
- `capability_for_operation(...)` — maps a capability operation string to its
  `CapabilityId` variant (`"rename-symbol"` → `CapabilityId::RenameSymbol`),
  returning `DispatchError::InvalidArguments` with
  `act refactor does not support capability resolution for '<operation>'` and
  the supported capability-operation tokens for unknown operations.
- `missing_requirements_error() -> DispatchError` — builds the deterministic
  `DispatchError::InvalidArguments` with `act refactor requires ...`, every
  required flag (`--provider <plugin>`, `--refactoring <operation>`,
  `--file <path>`, `--position <line:col>`), valid provider and refactoring
  values, and a next-command example derived from the first supported
  provider/refactoring or the `<plugin>` / `<operation>` placeholders. Called
  by the argument-builder when one or more required flags are absent.

Both public validators are instrumented with `tracing` spans at `debug` level.
The `GuidanceValues` struct carries the provider and refactoring lists into
guidance construction so the next-command example and the shared error block
stay sourced from one place.

The full rendered message for each failure path is guarded by committed `insta`
snapshots under `crates/weaverd/src/dispatch/act/refactor/snapshots/`. The
snapshot tests sit beside the existing substring assertions: they fail on any
change to the message structure, covering the required-flag list, the valid
provider and refactoring lists, the trailing-argument rules, and the
next-command guidance. After an intentional message change, run
`cargo insta review`, inspect the proposed snapshots, and commit the accepted
files so CI fails on an unintentional reformat.

## 23 `weaver-lsp-host` BDD world rebuild guarantee

`crates/weaver-lsp-host/src/tests/support/world.rs` defines `TestWorld`, the
BDD fixture that owns the `LspHost` under test plus its registered stub
language servers. Steps mutate a `TestWorld` through methods such as
`request_definition`, `notify_did_open`, and `rebuild_host`, then assert on the
recorded `last_error`, `last_definition`, `last_references`,
`last_diagnostics`, or `last_capabilities` fields.

`TestWorld::rebuild_host(overrides)` replaces the host and its stub-server
registrations using the configs previously set with `TestWorld::set_configs`.
Registration can fail partway through — for example when a config's
`initialization_error` causes `RecordingLanguageServer::failing_initialize` to
report a registration failure for one of several stub servers. `rebuild_host`
builds the replacement `LspHost` and handle map in local variables and only
assigns them to `self.host` and `self.handles` after every registration in the
loop has succeeded. A mid-loop failure therefore returns `Err` without mutating
`self.host`, `self.handles`, or `self.active_overrides`, leaving the previously
built world exactly as it was before the failed call. Tests that want to
exercise this path call `set_configs` with a config that is known to fail, call
`rebuild_host` again, and assert that the pre-existing host and handles are
unchanged.

This guarantee is specific to `TestWorld::rebuild_host`; other crates
(`weaverd`, `weaver-sandbox`, `weaver-cli`) have their own internal
`TestWorld`-style harnesses that are not covered by this section.

### 23.1 Capability sets and request dispatch

`weaver-lsp-host` is split into four modules with a deliberate dependency
direction:

- `server` owns the `LanguageServer` trait and `ServerCapabilitySet`.
- `capability` owns `CapabilityKind`, `CapabilitySource`, and
  `CapabilitySummary`, and consumes `weaver-config`'s `CapabilityMatrix`
  alongside them.
- `host` owns `LspHost`, `Session`, `CallContext`, and the dispatch helpers.
- `adapter` provides the process-backed `LanguageServer` implementation.

`capability` depends on `server`, `weaver-config`, and `language`; `server`
depends only on `capability::CapabilityKind`; and `host` depends on `server`,
`capability`, and `weaver-config`. Adaptors implement the trait without knowing
how negotiation or dispatch works. `host` combines the two at runtime, while
`capability` itself imports `ServerCapabilitySet` to resolve each language's
advertised capabilities.

`ServerCapabilitySet` stores a `BTreeSet<CapabilityKind>` rather than one
boolean per capability. New capabilities are added by extending
`CapabilityKind` and adding a builder (`with_*`) plus accessor (`supports_*`)
pair, so existing adaptors keep compiling and an unadvertised capability is
unavailable by default. `supports(capability)` is the general query.
Negotiation is `resolve_state` in `crates/weaver-lsp-host/src/capability.rs`,
which calls `ServerCapabilitySet::supports(capability)` directly; the
`supports_*()` accessors are convenience wrappers for callers outside the
negotiation path.

Every request routes through the same three stages:

1. The public request method constructs a `CallContext` describing the
   language, operation, and optional required capability. Capability-gated
   requests reach it through `call_with_capability`, which pairs a `CallSpec`
   (capability plus operation) with the context; notifications construct the
   ungated context directly with `CallContext::for_operation`.
2. `call_with_session` borrows the session and override matrix from
   `session_mut`, initialises the server on first use, and then enforces the
   capability: an unavailable capability returns
   `LspHostError::CapabilityUnavailable` with the negotiation `source`.
3. The closure runs against the server and any `LanguageServerError` is mapped
   to `LspHostError::Server` carrying the operation that failed.

Keeping the three stages separate means capability negotiation decisions live
in exactly one function, and each public request method is a one-line
composition rather than a copy of the checks. `session_mut` is private
precisely so that no caller can hold a session borrow outside these stages;
adding a public accessor would allow code to issue requests that bypass
capability negotiation.

### 23.2 Process adapter layout, cleanup and framing

The adapter code lives in these files:

- `host/mod.rs` holds `LspHost` and its dispatch helpers; `host/call_context.rs`
  holds `CallContext` and `CallSpec`.
- `adapter/process/mod.rs` holds `ProcessLanguageServer`; `process/debug.rs`
  holds its `Debug` rendering, which survives a poisoned state mutex;
  `process/tests.rs` holds its unit tests.
- `adapter/lifecycle.rs` holds the child cleanup helpers, and
  `adapter/lifecycle_tests.rs` their tests.
- `adapter/transport/mod.rs` holds `StdioTransport`; `transport/framing.rs`
  holds the header helpers.

`ReapableChild` is the seam the cleanup helpers are generic over. It exposes
the two operations cleanup needs, `kill` and `wait`; `std::process::Child`
implements it by forwarding to its inherent methods, and the tests supply a
`FakeChild` that can be told to refuse either call, because a real `Child`
cannot be made to fail on demand. Two policies sit on top of it:

- `kill_and_reap` attempts both steps whatever the first returns, because a
  failed kill does not prove the process has gone. An unresponsive server uses
  it, since the server must not outlive its deadline.
- `kill_then_reap` waits only after a successful kill, because waiting on a
  process that refused the signal can block teardown for as long as the process
  lives. The drop path uses it.

Each failed step logs one warning on the `weaver_lsp_host::adapter` target
carrying the language and the error. The `FakeChild` tests pin the message,
target, fields and call counts of each case. `stop_unresponsive` sets the
adapter state to `Stopped` before cleanup runs, so the transition does not
depend on either call succeeding.

`transport/framing.rs` reads and writes only the LSP envelope:
`Content-Length: <n>\r\n\r\n` followed by exactly `n` bytes. `write_framed`
writes the header, the body and a flush. `read_content_length` reads header
lines until the blank line that ends the block. After trimming, a line counts
as the length header only if it begins with the exact prefix `Content-Length:`
followed by one ASCII space, so `Content-Length: 7` is recognised and
`Content-Length:7` is ignored; every other line is ignored too. A later
duplicate wins. Its failures are `TransportError::Io` with `UnexpectedEof` when
the stream closes inside the header block, `TransportError::InvalidHeader` when
the value does not parse as a `usize` (non-numeric, negative or out of range),
and `TransportError::MissingContentLength` when the block ends without one.

## 24 Act-refactor position parsing and byte-offset conversion

The daemon-side `act refactor` implementation accepts user-facing source
positions and converts them into the internal plugin contract shape before
dispatch. The E2E daemon harness mirrors the command argument shape documented
in the earlier
`Request-routing helpers (weaver-e2e/tests/test_support/refactor_routing.rs)`
section; the production conversion path lives in the daemon modules described
below.

### 24.1 `positions` (`weaverd/src/dispatch/act/refactor/positions.rs`)

`crates/weaverd/src/dispatch/act/refactor/positions.rs` owns parsing and error
reporting for human source positions.

`LineCol` is the validated domain type for one-indexed line and
Unicode-character column values.
`parse_line_col(value: &str) -> Result<LineCol, DispatchError>` accepts
`LINE:COL` values. Both components are one-indexed, and zero values are
rejected before request construction continues.

The daemon passes the content, line, column and optional file path to
`line_col_to_byte_offset`. It keeps tracing and path-aware argument errors
local. Card extraction maps failures to
`CardExtractionError::PositionOutOfRange`. Both adapters use
`weaver_syntax::scalar_position_offset` for one-based human coordinates. Keep
Tree-sitter byte columns and Language Server Protocol (LSP) UTF-16 code units
separate.

An empty source has no lines. Each LF terminates a line without creating a
trailing empty line. A CR immediately before LF or at the end of the source is
hidden. An interior CR counts as one scalar, as do tabs and combining marks.
The column after the final scalar is an insertion point before the terminator.
Zero or larger out-of-range coordinates fail.

For example, in `"é\r\n🦀x"`, `1:2` selects byte 2 before CRLF, `2:2` selects
byte 8 at `x`, and `2:3` selects byte 9 at the end of the source. In `"\n"`,
only `1:1` is valid and selects byte 0.

The conversion scans preceding lines and the requested scalar prefix without
allocating an index. A release probe with overflow checks enabled compared the
previous daemon arithmetic with the shared function. Over seven runs on a busy
Linux host, 30 lookups at the insertion point of a 1 MiB line of four-byte
scalars took a median of 43 ms before and 53 ms after. For 1000 lookups of
column 2 in the last of 500 `"aé\r\n"` lines, the medians were 7.8 ms and 5.0
ms. Variation exceeded the observed differences. Neither workload establishes a
need for a persistent index.

The [Kani harness](../proofs/positions/kani.rs) includes the production
converter directly. It checks symbolic `u32` coordinates on a fixed source with
an unwind bound of 6. The [Verus lemma](../proofs/positions/verus.rs) relates a
sequence of successive byte boundaries to the sum of the preceding scalar
widths. The correspondence assumes Rust's `char_indices` yields each scalar
start in order and the appended string length supplies the final boundary. The
lemma does not verify the standard library. Run these checks from the
repository root with the respective tools and a compatible solver installed.

```sh
kani proofs/positions/kani.rs
verus proofs/positions/verus.rs
```

### 24.2 `metrics` (`weaverd/src/dispatch/act/refactor/metrics.rs`)

`crates/weaverd/src/dispatch/act/refactor/metrics.rs` defines
`RefactorMetrics`, the metrics port for `act refactor`. It records position
parse and conversion failures plus the argument-validation failures that refuse
a request before plugin work begins: missing required flags, missing flag
values, conflicting `--position` and `offset=` arguments, malformed or
interleaved trailing arguments, unsupported providers, and unsupported
refactorings. `AtomicRefactorMetrics` is the production implementation; it uses
private, process-local `AtomicU64` counters. `NullRefactorMetrics` is the
test-only no-op implementation, and `CountingRefactorMetrics` records
increments so tests can assert exactly one counter moved per rejection.

`parse_refactor_args` receives metrics and increments the matching counter at
each rejection point. `prepare_plugin_request` threads the same metrics into
rename mapping and increments the conversion-error counter when
`line_col_to_byte_offset` fails.

Crate-visible accessors expose the current process-local counts for every
counter. Exporter integration remains pending RFC 0001 and issue `#122`.

### 24.3 `arguments` (`weaverd/src/dispatch/act/refactor/arguments/mod.rs`)

`RefactorArgs` carries the optional `position: Option<LineCol>` field alongside
`provider`, `refactoring`, `file`, and trailing `KEY=VALUE` arguments. The
internal `RefactorArgsBuilder` has the matching `position: Option<LineCol>`
field so parsing stores the validated domain value instead of preserving a raw
string for later reparsing.

The `--position` flag path runs through `parse_position_flag`. That helper
consumes the flag value, delegates to `parse_line_col` for early validation,
and then stores the validated `LineCol` on `RefactorArgs`. The builder also
rejects requests that provide both `--position` and deprecated trailing
`offset=` before request building begins. The byte-offset conversion happens
later, after request building has loaded the target file content.

Validation is observable at the dispatch target. `parse_refactor_args` is
instrumented at `DEBUG` level and records the argument count; the builder,
`validate_provider`, and `validate_refactoring` create nested spans. Each
accepted flag emits a `debug!` event, while each rejection emits a `warn!`
event whose `event` field names the failure (`missing_required_flags`,
`missing_flag_value`, `conflicting_position_arguments`,
`malformed_trailing_arguments`, `unsupported_provider`,
`unsupported_refactoring`, or `invalid_position`). The instrumentation only
adds spans, events, and counter increments; it does not change the
`DispatchError` variants or the JSONL transport envelope.

### 24.4 `request_building` (`weaverd/src/dispatch/act/refactor/request_building/mod.rs`)

`CapabilityMappingContext` carries the data needed to translate user-facing
arguments into the plugin contract: `capability`, `file_path`, `file_content`,
and `position`. `file_content` is deliberately part of the context because
`LINE:COL` cannot be converted to a byte offset without the target source text.

`apply_capability_argument_mapping` dispatches by `context.capability`.
Currently only `CapabilityId::RenameSymbol` has a mapping; other capabilities
leave plugin arguments unchanged.

`apply_rename_symbol_mapping` applies the rename-specific argument rules in a
fixed order:

1. Reject the request when `position` already exists in `plugin_args`, because
   trailing `position=` is reserved for the internal plugin contract.
2. When `--position` is present, convert the parsed `LineCol` to a byte offset
   with `line_col_to_byte_offset`.
3. When only the deprecated form is present, consume `offset=` from
   `plugin_args` and forward it as the plugin-contract `position` value.
4. Return an invalid-arguments error when neither `--position` nor `offset=`
   is available.

## 25 Runtime paths and process supervision

`RuntimePaths` in `weaver-config` gives the CLI and daemon one canonical set of
runtime artefact paths for a configured endpoint. Unix socket endpoints use the
socket's parent directory. TCP endpoints use the per-user runtime directory:
the platform runtime directory on Unix, with a per-user temporary directory
fallback, and the temporary directory on non-Unix platforms.

The default endpoint retains the legacy names `weaverd.lock`, `weaverd.pid`, and
`weaverd.health`. Other endpoints use those prefixes with a SHA-256 identifier
derived from the complete endpoint, including its transport and, for TCP, host
and port. This keeps artefacts for distinct endpoints separate without putting
endpoint text in filenames. `RuntimePaths::from_config` derives the paths and
creates the runtime directory; use `RuntimePaths::from_config_readonly` when
paths are needed without filesystem changes. The public accessors expose the
runtime directory, each full artefact path, and each artefact filename.

`ProcessGuard` owns the daemon's runtime lock for the guard's lifetime. It
opens the persistent lock file relative to the capability-opened runtime
directory, then locks that same open file: supported Unix targets use `flock`,
Solaris uses `fcntl` plus a process-local guard, and Windows uses `LockFileEx`.
The lock file remains in place during normal cleanup so another process cannot
race by locking a different inode. On Solaris, the child reacquires the
process-associated lock after daemonization; the parent's lock holds until the
parent exits.

When startup finds an existing lock file, it tries to take the OS lock before
consulting the recorded PID. A free lock is reclaimed even when the recorded
PID still names a live process, because that number may have been reused after
the original daemon exited. A held lock is reported as already running when the
recorded PID is live, and as already in progress when no live PID is recorded.
The launch binds its endpoint while still holding the lock, and only a
successful bind lets it remove the predecessor's stale PID and health files.
Binding can fail because another daemon, possibly an older release that holds
no lock, still serves the endpoint; that daemon's PID file is then the only way
to stop it, so a failed launch must leave it in place. On normal guard cleanup,
the guard removes the PID and health files it wrote and retains the persistent
lock file; a guard that never wrote a PID removes neither. The `sha2`
dependency derives endpoint identifiers, `rustix` provides Unix file-lock
operations, and `windows-sys` exposes the Windows `LockFileEx` and
`UnlockFileEx` APIs.

### 25.1 Test infrastructure for runtime paths

`crates/weaverd/src/tests/support/` holds the helpers that daemon tests use to
exercise endpoint-scoped runtime artefacts without touching a real daemon's
files.

`TestConfigLoader` (`config_loader.rs`) provisions a Unix socket path under a
temporary directory. Its `runtime_paths` method loads that configuration and
derives `RuntimePaths` with `from_config_readonly`, so a test sees the same
endpoint-scoped lock, PID, and health names that production derives while no
runtime directory is created as a side effect.

`ProcessTestWorld` (`process_world.rs`) stores those derived paths and exposes
`lock_path`, `pid_path`, and `health_path`. Scenarios assert against those
accessors rather than fixed `weaverd.*` names, which keeps the behavioural
features independent of the endpoint identifier.

`terminate_before_pid_write`
(`crates/weaverd/src/process/guard/test_support.rs`) acquires a real
`ProcessGuard` on the runtime directory and simulates a launch that dies after
taking the lock but before it writes a PID. The world's method of the same name
delegates to it, and the resulting stale lock exercises startup reclamation.

`ProcessTestWorld::lock_exists` returns `Result<bool, String>` rather than a
plain `bool`: `Ok(true)` and `Ok(false)` report a successful existence check,
while `Err` reports that the check itself failed. A permission or I/O error is
therefore surfaced instead of being flattened into "absent", which would let a
test pass for the wrong reason.

`ProcessTestWorld::wait_for_condition` takes a predicate returning
`Result<bool, String>` and polls it until it reports `true` or the wait
deadline expires. A predicate error is returned immediately rather than being
retried until the timeout, so a broken probe fails the step with its own
diagnosis instead of a misleading "timed out waiting for …" message.

The end-to-end counterpart lives in
`crates/weaver-e2e/tests/runtime_artefacts/`. Its `main.rs` carries
`#![cfg(unix)]` because the scenario drives real `weaver` and `weaverd`
processes over Unix sockets; the module is therefore compiled and run only on
Unix hosts. Unlike the daemon unit tests, it derives the expected artefact
names through the public `RuntimePaths` API rather than the `test-support`
helpers, so the assertions exercise the same surface a user's configuration
reaches.

The scenario starts two daemons on two non-default Unix endpoints that share
one runtime directory, then checks endpoint isolation end to end. It first
asserts that the two endpoints derive distinct lock, PID, and health names.
After both daemons are running it writes legacy `weaverd.pid` and
`weaverd.health` decoys into the shared directory and confirms that
`weaver status` reports the endpoint-scoped PID rather than the decoy. Stopping
endpoint A must remove A's PID and health files while retaining A's persistent
lock, and must leave endpoint B's daemon running with its artefacts intact. The
scenario then removes B's PID file and confirms that `weaver stop` refuses to
signal a reachable socket it cannot verify, before stopping B normally and
checking the same cleanup contract. A `DaemonGuard` sends `SIGTERM` to any
daemon still recorded as running when the test unwinds, so a failed assertion
does not leak processes.

The scenario's process probes use the `nix` crate, declared as a Unix-only
development dependency in `crates/weaver-e2e/Cargo.toml` under
`[target.'cfg(unix)'.dev-dependencies]` with the `signal` feature enabled. That
feature supplies both the signal-0 existence probe and the `SIGTERM` cleanup
path; the dependency is scoped to Unix targets because the whole module is.

## 26 Dispatch lifecycle observability internals

This section documents the dispatch and startup-observability helpers added for
daemon request handling and CLI lifecycle guidance. The pieces are
intentionally small: dispatch owns request telemetry at the daemon boundary,
while lifecycle monitoring owns the runtime files that explain daemon readiness.

### 26.1 `DispatchConnectionHandler` (`weaverd/src/dispatch/handler/`)

`crates/weaverd/src/dispatch/handler/` is split into three modules:

- `mod.rs` owns orchestration. It implements `DispatchConnectionHandler`,
  wires the transport `ConnectionHandler` trait, reads one JSONL request,
  validates it, routes it through `DomainRouter`, and writes response or exit
  records.
- `reader.rs` owns bounded JSONL reading. It reads from `ConnectionStream`,
  retries interrupted reads, preserves partial requests at EOF, and rejects
  lines above `JSONL_REQUEST_MAX_LINE_BYTES`.
- `structured_event.rs` owns structured dispatch event serialization and
  emission. It builds JSON payloads, redacts request bodies, and sends events
  through tracing.

`DispatchConnectionHandler::new` takes four constructor arguments:

- `backends: BackendManager` gives routed commands access to shared daemon
  backends.
- `workspace_root: PathBuf` is passed into `DomainRouter::new` so request
  routing can resolve workspace-relative operations consistently.
- `endpoint: impl Into<String>` records the socket or TCP endpoint handling
  the request. Structured dispatch events include this value for operator
  correlation.
- `runtime_paths: RuntimePaths` supplies the selected runtime directory and
  endpoint-scoped health-snapshot path, so logs and CLI guidance point at the
  same runtime artefacts.

The connection flow is:

1. `handle` delegates to the synchronous dispatch path.
2. `receive_request` reads bytes, parses `CommandRequest`, validates the
   command, and emits rejection events for read, parse, and validation failures.
3. Valid requests emit a `dispatching_request` event with domain, operation,
   endpoint, runtime directory, and request size metadata.
4. `route_request` calls `DomainRouter::route` through `BackendManager` and
   writes either the domain result status or a structured error response.

Event emission stays in the receive-request path because the handler still has
the raw request size, endpoint, runtime directory, and failure classification
at that point. Extracting emission away from that boundary would either pass a
large context object through parse and validation helpers, or lose the
distinction between client disconnects, read failures, malformed JSON, invalid
commands, and oversized requests.

### 26.2 Structured dispatch events

`StructuredEventMetadata` carries optional domain, operation, size, and
maximum-size fields for structured dispatch logs. Its constructors and builder
methods keep event construction explicit:

- `none()` creates metadata with no domain or operation, used when the request
  was not parseable enough to identify a command.
- `new(domain, operation)` records the command target for routed or validated
  requests.
- `with_size(size)` records the observed request size.
- `with_max_size(max_size)` records the configured upper bound for size
  failures.
- `extend_payload(payload)` appends whichever metadata fields are present to a
  JSON object.

`StructuredDispatchEvent` contains the event name, endpoint, runtime directory,
metadata, and five optional sensitive request fields:

- `patch`
- `body`
- `source`
- `env`
- `full_payload`

`serialize_structured_event` always includes `event`, `endpoint`,
`runtime_dir`, and the endpoint-scoped health path supplied by `RuntimePaths`,
then extends the payload with metadata. If any sensitive field is present, the
serializer writes the field with the `"<redacted>"` marker rather than the
original content. That keeps structured logs useful for diagnosing dispatch
failures without exposing patch contents, request bodies, source text,
environment values, or complete payloads.

`emit_structured_event` formats the event as JSON and logs it to
`DISPATCH_TARGET`. It uses `tracing::error!` when `is_error` is true and
`tracing::info!` otherwise. Both paths include the event name, human message,
and serialized payload under the same target so downstream tracing filters can
collect dispatch telemetry consistently.

### 26.3 `monitoring_readers` (`weaver-cli/src/lifecycle/monitoring_readers.rs`)

`monitoring_readers` centralizes runtime-file reads for daemon lifecycle
monitoring. It exists so health and PID files share the same missing-file,
empty-file, read-error, and parse-error semantics.

The `define_reader!` macro generates concrete typed readers from a small
contract: the return type, the `LifecycleError` variant for I/O failures, the
variant for parse failures, and the parser expression. The generated reader
trims file content, treats empty content as absent, and maps parse failures to
the configured semantic lifecycle error.

`read_optional_file` reads a file from the already-open runtime directory. It
returns `Ok(None)` for `NotFound`, because missing runtime files are expected
during daemon startup and shutdown. Other I/O errors are returned for the
caller to classify.

`read_and_parse` combines optional-file reading with parse handling. It maps
read errors through the caller-provided read-error constructor and delegates
non-empty content to the caller-provided parse closure.

The concrete readers have these return semantics:

- `read_health` returns `Ok(Some(HealthSnapshot))` when the configured health
  snapshot is present and valid JSON, `Ok(None)` when the file is missing or
  empty, `Err(LifecycleError::ReadHealth { .. })` when reading fails, and
  `Err(LifecycleError::ParseHealth { .. })` when JSON parsing fails.
- `read_pid` returns `Ok(Some(u32))` when the PID file is present and contains
  a valid integer, `Ok(None)` when it is missing or empty,
  `Err(LifecycleError::ReadPid { .. })` when reading fails, and
  `Err(LifecycleError::ParsePid { .. })` when integer parsing fails.

### 26.4 `runtime_dir` in lifecycle errors

`LifecycleError::LaunchDaemon` and `LifecycleError::StartupFailed` both carry
`runtime_dir: PathBuf`. `StartupFailed` also carries the endpoint-scoped
`health_path: PathBuf` supplied by `RuntimePaths`. The CLI keeps these paths
with the errors because startup guidance is produced after the lower-level
lifecycle operation has already failed.

For launch failures, guidance can tell the operator where to inspect runtime
artefacts even when the daemon process never starts. For startup failures,
guidance uses the endpoint-scoped health path and points directly at the health
snapshot that should explain why readiness was not reached.

`startup_readiness_guidance` keeps the shared alternatives layout for
`StartupFailed`, `StartupTimeout`, and `StartupAborted`. It is private to
`actionable_guidance.rs` and should remain limited to those lifecycle variants.
Other modules use `write_startup_guidance`, so the constructor's details and
operator-facing wording stay owned by the CLI renderer.

## 26 Plugin protocol round-trip test helper

The JSON round-trip assertion in `crates/weaver-plugins/src/protocol/tests.rs`
is private to those protocol tests. It handles serialization, deserialization,
and equality; each caller retains its protocol-specific assertions. Reuse it
within that module only, rather than exporting a test-support API for an
unrelated protocol.

## 27 Milestone 4.1.5: formula model and normalization pipeline

Pull request #104 introduced the canonical formula model together with the
normalization and validation stages that sit between YAML parsing and query
plan construction. The pipeline lowers both grammar generations parsed by
`sempai_yaml` (`LegacyFormula` and `MatchFormula`) into one canonical
`Formula`, then rejects structurally invalid formulas before any plan is built.

- `crates/sempai-core/src/formula.rs` — canonical `Formula`, `Atom`, and
  `Decorated<T>` types.
- `crates/sempai/src/normalize.rs` — legacy and v2 lowering.
- `crates/sempai/src/normalize_constraints.rs` — `where` clause parsing.
- `crates/sempai/src/semantic_check/` — structural validation and
  diagnostics.
- `crates/sempai/src/engine.rs` — pipeline wiring and `QueryPlan`.

The sections below document the model and each pipeline stage in the order in
which a rule traverses them. Section 14 remains a short summary of the same
milestone.

### 27.1 The `Formula` and `Atom` model

`sempai_core::formula::Formula` is the single tree shape consumed by later
stages. A node is a leaf atom, a boolean combination, or a context constraint:

```rust
pub enum Formula {
    /// A leaf pattern or regex atom.
    Atom(Atom),
    /// Negation: the inner formula must not match.
    Not(Box<Decorated<Self>>),
    /// Context constraint: the anchor must be inside a match of the inner.
    Inside(Box<Decorated<Self>>),
    /// Context constraint: the inner must match somewhere in scope.
    Anywhere(Box<Decorated<Self>>),
    /// Conjunction: all branches must match.
    And(Vec<Decorated<Self>>),
    /// Disjunction: at least one branch must match.
    Or(Vec<Decorated<Self>>),
}
```

The variants divide into two groups:

- Match candidates — `Atom`, `And`, and `Or` can produce a match.
- Constraint forms — `Not`, `Inside`, and `Anywhere` restrict or remove
  matches instead of producing one.

The semantic validator relies on this distinction when deciding whether a
conjunction contains a positive term (Section 27.4).

Leaves are represented by `Atom`:

```rust
pub enum Atom {
    /// A host-language pattern snippet.
    Pattern(PatternAtom),
    /// A regex pattern.
    Regex(RegexAtom),
    /// A raw Tree-sitter query (escape hatch).
    TreeSitterQuery(TreeSitterQueryAtom),
}
```

- `Atom::Pattern(PatternAtom)` — carries `text`, the raw host-language code
  fragment written with Semgrep tokens.
- `Atom::Regex(RegexAtom)` — carries `pattern`, the regular expression source.
- `Atom::TreeSitterQuery(TreeSitterQueryAtom)` — carries `query`, a direct
  Tree-sitter query string used as an escape hatch. Normalization also uses it
  as a non-matchable placeholder for dependency principals (Section 27.3).

### 27.2 The `Decorated<T>` wrapper

Every formula node travels inside `Decorated<T>`, which keeps metadata beside
the node it applies to:

```rust
pub struct Decorated<T> {
    /// The core formula or atom.
    pub node: T,
    /// Optional `where` constraint clauses.
    pub where_clauses: Vec<WhereClause>,
    /// Optional alias binding name.
    pub as_name: Option<String>,
    /// Optional fix template text.
    pub fix: Option<String>,
    /// Source span for diagnostic anchoring.
    pub span: Option<SourceSpan>,
}
```

- `node` — the wrapped `Formula` (or the metadata point being decorated).
- `where_clauses` — normalized `where` constraints attached to this node.
- `as_name` — the optional alias binding written with `as`.
- `fix` — the optional autofix template. Normalization carries the text
  through; Sempai does not apply fixes at this stage.
- `span` — the source location used to anchor diagnostics.

`Formula::And` and `Formula::Or` store `Vec<Decorated<Formula>>`, while `Not`,
`Inside`, and `Anywhere` store `Box<Decorated<Formula>>`. Metadata therefore
travels with each subtree rather than with the tree as a whole. When a parsed
node has no span of its own, normalization copies the enclosing rule span into
`span` as a fallback when one is present; if no fallback span is available
either, the node carries no diagnostic location.

### 27.3 Normalization pipeline (`normalize.rs`)

`normalize_search_principal` is the crate-internal entry point. It accepts a
parsed `SearchQueryPrincipal` plus an optional fallback `SourceSpan` and returns
`Result<Decorated<Formula>, DiagnosticReport>`. The generation-specific workers
`normalize_legacy` and `normalize_match` are private and recursive.

The algorithm proceeds in five steps:

1. Dispatch on the principal variant: `Legacy` calls `normalize_legacy`,
   `Match` calls `normalize_match`, and `ProjectDependsOn` calls
   `normalize_dependency_principal`.
2. Recursively map every syntax variant onto canonical constructors. Unary
   forms share one helper that normalizes the child and then wraps it in `Not`,
   `Inside`, or `Anywhere`.
3. Parse `where` clauses with `parse_constraint`, attaching the resulting
   `WhereClause` values to the `Decorated` node that owns them.
4. Thread the optional fallback `SourceSpan` through the recursion so a
   produced node carries a diagnostic location when one is available.
5. Return the decorated tree, or propagate the `DiagnosticReport` produced by
   a malformed recognized `where` clause.

Table: Legacy keys lowered to canonical `Formula` constructors

| Legacy clause                            | Canonical constructor               |
| ---------------------------------------- | ----------------------------------- |
| `pattern: "..."`                         | `Formula::Atom(Atom::Pattern(...))` |
| `pattern-regex: "..."`                   | `Formula::Atom(Atom::Regex(...))`   |
| `patterns: [...]`                        | `Formula::And([...])`               |
| `pattern-either: [...]`                  | `Formula::Or([...])`                |
| `pattern-not: ...`                       | `Formula::Not(Box<...>)`            |
| `pattern-inside: ...`                    | `Formula::Inside(Box<...>)`         |
| `pattern-not-inside: ...`                | `Formula::Not(Inside(...))`         |
| `pattern-not-regex: "..."`               | `Formula::Not(Atom(Regex(...)))`    |
| `semgrep-internal-pattern-anywhere: ...` | `Formula::Anywhere(Box<...>)`       |

Table: v2 `match` keys lowered to canonical `Formula` constructors

| v2 clause                  | Canonical constructor                |
| -------------------------- | ------------------------------------ |
| `"..."` (string shorthand) | `Formula::Atom(Atom::Pattern(...))`  |
| `pattern: "..."`           | `Formula::Atom(Atom::Pattern(...))`  |
| `regex: "..."`             | `Formula::Atom(Atom::Regex(...))`    |
| `all: [...]`               | `Formula::And([...])`                |
| `any: [...]`               | `Formula::Or([...])`                 |
| `not: ...`                 | `Formula::Not(Box<...>)`             |
| `inside: ...`              | `Formula::Inside(Box<...>)`          |
| `anywhere: ...`            | `Formula::Anywhere(Box<...>)`        |
| `where`, `as`, `fix`       | `Decorated<Formula>` metadata fields |

Three details are specific to normalization:

- A legacy `patterns` array is split by clause kind. Formula entries become
  `And` branches; constraint entries become `where_clauses` on the enclosing
  `And` decorator.
- A v2 decorated object is normalized first, then its `where`, `as`, and `fix`
  values are re-attached to the resulting decorator, because the canonical
  model stores them on the wrapper rather than on the inner node.
- A `r2c-internal-project-depends-on` principal has no formula body, so it
  lowers to the non-matchable placeholder
  `(__NONEXISTENT_NODE__) @_dependency_check`. The dependency payload is not
  retained: `normalize_dependency_principal` ignores it, and `QueryPlan` stores
  only the rule identifier, language, and formula. Dependency execution
  semantics remain a later milestone.

### 27.4 Semantic validation (`semantic_check/`)

`semantic_check/mod.rs` exposes two validation stages. `validate_formula`
checks formula-tree structure; `semantic_check/analysis.rs` performs one
recursive walk that collects per-subtree facts and merges them upwards, so a
parent operator can judge its branches without a second traversal.
`validate_constraints` walks the decorated tree for constraint payload
semantics; it is currently a placeholder pending execution-layer context; see
issue #152.

Structural validation enforces these rules:

- `InvalidNotInOr` — an `Or` branch subtree must not contain a `Not`.
  Negated terms have no defined meaning inside a disjunction, so the formula is
  rejected with `E_SEMPAI_INVALID_NOT_IN_OR`. The first occurrence wins, and
  this diagnostic is reported ahead of a missing-positive-term failure because
  it is the more specific defect.
- `MissingPositiveTermInAnd` — an `And` must contain at least one positive
  match-producing term. An `Atom` is positive, while `Not`, `Inside`, and
  `Anywhere` clear positivity for their entire subtree. An `And` or `Or` is
  positive when at least one of its direct branches is positive. A conjunction
  with no positive branch is rejected with
  `E_SEMPAI_MISSING_POSITIVE_TERM_IN_AND`, so `And(Not(Atom))` fails even
  though the negated subtree contains an atom.
- Depth limit — nesting above `MAX_FORMULA_DEPTH` (1000) is rejected with
  `E_SEMPAI_SCHEMA_INVALID`, keeping the recursive analysis clear of the stack
  limit.

The operator-precedence reference exempts metavariable-pattern contexts from
the conjunction rule. The current constraint model stores a
`metavariable-pattern` body as text in `Constraint::MetavariablePattern` rather
than as an `And` subtree, so no conjunction from that context reaches the
check; the validator therefore needs no exemption branch.

Diagnostics select a span per rule. `InvalidNotInOr` prefers the negation's own
span, then the containing `Or` branch span, then the `Or` span or its inherited
fallback. `MissingPositiveTermInAnd` prefers the `And` span, then the first
branch that carries a span, then the inherited fallback. Normalization supplies
the enclosing rule span as that fallback on every node it produces; it does not
extract spans for individual formula nodes.

For example, this tree is rejected because the disjunction contains a negation:

```rust
use sempai_core::formula::{Atom, Decorated, Formula, PatternAtom};

fn decorate(node: Formula) -> Decorated<Formula> {
    Decorated {
        node,
        where_clauses: vec![],
        as_name: None,
        fix: None,
        span: None,
    }
}

let pattern = decorate(Formula::Atom(Atom::Pattern(PatternAtom {
    text: String::from("foo"),
})));
let formula = decorate(Formula::Or(vec![decorate(Formula::Not(Box::new(
    pattern,
)))]));

// validate_formula(&formula) returns a diagnostic with
// `E_SEMPAI_INVALID_NOT_IN_OR` and the message
// "negated terms are not allowed inside disjunction (Or/pattern-either)".
```

### 27.5 Engine wiring

`Engine::compile_yaml` performs the stages in a fixed order, and any failure
short-circuits with a `DiagnosticReport`:

1. Parse the YAML rule file with `parse_rule_file`.
2. Validate that every rule uses a mode the engine can execute; only `search`
   mode proceeds today.
3. Select search principals and normalize each one with
   `normalize_search_principal`, using `rule.rule_span()` as the fallback span.
4. Run `validate_formula` and then `validate_constraints` on the normalized
   formula.
5. Compile one plan per declared language and return
   `Ok(Vec<QueryPlan>)`.

A plan carries the rule identifier, the target language, and the validated
formula:

```rust
pub struct QueryPlan {
    rule_id: String,
    language: Language,
    formula: Arc<Decorated<Formula>>,
}
```

`QueryPlan::formula()` exposes the shared formula for tests and integration. The
`Arc` lets every language plan for one rule reference the same normalized tree
instead of cloning it. The earlier `_plan` placeholder field no longer exists.

### 27.6 Constraint parsing boundary (`normalize_constraints.rs`)

`normalize_constraints.rs` is the serialization boundary for rule `where`
clauses. It accepts raw YAML-backed JSON values and lowers them into
`sempai_core::formula::Constraint` domain values, keeping the core formula
types independent of transport formats.

`parse_constraint` recognizes two clause kinds by key:

- `metavariable-regex` — becomes `Constraint::MetavariableRegex` with the
  `metavariable` and `regex` strings. The regex is not compiled here.
- `metavariable-pattern` — becomes `Constraint::MetavariablePattern` with the
  `metavariable` and `pattern` strings.

Any other clause is preserved lossily as `Constraint::Other`, which holds the
parsed JSON value re-serialized as text. YAML formatting and comments are not
preserved, but unknown shapes survive normalization. A recognized key with a
malformed body produces `E_SEMPAI_SCHEMA_INVALID`, blamed on the fallback span
because the clause value carries no span of its own.

## 28 Human renderer internals

The localized human renderer for `definitions get` (roadmap 13.2.1, ADR 0016)
is assembled from pure policy, typed text, layout, and thin adapters. This
section records where each responsibility lives and the conventions a
contributor must keep when extending it.

### 28.1 Module map

- `weaver-config/src/presentation/` owns layered settings: `plain`, `width`,
  `color`, and `no_pager`, with defaults, file, environment, and command-line
  layers validated before merge. `boolean.rs`, `color.rs`, `columns.rs`, and
  `validate.rs` hold the parsers and provenance reporting; `mod.rs` exposes
  `PresentationConfig`, `PresentationOverrides`, and `PresentationError`.
- `weaver-cli/src/presentation/` owns the pure policy. `probe.rs` turns the
  environment and stream descriptors into `HostFacts`; `policy.rs` maps
  settings, facts, and output format to a `Policy`; `pager_command.rs` parses
  `PAGER`; `progress.rs` holds the time-driven progress state machine and its
  stderr writer.
- `weaver-cli/src/terminal/` owns the process adapters: `ProcessStreams`
  answers descriptor probes and `ProcessPager` starts the resolved pager, holds
  conditional interrupt and quit handlers, and classifies its wait status.
- `weaver-cli/src/output/text/` owns `SafeText`, classification, and fitting.
  `output/document/` owns the role-tagged document buffer and its styled and
  erased painting. `output/definitions/` builds the summary table, narrow
  labelled blocks, source context, and plain spoken lines. `output/render/`
  remains the shared location renderer for other human commands.
- `weaver-cli/src/output/delivery/` owns the single-sink rule, pager outcome
  handling, and the deferred payload notice written before delivery;
  `output/messages/` owns the renderer message vocabulary.
- `weaver-cli/src/daemon_output/` owns daemon response handling: `response`
  reads JSON Lines messages into events and carries the caller-supplied
  response-line bound without performing any stream I/O, `forward` writes
  streamed payloads, drives optional progress, collects definitions payloads,
  and flushes the streams, `definitions` renders collected definitions payloads
  without stream I/O and attaches a malformed-payload notice to the document,
  and `mod.rs` shares the stream-forwarding helpers.
- `weaver-cli/src/runner.rs` orchestrates parsing, preflight, configuration,
  daemon execution, and delivery; `runner_glue.rs` owns request building and
  the daemon transport, selecting the response-line bound for the response mode
  and requesting the progress writer built by `daemon_output::progress_writer`
  from the resolved policy, localized waiting text, and process clock.
- `weaver-cli/src/presentation/progress.rs` keeps the frame state machine pure
  and injects a `Clock` into `ProgressWriter`, so wall-clock time is read only
  through the boundary the caller supplies; the forwarding path passes the
  writer and the standard-error sink explicitly.

`presentation` and `output` are pure and import no adapter. Pager, source, and
configuration access enter through the `Pager`, `SourceProvider`, and
`ConfigLoader` ports; production adapters are chosen only at `run` or `main`.

### 28.2 Safe-text rule

Every foreign string bound for a human terminal passes through
`output::text::neutralize`, `neutralize_lines`, or (for streamed output)
`StreamNeutralizer` before it can be written. Foreign strings include source
lines, file paths from URIs, daemon payloads, configuration values echoed in
errors, and diagnostics. A raw payload must not be formatted or concatenated
into styled output directly: `SafeText` is the only type the document builder
accepts, so bypassing neutralization requires changing the type, not just
forgetting a call.

Neutralization replaces unsafe scalars with visible `<U+XXXX>` spellings; tabs
expand to four-cell stops. Line feeds separate lines of a `Document`, and the
bounded role SGR sequences are emitted by `Document` itself, never carried in
`SafeText`. Formatted messages are neutralized again before writing, because a
localizer or interpolated value may introduce unsafe characters.

Streamed daemon output uses `output::text::StreamNeutralizer`, which carries
the running column, zero-width run, and pending CRLF state across message
chunks and writes bounded buffers without building a `SafeText` piece table.
Complete lines still use `neutralize` or `neutralize_lines`.

`SafeText` stores its neutralized text once with one packed metadata byte per
logical piece, and the `output::text` helpers provide wrapping, windowing, and
cell queries over that representation. A long source line therefore costs
storage proportional to its text and piece count, not one descriptor struct per
character, mixed shapes remain bounded, and a narrow decorated view does not
materialize a full-line width vector. Wrapped segments are emitted through a
forward cursor so bounded-width output does not rescan the line per segment.
`Piece` remains the logical layout unit yielded by iteration, including for
escaped scalars and expanded tabs. `Document` appends role-tagged safe text
into one output buffer and erases its role SGR sequences for unstyled output,
so a near-limit tab-heavy line wrapped at a bounded width retains one buffer
proportional to the painted text rather than millions of line and span records;
`Document::into_paint` hands that buffer to delivery without copying when no
erasure is needed.

### 28.3 Adding a message

Renderer prose is defined once in `output/messages/mod.rs`: add a `Message`
variant with its Fluent identifier and English fallback, then add the same
identifier to `locales/en-US/messages.ftl` and to every prepared catalogue under
`locales/*/messages.ftl`. Run
`cargo test -p weaver-cli --test localization_catalogues`; it fails until every
catalogue carries the new identifier. If the value cannot be translated
immediately, carry it in English and add the identifier to
`PENDING_TRANSLATION` in `tests/localization_catalogues.rs` rather than leaving
a catalogue short. Command-surface help identifiers follow the same rule
against the same catalogues.

### 28.4 The pseudo-terminal harness

`crates/weaver-e2e/tests/terminal_contexts/` proves terminal-sensitive
behaviour that an in-process double cannot: colour decision, progress
animation, and paging. `support/pty.rs` opens one pseudo-terminal pair and
attaches each standard stream independently, so a test can mix a terminal with
a pipe in the same invocation. The child starts in a new session with the
pseudo-terminal as its controlling terminal, making it the foreground process
group so a written `\x03` reaches the pager like Ctrl-C. One `unsafe`
`pre_exec` call sets up that session and controlling terminal, documented with a
`SAFETY` comment in `support/pty_io.rs`.

`support/pty_io.rs` owns the descriptor plumbing, reader threads, process-group
cleanup, and `ONLCR` normalization. `terminal_contexts/support.rs` builds a
fixture with a fake daemon, source files, and an isolated environment;
`terminal_contexts/pager/` holds the Table 5 pager rows and the D6 outcome
cases. `Session` records the terminal's local line-discipline modes before the
child starts and exposes the current modes so the interrupt test can assert
that the pager restored them.

The harness requires a Unix host. `weaver-cli` uses `terminal_size` for stream
sizes and, on Unix, `rustix` and `signal-hook` for terminal and pager
behaviour; the `weaver-e2e` dev-dependencies enable `rustix`'s `pty`,
`termios`, and `process` features under `cfg(unix)`.
