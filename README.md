# Weaver

[![Ask DeepWiki](https://deepwiki.com/badge.svg)](
https://deepwiki.com/leynos/weaver)

A human-friendly, agent-native semantic command-line tool.

Weaver is your AI agent's best friend when it comes to understanding and
modifying code. We believe the shell should speak the language of semantics—not
just bytes and lines—so we've built a tool that brings deep code intelligence
to your terminal.

## What is Weaver?

Weaver is a Rust-based CLI tool that provides semantic operations on codebases
through a simple, composable interface. It follows the UNIX philosophy: small,
focused tools that communicate clearly and play nicely with existing shell
utilities like `jq`, `xargs`, and `find`.

Under the bonnet, Weaver runs a daemon (`weaverd`) that orchestrates language
servers, syntax analysers, and specialized plugins—all sandboxed for
safety—while the lightweight CLI (`weaver`) lets you issue commands and stream
results. Whether you're an AI agent planning a refactor or a human debugging a
tricky rename, Weaver gives you the semantic primitives you need.

## Status

Weaver is in active early development before the first v0.1.0 release. The
repository already contains the CLI/daemon architecture, shared configuration,
Language Server Protocol (LSP) hosting, Tree-sitter syntax support, graph and
card foundations, plugin infrastructure, sandboxing, and write-operation safety
harness work. The public command surface is now being reset around
[ADR 0007](docs/adrs/adr-0007-agent-native-command-surface.md), which makes the
0.1.0 target human-friendly and agent-native without preserving compatibility
with the prototype `observe` / `act` / `verify` grammar.

The prototype `weaver observe graph-slice` command is available as of milestone
7.2.1 and returns a deterministic same-file card slice; typed-edge traversal is
roadmap work. See the
[graph-slice reference](docs/users-guide.md#observe-graph-slice) in the user's
guide for the response contract.

Check the [roadmap](docs/roadmap.md) for the current build sequence and the
[user's guide](docs/users-guide.md) for the split between current prototype
commands and the 0.1.0 target contract.

## Key features

- **Semantic operations as shell verbs** — Current prototype commands expose
  code intelligence today; the 0.1.0 target moves to resource-first commands
  such as `definitions get`, `references list`, and `symbols rename`.
- **Agent-native output contracts** — The target surface keeps readable human
  defaults while making `--json` the stable machine-readable path.
- **Multi-layer fusion** — Combines Language Server Protocol (LSP), Tree-sitter
  parsing, and call graph analysis for comprehensive code understanding.
- **Zero-trust sandboxing** — External tools run in isolated environments using
  Linux namespaces and seccomp-bpf filters.
- **Graceful degradation** — When a capability isn't available, Weaver tells you
  what's missing and suggests alternatives.

## Components

Weaver is organized as a Cargo workspace with dedicated crates for the CLI,
daemon, configuration, LSP hosting, syntax parsing, graph support, cards,
plugins, sandboxing, Sempai query planning, build utilities, and end-to-end
tests. See [the repository layout](docs/repository-layout.md) for the current
crate map and planned component ownership.

## Getting started

Here's the quickest path to your first Weaver command:

```sh
# Start the daemon
weaver daemon start

# Query a symbol definition
weaver definitions get --uri file:///path/to/main.rs --position 42:17

# Check daemon status
weaver daemon status

# Stop the daemon when you're done
weaver daemon stop
```

For full installation, configuration, and usage instructions, please see the
[User's Guide](docs/users-guide.md). It covers daemon lifecycle management,
configuration layering, and the complete command reference.

## Building from source

Weaver requires the pinned **Nightly Rust toolchain `nightly-2026-11-06`** for
local builds. The workspace `.cargo/config.toml` uses options that require the
Nightly toolchain, so stable Rust is not sufficient for local Cargo builds in
this checkout. To build:

On Linux, install the `mold` linker first: the workspace `.cargo/config.toml`
links Linux builds with it, and Cargo applies that to a bare release build too.

```sh
make release
```

`make release` adds neither the configuration's frontend flag nor `mold`, and
forwards any `RUSTFLAGS` you export. The bare equivalent,
`cargo +nightly-2026-11-06 build --release`, takes the frontend flag (and
`mold` on Linux) because Cargo applies the configuration to every build.

To run the test suite:

```sh
cargo +nightly-2026-11-06 test --workspace
```

### Toolchain prerequisites

The workspace `.cargo/config.toml` enables Nightly-only build settings (the
parallel frontend and the native metadata key). Install the pinned toolchain
with:

```sh
rustup toolchain install nightly-2026-11-06
```

Set a local override so Cargo uses that pinned Nightly automatically in this
checkout:

```sh
rustup override set nightly-2026-11-06
```

If this prerequisite is missing, the failure mode is often opaque: Cargo may
report unstable `-Z` option errors. When that happens, verify the pinned
Nightly toolchain first, then investigate the workspace itself.

## Documentation

- [User's Guide](docs/users-guide.md) — Configuration, daemon lifecycle, and
  command reference
- [Design Document](docs/weaver-design.md) — Architecture, philosophy, and
  technical deep-dive
- [Roadmap](docs/roadmap.md) — Development phases and upcoming features

## Licence

Weaver is released under the [ISC License](LICENSE).
