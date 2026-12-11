# Weaver `act refactor` provider migration guide

## Who should read this

Operators, scripts, and editor integrations that invoke `weaver act refactor`
must read this guide when upgrading across the boundary introduced by PR
\#102[^1]. That change made `--provider` a required argument. An invocation
that omits the flag and relies on automatic provider routing now fails during
argument validation, before the daemon reads the target file, starts a backend,
or launches a plugin.

This guide describes the pull-request boundary rather than a released version,
because no tag in this checkout identifies the first release that carried the
change.

## Impact at a glance

| Priority    | Area                       | What to do                                                                                  |
| ----------- | -------------------------- | ------------------------------------------------------------------------------------------- |
| Required    | Every `act refactor` call  | Pass `--provider` with the plugin name that matches the target language.                    |
| Required    | Scripts and editor tooling | Replace implicit routing with an explicit provider; do not infer it at run time.            |
| Required    | Error handling             | Treat the missing-provider diagnostic as a validation failure; no fallback route exists.    |
| Recommended | Rename position arguments  | Keep `offset=` only as a transitional compatibility path and move to `--position LINE:COL`. |
| Optional    | Provider rollout           | Pin the provider name in shared tooling so every caller selects the same plugin.            |

_Table 1: Breaking changes when moving to the explicit-provider contract._

## 1. Add `--provider` to every invocation

Before PR #102, the daemon accepted an optional provider: the flag was not
required. When it was omitted, `weaverd` inferred the language from `--file`
and selected a registered plugin that declared the `rename-symbol` capability.
The current contract removes that fallback, so the provider must name the
plugin explicitly.

The before examples below reproduce the historical syntax. The current daemon
rejects them with the missing-provider diagnostic quoted under
[Common errors and fixes](#common-errors-and-fixes).

### Python rename with `rope`

Before:

<!-- tested-example: provider-migration-python-before -->
```sh
weaver act refactor --refactoring rename --file src/main.py offset=4 new_name=renamed_symbol
```

After:

<!-- tested-example: provider-migration-python-after -->
```sh
weaver act refactor --provider rope --refactoring rename --file src/main.py offset=4 new_name=renamed_symbol
```

### Rust rename with `rust-analyzer`

Before:

<!-- tested-example: provider-migration-rust-before -->
```sh
weaver act refactor --refactoring rename --file src/main.rs offset=3 new_name=renamed_symbol
```

After:

<!-- tested-example: provider-migration-rust-after -->
```sh
weaver act refactor --provider rust-analyzer --refactoring rename --file src/main.rs offset=3 new_name=renamed_symbol
```

The provider names are the built-in actuator registrations. `rope` handles
Python rename flows, and `rust-analyzer` handles Rust rename flows. The
[act refactor](users-guide.md#act-refactor) section of the user's guide records
the current command syntax and flag semantics.

## 2. Match the provider to the target language

| Provider        | Language | Capability      | Registration                                       |
| --------------- | -------- | --------------- | -------------------------------------------------- |
| `rope`          | Python   | `rename-symbol` | Built-in actuator registration, 30-second timeout. |
| `rust-analyzer` | Rust     | `rename-symbol` | Built-in actuator registration, 60-second timeout. |

_Table 2: Built-in `act refactor` providers and the languages they support._

The daemon validates the provider name before plugin resolution. An unknown
provider is rejected with a deterministic error that lists the supported names.
A registered provider that does not support the target language is refused
during capability resolution with `explicit_provider_mismatch`; a provider that
lacks the requested capability is refused with `provider_lacks_capability`. See
[parameter semantics and valid values][parameter-semantics] and
[refusal reason codes][refusal-codes] for the full validation contract.

## 3. Plan the move from `offset=` to `--position`

`offset=` remains accepted when `--position` is absent, so the provider change
does not force a position rewrite in the same step. The daemon emits this
warning on stderr before capability resolution and plugin execution:

<!-- tested-example: provider-migration-offset-warning -->
```text
Warning: 'offset=' is deprecated; use '--position LINE:COL' instead.
```

Do not pass both forms together; that combination is rejected. The
[rename position migration guide][position-migration] records the replacement
syntax and the one-indexed `LINE:COL` contract.

## Why `--provider` became mandatory

PR #102 replaced the optional provider model with an explicit contract for
three reasons:

- Implicit routing hid mistakes. Omitting the flag removed any opportunity to
  validate the provider name, and automatic selection made the chosen plugin an
  implementation detail rather than an operator decision.
- Two daemon installations with different registries could route the same
  command differently. Naming the provider makes the selection reproducible.
- The daemon can now reject an incomplete invocation in one deterministic
  response that lists every required flag, the supported providers, and a
  concrete next command. Validation happens before capability resolution, file
  I/O, backend startup, and plugin execution, so a rejected request cannot
  partially modify the workspace.

The authoritative decision record is the ExecPlan
[2.3.4 Return complete argument requirements for `act refactor`][ep]. It
records the contract, the alternatives considered, and the acceptance criteria
that produced the current behaviour. The user-facing contract appears under
[act refactor][act-refactor],
[parameter semantics and valid values][parameter-semantics], and
[expected behaviour of the worked examples][worked-examples].

## What does not need to change

- Invocations that already pass `--provider` keep working unchanged. The flag
  name, supported values, and trailing `KEY=VALUE` arguments are unchanged.
- The JSONL request and response envelope, exit statuses, output formats, and
  the Double-Lock safety flow are unchanged.
- `--refactoring rename`, `--file`, `--position`, and `new_name=` retain their
  semantics.
- `offset=` remains a compatibility path until its removal. No immediate action
  is required beyond scheduling the move to `--position`.
- Other domains and commands, including `observe`, `verify`,
  `act apply-patch`, and `act apply-rewrite`, are unaffected.

## Migration checklist

- [ ] Add `--provider rope` to every `act refactor` invocation that targets
      Python.
- [ ] Add `--provider rust-analyzer` to every `act refactor` invocation that
      targets Rust.
- [ ] Remove any wrapper that omitted `--provider` and depended on automatic
      routing.
- [ ] Update error handling to treat the missing-provider diagnostic as a
      permanent validation failure.
- [ ] Schedule replacement of `offset=` with `--position LINE:COL`.
- [ ] Run the updated commands in a staging workspace before rolling them out.

## Common errors and fixes

- **Error:** `invalid arguments: act refactor requires --provider <plugin>,
  --refactoring <operation>, --file <path>, and --position <line:col>`
  - **Fix:** Add `--provider` with a supported name. The error block lists the
    providers and refactorings that the daemon accepts, then prints a concrete
    next command. See [act refactor](users-guide.md#act-refactor).
- **Error:** `invalid arguments: act refactor does not support provider
  '<name>'`
  - **Fix:** Use `rope` for Python or `rust-analyzer` for Rust. The same error
    block lists the supported provider names.
- **Error:** exit status `1` with a `CapabilityResolution` record containing
  `"refusal_reason":"explicit_provider_mismatch"`
  - **Fix:** Align the provider with the target language, or correct `--file`
    when it names a file in a different language.

## Related documentation

- [User's guide: act refactor][act-refactor]
- [User's guide: parameter semantics and valid values][parameter-semantics]
- [User's guide: expected behaviour of the worked examples][worked-examples]
- [User's guide: validation logging][validation-logging]
- [Rename position migration guide][position-migration]
- [ExecPlan 2.3.4][ep]

[act-refactor]: users-guide.md#act-refactor
[parameter-semantics]: users-guide.md#parameter-semantics-and-valid-values
[refusal-codes]: users-guide.md#refusal-reason-codes
[position-migration]: weaver-act-refactor-rename-position-migration-guide.md
[worked-examples]: users-guide.md#expected-behaviour-of-the-worked-examples
[validation-logging]: users-guide.md#validation-logging
[ep]: execplans/2-3-4-return-argument-requirements-for-act-refactor.md

[^1]: <https://github.com/leynos/weaver/pull/102>
