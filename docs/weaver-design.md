# Weaver: Final Design Document & Roadmap

## Executive Summary

This document presents the fourth-generation design and strategic roadmap for
`Weaver`, a human-friendly, agent-native semantic command-line tool. Moving
beyond the initial proof-of-concept, this design solidifies `Weaver` as a
high-performance, secure, and composable tool built entirely in Rust. Its core
mission is to provide a robust interface for understanding and modifying
codebases by orchestrating semantic operations across a wide array of
programming languages while keeping humans, scripts, and agents on one command
contract.

The architectural philosophy of `Weaver` represents a deliberate departure from
monolithic, integrated solutions like the Serena Model Context Protocol Server.
Instead, `Weaver` is conceived as a suite of composable UNIX-style primitives.
It keeps JSON Lines (JSONL) as the internal daemon and provider transport,
while the public `weaver` command exposes two first-class renderers from one
schema-backed command contract. The default renderer is localized and readable
for humans at a terminal. The `--json` renderer is stable, non-localized, and
parseable for agents and scripts. This approach treats semantic operations not
as features within a closed application, but as fundamental resources in the
developer's shell.

The system's intelligence is derived from a layered "Semantic Fusion Engine"
that integrates data from three distinct sources: the Language Server Protocol
(LSP) for deep semantic understanding, Tree-sitter for fast and fault-tolerant
syntactic analysis, and a dedicated graph module for relational insights like
call graphs. This fusion of, at times, noisy and incomplete data streams allows
`Weaver` to construct a more accurate and resilient "world model" of the target
codebase.

A paramount design consideration is safety, especially in the context of AI
agent-driven execution. `Weaver` implements a zero-trust security model, where
all external tools---including LSP servers and specialized refactoring
plugins---are executed within a restrictive sandbox. All code modifications are
subjected to a novel "Double-Lock" safety harness, a two-phase verification
process that uses Tree-sitter for syntactic validation and LSP for semantic
integrity checks. This ensures that any proposed change is both syntactically
correct and does not introduce new compilation or type errors before it is
committed to the filesystem.

This document provides a comprehensive survey of the existing tooling and
academic literature that informs these design decisions. It details the refined
system architecture, presents a technical deep dive into each core component,
outlines the strategy for security and sandboxing, and describes advanced
capabilities tailored for agents, such as capability-aware orchestration,
structured introspection, selector pipelines, and project onboarding via
Retrieval-Augmented Generation (RAG). The report culminates in a revised,
phased development roadmap that prioritizes safety, incremental value delivery,
and the progressive enhancement of the tool's intelligence.

## 1. Vision and Strategic Positioning

This section establishes the foundational principles of `Weaver`, positioning
it not merely as a new tool, but as a proponent of a distinct architectural
paradigm for AI-driven software development. It contrasts this philosophy with
existing approaches to articulate its unique strategic value.

### 1.1. The Weaver Philosophy: Semantics as a Composable Primitive

The core vision of `Weaver` is rooted in the enduring principles of the UNIX
philosophy: build simple, single-purpose tools that interoperate
effectively.^1^ In an era of increasingly complex and integrated development
environments,

`Weaver` champions a return to this model of composability. Its central thesis
is that to effectively empower AI agents, semantic code operations should not
be locked away within monolithic applications or proprietary protocols.
Instead, they must be exposed as fundamental, composable primitives, accessible
directly from the command line.

The public command contract is the modern embodiment of this philosophy for
structured data. Just as traditional UNIX tools operate on streams of plain
text, `Weaver` operates on resources that can be rendered for humans by default
or as structured JSON with `--json`. This decision ensures immediate and
universal interoperability with a vast ecosystem of existing tools. An AI
agent, or a human user, can pipe selector records from a `weaver` command
directly into utilities like `jq` for filtering and transformation, `less` for
inspection, and `xargs` for batch processing.^3^

Within this paradigm, `Weaver` adopts resource-first command names and
community-consistent verbs. The 0.1.0 target grammar uses examples such as:

```sh
weaver definitions get --uri file:///src/main.rs --position 10:5
weaver references list --uri file:///src/main.rs --position 10:5
weaver diagnostics list --workspace .
weaver symbols list --query 'fn $name(...)'
weaver symbols rename --query 'fn process_request(...)' --new-name run_request
weaver symbols rename --uri file:///src/main.rs --position 10:5 --new-name run
weaver patches apply --file changes.patch --dry-run
weaver context --json
```

The historical `observe` / `act` / `verify` domain grammar is useful prototype
evidence, but it is superseded by ADR 0007 for the 0.1.0 target. The future
public surface describes resources, selectors, and capabilities directly.
Observe-style resource commands emit selector records that act-style mutation
commands can consume directly or after ordinary UNIX filtering:

```sh
weaver symbols list --query 'fn $NAME(...)' --json \
  | jq -c '
      if .schema == "weaver.selector.v1" then
        select((.captures.NAME.text? // "") | startswith("old_"))
      else
        .
      end
    ' \
  | weaver symbols rename --selectors - --replace-prefix old_ --with-prefix new_
```

Sempai one-liner queries are a first-class selector form, peer to position
references. This keeps code semantics a scriptable building block without
forcing callers through provider-specific commands or hidden session state.

### 1.2. Architectural Counterpoint: A Comparative Analysis of Weaver and Serena

To fully appreciate the strategic design of `Weaver`, it is instructive to
compare it with its primary inspiration, the Serena Model Context Protocol
(MCP) Server. While both tools aim to provide LLMs with semantic understanding
of code, they do so through fundamentally different architectural and
philosophical lenses. Serena represents a powerful, integrated, and
agent-centric approach, while Weaver champions a decoupled, composable, and
environment-centric model.

Serena is architected as a sophisticated MCP server, designed to integrate
tightly with MCP-compatible clients such as IDEs, local GUIs, and dedicated
command-line interfaces.^5^ It functions as a stateful intermediary, managing
project contexts, onboarding processes, and even a "memory" system to enhance
an LLM's understanding over a session.^5^ The primary interaction model is
conversational or tool-calling, mediated by the MCP specification and its
corresponding SDKs.^6^ This makes Serena a first-class citizen within the
burgeoning MCP ecosystem, offering a rich, out-of-the-box experience for
supported clients.^8^

`Weaver`, in contrast, is architected as a suite of command-line tools that
expose semantic operations directly to the shell environment. Its client-daemon
architecture is a performance optimization, but its public interface remains
the universal standard of STDIN and STDOUT, communicating via JSONL streams.
This design choice fundamentally decouples the "semantic engine" from any
specific LLM, agent framework, or client application.

This distinction is more than a technical preference; it dictates the nature of
each tool's ecosystem and its capacity for future evolution. Serena's ecosystem
is defined by the set of clients that explicitly implement the Model Context
Protocol. Its evolution is intertwined with the evolution of the MCP standard
itself. It operates within what can be considered a structured ecosystem of
tools that interoperate through a shared, high-level protocol.^2^

Weaver's ecosystem, by contrast, is the entire universe of past, present, and
future command-line utilities that can process structured text. Its potential
for integration is not predefined by a specific protocol but is emergent,
limited only by the user's ability to combine tools in novel ways. This
positions Weaver for a broader range of applications, including not just AI
agents but also CI/CD automation, custom developer scripts, and interactive
shell usage. While Serena is built for structured integration, Weaver is built
for emergent composition.

#### Table 1: Weaver vs. Serena: A Philosophical and Architectural Comparison

| Dimension             | Weaver                                                       | Serena MCP Server                                          |
| --------------------- | ------------------------------------------------------------ | ---------------------------------------------------------- |
| **Core Philosophy**   | Composable UNIX Primitive                                    | Integrated Agent Toolkit                                   |
| **Interaction Model** | Command-line (JSONL streams over STDIN/STDOUT)               | Model Context Protocol (RPC/Tool-Calling)                  |
| **Ecosystem**         | Universal (any shell tool: `jq`, `xargs`, `find`, etc.)      | Specific (MCP-compatible clients: IDEs, GUIs, etc.)        |
| **State Management**  | Primarily stateless commands; daemon amortizes startup cost  | Stateful session management (project onboarding, memories) |
| **Security Model**    | Process-level sandboxing (zero-trust for all external tools) | Application-level permissions (e.g., read-only mode)       |
| **Extensibility**     | Sandboxed plugins (isolated external processes)              | Internal tool adaptation and framework integration         |
| **Primary User**      | Shell environment (human or AI agent)                        | LLM via an MCP client                                      |

## 2. System Architecture: A Composable, Multi-Layered Approach

The architecture of `Weaver` is designed to be robust, performant, and
extensible, reflecting its core philosophy of composable, layered intelligence.
It separates the high-cost initialization of language analysis tools from the
rapid execution of commands, and it fuses multiple data sources to build a
comprehensive model of the codebase.

### LSP host structure

The host, rust-analyzer plugin, and end-to-end (E2E) client share the
synchronous `weaver_framing::lsp` codec. Each adapter owns its child, clocks,
response attempts, and error mapping. The host retains bytes. The plugin and
E2E client decode UTF-8 after framing. The typed `lsp-server::Message` API
would require JSON decoding at the byte transport boundary. Extracting the
common envelope instead preserves byte transparency and uses the existing
bounded LF reader without adding a dependency.

The shared reader also exposes `read_frame_with_diagnostics` for adapter-owned
refusal reporting. It uses the same parser as `read_frame` and passes only a
static category and configured byte limit. The host logs those fields; the
rust-analyzer adapter preserves them in its output error. No header values or
payloads enter diagnostics.

The reader charges every line ending and the blank separator to both the 8 KiB
line limit and the 32 KiB header budget. These leave room for extension fields
while bounding repeated small headers. It trims outer whitespace, accepts LF
and CRLF, and ignores unknown UTF-8 fields. Only the exact prefix
`Content-Length:` (one space) introduces a length. The last recognized length
wins, but any malformed or excessive recognized value fails at once. Only ASCII
digits are accepted. EOF before the separator or the end of the body is a
stream failure. The writer emits a CRLF header, the exact body, then flushes.
Both directions allow 64 MiB per body to accommodate large document and symbol
messages. These limits exclude queued frames and underlying reader buffers. A
reader must honour the standard buffered read contract, including retaining
unconsumed bytes.

The following class diagram captures the structure of the `weaver-lsp-host`
module, showing how capability negotiation, session state, and language server
adaptors fit together:

```mermaid
classDiagram
    class LspHost {
        -CapabilityMatrix overrides
        -HashMap~Language, Session~ sessions
        +new(overrides: CapabilityMatrix) LspHost
        +register_language(language: Language, server: Box~LanguageServer~) Result~(), LspHostError~
        +initialize(language: Language) Result~CapabilitySummary, LspHostError~
        +capabilities(language: Language) Option~CapabilitySummary~
        +goto_definition(language: Language, params: GotoDefinitionParams) Result~GotoDefinitionResponse, LspHostError~
        +references(language: Language, params: ReferenceParams) Result~Vec~Location~, LspHostError~
        +diagnostics(language: Language, uri: Uri) Result~Vec~Diagnostic~, LspHostError~
        +did_open(language: Language, params: DidOpenTextDocumentParams) Result~(), LspHostError~
        +did_change(language: Language, params: DidChangeTextDocumentParams) Result~(), LspHostError~
        +did_close(language: Language, params: DidCloseTextDocumentParams) Result~(), LspHostError~
        +prepare_call_hierarchy(language: Language, params: CallHierarchyPrepareParams)
          Result~Option~Vec~CallHierarchyItem~~, LspHostError~
        +incoming_calls(language: Language, params: CallHierarchyIncomingCallsParams)
          Result~Vec~CallHierarchyIncomingCall~, LspHostError~
        +outgoing_calls(language: Language, params: CallHierarchyOutgoingCallsParams)
          Result~Vec~CallHierarchyOutgoingCall~, LspHostError~
        +hover(language: Language, params: HoverParams) Result~Option~Hover~, LspHostError~
        -call_with_capability(language: Language, spec: &CallSpec, call: FnOnce)
          Result~T, LspHostError~
        -call_with_session(context: &CallContext, call: FnOnce) Result~T, LspHostError~
        -ensure_initialized(language: Language, session: &mut Session,
          overrides: &CapabilityMatrix) Result~CapabilitySummary, LspHostError~
        -session_mut(language: Language) Result~(&mut Session, &CapabilityMatrix), LspHostError~
    }

    class Session {
        -Box~LanguageServer~ server
        -SessionState state
    }

    class SessionState {
        <<enum>>
        Pending
        Ready(summary: CapabilitySummary)
    }

    class CallContext {
        -Language language
        -Option~CapabilityKind~ capability
        -HostOperation operation
        +for_operation(language: Language, operation: HostOperation) CallContext
        +with_capability(language: Language, operation: HostOperation,
          capability: CapabilityKind) CallContext
    }

    class CallSpec {
        +CapabilityKind capability
        +HostOperation operation
    }

    class LanguageServer {
        <<interface>>
        +initialize() Result~ServerCapabilitySet, LanguageServerError~
        +goto_definition(params: GotoDefinitionParams) Result~GotoDefinitionResponse, LanguageServerError~
        +references(params: ReferenceParams) Result~Vec~Location~, LanguageServerError~
        +diagnostics(uri: Uri) Result~Vec~Diagnostic~, LanguageServerError~
        +did_open(params: DidOpenTextDocumentParams) Result~(), LanguageServerError~
        +did_change(params: DidChangeTextDocumentParams) Result~(), LanguageServerError~
        +did_close(params: DidCloseTextDocumentParams) Result~(), LanguageServerError~
        +prepare_call_hierarchy(params: CallHierarchyPrepareParams)
          Result~Option~Vec~CallHierarchyItem~~, LanguageServerError~
        +incoming_calls(params: CallHierarchyIncomingCallsParams)
          Result~Option~Vec~CallHierarchyIncomingCall~~, LanguageServerError~
        +outgoing_calls(params: CallHierarchyOutgoingCallsParams)
          Result~Option~Vec~CallHierarchyOutgoingCall~~, LanguageServerError~
        +hover(params: HoverParams) Result~Option~Hover~, LanguageServerError~
    }

    class ServerCapabilitySet {
        -BTreeSet~CapabilityKind~ supported
        -Option~PositionEncodingKind~ position_encoding
        +new(definition: bool, references: bool, diagnostics: bool) ServerCapabilitySet
        +with_call_hierarchy(supported: bool) ServerCapabilitySet
        +with_hover(supported: bool) ServerCapabilitySet
        +with_position_encoding(encoding: Option~PositionEncodingKind~) ServerCapabilitySet
        +supports(capability: CapabilityKind) bool
        +supports_definition() bool
        +supports_references() bool
        +supports_diagnostics() bool
        +supports_call_hierarchy() bool
        +supports_hover() bool
        +position_encoding() Option~&PositionEncodingKind~
    }

    class LanguageServerError {
        -String message
        -Option~Error~ source
        +new(message: String) LanguageServerError
        +with_source(message: String, source: Error) LanguageServerError
        +message() &str
    }

    class CapabilityKind {
        <<enum>>
        Definition
        References
        Diagnostics
        CallHierarchy
        Hover
        +key() &str
    }

    class CapabilitySource {
        <<enum>>
        ServerAdvertised
        ForcedOverride
        DeniedOverride
        MissingOnServer
    }

    class CapabilityState {
        +CapabilityKind kind
        +bool enabled
        +CapabilitySource source
        +new(kind: CapabilityKind, enabled: bool, source: CapabilitySource) CapabilityState
    }

    class CapabilitySummary {
        -Language language
        -BTreeMap~CapabilityKind, CapabilityState~ states
        +language() Language
        +state(capability: CapabilityKind) CapabilityState
        +states() Iterator~CapabilityState~
    }

    class Language {
        <<enum>>
        Rust
        Python
        TypeScript
        +as_str() &str
        +from_str(input: &str) Result~Language, LanguageParseError~
    }

    class LanguageParseError {
        -String input
        +input() &str
    }

    class HostOperation {
        <<enum>>
        Initialise
        Definition
        References
        Diagnostics
        DidOpen
        DidChange
        DidClose
        PrepareCallHierarchy
        IncomingCalls
        OutgoingCalls
        Hover
    }

    class LspHostError {
        <<enum>>
        UnknownLanguage(language: Language)
        DuplicateLanguage(language: Language)
        CapabilityUnavailable(language: Language, capability: CapabilityKind, reason: CapabilitySource)
        Server(language: Language, operation: HostOperation, source: LanguageServerError)
        +unknown(language: Language) LspHostError
        +duplicate(language: Language) LspHostError
        +capability_unavailable(language: Language, capability: CapabilityKind, reason: CapabilitySource) LspHostError
        +server(language: Language, operation: HostOperation, source: LanguageServerError) LspHostError
    }

    class CapabilityMatrix {
    }

    %% Relationships
    LspHost --> Session : manages
    LspHost --> CapabilityMatrix : uses overrides
    LspHost --> CapabilitySummary : returns
    LspHost --> LspHostError : returns
    LspHost ..> CallContext : dispatches with
    LspHost ..> CallSpec : gates with
    Session --> SessionState : has
    Session --> LanguageServer : owns
    CapabilitySummary --> CapabilityState : aggregates
    CapabilitySummary --> CapabilityKind : keyed by
    CapabilityState --> CapabilityKind : describes
    CapabilityState --> CapabilitySource : describes
    LspHostError --> Language : references
    LspHostError --> CapabilityKind : references
    LspHostError --> CapabilitySource : references
    LspHostError --> HostOperation : references
    LspHostError --> LanguageServerError : wraps
    LanguageServerError --> ServerCapabilitySet : produced by initialize
    ServerCapabilitySet --> CapabilityKind : describes support for
    Language --> LanguageParseError : parse failure
    CapabilityMatrix ..> Language : keyed by
    CapabilityMatrix ..> CapabilityKind : keyed by
    LanguageServer <|.. RecordingLanguageServer

    class RecordingLanguageServer {
        <<test double>>
    }
```

### 2.1. Client-Daemon Interaction: The UNIX Way with JSONL

The system is split into two primary components: `weaver`, a lightweight
command-line client, and `weaverd`, a long-running daemon process. This
separation is a pragmatic solution to the significant startup overhead
associated with language servers and other complex analysis tools. By
maintaining these tools in a persistent daemon process, `Weaver` can offer
near-instantaneous response times for subsequent commands, amortizing the
initial cost over the entire development session.

Crucially, this client-daemon model is implemented in a way that remains
faithful to the UNIX pipe-and-filter paradigm. The 0.1.0 target separates the
public command contract from the internal daemon transport:

- the public `weaver` CLI parses resource-first commands, selectors, and flags;
- default CLI output is localized human output;
- `--json` emits stable operation result schemas on stdout and structured
  error schemas on stderr;
- JSONL remains the internal request and response transport between the CLI,
  daemon, and providers.

At the transport boundary, the `weaver` client's responsibilities are to:

1. Parse command-line arguments and flags using the `clap` library.

2. Serialize these arguments into a single JSONL object representing a command
    request.

3. Write this JSONL object to the standard input of the `weaverd` process.

4. Pipe the standard output and standard error from `weaverd` directly to the
    user's terminal.

The `weaverd` daemon, managed by libraries like `daemonize-me`, continuously
listens on its standard input for incoming JSONL request objects. Upon
receiving a request, it executes the corresponding operation and writes one or
more JSONL objects---representing either successful results or structured
errors---to its standard output.

This design ensures that while a daemon is used for performance, the
public-facing *interface* behaves like a standard command-line tool. Internal
debugging tools may still interact with the daemon transport directly. For
example:

```sh
echo '{"command": "observe", "subcommand": "get-definition"}' | weaverd
```

That transport envelope is not the 0.1.0 public CLI contract. It is a
current-state diagnostic example of the daemon protocol. Public documentation
and examples should prefer resource-first `weaver` commands and `--json`
operation result schemas.

#### 2.1.1. Agent-native command surface

ADR 0007 defines the 0.1.0 command surface as a generated or validated contract
with two first-class renderers. Weaver depends on OrthoConfig for reusable
documentation intermediate representation, agent-context, policy, renderer,
profile, delivery, feedback, and execution-ledger contracts where the
OrthoConfig roadmap provides them. Weaver owns the semantic adapter that maps
application resources to capabilities, providers, safety classes, transaction
semantics, selectors, examples, output schemas, and error schemas.

The semantic adapter records, at minimum:

- resource path and canonical verb,
- capability ID,
- selector forms accepted by the command,
- whether structured stdin is accepted,
- mutability and async class,
- pagination and bounded-output behaviour,
- profile and delivery participation,
- provider selection policy,
- safety and transaction behaviour,
- human message identifiers and examples,
- JSON success and error schemas,
- skill manifest references.

Generated or validated outputs include clap definitions, daemon router
metadata, localized help, manpages, shell completions, documentation snippets,
`weaver context --json`, skill manifests, JSON Schema fixtures, vocabulary
linting, and tests. Adding or renaming a public command requires one semantic
adapter or OrthoConfig metadata change. CI must fail when router metadata,
help, docs, tests, or `context --json` drift.

Local generic command-contract code is temporary by default. If Weaver must
ship a local adapter before the corresponding OrthoConfig dependency is
available, the roadmap task must state the dependency, the temporary scope, and
the removal condition.

For roadmap 12.1.2, Weaver's pure command tree projects into OrthoConfig's
recursive documentation IR. The projected value drives the shared Clap help
command used by runtime help and manual-page generation. The legacy daemon
domain catalogue is part of that tree and is checked against daemon routing;
completion and `weaver context --json` remain deferred to their assigned
roadmap items.

For roadmap 12.1.3, the build also consumes OrthoConfig's compact context and
skill contracts. `crates/weaver-cli/src/compact_metadata/` bridges the same
projected tree through
`cargo_orthohelp::agent_context::bridge_ir_to_agent_context` and checks the
pilot capability record and its skill claims with
`cargo_orthohelp::skill_validation::validate`. The module is compiled into the
build script and its test targets only, never into the runtime library.

Two invariants hold that the display projection alone cannot supply:

- **Invocation paths, not labels.** The bridge appends each child's `app_name`
  to the inherited path, so a node that carries the display label
  (`definitions get`) would produce one segment where a caller types two. The
  projection therefore takes a private `CommandNameStyle`: human help and the
  manual page keep the display label (`CommandNameStyle::new(false)`), while
  the compact consumer selects invocation tokens
  (`CommandNameStyle::new(true)`) and gets `weaver definitions get` as three
  segments.
- **Weaver fields stay outside the generic schema.** Capability, provider
  policy and skill identifiers live on `CommandSurfaceRecord`. The compact
  consumer pairs the bridged `AgentContext` with that record in a private type
  rather than flattening Weaver fields into the upstream JSON, so the document
  stays valid for any other OrthoConfig reader.

The shipped document declares an empty `skill_manifests`. The upstream schema
models a manifest with a repository-relative path and an opaque version, and
Weaver's only skill currently documents legacy daemon commands rather than the
pilot, so linking it would publish a claim the skill does not honour. The
populated route is proved by tests that inject a manifest citing the real pilot
path and flags.

The production check runs the upstream validator with `PolicyMode::Off` and an
empty root-global surface. The pilot flags (`uri`, `position`) are not yet in
the canonical vocabulary that policy advice would enforce, and that vocabulary
work belongs to roadmap 12.1.4, so `Deny` would fail on policy advice rather
than on a broken claim. The CLI also splits its configuration flags
(`config-path`, `daemon-socket`, `log-filter`, `log-format`,
`capability-overrides`, `locale`) out of the argument list before parsing and
honours them only ahead of the command tokens, so none is offered as a global
option: a claim naming one on the pilot is reported as an unknown flag rather
than validated. `Deny` is exercised only by tests, which proves the mode is
honoured without making the shipped build depend on vocabulary it does not yet
declare.

The build writes the validated bytes to a private `OUT_DIR/agent-context.json`
and publishes the path to tests through `cargo:rustc-env`. It is a build
artefact only: nothing in the shipped binary references it, and
`weaver context --json` remains deferred to roadmap 13.3.1.

#### 2.1.2. Selector and pipeline contract

Selectors are first-class inputs. A selector is any stable way to identify one
symbol or a collection of symbols. The initial selector forms are Sempai
one-liner queries, position references, and structured selector streams.

Sempai one-liner queries use a canonical flag such as
`--query <sempai-one-liner>`. They are not a secondary search feature; they are
a peer to `--uri` plus `--position`. Any symbol-consuming command must state
which selector forms it accepts and what happens for zero, one, and many
matches.

Observe-style resource commands must emit selector records that downstream
act-style commands can consume either directly or after ordinary UNIX
filtering. For example:

```sh
weaver symbols list --query 'fn $NAME(...)' --json \
  | weaver symbols rename --selectors - --suffix _renamed

weaver symbols list --query 'fn $NAME(...)' --json \
  | jq -c '
      if .schema == "weaver.selector.v1" then
        select((.captures.NAME.text? // "") | startswith("old_"))
      else
        .
      end
    ' \
  | weaver symbols rename --selectors - --replace-prefix old_ --with-prefix new_

weaver symbols rename --query 'fn process_request(...)' --new-name run_request

weaver symbols rename \
  --uri file:///src/main.rs \
  --position 10:5 \
  --new-name run_request

weaver symbols list --query 'class $name' --json | less
```

Selector records must preserve enough provenance for safe mutation: source URI,
range or point, resolved symbol identity when available, query provenance,
provider provenance, workspace root, and capability compatibility. This lets a
filtered observe stream remain a trustworthy act input.

#### 2.1.3. Human and machine renderer contracts

The default renderer is for humans. It emits localized, readable output with
stable headings, examples, recovery guidance, terminal-width-aware layouts, and
accessible plain-output fallbacks. Human output must not convey meaning by
colour alone. ANSI styling, spinners, and pagers are disabled outside terminal
contexts unless explicitly forced. Progress and diagnostics go to stderr.
Primary command results go to stdout.

Human rendering flags are:

```plaintext
--plain
--color auto|always|never
--no-pager
--width <columns>
--locale <tag>
```

The machine renderer is selected with `--json`. Every data-returning command
accepts it. In JSON mode, success writes only the operation result to stdout.
Failure writes a structured error object to stderr and exits with a stable
non-zero exit class. Field names, enum values, schema versions, error codes,
capability IDs, and exit classes are protocol identifiers and are not
localized. Agents must not need localized prose to decide the next action.

The 0.1.0 target does not use root `--output auto|human|json` or operation-local
`--format` as public machine-output controls. The canonical machine switch is
`--json`.

#### 2.1.4. Structured introspection and skills

Weaver exposes three introspection layers:

```sh
weaver --help
weaver context --json
weaver skill-path
```

Human help remains localized and accessible. `weaver context --json` returns
the OrthoConfig-shaped agent-context payload: CLI version, schema version,
commands, flags, enum values, output schemas, error taxonomy, installed
capabilities, provider summaries, profiles, jobs, delivery schemes, feedback
state, and skill paths. The public command name follows the OrthoConfig 6.2.3
downstream naming convention. Weaver must not add a public `agent-context`
alias before 0.1.0 unless a later ADR records the reason.

Runtime capability availability is exposed separately:

```sh
weaver capabilities list --json
```

`weaver skill-path` prints the directory containing workflow `SKILL.md`
manifests. Skill manifest metadata and validation should be delegated to
OrthoConfig 6.3 where possible.

#### 2.1.5. Agent state and recoverable workflows

The public contract includes durable state surfaces for workflows that cannot
be represented as one stateless call:

```sh
weaver jobs list --json
weaver jobs get <job-id> --json
weaver jobs prune --older-than 7d
weaver profiles save <name>
weaver profiles list --json
weaver profiles show <name> --json
weaver profiles delete <name> --force
```

Async-submitting commands support `--wait` and write recoverable records to a
durable XDG state job ledger. Mutations and async submissions accept
idempotency keys. Retrying the same request with the same idempotency key
returns the existing in-flight or completed job instead of duplicating work.

Profiles are named bundles of durable configuration. The precedence order is:

```plaintext
built-in defaults < config files < selected profile < environment < flags
```

Profiles appear in `weaver context --json` by name and metadata only. Secrets
must remain redacted or represented as secret references. Weaver depends on
OrthoConfig 9.1 for profile contracts and redaction metadata, and on
OrthoConfig 9.3 for reusable execution-ledger metadata. Weaver owns the
semantic job record contents, workspace safety integration, idempotency
semantics, storage path choice, and public `jobs` behaviour.

#### 2.1.6. Two-way I/O

Weaver supports delivery sinks for artefacts that need to land somewhere other
than stdout:

```plaintext
--deliver stdout
--deliver file:<path>
--deliver webhook:<url>
```

File delivery writes atomically. Webhook delivery surfaces the HTTP status and
does not retry forever. Unknown schemes return structured refusals that
enumerate valid schemes.

Feedback is the reverse channel:

```sh
weaver feedback create "the enum error did not list valid values"
weaver feedback list --json
weaver feedback send --force
```

Feedback writes local JSONL by default. Upstream submission is optional and
only enabled when explicitly configured. Feedback availability appears in
`weaver context --json`. Weaver depends on OrthoConfig 9.2 for reusable
delivery target parsing and feedback storage contracts. Weaver owns the
semantic payloads, safety checks, webhook payload shape, and how delivered
artefacts relate to code-edit transactions.

#### 2.1.7. Current JSONL envelope and capability probe

The initial CLI implementation serializes every invocation into a single JSONL
object. The object contains a `command` descriptor comprising the command
`domain` (such as `observe`) and `operation` (for example `get-definition`),
alongside an `arguments` array carrying the remaining tokens verbatim. This
mirrors the design table's two-level verb hierarchy while keeping the framing
explicit and stable for downstream tooling. A typical payload looks like the
following:

```json
{"command":{"domain":"observe","operation":"get-definition"},"arguments":["--symbol","main"]}
```

The `act apply-patch` command extends the envelope with an optional `patch`
field that carries the raw patch stream as a JSON string (newline characters
are escaped in the serialized form). The CLI only sets this field for
`act apply-patch`, preserving backward compatibility for other commands.

The daemon enforces a 1 MiB limit per JSONL request line to keep memory usage
bounded. The limit includes the line feed (LF). Large patch streams must be
split across multiple `act apply-patch` invocations.

`weaver-framing` owns byte admission for synchronous record adapters. It has no
schema, socket or process policy. The daemon accepts a non-empty final record
at end of file and reads one request per connection. Adapters reading several
records must retain their buffered reader between calls because it can hold the
start of the next record. A refusal ends that stream.

The CLI keeps the raw patch limit separate. It serializes once into
`BoundedWriter`, including JSON escapes and LF, then checks `rejected_size`
before writing to the socket. After refusal the writer discards the prefix and
counts further bytes to report the complete size. No separate budget object is
needed for this single monotonic length.

The reader uses `memchr` 2.8.0 for LF. A local release build compared `memchr`
with `iter().position()` in 1024-byte chunks ending at the final LF. Across
five runs the median scan cost for 48 bytes was 7 ns with `memchr` and 19 ns
with the iterator (five million repetitions). For 1 MiB it was 16,651 ns and
315,385 ns respectively (500 repetitions). These measurements exclude transport
and serialization.

The Kani harness in `crates/weaver-framing/proofs/admission.rs` checks the
production length decision over all three machine-word inputs. The Verus model
in `crates/weaver-framing/proofs/prefix.rs` proves that one step preserves the
concatenation of the accepted prefix and the unread remainder. The model trusts
the scanner to locate the first LF and the buffered reader to expose and
consume the specified bytes. Neither proof covers allocation, JSON
serialization or operating system behaviour.

The CLI uses `clap`'s trailing argument capture to ensure any flag-like values
(`--uri`, `--range`, and similar) are forwarded without interpretation. Daemon
responses are consumed line by line, expecting each JSON object to specify the
target stream (`stdout` or `stderr`). The client writes the data to the
corresponding host stream and honours the terminal `exit` message to mirror the
daemon's status code. A connection timeout of five seconds prevents the CLI
from blocking indefinitely if the daemon is unreachable. Additionally, the
reader abandons the session after ten consecutive blank lines and treats the
absence of a terminating `exit` message as a failure. This ensures operators do
not mistake a partial or stalled response for a successful execution.

The prototype capability probe is exposed as `weaver --capabilities`. ADR 0007
supersedes that root flag for the 0.1.0 target. Runtime capability availability
moves to `weaver capabilities list --json`, while full command and workflow
introspection moves to `weaver context --json`.

Known-domain invocations that omit the operation (for example,
`weaver observe`) are also handled entirely on the client side. The CLI now
consults a canonical built-in domain catalogue, prints the valid operations for
the supplied domain, and exits non-zero before configuration discovery, daemon
startup, or transport setup.

Unknown domains follow a separate client-side preflight rule. Any invocation
whose first positional token is not one of the canonical domains `observe`,
`act`, or `verify` fails before configuration discovery, daemon startup, or
transport setup regardless of whether an operation token is present. The error
body always includes `Valid domains: observe, act, verify`. When exactly one
valid domain is within edit distance 2 of the supplied token, the CLI appends a
single deterministic `Did you mean ...?` suggestion; otherwise it emits no
suggestion.

Unknown operations deliberately remain daemon-routed because the daemon router
owns the canonical per-domain `known_operations` slices. When a request such as
`weaver observe nonexistent` reaches `weaverd`, the daemon now writes a
structured stderr payload inside the existing JSONL `stream` envelope:

```json
{
  "status": "error",
  "type": "UnknownOperation",
  "details": {
    "domain": "observe",
    "operation": "nonexistent",
    "known_operations": [
      "get-definition",
      "find-references",
      "grep",
      "diagnostics",
      "call-hierarchy",
      "get-card"
    ]
  }
}
```

The current CLI preserves that payload unchanged in prototype `--output json`
mode. The 0.1.0 machine renderer will instead use universal `--json` and
structured error JSON on stderr. Human mode renders the payload into an
actionable guidance block following the unified three-part error template
(prototype archive roadmap 2.3.3):

```plaintext
error: unknown operation 'nonexistent' for domain 'observe'

Available operations:
  get-definition
  find-references
  grep
  diagnostics
  call-hierarchy
  get-card

Next command:
  weaver observe get-definition --help
```

The three-part template—error statement, alternatives block, and next
command—provides consistent, actionable guidance across all Level 10 failure
paths. The CLI does not consult its own discoverability catalogue for unknown
operations, preventing drift between client help text and daemon dispatch
authority.

#### 2.1.8. Lifecycle orchestration

Operators now control the daemon lifecycle directly through the CLI via
`weaver daemon start`, `weaver daemon stop`, and `weaver daemon status`. These
commands defer to a shared lifecycle helper that lives alongside the transport
runtime, ensuring every entry point honours the same socket, logging, and
capability overrides. The helper exposes the `RuntimePaths` abstraction (moved
into `weaver-config`) so both the CLI and daemon derive the lock, PID, and
health file locations from the same source of truth regardless of the socket
transport.

`daemon start` refuses to launch when the configured socket already accepts
connections, spawns the `weaverd` binary with any CLI configuration overrides,
and waits for the health snapshot to report `ready`. Operators see immediate
feedback when `weaverd` fails early or takes too long to publish readiness, and
the command prints the runtime directory holding the artefacts for later
inspection. `daemon stop` reads the PID file, sends `SIGTERM`, and polls both
the runtime files and socket reachability to confirm shutdown, surfacing an
actionable error when the socket is still bound but the PID file is missing.
`daemon status` reports the structured state recorded in the health snapshot,
falling back to the PID file and socket probe when health data is unavailable.
Because lifecycle commands operate exclusively on shared filesystem artefacts
they remain side-effect free with respect to the JSONL transport and can be
used safely from automation tooling.

#### 2.1.9. Automatic daemon startup

When a domain command is invoked and the daemon is not running, the CLI
automatically attempts to start the daemon rather than failing immediately.
This removes friction for operators who expect commands to "just work" without
explicit daemon management. The CLI prints "Waiting for daemon start…" to
stderr while waiting, and uses a 30-second timeout to allow sufficient time for
daemon initialization. If the daemon fails to start, the CLI reports the
failure and exits; if it starts successfully, the original command proceeds.

The following sequence diagram illustrates the auto-start flow within
`execute_daemon_command()`:

```mermaid
sequenceDiagram
    actor User
    participant WeaverCLI
    participant Config
    participant DaemonSocket
    participant DaemonSpawner as DaemonSpawner_utils

    User->>WeaverCLI: invoke domain command
    WeaverCLI->>Config: load configuration
    Config-->>WeaverCLI: Config
    WeaverCLI->>DaemonSocket: connect(daemon_socket)
    alt connection succeeds
        DaemonSocket-->>WeaverCLI: Ok(connection)
        WeaverCLI->>DaemonSocket: send CommandRequest
        DaemonSocket-->>WeaverCLI: responses
        WeaverCLI-->>User: exit code from daemon response
    else error indicates daemon not running
        DaemonSocket-->>WeaverCLI: Err(AppError::Connect)
        WeaverCLI->>WeaverCLI: is_daemon_not_running(error) == true
        WeaverCLI->>DaemonSpawner: try_auto_start_daemon(LifecycleContext, stderr)
        DaemonSpawner->>DaemonSpawner: prepare_runtime(context)
        DaemonSpawner->>DaemonSpawner: spawn_daemon(config_arguments)
        DaemonSpawner->>DaemonSpawner: wait_for_ready(paths, child, started_at, AUTO_START_TIMEOUT)
        DaemonSpawner-->>WeaverCLI: Ok(()) or LifecycleError
        alt daemon started successfully
            WeaverCLI->>DaemonSocket: connect(daemon_socket) retry
            alt retry succeeds
                DaemonSocket-->>WeaverCLI: Ok(connection)
                WeaverCLI->>DaemonSocket: send CommandRequest
                DaemonSocket-->>WeaverCLI: responses
                WeaverCLI-->>User: exit code from daemon response
            else retry fails
                DaemonSocket-->>WeaverCLI: Err(retry_error)
                WeaverCLI->>User: print retry_error to stderr
                WeaverCLI-->>User: ExitCode::FAILURE
            end
        else auto start fails
            DaemonSpawner-->>WeaverCLI: Err(start_error)
            WeaverCLI->>User: print start_error to stderr
            WeaverCLI-->>User: ExitCode::FAILURE
        end
    else other connection error
        DaemonSocket-->>WeaverCLI: Err(other_error)
        WeaverCLI->>User: print other_error to stderr
        WeaverCLI-->>User: ExitCode::FAILURE
    end
```

The error classification uses `is_daemon_not_running()` to distinguish
recoverable connection failures (`ConnectionRefused`, `NotFound`,
`AddrNotAvailable`) from other errors that should fail immediately. This
ensures the CLI only attempts auto-start when the daemon genuinely isn't
running, rather than masking configuration errors or network issues.

When auto-start fails, the CLI renders the failure using the unified three-part
error template (prototype archive roadmap 2.3.3). For a missing `weaverd`
binary:

```plaintext
error: failed to spawn weaverd binary 'weaverd'

Valid alternatives:
  - Verify weaverd is installed and in your PATH
  - Set WEAVERD_BIN to the full path to the weaverd binary

Next command:
  command -v weaverd || echo 'weaverd not found in PATH'
```

For startup failures (daemon exits without becoming ready):

```plaintext
error: daemon exited before reporting ready (status: Some(1))

Valid alternatives:
  - Check the daemon logs for errors
  - Run with WEAVER_FOREGROUND=1 to see startup output

Next command:
  WEAVER_FOREGROUND=1 weaver daemon start
```

This consistent structure—error statement, alternatives block, and next
command—applies across all Level 10 failure paths including bare invocation,
unknown domains, unknown operations, and startup failures.

#### 2.1.10. Current human-readable output and code context blocks

Weaver continues to treat JSONL as the canonical, machine-readable transport,
but the CLI may emit human-readable output when the daemon streams plain text
payloads. Whenever a command returns code locations or diagnostics, the
human-readable output must include code context blocks rendered using `miette`
(a user-friendly diagnostic rendering library) or a renderer modelled on its
output. This applies to any response containing `Location`, `Range`, or
`Diagnostic` data, including definition lookups, reference searches, call
hierarchy edges, structural matches, rewrite results, and verification failures
surfaced by the safety harness.

The current prototype CLI exposes an `--output` flag with `auto`, `human`, and
`json` values. ADR 0007 supersedes that public target. The 0.1.0 design keeps
the human context-block requirement but replaces `--output json` with universal
`--json`, `--plain`, `--color`, `--no-pager`, and `--width` controls. The human
renderer follows `miette`-style ASCII output even when a direct `miette`
dependency is not used.

Context blocks are required because line-and-column tuples alone are
insufficient for fast triage. The renderer should show a labelled header with
the path and coordinate, a small window of surrounding source (defaulting to
two lines of context before and after), and a caret span highlighting the exact
range. Multi-line ranges should render a distinct marker on each line. When
multiple results point into the same file, the output should group them under a
single file header to avoid repetition while still emitting a separate context
block for each location.

If the renderer cannot access the file contents (for example, the file is
missing or was generated in-memory), the output should fall back to the
path-and-range header plus a short explanation describing why the context could
not be rendered. JSONL payloads remain unchanged; the context blocks are an
additive, human-facing presentation layer.

Example (ASCII-only, modelled on `miette`):

```text
error: Undefined variable `new_function_name`
  --> src/main.py:42:5
   |
42 |     print(new_function_name)
   |           ^^^^^^^^^^^^^^^^^ not found in this scope
```

#### 2.1.11. Localized help and reference surfaces

Weaver's human-facing text should be localized without changing the JSONL
protocol or daemon routing semantics. The daemon continues to emit stable
reason codes and structured payloads; the CLI is responsible for rendering
those codes into locale-specific prose. This keeps automation, plugin
contracts, and test fixtures language-neutral while still allowing operators to
work in their preferred language.

Locale selection belongs to `weaver-config` rather than ad-hoc CLI parsing. The
shared `Config` schema gains a `locale` field surfaced as `--locale`,
`WEAVER_LOCALE`, and a config-file key, following the same precedence order as
the rest of the configuration contract. The CLI still needs a bootstrap locale
before full configuration loading so `--help`, bare-invocation guidance, and
parse failures can be localized even when they occur before the full config has
been merged. Weaver therefore performs a narrow pre-config pass that extracts
`--locale` (including `--locale=<tag>`) before constructing any clap display
surface. The bootstrap order should therefore be `--locale`, `WEAVER_LOCALE`,
`LC_ALL`, `LC_MESSAGES`, `LANG`, then `en-US`; once `Config::load` succeeds,
the CLI rebuilds the localizer if `Config::locale` resolves to a different
value. This means early clap-only paths can honour the explicit CLI flag and
the Weaver-scoped environment override immediately, while file-backed locale
selection becomes authoritative only after the full config load completes.

Bootstrap locale handling should distinguish explicit overrides from inherited
process hints. Malformed `--locale` and `WEAVER_LOCALE` values are hard errors
because they are explicit Weaver inputs and should behave like other invalid
configuration values. Malformed `LC_ALL`, `LC_MESSAGES`, or `LANG` values
should emit a warning and fall through to the next source so inherited shell
state does not break `weaver --help`. Locale values read during config loading
continue to be validated as BCP 47 language identifiers so malformed
configuration files fail fast instead of silently falling back to the wrong
language.

Runtime localization should use `ortho_config::FluentLocalizer` with an
embedded mandatory `en-US` bundle and optional consumer bundles under
`crates/weaver-cli/locales/<locale>/messages.ftl`. Building the localizer via
`FluentLocalizer::builder(...)` allows Weaver to layer the selected locale over
`en-US`, attach an error reporter for Fluent formatting failures, and fall back
deterministically when a message is missing. `NoOpLocalizer` remains the final
safety net so the CLI never crashes because of a malformed translation bundle.

The runtime builder disables Fluent's Unicode bidirectional isolation marks for
the `en-US` catalogue with `with_use_isolating(false)`. The U+2068 FIRST STRONG
ISOLATE and U+2069 POP DIRECTIONAL ISOLATE characters that Fluent otherwise
inserts around interpolated values are invisible in terminals but break
ASCII-only output, snapshot comparisons, and `grep`. Weaver ships only an
`en-US` (left-to-right) catalogue today, so mixed-direction values embedded in
English diagnostics lose that protection; the trade-off is accepted for
`en-US`. When a right-to-left catalogue is introduced, its localizer must keep
Fluent isolation enabled so mixed-direction text retains that protection. The
setting also preserves any isolation controls supplied by the caller, whereas
the previous post-format workaround removed them from the interpolated value as
well. This setting replaces the temporary per-call workaround whose removal
gate was issue #452.

Clap integration should use `Cli::command().localize(&localizer)` for help text
and `localize_clap_error_with_command` for parse and validation errors. Manual
surfaces such as bare-invocation help, lifecycle guidance, and daemon-side
human-readable rendering should resolve Fluent IDs through the same helper API
and pass variable data through `LocalizationArgs`, rather than embedding
English prose in code. This gives Weaver one message catalogue for static help,
dynamic errors, and config-derived guidance.

Roadmap item `3.2.1` deliberately stops short of full clap localization. The
shipped implementation uses a shared augmented clap `Command` for help and
manpage generation so the `weaver-config` contract is visible in
`weaver --help` and `weaver daemon start --help`, while the runtime parser
remains strict about configuration flag ordering. This keeps the operator
surface truthful without making post-domain forms such as
`weaver daemon start --log-filter debug` appear to work.

Localization also requires a single structured command catalogue. The current
hard-coded `after_help` strings are sufficient for English smoke tests, but
they duplicate router knowledge and will drift as new operations are added.
Weaver should define one catalogue describing domains, operations, examples,
and message IDs. The router, contextual-help renderer, `weaver help` topics,
and test fixtures should all read from that catalogue so adding an operation
updates validation, localization, and help output in one place.

`weaver-config` annotates config-backed fields with stable documentation IDs
and exposes `OrthoConfigDocs` metadata; shared CLI help consumes OrthoConfig's
command metadata and projects the command tree into documentation IR 2.0. The
separate `cargo orthohelp` installation and packaging workflow is not adopted.
Runtime help continues to use Weaver's Fluent catalogues and shared help
renderer.

#### 2.1.12. Workspace identity and daemon tenancy

The default `weaverd` endpoint is one local, per-user service boundary, not one
repository boundary. Every routable CLI request must therefore carry a
workspace locator derived from the invocation context or an explicit public
override. Missing or incompatible request fields fail transport schema/version
validation with stable reason codes. A present locator that fails
accessibility, containment, canonicalization, or topology checks fails
domain-shaped locator validation with a stable daemon-side reason code. Both
checks happen before domain routing, after which the daemon selects
workspace-owned state using the resulting key. A client path is untrusted
input; it does not become filesystem authority merely because the client calls
it canonical.

The current implementation captures one startup directory as a
`WorkspaceBoundary`: the canonical root plus a `cap_std` directory capability
opened once at daemon start-up. `observe graph-slice` validates a client URI
against the canonical root, rechecks that the stored root still names the
retained handle before validation and again before the read, and reads the
canonical relative target through the retained capability. A root replaced
after the final check cannot escape the workspace, though a concurrent
replacement inside it can select another in-workspace file. Until the workspace
request contract and registry land, separate configured sockets remain the only
safe way to run one daemon against each repository.
[RFC 0002](rfcs/rfc-0002-multi-workspace-daemon-and-language-server-lifecycle.md)
defines the migration from that implementation to the target per-user,
multi-workspace service.
[ADR 0008](adrs/adr-0008-workspace-scoped-daemon-tenancy.md) records the
proposed tenancy boundary; its
[2026-12-06 addendum](adrs/adr-0008-workspace-scoped-daemon-tenancy.md#addendum-2026-12-06-retained-workspace-capability)
records the interim boundary implemented by
`crates/weaverd/src/dispatch/workspace.rs`.

The workspace key must be resolved before capability selection, cache lookup,
language-server leasing, plugin execution, or mutation. Workspace-sensitive
state never falls back to process working directory. Immutable registries may
remain daemon-global, while path-, revision-, configuration-, document-, and
toolchain-sensitive state belongs to one workspace.

### 2.2. Semantic, Syntactic, and Relational Fusion

A core premise of `Weaver` is that a truly robust understanding of a codebase
cannot be derived from a single source of truth. The Language Server Protocol,
while powerful, is often inconsistent or incomplete. Raw text analysis is fast
but lacks structural awareness. Therefore, the heart of `weaverd` is the
"Semantic Fusion Engine," a system designed to integrate data from multiple,
imperfect sources to create a high-fidelity "world model" of the code. This
"sensor fusion" approach allows the system to cross-validate information and
provide more reliable results.

The engine is built on three distinct layers of analysis:

1. **The Semantic Foundation (LSP):** Managed by the `weaver-lsp-host` crate,
    this layer provides the primary source of deep semantic understanding. It
    leverages external Language Server Protocol servers to obtain information
    about definitions, references, type hierarchies, diagnostics, and other
    complex language constructs.^9^ This forms the bedrock of Weaver's
    intelligence.

2. **The Syntactic Scaffolding (Tree-sitter):** Managed by the `weaver-syntax`
    crate, this layer provides a fast, fault-tolerant, and universally
    available structural view of the code.^11^ Tree-sitter can build a concrete
    syntax tree even in the presence of errors, making it exceptionally robust.
    Its key roles are to provide syntactic guardrails for all edit operations,
    enable high-precision structural search and manipulation that LSP often
    lacks, and facilitate context-aware code slicing for prompt engineering.^13^

3. **Relational Insight (Call-Graph Analysis):** Managed by the `weaver-graph`
    crate, this layer builds a higher-level model of the program's control flow
    and component relationships. It is not limited to a single data source;
    instead, it fuses evidence from LSP's `callHierarchy` feature, dedicated
    static analysis plugins, and potentially the output of dynamic profiling
    tools to construct a more complete and accurate call graph.^15^

> **Related design:** The call graph is intentionally treated as one relational
> view. A richer, “cards-first” symbol context layer (symbol cards, typed edges,
> budgeted graph slices, and optional time-travel diffs) is specified in
> [jacquard-card-first-symbol-graph-design.md](jacquard-card-first-symbol-graph-design.md)
> as an extension of this fusion engine.

The following class diagram captures the structure of the `weaver-syntax`
module, showing how language detection, parsing, pattern matching, rewriting,
and syntactic lock validation fit together:

```mermaid
classDiagram
    class SupportedLanguage {
      <<enum>>
      +Rust
      +Python
      +TypeScript
      +from_extension(ext str) SupportedLanguage?
      +from_path(path Path) SupportedLanguage?
      +tree_sitter_language() Language
      +as_str() str
      +all() SupportedLanguage[]
    }

    class LanguageParseError {
      +input() str
    }

    class SyntaxError {
      <<enum>>
      +ParserInitError
      +UnsupportedExtension
      +UnknownLanguage
      +ParseError
      +PatternCompileError
      +InvalidMetavariable
      +RewriteError
      +InvalidReplacement
      +InternalError
    }

    class Parser {
      +new(language SupportedLanguage) Result~Parser, SyntaxError~
      +language() SupportedLanguage
      +parse(source str) Result~ParseResult, SyntaxError~
    }

    class ParseResult {
      +source() str
      +language() SupportedLanguage
      +has_errors() bool
      +errors() SyntaxErrorInfo[]
      +root_node() Node
    }

    class SyntaxErrorInfo {
      +byte_range Range~usize~
      +line u32
      +column u32
      +context str
      +message str
    }

    class Pattern {
      +compile(source str, language SupportedLanguage) Result~Pattern, SyntaxError~
      +source() str
      +language() SupportedLanguage
      +metavariables() MetaVariable[]
      +parsed() ParseResult
      +has_metavariables() bool
    }

    class MetaVariable {
      +name str
      +kind MetaVarKind
      +offset usize
    }

    class MetaVarKind {
      <<enum>>
      +Single
      +Multiple
    }

    class Matcher {
      +new(pattern Pattern) Matcher
      +find_all(parsed ParseResult) MatchResult[]
      +find_first(parsed ParseResult) MatchResult?
    }

    class MatchResult {
      +node() Node
      +text() str
      +byte_range() Range~usize~
      +start_position() (u32, u32)
      +end_position() (u32, u32)
      +captures() &HashMap~String, CapturedValue~
      +capture(name str) CapturedValue?
    }

    class CapturedValue {
      <<enum>>
      +Single
      +Multiple
      +text() str
      +byte_range() Range~usize~
    }

    class CapturedNode {
      +node() Node
      +text() str
      +byte_range() Range~usize~
    }

    class CapturedNodes {
      +nodes() CapturedNode[]
      +text() str
      +byte_range() Range~usize~
    }

    class RewriteRule {
      +new(pattern Pattern, replacement str) Result~RewriteRule, SyntaxError~
      +pattern() Pattern
      +replacement() str
    }

    class Rewriter {
      +new(language SupportedLanguage) Rewriter
      +apply(rule RewriteRule, source str) Result~RewriteResult, SyntaxError~
      +apply_all(rules RewriteRule[], source str) Result~RewriteResult, SyntaxError~
    }

    class RewriteResult {
      +output() str
      +num_replacements() usize
      +has_changes() bool
    }

    class TreeSitterSyntacticLock {
      +new() TreeSitterSyntacticLock
      +validate_file(path Path, content str) Result~ValidationFailure[], SyntaxError~
      +validate_files(files (Path, str)[]) Result~ValidationFailure[], SyntaxError~
      +supports_file(path Path) bool
    }

    class ValidationFailure {
      +path PathBuf
      +line u32
      +column u32
      +message str
    }

    %% Relationships
    Parser --> SupportedLanguage
    Parser --> ParseResult
    Parser --> SyntaxError

    ParseResult --> SupportedLanguage
    ParseResult --> SyntaxErrorInfo

    Pattern --> SupportedLanguage
    Pattern --> ParseResult
    Pattern --> MetaVariable
    Pattern --> SyntaxError

    MetaVariable --> MetaVarKind

    Matcher --> Pattern
    Matcher --> ParseResult
    Matcher --> MatchResult

    MatchResult --> CapturedValue
    CapturedValue --> CapturedNode
    CapturedValue --> CapturedNodes

    RewriteRule --> Pattern
    RewriteRule --> SyntaxError

    Rewriter --> SupportedLanguage
    Rewriter --> RewriteRule
    Rewriter --> Parser
    Rewriter --> RewriteResult
    Rewriter --> SyntaxError

    TreeSitterSyntacticLock --> Parser
    TreeSitterSyntacticLock --> SupportedLanguage
    TreeSitterSyntacticLock --> SyntaxError
    TreeSitterSyntacticLock --> ValidationFailure
```

The following sequence diagram shows how a caller typically composes the
`weaver-syntax` APIs for parsing, matching, rewriting, and syntactic validation:

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant Parser
    participant Pattern
    participant Matcher
    participant Rewriter
    participant Lock as SyntacticLock

    User->>Parser: new(language) / parse(source)
    Parser-->>User: ParseResult (tree + SyntaxErrorInfo?)

    User->>Pattern: compile(pattern_src, language)
    Pattern->>Parser: parse(wrapped_or_normalized_pattern)
    Parser-->>Pattern: ParseResult (pattern AST + metavariables)

    User->>Matcher: find_all(pattern, parsed_source)
    Matcher->>Matcher: recursive traversal & SequenceMatcher backtracking
    Matcher-->>User: Vec<MatchResult> (captures + positions)

    User->>Rewriter: apply(rule, source)
    Rewriter->>Parser: parse(source)
    Rewriter->>Matcher: find_all(rule.pattern, parsed)
    Rewriter->>Rewriter: perform substitutions (end‑to‑start)
    Rewriter-->>User: RewriteResult (output + replacement count)

    User->>Lock: validate_file(path, content)
    Lock->>Parser: parse(content, detected_language)
    Lock->>Lock: detect ERROR nodes → build ValidationFailure(s)
    Lock-->>User: Vec<ValidationFailure>
```

*Figure: Typical `weaver-syntax` API flow across parsing, matching, rewriting,
and syntactic validation.*

The following sequence diagram focuses on the syntactic lock integration used
by the safety harness to validate modified files:

```mermaid
sequenceDiagram
    actor Operator
    participant SafetyHarness
    participant TreeSitterSyntacticLock
    participant Parser
    participant TreeSitter

    Operator->>SafetyHarness: request_validation(modified_files)
    SafetyHarness->>TreeSitterSyntacticLock: validate_files(files)

    loop for_each_file
        TreeSitterSyntacticLock->>TreeSitterSyntacticLock: SupportedLanguage::from_path(path)
        alt supported_language
            TreeSitterSyntacticLock->>TreeSitterSyntacticLock: lookup_or_create Parser
            TreeSitterSyntacticLock->>Parser: parse(content)
            Parser->>TreeSitter: parse(source,language)
            TreeSitter-->>Parser: Tree
            Parser-->>TreeSitterSyntacticLock: ParseResult
            TreeSitterSyntacticLock->>ParseResult: errors()
            ParseResult-->>TreeSitterSyntacticLock: SyntaxErrorInfo[]
            alt errors_found
                TreeSitterSyntacticLock->>TreeSitterSyntacticLock: map_to ValidationFailure
            else no_errors
                TreeSitterSyntacticLock->>TreeSitterSyntacticLock: no_failure_for_file
            end
        else unsupported_extension
            TreeSitterSyntacticLock->>TreeSitterSyntacticLock: skip_file(pass_through)
        end
    end

    TreeSitterSyntacticLock-->>SafetyHarness: all ValidationFailure[]
    SafetyHarness-->>Operator: report_pass_or_fail
```

*Figure: Syntactic lock validation flow across the safety harness.*

The following sequence diagram focuses on the end-to-end rewrite application
flow from the CLI through to match discovery and substitution:

```mermaid
sequenceDiagram
    actor Operator
    participant CLI
    participant Rewriter
    participant Parser
    participant Pattern
    participant Matcher

    Operator->>CLI: act apply-rewrite(rule,source)
    CLI->>Rewriter: apply(rule,source)

    Rewriter->>Parser: new(language)
    Parser-->>Rewriter: Parser
    Rewriter->>Parser: parse(source)
    Parser-->>Rewriter: ParseResult

    Rewriter->>Pattern: pattern()
    Pattern-->>Rewriter: Pattern
    Rewriter->>Pattern: find_all(ParseResult)
    Pattern->>Matcher: new(Pattern)
    Matcher->>Matcher: find_all(parsed)
    Matcher-->>Pattern: MatchResult[]
    Pattern-->>Rewriter: MatchResult[]

    alt matches_found
        loop for_each_match(descending_offsets)
            Rewriter->>Rewriter: substitute_metavariables(template,MatchResult)
        end
        Rewriter-->>CLI: RewriteResult(output,has_changes=true)
    else no_matches
        Rewriter-->>CLI: RewriteResult(output=source,has_changes=false)
    end

    CLI-->>Operator: display_rewritten_source
```

*Figure: Rewrite application flow from CLI to substitutions.*

Each piece of information gathered by these layers---a symbol reference from
LSP, a potential call site identified by a Tree-sitter query, a dependency link
from a build file---is treated as an input to the fusion engine. The engine
annotates all data with its provenance and a confidence score, allowing the
agent to reason about the reliability of its world model.

### 2.3. Crate Structure and Responsibilities (Revised)

The project's crate structure is designed for clear separation of concerns,
modularity, and maintainability. Based on the expanded technical analysis, the
original structure is refined to better isolate complex functionalities and
elevate the importance of key components.

| Crate             | Purpose and Key Responsibilities                                                                                                                                                                                                                                                                            |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `weaver-common`   | Defines core serializable types (using `serde`) and structured error enums (using `thiserror`). This includes critical types like `CapabilityError` and the request/response objects for the JSONL protocol.                                                                                                |
| `weaver-config`   | Manages hierarchical configuration using `ortho-config`. Defines the crucial **Language Capability Matrix**, allowing users to override or supplement the capabilities reported by LSP servers, thus hardening the system against buggy servers.                                                            |
| `weaver-cli`      | The thin client executable (`weaver`). Uses `clap` for argument parsing and is responsible for serializing commands into JSONL and communicating with the `weaverd` daemon. The 0.1.0 target consumes the command-surface adapter for `context --json`, `capabilities list`, human rendering, and `--json`. |
| `weaverd`         | The main daemon executable. Acts as the central orchestrator and **broker process**. Manages the project registry, hosts the analysis backends, dispatches commands to the appropriate crates, and implements the "Double-Lock" verification logic.                                                         |
| `weaver-lsp-host` | Manages the lifecycle of external LSP servers. Handles initialization, capability detection, request/response multiplexing, and enforces back-pressure on overloaded servers. Contains logic for language-specific workarounds.                                                                             |
| `weaver-syntax`   | The Tree-sitter powered syntax layer. Implements the `ast-grep` and `srgn`-inspired engine for structural search and rewriting behind resource-first commands such as `symbols list` and `patches apply`. Provides the "Syntactic Lock" for the safety harness and context-aware code slicing.              |
| `weaver-sandbox`  | A new, dedicated crate encapsulating all security and sandboxing logic. It is responsible for creating and managing the restrictive environments in which all external tools (LSPs, plugins) are executed, using OS primitives like namespaces and seccomp-bpf.                                             |
| `weaver-graph`    | Implements the relational intelligence layer. Orchestrates multiple providers (LSP, static analysis plugins, dynamic profilers) to generate and fuse call graphs and other relational models of the codebase.                                                                                               |
| `weaver-plugins`  | Implements the plugin management and execution framework. Defines the IPC protocol between `weaverd` (as the broker) and sandboxed plugins, and manages the lifecycle of specialist tools.                                                                                                                  |

#### 2.3.1. Configuration contract

`weaver-config` formalizes the shared configuration contract for the CLI and
daemon. The crate centralizes the capability overrides, socket defaults, and
logging format expectations so both binaries surface the same behaviour.
Configuration is layered with `ortho-config`, producing the precedence order
`defaults < files < environment < CLI`. File discovery honours `--config-path`
alongside the standard XDG locations, ensuring the CLI and daemon resolve
identical results regardless of which component loads the settings.

The workspace targets `ortho_config` v0.12.0 and Rust 1.90. The `weaver-config`
library retains a Rust 1.89 minimum because its runtime dependency graph
supports that floor. The workspace application floor is Rust 1.90 because
`tree-sitter` 0.27.1 requires it. The OrthoConfig v0.9.0 release introduced
inline discovery policy through the `#[ortho_config(discovery(...))]`
attribute. The app name, dotfile, project file, and `--config-path` flag are
all defined next to the struct, so every consumer shares the same generated
loader without bespoke builders.

The `ortho_config` v0.12.0 loader preserves the stricter discovery and parsing
model adopted in earlier releases: if any discovered configuration file fails
to parse, `ConfigDiscovery::load_first` returns an aggregated `OrthoError`.
Both the CLI and daemon bubble that error to the user instead of quietly
falling back to defaults, making misconfigurations immediately visible. A
non-empty explicit selector is now a required candidate: a broken
`--config-path` or `WEAVER_CONFIG_PATH` value fails the load even when a valid
automatic candidate exists. An empty selector selects nothing, and automatic
candidates remain optional. `extends` chains are bounded at
`ortho_config::MAX_EXTENDS_DEPTH` (64 files per chain).

The environment provider deep-merges sibling keys under one object, so
`WEAVER_DAEMON_SOCKET__TRANSPORT`, `WEAVER_DAEMON_SOCKET__HOST`, and
`WEAVER_DAEMON_SOCKET__PORT` contribute to one `daemon_socket` value. A scalar
parent and a nested child at the same key path are rejected as a conflict
instead of being resolved by enumeration order. The same rule applies at every
depth. Documentation IR remains at 2.0; the optional `renderer`, `output`, and
`profile_field` slots stay absent because Weaver declares none of those
capabilities, so the serialized command metadata and man page are unchanged.
The compact-context build generates and validates `OUT_DIR/agent-context.json`
from the command tree using the agent-context schema rather than the
documentation IR, so every command carries a `renderer` object even when
undeclared. The shipped runtime does not ship or reference that artefact; see
§2.1.1.

`ortho_config` v0.12.0 also resolves layered and overriding configuration
sources through its dependency-graph model, so the effective merge order remains
`defaults < files < environment < CLI` even when multiple discovered files and
overrides participate in the same load. Later sources shadow earlier values
without bespoke builder calls, because the generated loader derives the full
precedence graph from the inline discovery contract. All configuration files
are parsed according to TOML v1 rules, including explicit `true` and `false`
booleans, TOML integer, float, and datetime formats, quoted and multiline
string forms, table and dotted-key merging semantics, and the explicit typing
rules for arrays and inline tables. TOML does not provide YAML anchors or
aliases, and it does not perform implicit `yes` or `no` boolean conversion, so
authored configuration must use TOML's explicit value syntax.

An explicit CLI value now wins even when it equals the clap default. Optional
boolean values use an attached spelling such as `--force=false`; the spaced form
`--force false` is rejected.

The daemon transport defaults to a Unix domain socket placed under
`$XDG_RUNTIME_DIR/weaver/weaverd.sock`. When the runtime directory is absent,
or otherwise unavailable, the path falls back to a per-user namespace under the
system temporary directory—for example, `/tmp/weaver/uid-1000/weaverd.sock`.
`weaverd` ensures the parent directory exists with restrictive permissions
before binding, reporting a descriptive error when creation fails. Non-Unix
targets cannot rely on domain sockets, so the default becomes a loopback TCP
listener on `127.0.0.1:9779`. These defaults are surfaced consistently via the
`--daemon-socket` CLI flag and the `WEAVER_DAEMON_SOCKET` environment variable.

Structured logging is configured through the `--log-filter` flag (or
`WEAVER_LOG_FILTER`) and the `--log-format` flag (`WEAVER_LOG_FORMAT`). Weaver
uses an `info` filter with JSON output by default, giving operators structured
events suitable for ingestion by observability stacks while keeping console
noise predictable.

User-interface localization follows the same shared contract. `Config` gains a
locale field surfaced as `--locale`, `WEAVER_LOCALE`, and a config-file key.
The value controls help text, human-readable diagnostics, generated reference
artefacts, and other operator-facing strings, but does not affect the JSONL
protocol or plugin execution environment. Invalid locale identifiers are
reported as configuration errors instead of silently falling back, preserving
the fail-fast behaviour expected from the rest of the config loader.

For prototype archive roadmap item `3.2.1`, `locale` ships as a validated
`weaver-config` newtype that accepts only well-formed BCP 47 identifiers and
defaults to `en-US`. The later bootstrap-localizer work in prototype archive
roadmap `3.3.1` remains responsible for honouring that setting before clap-only
help and parse-error surfaces are constructed.

The capability override matrix is expressed as a sequence of directives using
the syntax `language:capability=directive`. The directive may be `allow`,
`deny`, or `force`, letting the operator mask unreliable capabilities or force
a feature on when a server under-reports its support. Inputs are normalized by
lowercasing identifiers and trimming surrounding whitespace, while duplicate
entries are resolved by honouring the last directive supplied for a given
language and capability pair. These directives merge with the daemon's runtime
discovery to produce the negotiated capability surface. The prototype surface
exposes that matrix through `weaver --capabilities`; the 0.1.0 target exposes
runtime availability through `weaver capabilities list --json` and broader
command introspection through `weaver context --json`.

#### 2.3.2. Daemon bootstrap decisions

The initial daemon bootstrap focuses on observability and safety. The
implementation introduces a `ConfigLoader` trait so the production loader and
tests share a common interface while avoiding global environment mutation. The
bootstrap harness uses this trait to inject failing loaders in behavioural
tests, proving that configuration errors propagate as structured events.

Structured telemetry is configured through `tracing` and `tracing-subscriber`.
The daemon installs a global subscriber once per process using a `OnceCell`
guard. The log filter and format derive from the shared configuration, so the
CLI and daemon emit consistent JSON or compact output. Health reporting flows
through a `StructuredHealthReporter` that records `bootstrap_starting`,
`bootstrap_succeeded`, `bootstrap_failed`, and backend lifecycle events. These
events are logged as structured traces, matching the roadmap's requirement for
supervised backends.

Process supervision now enforces one daemon per user and complete configured
`SocketEndpoint`. Separate configured sockets can therefore run concurrently,
including Unix sockets that share a parent directory. This singleton process is
intended to host several isolated workspaces; it is not evidence that the
daemon owns only its bootstrap directory. The default endpoint retains the
`weaverd.lock`, `weaverd.pid`, and `weaverd.health` artefact names; non-default
endpoints derive all three names from a deterministic, filesystem-safe SHA-256
endpoint identifier. A dedicated `ProcessGuard` claims the resulting lock file
under the runtime directory before any work begins. The guard holds an advisory
exclusive ownership lock on that persistent file, so a live owner cannot race a
second daemon. If a pre-existing lock is actively owned, acquisition returns
`LaunchError::StartupInProgress`, unless the recorded PID names a live process,
in which case it returns `LaunchError::AlreadyRunning`. A lock that is not
owned is reclaimed, and the same lock inode is reused even when the recorded
PID still names a live process, because the kernel may have reused that number.
Stale PID and health files are removed only after the launch has bound its
endpoint. A launch that fails to bind therefore leaves them untouched: another
daemon, possibly an older release that holds no lock, still serves the
endpoint, and its PID file is then the only record `weaver daemon stop` can use
to reach it. Cleanup likewise removes only the artefacts the current guard
wrote, so a guard that never wrote a PID deletes nothing. Clean shutdown
retains the lock file and removes only the PID and health files, avoiding
unlink-and-recreate races. This recovery covers termination after lock
acquisition but before `write_pid`, and integration tests must prove that a
subsequent launch recovers without permitting two live daemons. Only a lock
that is actively owned causes the guard to probe the recorded PID using
`kill(pid, 0)`; a live peer aborts the launch. Successful launches background
the daemon via `daemonize-me`, bind the endpoint while still holding the lock,
reclaim any stale artefacts, and only then write the current PID and publish a
JSON health snapshot. Both artefacts are written atomically via a temporary
file and rename, so readers never observe a truncated payload. The snapshot
records the lifecycle state (`starting`, `ready`, `stopping`), the PID, and a
UNIX timestamp, so external probes can consume the same readiness signal as the
CLI. The endpoint-scoped naming and upgrade boundary are recorded in
[ADR 0014](adrs/adr-0014-endpoint-scoped-runtime-artefacts.md). A daemon
started by an older version with a non-default endpoint must be stopped before
upgrading: legacy runtime files contain no endpoint identity, so the new CLI
refuses to infer ownership from a reachable socket or shared PID file.

The private runtime lock module keeps platform details at the `ProcessGuard`
boundary: Unix uses `flock`, Solaris uses `fcntl` with a process-local guard
and reacquires the lock in the daemon child after `fork`, and Windows uses
`LockFileEx` on the capability-opened file handle.

The daemon now binds a socket listener as part of startup. The listener binds
to the configured `SocketEndpoint`, switches into a non-blocking accept loop,
and spawns lightweight handler threads so multiple clients can connect
concurrently without stalling the daemon. Connection and accept failures are
logged and throttled with backoff rather than crashing the process. For Unix
domain sockets, any stale socket file is removed only after confirming no
listener responds, and the daemon cleans up the socket file on shutdown to
avoid lingering bind errors. Until the request loop is fully implemented, the
placeholder handler reads a single JSONL request line, replies with a minimal
`exit` message, and closes the connection, so CLI clients do not hang while
waiting for a response.

A `SystemShutdownSignal` built on `signal-hook` listens for `SIGTERM`, `SIGINT`,
`SIGQUIT`, and `SIGHUP`, logging the event and giving the runtime a ten-second
budget to shut down gracefully. Developers can opt into a foreground mode for
debugging by setting the `WEAVER_FOREGROUND` environment variable, which
bypasses daemonization while preserving the same PID/lock/health choreography.

```mermaid
erDiagram
    PROCESS_GUARD {
        string lock_path
        string pid_path
        string health_path
        int pid
    }
    HEALTH_SNAPSHOT {
        string status
        int pid
        int timestamp
    }
    PROCESS_GUARD ||--o| HEALTH_SNAPSHOT : writes
    PROCESS_GUARD ||--o| LOCK_FILE : manages
    PROCESS_GUARD ||--o| PID_FILE : manages
    PROCESS_GUARD ||--o| HEALTH_FILE : manages
    LOCK_FILE {
        string path
    }
    PID_FILE {
        string path
        int pid
    }
    HEALTH_FILE {
        string path
        string status
        int pid
        int timestamp
    }
```

Semantic Fusion backends are modelled as a `FusionBackends` registry. Each
backend starts lazily via `ensure_backend`, keeping the process lightweight
until a command requires a specific capability. The supervisor records whether
a backend has already started and surfaces errors using a dedicated
`BackendStartupError`. Behavioural tests exercise both successful and failing
paths, ensuring that lazy initialization and error propagation behave as
designed.

#### 2.3.3. Workspace registry and execution boundary

The target daemon replaces one request-wide backend owner with a
`WorkspaceManager`. The manager maps daemon-resolved canonical roots to
reference-counted `WorkspaceState` values. Its lock covers lookup,
reservation/publication, retirement marking, and removal only. For each
workspace key, an `Arc<InFlightWorkspaceCreation>` reservation provides
single-flight creation: the creator performs registry input/output and state
initialization outside the manager lock, then publishes only a fully initialized
`Arc<WorkspaceState>` under the registry lock. Concurrent first requests wait
for and share the one creation result. If creation fails, the reservation is
cleared and all waiters receive the same error; no partial state is published.
Routing, filesystem input/output, plugin execution, server startup, and queue
waits all occur after that lock has been released.

For screen readers: the following diagram shows daemon-global admission and
immutable registries feeding a short-lived workspace lookup, after which work
continues inside independent workspace states.

```mermaid
flowchart TB
    A[Bounded daemon admission] --> M[Workspace manager]
    M --> W1[Workspace A state]
    M --> W2[Workspace B state]
    G[Immutable daemon registries] --> W1
    G --> W2
    W1 --> P1[Language-server pool]
    W1 --> C1[Caches and revision]
    W1 --> X1[Mutation coordinator]
    W2 --> P2[Language-server pool]
    W2 --> C2[Caches and revision]
    W2 --> X2[Mutation coordinator]
```

*Figure 1: Daemon-global admission and isolated workspace-owned state.*

Each workspace state owns caches, the committed revision, language-server
lifecycle, and mutation coordination. Its lifecycle is explicit: creation is
single-flight, active leases prevent eviction, draining refuses new work, and
retirement occurs only after outstanding leases finish or are cancelled within
a bounded shutdown policy. Server and workspace budgets are independent, so
evicting one idle server does not require discarding all workspace metadata.

Admission is bounded at daemon, workspace, and server scopes. Whenever the
transport can respond, saturation must produce a structured, retryable result
and must not silently drop the request; queue wait, execution time, rejection,
restart, and eviction remain separate observability events governed by
[RFC 0001](rfcs/rfc-0001-local-daemon-observability.md). [ADR 0010](adrs/adr-0010-workspace-local-concurrency.md)
records the proposed concurrency boundary.

## 3. Core Components: A Technical Deep Dive

This section provides a detailed examination of the core technologies that
power the Weaver Intelligence Engine. It moves beyond a simple description of
their features to analyse their limitations and detail the specific strategies
`Weaver` will employ to harden its implementation and ensure robust, reliable
operation.

### 3.1. The Semantic Foundation: Harnessing and Hardening the Language Server Protocol

The Language Server Protocol (LSP) is the de facto industry standard for
decoupling language-specific intelligence from code editors and IDEs.^9^ By
leveraging LSP,

`Weaver` gains access to rich semantic analysis for a vast number of languages
without needing to implement a parser and type checker for each one. However, a
successful implementation requires a pragmatic and defensive posture, as the
protocol and its various server implementations are notoriously inconsistent
and contain fundamental design limitations. `Weaver` must therefore treat LSP
servers as powerful but untrusted and unreliable data sources, building a
robust hardening layer around them.

The primary value of LSP is its standardized set of JSON-RPC methods for common
developer tasks, such as `textDocument/definition` for "go to definition,"
`textDocument/references` for finding all references, and
`textDocument/publishDiagnostics` for reporting errors and warnings.^10^ This
provides the semantic bedrock for Weaver's

`observe` and `verify` commands.

However, the protocol's practical application is fraught with challenges. The
specification is vast, and server implementations vary widely in quality and
completeness.^19^ A server's self-reported

`ServerCapabilities` during the `initialize` handshake cannot always be
trusted. Some servers may claim to support a feature like `workspace/rename`
but have a buggy or incomplete implementation. To mitigate this, the "Language
Capability Matrix" defined in the `weaver-config` crate is an essential
hardening mechanism. It allows users and the system itself to maintain an
override file that can disable or modify the advertised capabilities for
specific language servers (e.g., `"csharp-ls": {"renameProvider": false}`).
This ensures that `Weaver` can work around known bugs and maintain stable
behaviour even when interacting with non-compliant servers.

More problematic are the fundamental design flaws in the protocol itself,
particularly concerning causality and state synchronization.^19^ LSP operates
asynchronously. A client (like

`Weaver`) can send a `textDocument/didChange` notification to inform the server
of a file modification and immediately follow it with a
`textDocument/references` request. There is no protocol-level guarantee that
the server has fully processed the change before it responds to the reference
request. This can lead to the server operating on a stale version of the file,
returning incorrect or outdated information. For an automated agent performing
a sequence of edits, this lack of causal consistency is a critical
vulnerability that can lead to cascading failures.

This fundamental weakness in LSP is the primary driver for Weaver's two-pillar
architecture, where the syntactic layer is not merely an enhancement but a
co-equal partner required for correctness. `Weaver` cannot trust an LSP
server's response to a refactoring request or assume that the diagnostics it
provides immediately after an edit are valid. It must impose its own layer of
causal consistency. This is the role of the "Double-Lock" Safety Harness
(detailed in Section 4.2), which uses the fast and reliable Tree-sitter layer
to validate the syntactic state of the code before and after an operation, and
then explicitly requests a fresh set of diagnostics from the LSP server to
verify the semantic state. This approach makes `Weaver` resilient to the
inherent race conditions and state inconsistencies of the Language Server
Protocol.

#### 3.1.1. Workspace-scoped server lifecycle and execution identity

The target `LspHost` is owned beneath one `WorkspaceState`. It may reuse a
healthy server only while the server's complete execution identity remains
equal: language, configured command and arguments, resolved executable or
toolchain, server configuration, adapter-declared environment inputs, and a
server-root topology fingerprint derived from the process working directory,
`rootUri`, and ordered `workspaceFolders`. Launch and `initialize` derive from
that fingerprint. Unrelated repositories never share a process merely because
they use the same language or Rust toolchain.

Every server starts from the adapter-selected process root recorded in that
fingerprint and initializes with matching `rootUri` and ordered
`workspaceFolders` values when the server supports workspace folders. Open
documents, document versions, pending diagnostics, and request correlation
remain session-local. An adapter may select a nested project root inside a
workspace, but it may not add an unrelated repository to the session.

Rust server identity is resolved explicitly in the selected process root. When
rustup manages the executable, Weaver records the active toolchain and launches
`rustup run <toolchain> rust-analyzer` from that same selected process root; it
does not rely on the target workspace or the daemon's working directory or
silently fall back when the selected toolchain lacks the component. Changes to
toolchain files, Cargo configuration, Weaver adapter configuration, declared
environment inputs, or bounded external override freshness retire the stale
server before a replacement receives work.

Health checks, bounded restart backoff, circuit breaking, process budgets, and
idle eviction complete the lifecycle contract.
[ADR 0009](adrs/adr-0009-workspace-scoped-language-server-lifecycle.md) records
the proposed decision, and
[RFC 0002](rfcs/rfc-0002-multi-workspace-daemon-and-language-server-lifecycle.md)
defines its migration and verification requirements.

### 3.2. The Syntactic Scaffolding: Precision and Safety with Tree-sitter

The `weaver-syntax` crate provides the second pillar of the intelligence
engine, offering a fast, robust, and precise understanding of the code's
structure. It is built upon Tree-sitter, a parser generator and incremental
parsing library designed to be general enough for any language, fast enough for
real-time use, and robust enough to handle syntax errors gracefully.^11^ These
properties make it the ideal foundation for the syntactic layer, which serves
several critical functions within the

`Weaver` architecture.

The design of this crate is heavily inspired by the capabilities of modern,
Tree-sitter-based command-line tools like `ast-grep` and `srgn`. In the 0.1.0
target, structural search is exposed through resource-first commands such as
`weaver symbols list --query 'fn $name(...)'`. Instead of complex regular
expressions, users and agents can provide code-like Sempai one-liners or
patterns with metavariables (for example, `console.log($ARG)`) to find and
capture specific abstract syntax tree (AST) nodes.^13^ This approach is more
readable, less error-prone, and far more powerful than text-based searching, as
it understands concepts like scope, nesting, and language grammar.

Similarly, patch and rewrite commands draw inspiration from the rewriting
capabilities of these tools. `srgn`, for example, demonstrates the power of
combining Tree-sitter queries for precise scoping with a set of actions like
`delete` or `replace`.^21^ Weaver adopts this model behind capability-routed
commands such as `symbols rename`, `symbols move`, and `patches apply`.

The key responsibilities of the `weaver-syntax` crate are:

1. **High-Precision Search and Analysis:** Powering structural resource
    commands and providing the raw data for advanced analysis,
    such as identifying all function definitions or generating a preliminary
    call graph based on call expressions.^12^

2. **Syntactic Guardrails:** Serving as the "Syntactic Lock" in the
    Double-Lock safety harness. Before any change is committed, this layer
    verifies that all modified files can be successfully parsed into a valid
    syntax tree. This is a fast, crucial first line of defence against
    corrupted code.

3. **Contextual Prompt Engineering:** Enabling agents to extract specific,
    contextually relevant code snippets for inclusion in prompts for Large
    Language Models. An agent can request "the body of the function named
    `calculate_total`" or "the class definition for `UserManager`" without
    needing to parse the file text itself.

4. **LSP Fallback Mechanism:** When an LSP server does not support a specific
    semantic operation (e.g., `rename`), the syntactic layer provides a robust
    fallback. The agent can be instructed to use
    `weaver symbols list --query ... --json` to find all textual occurrences
    within the correct syntactic scope (for example, not inside comments or
    strings) and then use `weaver patches apply --dry-run` before committing a
    safe syntactic replacement.

### 3.3. Relational Insight: A Pragmatic Approach to Call Graph Generation

Understanding the relationships between different parts of a
codebase---particularly the call graph---is essential for tasks like impact
analysis, dependency management, and architectural comprehension. However,
generating a complete and perfectly accurate call graph is a notoriously
difficult problem, especially for dynamic languages like Python and TypeScript.
Static analysis struggles with dynamic dispatch, function pointers, and
higher-order functions, often leading to an overapproximation of possible calls
(including many that are infeasible in practice). Dynamic analysis, conversely,
produces an exact graph for a specific execution but provides an
underapproximation of all possible behaviours.^15^

Given this complexity, `Weaver` will not attempt to build a single, monolithic
call graph generator. Instead, the `weaver-graph` crate will adopt a pragmatic,
multi-provider, and progressive enhancement strategy. It will act as a fusion
engine, capable of consuming and merging graph data from various sources, each
with its own trade-offs in terms of speed, precision, and coverage.

The provider-based model will be implemented in phases, allowing the system to
deliver value incrementally while building towards a more comprehensive
solution.

#### Table 3: Phased Call Graph Provider Implementation

| Phase                   | Provider                   | Underlying Technology                                                | Pros                                                                                                            | Cons                                                                                                                  |
| ----------------------- | -------------------------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| **1 (MVP)**             | LSP Provider               | LSP `textDocument/callHierarchy` request                             | Fast, deeply integrated with the existing semantic layer, requires no additional tool setup.                    | Inconsistent support across language servers, may be inaccurate or incomplete, limited to direct calls.               |
| **2 (Specialist)**      | Static Analysis Plugin     | Language-specific static analysis tools (e.g., PyCG for Python ^25^) | Higher accuracy and recall, better handling of language-specific dynamic features, more comprehensive analysis. | Requires installing and configuring external plugin tools, slower than LSP, implementation is language-specific.      |
| **3 (Execution-Aware)** | Dynamic Analysis Ingestion | Output from profilers (e.g., `gprof` ^27^, `callgrind` ^28^)         | Provides "ground truth" for a given execution, accurately captures dynamic dispatch and runtime behaviour.      | Incomplete coverage (only shows paths that were executed), requires the ability to run the code (e.g., a test suite). |

The `weaver-graph` engine will be responsible for merging the graphs produced
by these providers. When an agent requests a call graph, it can specify which
providers to use. The resulting graph will have its edges annotated with their
provenance (e.g., `{source: "lsp", confidence: 0.8}` or
`{source: "dynamic", execution_id: "test-run-123"}`). This allows the agent to
reason about the completeness and accuracy of the graph and to make more
informed decisions based on the available relational data.

> **Jacquard extension:** The cards-first symbol graph design builds on
> `weaver-graph` output but extends it with typed edges beyond `call` (for
> example, `import` and `config`), budgeted slice traversal, and history diffs
> over recent commits. See
> [jacquard-card-first-symbol-graph-design.md](jacquard-card-first-symbol-graph-design.md)
> for the request/response schemas and rollout plan.

#### Phase 2 implementation notes (LSP provider)

The initial `weaver-graph` implementation uses LSP call hierarchy requests as
the first provider, with the following concrete design choices:

- Nodes are identified by `{path}:{line}:{column}:{name}` to keep IDs stable
  across providers and easy for humans to read.
- Edges carry an explicit `source` (`lsp`, `static`, or `dynamic`) plus an
  optional call-site position when the provider supplies it.
- The LSP provider uses `textDocument/prepareCallHierarchy` to seed the graph,
  then performs depth-limited traversal of incoming and outgoing calls while
  deduplicating nodes by their IDs.
- The graph stores both incoming and outgoing indices so callers and callees
  can be queried in O(1) time for a given node ID.

## 4. The Actuation and Verification Layer

This section details the components of `Weaver` responsible for actively
modifying code. It outlines the strategy for orchestrating powerful external
tools and the critical safety mechanisms that ensure these operations can be
performed reliably and without risk to the integrity of the codebase.

### 4.1. The Plugin Ecosystem: Orchestrating Best-in-Class Tooling

A central tenet of the `Weaver` philosophy is to orchestrate, not reinvent. The
plugin system, managed by the `weaver-plugins` crate, is the primary embodiment
of this principle. Rather than attempting to re-implement complex,
language-specific refactoring logic, `Weaver` will delegate these tasks to
best-in-class, specialized tools developed by language experts. This allows
`Weaver` to provide a unified, safe, and consistent interface while leveraging
the deep capabilities of the broader open-source ecosystem.

Plugins are categorized by the capability contract they implement. A perceptor
is a read-only provider that observes the codebase and returns facts,
diagnostics, cards, graph slices, matches, selector records, or provenance. An
actuator is a mutation-planning provider that returns proposed edits, diffs,
patches, plans, or workspace changes. Actuators never commit directly; the
daemon broker owns provider selection, idempotency, jobs, safety verification,
and final rendering. The Python tooling landscape provides an excellent case
study for this model:

- **`jedi` as a perceptor provider:** `jedi` is a powerful static analysis
    library with a primary focus on autocompletion, goto definition, and
    finding references.^29^ While there is some overlap with LSP
    functionality,

    `jedi` can often provide supplementary or alternative analysis. It can be
    integrated as a sensor plugin, offering another data stream to the Semantic
    Fusion Engine, which can be particularly useful for cross-validation or
    when an LSP server is unavailable.

- **`rope` as an actuator provider:** `rope` is a dedicated and mature Python
    refactoring library, recognized as being more powerful and comprehensive
    for refactoring tasks than `jedi`.^31^ It supports a wide range of complex
    operations, such as "Extract Method," "Change Signature," and "Move
    Method".^33^

    `rope` remains a primary actuator provider for Python. In the 0.1.0 target
    the ordinary public command is capability-first, for example
    `weaver symbols rename --uri file:///src/main.py --position 10:5
    --new-name new_function_name` or `weaver symbols rename --query
    'def old_name(…)' --new-name new_name`. The prototype `act refactor
    --provider rope --refactoring rename` workflow remains current
    implementation evidence, but it is not the future public grammar. Provider
    names appear in provenance, diagnostics, `--verbose` output, JSON, and
    expert policy overrides.

    The `extricate-symbol` capability maps to the public command
    `weaver symbols move`: it relocates a selected symbol to another module or
    file while preserving behaviour. It must not be conflated with Rope's
    "Extract Method" operation. `extract-method` remains a distinct future
    capability for turning a selected code region into a new callable.

This model extends to other domains as well. Tools like `srgn`, `ast-grep`,
Sempai, rust-analyzer, and Tree-sitter can provide perceptor or actuator
capabilities behind stable Weaver commands.^13^ This gives agents and humans a
spectrum of semantic operations without asking them to learn provider-specific
incantations. Provider choice remains deterministic, inspectable, and secured
by the `weaverd` daemon.

#### 4.1.1. Implementation decisions (Phase 3.1.1)

The `weaver-plugins` crate (`crates/weaver-plugins/`) implements the plugin
orchestration layer described above. The following design decisions were made
during the initial implementation:

- **IPC protocol: JSONL over stdio (one-shot).** Plugins are short-lived,
  one-shot processes. The broker writes a single JSONL line to the plugin's
  stdin, closes stdin, reads a single JSONL line from stdout, and waits for
  exit. This is simpler than the JSON-RPC 2.0 framing used by LSP servers (in
  `weaver-lsp-host`) and aligns with the existing CLI-to-daemon JSONL
  convention.

- **File content passed in-band.** File content is passed inline in the JSON
  request body as `FilePayload` objects (path + full text content). This avoids
  requiring the sandboxed plugin to have filesystem access and is consistent
  with how `act apply-patch` passes patch content. File descriptor passing can
  be added as a future optimization.

- **Plugin trait with process-based implementation.** A `PluginExecutor` trait
  defines the execution contract. `SandboxExecutor` provides the concrete
  implementation using `weaver-sandbox`. Test code implements the trait with
  mock executors returning pre-configured responses, enabling unit and BDD
  tests without spawning real processes.

- **Safety harness integration via `ContentTransaction`.** Actuator plugin diff
  output will be parsed into `ContentChange::Write` values and fed through the
  existing `ContentTransaction` pipeline (syntactic + semantic locks). No new
  safety harness code is needed — the plugin system reuses the Double-Lock
  infrastructure established in Phase 2.

#### 4.1.2. Implementation decisions (Phase 3.1.1a — rope actuator)

The first concrete actuator plugin for Python refactoring is now implemented as
`weaver-plugin-rope` (`crates/weaver-plugin-rope/`). The following decisions
govern this rollout:

- **Dedicated executable plugin crate.** Rope-specific refactoring logic lives
  in its own executable crate rather than in `weaverd`. This keeps specialist
  tool logic replaceable and preserves the broker/plugin boundary.

- **Default runtime registration in `weaverd`.** The daemon registers a `rope`
  actuator manifest at startup. The executable path defaults to
  `/usr/bin/weaver-plugin-rope` and can be overridden with
  `WEAVER_ROPE_PLUGIN_PATH`.

- **Refactor diff handoff reuses `act apply-patch`.** Successful
  `PluginOutput::Diff` from `act refactor` is forwarded into the existing
  apply-patch handler, ensuring one safety-critical path for patch parsing,
  syntactic verification, semantic verification, and atomic commit.

- **One-shot rope operation support.** The first operation is `rename`, taking
  `offset` and `new_name` arguments. Unsupported operations and invalid
  arguments return plugin diagnostics without filesystem mutation.

- **Ergonomics-tested CLI workflows.** End-to-end tests now snapshot actuator
  usage in isolation and an operator pipeline (`observe` query piped through
  `jq` into `act refactor`) using `assert_cmd` and `insta`.

#### 4.1.3. Implementation decisions (Phase 3.1.1b — rust-analyzer actuator)

The second concrete actuator plugin for Rust refactoring is now implemented as
`weaver-plugin-rust-analyzer` (`crates/weaver-plugin-rust-analyzer/`). The
following decisions govern this rollout:

- **Dedicated executable plugin crate mirroring rope.** The crate mirrors the
  rope plugin structure (dispatch, adapter trait, focused tests) so operator
  behaviour and maintenance ergonomics remain consistent across providers.

- **LSP-native adapter over stdio JSON-RPC 2.0.** The production adapter runs a
  short-lived rust-analyzer session (`initialize`, `didOpen`, `rename`,
  `shutdown`, `exit`) and converts returned `WorkspaceEdit` payloads into
  updated content.

- **Stub Cargo workspace for semantic context.** Each invocation materializes a
  temporary workspace with a minimal `Cargo.toml` plus the target file, giving
  rust-analyzer enough project context to perform semantic rename safely inside
  the sandbox.

- **Longer timeout budget for startup cost.** `weaverd` now registers the
  rust-analyzer actuator with a `60` second timeout and executable override via
  `WEAVER_RUST_ANALYZER_PLUGIN_PATH`.

- **Shared `rename-symbol` capability contract.** The rust-analyzer actuator
  now declares `rename-symbol` in its manifest, accepts `uri`, `position`, and
  `new_name` in plugin requests, and returns protocol-conforming refusal
  diagnostics with stable reason codes for unsupported operations and malformed
  payloads. The user-facing CLI still spells the operation as
  `--refactoring rename`; `weaverd` performs the contract mapping internally.

- **Daemon-side capability resolution with structured rationale.** `weaverd`
  now resolves `rename-symbol` by capability plus inferred file language before
  plugin execution. The operator-facing `act refactor` contract requires all
  three flags `--provider`, `--refactoring`, and `--file`, with provider names
  sourced from one canonical helper that currently exposes `rope` and
  `rust-analyzer`, and refactoring names sourced from the same helper that
  currently exposes `rename`. Missing required flags return one deterministic
  actionable `InvalidArguments` message that lists the full contract, valid
  alternatives, and one concrete next command. After validation succeeds, every
  selection or refusal still emits a structured `CapabilityResolution` payload
  containing the capability, inferred language, selection mode, selected or
  requested provider, stable refusal code, and candidate-by-candidate reasons
  so JSON consumers can inspect routing decisions while human mode stays
  readable.

- **Shared Double-Lock commit path remains unchanged.** As with rope, successful
  `PluginOutput::Diff` output from rust-analyzer is forwarded to
  `act apply-patch`, reusing the existing syntactic + semantic verification and
  atomic transaction machinery.

### 4.2. The "Double-Lock" Safety Harness: Ensuring Syntactic and Semantic Integrity

The "Double-Lock" safety harness is the single most critical feature for
ensuring the safety and reliability of agent-driven code modifications. It
addresses the fundamental problem that powerful external tools, while
effective, can sometimes produce incorrect results or have unintended side
effects. The harness wraps every action from an actuator provider in a
verifiable, atomic transaction, guaranteeing that no change is committed to the
filesystem unless it is proven to be both syntactically and semantically sound.

The workflow for any modification command (for example, `symbols rename`) is as
follows:

1. **Agent Request:** An agent issues a command such as:

    ```sh
    weaver symbols rename \
      --uri file:///src/main.py \
      --position 10:5 \
      --new-name new_function_name
    ```

2. **Capability routing and sandboxed execution:** The `weaverd` daemon maps
    the command to a capability such as `symbol.rename`, resolves an eligible
    provider such as `rope`, and invokes that provider within the secure,
    resource-limited sandbox (detailed in Section 5). The provider is supplied
    with the necessary context, such as file contents and arguments, via its
    standard input.

3. **Diff Capture:** The plugin executes the refactoring logic and, instead of
    writing directly to the filesystem, it outputs a set of proposed changes
    (e.g., a unified diff or a list of text edits) to its standard output.

4. **Pre-flight Verification (The Double Lock):** `weaverd` captures the
    proposed diff and applies it to an *in-memory* copy of the affected files.
    It then subjects these virtual file contents to a rigorous two-phase
    validation:

    - **Syntactic Lock:** The modified content of each affected file is
        passed to the `weaver-syntax` crate's Tree-sitter parser. If any file
        fails to parse into a valid, error-free syntax tree, the entire
        operation is immediately rejected. This is a fast, highly reliable
        check that catches syntax errors, unbalanced parentheses, and other
        structural problems.

    - **Semantic Lock:** If the syntactic lock passes, `weaverd` sends the
        full content of the modified files to the relevant LSP server (via a
        `textDocument/didChange` notification on the in-memory buffer) and then
        explicitly requests a full diagnostic report
        (`textDocument/publishDiagnostics`). It waits for the response and
        checks if any *new* errors or high-severity warnings have been
        introduced compared to the pre-edit state. If the semantic state of the
        project has degraded, the operation is rejected.

5. **Atomic Commit or Rollback:** Only if *both* the syntactic and semantic
    locks pass is the captured diff applied to the actual files on the
    filesystem. If either check fails, the filesystem is left untouched, and
    `weaverd` returns a detailed, structured error to the agent. For example:

    ```json
    {
      "status": "error",
      "type": "VerificationError",
      "details": {
        "phase": "SemanticLock",
        "diagnostics": [
          {
            "file": "src/main.py",
            "line": 42,
            "message": "Undefined variable 'new_function_name'"
          }
        ]
      }
    }
    ```

This model provides a powerful guarantee: it allows AI agents to confidently
leverage the most advanced and specialized refactoring tools available, knowing
that `Weaver` provides a safety net that protects the codebase from corruption
and regressions.

#### 4.2.1. Implementation decisions

The initial Double-Lock implementation resides in the `weaverd::safety_harness`
module. The architecture uses trait-based abstraction for both lock phases,
enabling straightforward unit and integration testing without requiring real
language servers or parsers during development.

**Core types**:

- `FileEdit` and `TextEdit` represent proposed changes using zero-based line
  and column offsets following LSP conventions.
- `VerificationContext` maintains in-memory copies of both original and
  modified file content, isolating the verification process from the real
  filesystem.
- `EditTransaction` orchestrates the full workflow: reading original files,
  applying edits in-memory, validating through both locks, and committing
  atomically on success.

**Lock traits**:

- `SyntacticLock::validate(&self, context: &VerificationContext) -> SyntacticLockResult`
  returns either `Passed` or `Failed { failures }`.
- `SemanticLock::validate(...)` permits the semantic backend to surface
  unavailability errors separately from verification failures.

**Placeholder implementations**:

Until `weaver-syntax` delivers Tree-sitter parsing, the
`PlaceholderSyntacticLock` unconditionally passes all files. This maintains the
contract while deferring parser integration. `PlaceholderSemanticLock` likewise
passes until the full LSP diagnostic comparison pipeline is wired through
`weaver-lsp-host`.

**Configurable test doubles**:

`ConfigurableSyntacticLock` and `ConfigurableSemanticLock` accept
pre-determined results, enabling BDD scenarios to exercise pass, fail, and
backend-unavailable paths without external dependencies. These doubles power the
`safety_harness.feature` behavioural tests.

**Atomic commit strategy**:

Successful transactions use two-phase commit with rollback:

1. **Prepare phase**: All modified content is written to temporary files in
   the same directory as the target files.
2. **Commit phase**: Temporary files are atomically renamed to their targets.
3. **Rollback**: If any rename fails, all previously committed files are
   restored to their original content from the `VerificationContext`.

This ensures multi-file atomicity: either all files are updated or none are.
Rollback is best-effort; catastrophic failures during rollback (e.g., disk
removal) may leave some files in an inconsistent state.

**Structured error reporting**:

`SafetyHarnessError` captures the lock phase, affected files, optional line and
column locations, and human-readable messages. Agents can parse this structure
to diagnose failures and regenerate corrected edits without manual intervention.

#### 4.2.2. LSP Document Sync for Semantic Validation

For operations spanning multiple files (renames, signature changes), the
semantic lock must validate cross-file references. Rather than writing modified
content to temporary files (which would break import resolution), the semantic
lock will use LSP's document synchronization protocol:

1. **`textDocument/didOpen`**: Open each affected file at its real URI,
   sending the modified content as the document text.
2. **Request diagnostics**: The LSP validates the in-memory content as if
   it were at the actual file path, allowing imports and references to resolve
   correctly.
3. **Compare diagnostics**: Check for new errors compared to the pre-edit
   baseline.
4. **`textDocument/didClose`**: Clean up the virtual document state.

This approach leverages the standard LSP document lifecycle that editors use,
where the LSP always validates in-memory content rather than disk content. The
`LanguageServer` trait in `weaver-lsp-host` is extended with `did_open`,
`did_change`, and `did_close` methods to support this workflow, and `LspHost`
routes the notifications to the appropriate server.

##### Design decisions

- Document sync notifications are routed through `LspHost` without capability
  gating because they are required to prepare diagnostics at real URIs.
- `LspHost` always initializes the server before invoking `did_open`,
  `did_change`, or `did_close`, so document sync behaves consistently with the
  request methods.
- Failures in document sync map to `HostOperation::DidOpen`, `DidChange`, or
  `DidClose` for clearer error reporting in the safety harness.

#### 4.2.3. Workspace-local mutation isolation

The shared mutation engine belongs beneath one selected `WorkspaceState`. A
mutation takes an exclusive workspace lease before capturing its baseline and
holds that lease through staging, formatting, both safety locks,
compare-and-swap checks, commit or rollback, and restoration of the shared LSP
document view. Two workspaces may mutate concurrently; two mutations in one
workspace may not commit concurrently.

Read-only work may proceed concurrently when it observes the same committed
revision and the selected backend supports concurrent requests. In the first
implementation, reads in the same workspace wait while a mutation exposes
staged documents to its live LSP session. This conservative rule prevents an
unrelated reader from observing transaction-local `didChange` content.
Transaction-scoped shadow servers remain a future optimization and require a
separate decision if latency evidence justifies their process and lifecycle
cost.

Content digests and workspace revision checks remain the final commit guard;
the mutation lease does not replace stale-base refusal. Disconnect and timeout
handling must cancel queued work without abandoning a live commit or leaking a
server lease. [ADR 0010](adrs/adr-0010-workspace-local-concurrency.md) records
this proposed coordination model.

### 4.3. The current `act apply-patch` command and target patch surface

This section records the implemented prototype patch path and the safety
properties it proves. ADR 0007 supersedes the public `act apply-patch` spelling
for the 0.1.0 target; the future resource-first surface is
`weaver patches apply`, backed by the same safety-locked transaction model.

`act apply-patch` provides a deterministic, command-line interface (CLI)-first
way to apply structured patches while still benefiting from Weaver's
Double-Lock safety harness. The command re-implements the `apply_patch`
semantics used by AI agent tooling, favouring resilient search-and-replace
blocks over line-numbered diffs. Every operation is validated through the
Tree-sitter syntactic lock and the LSP semantic lock before any file is written
to disk.

#### 4.3.1. Patch format and operations

`act apply-patch` reads a stream of Git-style file operations from standard
input (STDIN). Each operation starts with a `diff --git a/... b/...` header;
the tool targets the `b/` path relative to the workspace root and supports
quoted filenames. The operation type is inferred from the metadata lines that
follow:

- **Modify**: Uses one or more `SEARCH`/`REPLACE` blocks.
- **Create**: Uses `new file mode <permissions>` and a standard diff hunk.
- **Delete**: Uses `deleted file mode <permissions>` and an empty body.

`act apply-patch` accepts text-only patches. Binary diffs (for example, Git
binary patch blocks or hunks containing NUL bytes) are rejected with a
structured error; callers must supply text representations instead.

Example (modification):

```diff
diff --git a/src/main.rs b/src/main.rs
<<<<<<< SEARCH
fn main() {
    println!("Old Message");
}
=======
fn main() {
    println!("New Message");
}
>>>>>>> REPLACE
```

Example (creation):

```diff
diff --git a/src/new_module.rs b/src/new_module.rs
new file mode 100644
index 0000000..e69de29
--- /dev/null
+++ b/src/new_module.rs
@@ -0,0 +1,3 @@
+pub fn hello() {
+    println!("Hello World");
+}
```

#### 4.3.2. Modification semantics

The modify operation uses an ordered, cursor-based search to apply multiple
blocks within a single file:

- The file is loaded into memory and a `cursor` starts at byte offset 0.
- Each `SEARCH` block is matched against the remaining content from `cursor`.
- Matching tries an exact match first, then a fuzzy match that trims leading
  and trailing whitespace and normalizes line endings (`\r\n` vs `\n`).
- If a block fails to match, the entire command fails and no files are
  modified.
- When a match succeeds, the matched span is replaced with the `REPLACE`
  block and the cursor advances to the end of the replacement.

This strategy avoids false positives while remaining resilient to unrelated
line shifts and indentation changes. The replacement content preserves the
existing file's dominant line ending style; new files follow the line endings
present in the patch hunk, defaulting to `\n` when no style is implied.

#### 4.3.3. Apply-patch end-to-end flow

```mermaid
flowchart TD
    A[Start act_apply_patch] --> B[Read patch stream from STDIN]
    B --> C[Parse Git-style diff headers and metadata]
    C --> D[For each file operation]

    D --> E{Operation type}
    E --> F[Modify operation] --> F1[Load target file into memory]
    F1 --> F2[Initialise cursor at byte offset 0]
    F2 --> F3[For each SEARCH/REPLACE block]
    F3 --> F4[Try exact match from cursor]
    F4 --> F5{Exact match found?}
    F5 -->|Yes| F8[Replace span with REPLACE block]
    F5 -->|No| F6[Try fuzzy match with whitespace and line ending normalization]
    F6 --> F7{Fuzzy match found?}
    F7 -->|No| Z1[Fail command, no files modified]
    F7 -->|Yes| F8[Replace span with REPLACE block]
    F8 --> F9[Advance cursor to end of replacement]
    F9 --> F3

    E --> G[Create operation] --> G1[Extract added lines from first diff hunk]
    G1 --> G2[Normalize and validate target path]
    G2 --> G3[Create parent directories if missing]
    G3 --> G4[Prepare new file content in memory]

    E --> H[Delete operation] --> H1[Normalize and validate target path]
    H1 --> H2[Mark file for deletion]

    F3 -->|All blocks processed| I[All operations prepared in memory]
    G4 --> I
    H2 --> I

    I --> J[Run Tree-sitter syntactic lock on modified and created files]
    J --> K{Syntactic lock passes?}
    K -->|No| Z1
    K -->|Yes| L[Sync buffers to LSP and run semantic lock]

    L --> M{New diagnostics introduced?}
    M -->|Yes| Z1
    M -->|No| N[Commit all changes atomically to filesystem]

    N --> O[Return success, zero exit code]
    Z1 --> P[Return structured error, non-zero exit code]
    O --> Q[End]
    P --> Q[End]
```

*Figure: `act apply-patch` execution flow from patch parsing to lock-guarded
commit.*

#### 4.3.4. Apply-patch lock interaction sequence

```mermaid
sequenceDiagram
    actor Developer
    participant CLI as act_apply_patch_CLI
    participant Daemon as weaverd_daemon
    participant Harness as SafetyHarness_DoubleLock
    participant TS as TreeSitter
    participant LSP as LSPServer
    participant FS as WorkspaceFilesystem

    Developer->>CLI: Invoke weaver act apply-patch
    Developer->>CLI: Stream patch via STDIN
    CLI->>Daemon: JSONL request with raw patch stream
    Daemon->>Daemon: Parse patch
    Daemon->>Daemon: Classify operations (Modify/Create/Delete)

    Daemon->>Harness: Apply patch to in_memory_buffers
    Harness->>TS: Run syntactic_lock on modified and created files
    TS-->>Harness: Syntactic result (pass or fail)
    alt Syntactic lock fails
        Harness-->>Daemon: Lock_failure_syntax
        Daemon-->>CLI: Structured error, non_zero exit_code
        CLI-->>Developer: Report failure, no filesystem writes
    else Syntactic lock passes
        Harness->>LSP: Sync buffers and run semantic_lock
        LSP-->>Harness: Diagnostics and comparison vs baseline
        alt Semantic lock fails
            Harness-->>Daemon: Lock_failure_semantics
            Daemon-->>CLI: Structured error, non_zero exit_code
            CLI-->>Developer: Report failure, no filesystem writes
        else Both locks pass
            Daemon->>FS: Commit changes atomically
            FS-->>Daemon: Write result
            Daemon-->>CLI: Success response, zero exit_code
            CLI-->>Developer: Confirm patch applied safely
        end
    end
```

*Figure: `act apply-patch` sequence with Double-Lock verification and atomic
commit.*

The following sequence captures the CLI-to-daemon flow for `act apply-patch`,
from request construction to structured success or failure responses.

```mermaid
sequenceDiagram
    actor User
    participant CliMain as Cli_main
    participant IoStreams as IoStreams
    participant CliRunner as Cli_runner
    participant DaemonConn as Daemon_connection
    participant DaemonRouter as DomainRouter
    participant ApplyPatch as apply_patch_handler
    participant Harness as ContentTransaction
    participant Syntactic as SyntacticLock
    participant Semantic as LspSemanticLockAdapter

    User->>CliMain: invoke weaver act apply-patch < patch.diff
    CliMain->>IoStreams: create IoStreams(stdin, stdout, stderr)
    CliMain->>CliRunner: run(args, IoStreams)

    CliRunner->>CliRunner: parse Cli arguments
    CliRunner->>CliRunner: build CommandInvocation(domain=act, operation=apply-patch)
    CliRunner->>IoStreams: build_request(invocation, stdin)
    IoStreams->>IoStreams: read_to_string(patch)
    IoStreams-->>CliRunner: patch content

    CliRunner->>CliRunner: CommandRequest::with_patch(invocation, patch)
    CliRunner->>DaemonConn: connect(daemon_socket)
    CliRunner->>DaemonConn: send JSONL CommandRequest (includes patch)

    DaemonConn->>DaemonRouter: route(request)
    DaemonRouter->>DaemonRouter: route_act(request, writer, backends)
    DaemonRouter->>ApplyPatch: handle(request, writer, backends)

    ApplyPatch->>ApplyPatch: request.patch().ok_or(InvalidArguments)
    ApplyPatch->>backends: ensure_started(Semantic)
    ApplyPatch->>ApplyPatch: create ApplyPatchExecutor(workspace_root,<br/>TreeSitterSyntacticLockAdapter, LspSemanticLockAdapter)
    ApplyPatch->>ApplyPatch: executor.execute(patch)

    rect rgb(230,250,230)
        ApplyPatch->>ApplyPatch: parse_patch(patch)
        ApplyPatch->>ApplyPatch: build_changes(PatchOperation[])
        ApplyPatch->>Harness: ContentTransaction::new(syntactic_lock, semantic_lock)
        Harness->>Harness: add_changes(ContentChange[])

        Harness->>Syntactic: validate(VerificationContext)
        Syntactic-->>Harness: SyntacticLockResult

        alt syntactic lock failed
            Harness-->>ApplyPatch: TransactionOutcome::SyntacticLockFailed
        else syntactic lock passed
            Harness->>Semantic: validate(VerificationContext)
            Semantic-->>Harness: SemanticLockResult

            alt semantic lock failed
                Harness-->>ApplyPatch: TransactionOutcome::SemanticLockFailed
            else all locks passed
                Harness->>Harness: commit_changes_with_deletes
                Harness-->>ApplyPatch: TransactionOutcome::Committed
            end
        end
    end

    alt committed
        ApplyPatch->>ApplyPatch: build ApplyPatchSummary(status=ok,<br/>files_written, files_deleted)
        ApplyPatch->>DaemonRouter: DispatchResult::success()
        ApplyPatch->>DaemonConn: writer.write_stdout(summary_json)
        DaemonConn-->>CliRunner: JSONL success payload
        CliRunner-->>User: exit status 0
    else patch or verification error
        ApplyPatch->>ApplyPatch: map error to envelope (ApplyPatchError or VerificationError)
        ApplyPatch->>DaemonConn: writer.write_stderr(error_json)
        ApplyPatch-->>DaemonRouter: DispatchResult::with_status(1 or 2)
        DaemonConn-->>CliRunner: JSONL error payload
        CliRunner-->>User: non_zero exit status
    end
```

*Figure: `act apply-patch` CLI-to-daemon execution sequence.*

#### 4.3.5. Creation and deletion semantics

For `new file mode` operations, the tool extracts the added (`+`) lines from
the first diff hunk, creates any parent directories, and writes the new file
content. For `deleted file mode` operations, the target file is removed; any
additional body content is ignored.

#### 4.3.6. Safety harness integration and path validation

`act apply-patch` is governed by the same Double-Lock verification pipeline as
other `act` commands. The parsed patch is applied to in-memory buffers, then:

- **Syntactic Lock (Tree-sitter)**: All modified or created files are parsed
  to ensure they remain syntactically valid. If the parser is unavailable or a
  timeout elapses, the command fails fast with a structured backend-unavailable
  error.
- **Semantic Lock (LSP)**: The modified content is synchronized to the LSP
  server and diagnostics are checked for newly introduced errors. If the LSP
  backend is unavailable or times out, the command fails fast without falling
  back to a weaker validation mode.

Lock evaluation is single-shot: `act apply-patch` does not retry or fall back
when Tree-sitter or LSP validation is unavailable or exceeds the timeout.
Instead, it returns a structured backend-unavailable error and exits with a
non-zero status after leaving the filesystem untouched.

Only if both locks pass does the daemon commit the changes atomically. Paths
are normalized and rejected if they escape the workspace root (for example,
`../..` traversal or absolute paths), preventing patch-based directory
traversal attacks.

#### 4.3.7. Apply-patch response payloads and limits

`act apply-patch` returns a compact success payload and structured error
envelopes that align with other safety-harness responses:

- Success responses are JSON objects with `status: "ok"` and counts for
  `files_written` and `files_deleted`.
- Patch parsing and application failures return a JSON error envelope with
  `type: "ApplyPatchError"` and details about the failure, including the
  operation and path when available.
- Lock failures reuse the `VerificationError` envelope with a `phase` and
  per-file diagnostics.
- Backend or I/O failures return a generic error envelope with a dedicated
  `type` and exit status 2; patch and verification failures exit with status 1.

The request line size limit for JSONL requests is set to 1 MiB to accommodate
patch payloads without allowing unbounded memory growth. Callers with larger
patch streams must split them into multiple apply-patch commands.

## 5. Security by Design: A Zero-Trust Sandboxing Model

Given that `Weaver` is designed to be programmatically controlled by AI agents
and to execute a variety of third-party tools, security is not an optional
feature but a foundational requirement. The system is architected on a
principle of zero trust, where the `weaverd` daemon is the only trusted
component, and all external processes it orchestrates are treated as
potentially malicious or buggy.

### 5.1. Principles and Threat Model for AI Agent Execution

The threat model for `Weaver` assumes that any external tool it
executes---including language servers, refactoring plugins, formatters, and
static analysers---could attempt to perform unauthorized actions. The primary
threats are:

- **Unauthorized Filesystem Access:** Reading sensitive files (e.g.,
    `/etc/passwd`, SSH keys) or writing/deleting arbitrary files outside the
    project directory.

- **Unauthorized Network Access:** Making outbound network connections to
    exfiltrate data or download further malicious payloads.

- **Resource Exhaustion (Denial of Service):** Consuming excessive CPU or
    memory, either accidentally (due to a bug) or maliciously, thereby
    degrading or crashing the host system.

- **Process Spawning:** Launching additional, untrusted processes.

To counter these threats, `Weaver` will enforce a strict security policy where
all external tools are launched in a sandbox with the minimum possible
privileges required to perform their specific task.

### 5.2. Implementation Strategy: A Survey of Rust Sandboxing Libraries and Patterns

Implementing a robust, cross-platform sandbox is a complex systems engineering
challenge. The strategy for the `weaver-sandbox` crate will be to leverage
OS-native security primitives and build upon existing Rust libraries, while
recognizing that a fully mature solution requires a specific architectural
pattern.

On Linux, the foundational technologies for sandboxing are well-established.
`seccomp-bpf` allows for the creation of a syscall whitelist, preventing a
process from making any system calls not explicitly permitted (e.g., blocking
`socket` or `fork`). Linux namespaces provide isolation for filesystem mounts,
network stacks, process IDs, and other system resources.^35^ These primitives
provide a strong basis for process confinement.

A survey of existing Rust sandboxing libraries reveals several potential
starting points. The choice of which to use, or whether to build a custom
solution, depends on their maturity, feature set, and cross-platform
capabilities.

#### Table 2: Comparison of Rust Sandboxing Crates

| Crate      | Supported Platforms   | Mechanism                               | Key Features                                                         | Maturity/Status                                                                         | Recommendation for Weaver                                                                    |
| ---------- | --------------------- | --------------------------------------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `gaol`     | Linux, Windows, macOS | Namespaces, Job Objects, `sandbox_init` | Whitelist profiles, multiprocess model, designed for Servo.^36^      | Experimental and explicitly "not battle-tested" in the documentation.^36^               | Helpful reference for cross-platform techniques but too immature for production use.         |
| `birdcage` | Linux, macOS          | Namespaces, `sandbox_init`              | Focused on filesystem and network restrictions with native APIs.^35^ | Actively used in production by the Phylum CLI, offering a mature and focused scope.^35^ | **Recommended starting point.** Aligns with the primary filesystem and network threat model. |
| `bastille` | Linux                 | Namespaces, `pivot_root`                | Targets compatibility with the `std::process::Command` API.^37^      | Work in progress and limited to Linux.                                                  | Monitor for future development, but currently unsuitable for cross-platform goals.           |

While libraries like `birdcage` provide the necessary primitives, a truly
secure architecture requires more than just process isolation. The
documentation for `gaol` highlights a critical design pattern: the **broker
process**.^36^ In this model, the sandboxed child process has almost no
privileges itself. When it needs to perform a privileged operation (like
reading a specific file), it does not do so directly. Instead, it sends an
Inter-Process Communication (IPC) message to its trusted parent process (the
broker), requesting the operation. The broker can then validate the request and
perform the action on the child's behalf, for example, by opening the file and
passing back a file descriptor.

This pattern is central to Weaver's security design. The `weaverd` daemon will
act as the broker for all its plugins. A plugin will not be granted broad read
access to the project directory. Instead, when `weaverd` invokes it for a task
on `src/main.py`, it will open the file and pass the file descriptor to the
sandboxed plugin process. The plugin can read and write to that specific file
descriptor, but its `seccomp-bpf` filter will block any attempt to make its own
`open` syscalls. This architectural choice dramatically reduces the attack
surface and ensures that sandboxing is not just a library call, but a core
principle of the system's design.

### 5.3 Initial `weaver-sandbox` implementation

The first cut of the dedicated `weaver-sandbox` crate now wraps `birdcage`
v0.8.1 with Weaver defaults. Executables must be supplied as absolute paths and
whitelisted explicitly; the wrapper canonicalizes the whitelist before launch
to prevent symlink escapes. Standard Linux library roots (`/lib`, `/lib64`,
`/usr/lib`, and their architecture-specific variants) are whitelisted for
read-only access by default so dynamically linked binaries remain functional
without exposing the wider filesystem. Network access remains disabled unless
requested, and the environment is isolated by default with an allowlist for
specific variables when needed.

`birdcage` enforces a single-threaded caller; the wrapper performs a preflight
check and reports a `MultiThreaded` error instead of panicking when multiple
threads are active. The test harness runs with `RUST_TEST_THREADS=1` to cover
the happy path until a dedicated single-threaded launcher process lands.

Figure 5.1 illustrates the sandbox crate structure and its integration points.

```mermaid
classDiagram
    class Sandbox {
        - SandboxProfile profile
        + new(profile: SandboxProfile) Sandbox
        + spawn(command: SandboxCommand) Result~SandboxChild, SandboxError~
        - ensure_single_threaded() Result~(), SandboxError~
        - ensure_program_whitelisted(program: Path) Result~(), SandboxError~
        - collect_exceptions(program: Path) Result~Vec~Exception~, SandboxError~
        - canonical_program(program: Path) Result~PathBuf, SandboxError~
    }

    class SandboxProfile {
        - Vec~PathBuf~ read_only_paths
        - Vec~PathBuf~ read_write_paths
        - Vec~PathBuf~ executable_paths
        - EnvironmentPolicy environment
        - NetworkPolicy network
        + new() SandboxProfile
        + allow_executable(path: PathBuf) SandboxProfile
        + allow_read_path(path: PathBuf) SandboxProfile
        + allow_read_write_path(path: PathBuf) SandboxProfile
        + allow_environment_variable(key: String) SandboxProfile
        + allow_full_environment() SandboxProfile
        + allow_networking() SandboxProfile
        + read_only_paths() &[PathBuf]
        + read_write_paths() &[PathBuf]
        + executable_paths() &[PathBuf]
        + environment_policy() &EnvironmentPolicy
        + network_policy() NetworkPolicy
    }

    class EnvironmentPolicy {
        <<enum>>
        Isolated
        AllowList(keys: BTreeSet~String~)
        InheritAll
        + with_allowed(key: String) EnvironmentPolicy
        + to_exceptions() Vec~Exception~
    }

    class NetworkPolicy {
        <<enum>>
        Deny
        Allow
        + is_denied() bool
    }

    class EnvGuard {
        - HashMap~OsString, OsString~ original
        + capture() EnvGuard
        + restore() void
        - drop() void
    }

    class SandboxError {
        <<enum>>
        ProgramNotAbsolute(path: PathBuf)
        ExecutableNotAuthorised(program: PathBuf)
        MissingPath(path: PathBuf)
        CanonicalisationFailed(path: PathBuf, source: io::Error)
        MultiThreaded(thread_count: usize)
        ThreadCountUnavailable(source: io::Error)
        Activation(source: BirdcageError)
    }

    class RuntimeHelpers {
        + linux_runtime_roots() Vec~PathBuf~
        + thread_count() Result~usize, io::Error~
    }

    class BirdcageSandbox {
        <<external>>
        + new() BirdcageSandbox
        + add_exception(exception: Exception) Result~(), BirdcageError~
        + spawn(command: SandboxCommand) Result~SandboxChild, BirdcageError~
    }

    class BirdcageProcessTypes {
        <<external>>
        SandboxCommand
        SandboxChild
        SandboxOutput
    }

    class BirdcageException {
        <<external enum>>
        Read(path: PathBuf)
        WriteAndRead(path: PathBuf)
        ExecuteAndRead(path: PathBuf)
        Environment(key: String)
        FullEnvironment
        Networking
    }

    Sandbox --> SandboxProfile : uses
    Sandbox --> EnvGuard : uses
    Sandbox --> BirdcageSandbox : wraps
    Sandbox --> BirdcageException : builds
    Sandbox --> SandboxError : returns
    Sandbox --> RuntimeHelpers : uses

    SandboxProfile --> EnvironmentPolicy : has
    SandboxProfile --> NetworkPolicy : has
    SandboxProfile --> RuntimeHelpers : uses linux_runtime_roots

    EnvironmentPolicy --> BirdcageException : to_exceptions builds

    SandboxError --> BirdcageSandbox : wraps BirdcageError

    BirdcageSandbox --> BirdcageProcessTypes : spawns

    RuntimeHelpers --> BirdcageSandbox : preflight for spawn
```

## 6. Advanced Capabilities for Agents

Beyond core semantic resources, `Weaver` is designed with specific features to
enhance the planning and execution capabilities of sophisticated agents while
remaining useful to humans and scripts. These features address the practical
realities of the software development toolchain and provide superior context
without giving up local command-line composability.

### 6.1. Capability-Aware Orchestration and Graceful Degradation

As established in Section 3.1, the LSP ecosystem is fragmented. A feature that
works perfectly for one language may be buggy or entirely absent for another.
An AI agent that assumes uniform capabilities will be brittle and ineffective.
`Weaver` addresses this head-on with its capability-aware orchestration layer.

On startup, `weaverd` performs a capability-discovery process. It queries each
configured LSP server and plugin provider for its declared support, combines
that information with the user-defined override matrix from `weaver-config`,
and stores the fused data in a capability registry.^10^ Before planning a
complex sequence of actions, an agent can query the full command surface via
`weaver context --json` and the runtime capability availability via
`weaver capabilities list --json`. This allows the agent to tailor its strategy
to the known strengths and weaknesses of the available tooling without parsing
localized prose or provider-specific help text.

When an agent requests an operation that is not supported, `weaverd` does not
simply fail. It returns a structured `MissingCapability` error that is
machine-readable and actionable. Critically, this error response can include a
suggested fallback strategy. For example:

- **Request:** `weaver symbols rename` for Swift, where rename support is known
    to be limited.

- **Response:** `{"status": "error", "type": "MissingCapability", "details":
    {"language": "swift", "feature": "symbol.rename"}, "suggestion": "Use
    'weaver symbols list --query … --json' to find occurrences and
    'weaver patches apply --dry-run' for syntactic
    replacement."}`

This mechanism for graceful degradation transforms failures from dead ends into
decision points, enabling the agent to dynamically adapt its plan and still
make progress on its task.

### 6.2. Project Onboarding via Retrieval-Augmented Generation (RAG)

For an AI agent to perform non-trivial tasks on a large codebase, it needs a
high-level understanding of the project's architecture, key components, and
conventions. Simply feeding it a list of all files is inefficient and exceeds
the context limits of most models. The `onboard-project` command in `Weaver` is
designed to solve this problem by applying the principles of
Retrieval-Augmented Generation (RAG) to codebase analysis.

RAG is a technique that enhances the output of LLMs by grounding them in
relevant, externally retrieved information, which reduces hallucinations and
improves contextual accuracy.^38^ Research into RAG for code generation has
shown that retrieving relevant in-context code (like class definitions and API
documentation) is highly effective, whereas retrieving syntactically "similar"
but contextually irrelevant code can actually degrade performance.^40^

The `onboard-project` command implements a form of "Meta-RAG," a concept where
the retrieval process focuses on metadata and summaries *about* the code,
rather than the raw code itself.^41^ This creates a dense, token-efficient
summary of the project that is ideal for an LLM's initial planning phase. The
command will orchestrate a multi-step process to generate this summary, which
will be saved as a

`PROJECT.dna` file:

1. **Relational Scaffolding:** It will invoke `weaver-graph` to build a
    project-wide call graph and dependency graph, identifying key modules and
    their interconnections.

2. **API Surface Extraction:** It will use `weaver-syntax` to traverse the AST
    of all project files, extracting the public API surface: class definitions,
    function signatures, and their associated docstrings.

3. **Dependency Analysis:** It will parse project configuration files (e.g.,
    `pyproject.toml`, `package.json`, `Cargo.toml`) to identify and list all
    external dependencies.

4. **Synthesis:** It will synthesize these structured data points into a
    comprehensive yet concise Markdown or JSONL document. This `PROJECT.dna`
    file will contain sections on project structure, key modules, public APIs,
    and dependencies.

When an agent begins a task, this `PROJECT.dna` file serves as the primary
context document for its RAG system. This allows the agent to quickly gain a
high-level "map" of the codebase, enabling it to formulate more effective plans
and identify the specific files and symbols it needs to examine in more detail
using other `weaver` commands.

## 7. Historical Development Roadmap Context (v4)

This section records the roadmap context that preceded ADR 0007. It remains
useful as history and as evidence for completed foundation work, but
`docs/roadmap.md` and ADR 0007 supersede any future public command grammar
here. Prototype names such as `observe`, `act`, and `verify` in this section
should be read as historical planning language until they are migrated under
the resource-first 0.1.0 command contract.

The historical plan organized `Weaver` in a series of phased milestones. It
prioritized the establishment of core safety features early in the development
cycle and structured the implementation of advanced features in a logical,
incremental progression.

### Phase 0: Foundation & Tooling (Complete)

- **Goal:** Set up the project workspace, CI/CD pipeline, and core
    dependencies.

- **Status:** This foundational work is complete.

### Phase 1: Core MVP & Safety Harness Foundation

- **Goal:** Establish the core client/daemon architecture, basic LSP
    integration, and the foundational security and verification mechanisms. The
    MVP must be safe for write operations from day one.

- **Key Tasks:**

  - Implement the `weaver-cli` and `weaverd` crates with robust
        daemonization and process management.

  - Build the `weaver-lsp-host` crate with support for initialization,
        capability detection, and core LSP features (`definition`,
        `references`, `diagnostics`) for Rust, Python, and TypeScript.

  - Implement the initial version of the `weaver-sandbox` crate, using
        `birdcage` for its focused scope and production usage, prioritizing
        robust Linux support via namespaces and seccomp-bpf.

  - **Implement the full "Double-Lock" safety harness logic in `weaverd`.**
        This is a critical, non-negotiable feature for the MVP. All `act`
        commands must pass through this verification layer before committing to
        the filesystem.

  - Implement atomic edits to ensure that multi-file changes either succeed
        or fail as a single transaction.

### Phase 2: Syntactic & Relational Intelligence

- **Goal:** Add the Tree-sitter and call graph layers to provide deeper
    structural and relational understanding of code.

- **Key Tasks:**

  - Create the `weaver-syntax` crate and implement the structural search
        engine for `observe grep` and `act apply-rewrite`, drawing inspiration
        from `ast-grep`'s pattern language.

  - Integrate the "Syntactic Lock" from `weaver-syntax` into the
        "Double-Lock" harness.

  - Create the `weaver-graph` crate and implement the **LSP Provider** for
        call graph generation, using the `textDocument/callHierarchy` request
        as the initial data source.

### Phase 3: Plugin Ecosystem & Specialist Tools

- **Goal:** Build the plugin architecture to enable orchestration of
    best-in-class, language-specific tools.

- **Key Tasks:**

  - Design and implement the `weaver-plugins` crate, including the secure
        IPC protocol between the `weaverd` broker and sandboxed plugin
        processes.

  - Develop the first set of actuator plugins:

    - A plugin for `rope` to provide advanced Python refactoring.

    - A plugin for `srgn` to provide high-performance, precision
            syntactic editing.

  - Develop the first specialist sensor plugin:

    - A plugin for `jedi` to provide supplementary static analysis for
            Python.

  - Refine the graceful degradation logic to suggest specific plugin-based
        solutions when core LSP features are missing.

  - Implement the **Static Analysis Provider** for `weaver-graph` (e.g.,
        wrapping `PyCG`) as the first major graph plugin.

### Phase 4: Advanced Agent Support & RAG

- **Goal:** Introduce features specifically designed to support advanced
    agent planning and human-in-the-loop workflows.

- **Key Tasks:**

  - Implement the `onboard-project` command based on the "Meta-RAG" design,
        orchestrating other Weaver components to generate the `PROJECT.dna`
        summary file.

  - Implement a hybrid interactive mode (`--interactive`) that, in case of
        a "Double-Lock" verification failure, presents the proposed diff and
        the resulting errors to a human user for manual review, approval, or
        rejection.

  - Begin research and development for the **Dynamic Analysis Ingestion**
        provider for `weaver-graph`, allowing it to consume and merge profiling
        data from tools like `gprof` and `callgrind`.

## 8. Appendix

### A. Survey of Key Technologies and Prior Art

- **Language Server Protocol (LSP):** An open, JSON-RPC-based protocol that
    allows code editors and other tools to communicate with language-specific
    servers that provide features like code completion, diagnostics, and
    refactoring. While it has become the industry standard, its specification
    is large, implementations are inconsistent, and it has known design flaws
    related to state synchronization and causality, necessitating a defensive
    implementation strategy.^9^

- **Tree-sitter:** A parser generator tool and incremental parsing library.
    Its key advantages are speed, robustness in the face of syntax errors, and
    language agnosticism. It builds a concrete syntax tree, which is a more
    detailed representation than an abstract syntax tree, making it ideal for
    tools that perform structural search, analysis, and transformation. It is
    the core technology behind tools like `ast-grep` and is used for syntax
    highlighting in many modern editors.^11^

- **Structural Search & Rewrite Tools:** Tools like `ast-grep` and `srgn`
    represent the state-of-the-art in command-line code manipulation. They
    leverage Tree-sitter to allow users to specify patterns and transformations
    based on code structure rather than raw text. This provides a level of
    precision and safety that is impossible to achieve with regular
    expressions.^13^

    `Weaver`'s syntactic layer is directly inspired by their design.

- **Process Sandboxing:** A security mechanism for restricting the
    environment in which a program executes. On Linux, this is typically
    achieved using a combination of kernel features: namespaces (to isolate
    resources like filesystems, network, and process IDs) and seccomp-bpf (to
    whitelist allowed system calls). The "broker process" is a common
    architectural pattern where a sandboxed, low-privilege process communicates
    with a trusted, high-privilege parent to request specific, controlled
    operations.^36^

- **Call Graph Generation:** The process of creating a directed graph
    representing the calling relationships between subroutines in a program.
    **Static** call graphs are generated by analysing source code and represent
    all possible calls, but may be imprecise for dynamic languages. **Dynamic**
    call graphs are generated by observing a program's execution (e.g., with a
    profiler) and are precise for that run but provide incomplete coverage.
    Generating a perfectly accurate static call graph is an undecidable
    problem.^15^

- **Retrieval-Augmented Generation (RAG):** An AI technique that enhances the
    output of a large language model by providing it with relevant information
    retrieved from an external knowledge source. In the context of code, this
    involves retrieving project-specific documentation, API definitions, or
    related code snippets to ground the model's responses, improving accuracy
    and contextual relevance.^38^

### B. References

- Lewis, P., et al. (2020). *Retrieval-Augmented Generation for
    Knowledge-Intensive NLP Tasks*. arXiv:2005.11401.

- Salis, V., et al. (2021). *PyCG: Practical Call Graph Generation in
    Python*. Proceedings of the 30th USENIX Security Symposium.

- GitHub Engineering. (2021). *Semantic Code Search at Scale*. GitHub Blog.

- Outflux. (2016). *Sandboxing in Linux with seccomp*.

- Go Project. (n.d.). `go/language-server`: Issue #39461.

- Swift Project. (n.d.). `swift/language-server`: SR-16104.

- Zig Project. (n.d.). `zig/language-server`: Issue #398.

- C# Project. (n.d.). `csharp/language-server`: Issue #2612.

### C. Design Decision Log

#### 2026-12-09: Disable Fluent isolation marks in CLI output

Weaver adopts OrthoConfig's `with_use_isolating(false)` for its `en-US` runtime
`FluentLocalizerBuilder`, replacing the private `strip_bidi_isolates`
post-processing workaround in `discoverability.rs`. Interpolated values now
stay plain text for terminals, snapshot comparisons, and `grep`. The only
shipped catalogue is `en-US`, which is left-to-right. Disabling isolation gives
up Fluent's mixed-direction protection for values embedded in English
diagnostics, and that trade-off is accepted for `en-US`. When a right-to-left
catalogue is introduced, its localizer must keep Fluent isolation enabled.
Values supplied by callers are preserved verbatim, including any isolation
controls they contain; the former post-format workaround removed those controls
from the value as well. Tracked by issue #452.

#### 2026-12-02: Adopt `ortho_config` v0.12.0 without adding capabilities

Weaver moves its inherited OrthoConfig requirement from v0.10.0 to the
published v0.12.0 release and keeps `weaver-config` as the sole owner of
configuration policy. The migration preserves the precedence order, the
fail-fast file policy, the CLI flag surface, localization identifiers, and
generated man-page output. It adopts the fail-closed explicit-selector rule,
deep-merged environment siblings, bounded `extends` chains, and the new
metadata fields as absent (`None`) declarations. The optional renderer,
structured-output, profile-redaction, per-field environment-parser, and Fluent
isolation controls remain unadopted because no Weaver product contract requires
them; ADR 0007 continues to govern the consumer boundary.

#### 2026-08-12: Adopt `ortho_config` v0.9.0 without widening adapters

Weaver replaces the temporary v0.8.0 Git revision with the published v0.9.0
release and raises its Rust floor to 1.89. `weaver-config::Config` remains the
owner of configuration policy; the existing CLI and daemon `ConfigLoader` seams
remain the only adapter boundaries. The new `post_merge_hook` keeps
capability-directive normalization invariant whether configuration comes from
the generated loader or declarative test layers. Optional OrthoConfig command,
agent-context, metrics, and YAML capabilities remain governed by ADR 0007 and
are not consumed by this migration.

#### 2025-11-12: Adopt `rstest-bdd` 0.1.0 for scenario tests

The workspace dependency on `rstest-bdd`/`rstest-bdd-macros` moved from
`0.1.0-alpha4` to the `0.1.0` stable release to reduce reliance on pre-release
behavioural testing tooling. The upgrade keeps the ergonomics of
`compile-time-validation` and `strict-compile-time-validation` features intact
while benefiting from upstream fixes (notably improved localization support and
step registration diagnostics) that shipped with the stable tag. All crates
consuming the workspace dependency continue to share the same version through
`workspace.dependencies`, ensuring scenarios and supporting macros evolve in
lockstep. The default `diagnostics` feature is now disabled to avoid the
additional serde/serde_json surface when it is not required, which partially
offsets the build bloat introduced by the new localization stack (i18n-embed,
fluent, unic-langid). Upstream now ships `rstest-bdd-patterns` 0.1.0 via the
same pin, so the entire stack aligns on stable releases.

#### 2025-11-27: Introduce `weaver-lsp-host` with capability-aware routing

The new `weaver-lsp-host` crate owns the lifecycle of language servers for
Rust, Python, and TypeScript. Initialization now records the capabilities the
server advertises for `textDocument/definition`, `textDocument/references`, and
diagnostics, and then folds in operator overrides from `weaver-config`. Explicit
`force` directives enable missing features, while `deny` directives block
requests even when the server reports support. Core observe/verify calls are
routed through a small trait so higher layers can inject sandboxed or recording
implementations without spawning real servers during tests. Requests fail fast
with structured errors that surface both the language and the reason (server
missing, override deny, or server error) to callers, keeping the capability
matrix honest before the daemon adds sandboxing and transport.

#### 2025-12-03: Upgrade `rstest-bdd` from 0.1.0 to 0.2.0

The workspace dependency on `rstest-bdd`/`rstest-bdd-macros` moved from `0.1.0`
to `0.2.0` to pick up upstream fixes and API improvements needed by the growing
behavioural test suite. The upgrade keeps the default feature set disabled and
continues to pin the macros crate alongside the runtime crate via
`workspace.dependencies` so step definitions and scenario bindings remain
consistent across crates.

#### 2025-12-11: Deliver `weaver-syntax` crate with Tree-sitter integration

The new `weaver-syntax` crate provides the syntactic layer for the Semantic
Fusion Engine. It wraps Tree-sitter parsers for Rust, Python, and TypeScript
behind a unified `Parser` abstraction that detects languages from file
extensions. The `TreeSitterSyntacticLock` provides the syntactic lock required
by the Double-Lock safety harness, validating files by parsing them and
reporting any ERROR nodes as validation failures with line/column positions.
Unknown file extensions are silently skipped to avoid blocking edits to
non-code artefacts.

The crate also delivers an ast-grep-inspired pattern matching engine. Patterns
support metavariables (`$VAR` for single captures, `$$$VAR` for multiple) which
Tree-sitter parses as native `metavariable` nodes. The `Pattern` type compiles
a pattern string into a parsed tree and extracts metavariable definitions; the
`Matcher` walks the source tree and the pattern tree in parallel, yielding
`MatchResult` instances with captured text ranges. A `Rewriter` applies
`RewriteRule` instances to transform matched code, substituting captured values
into a replacement template and returning the rewritten source with a
change-tracking flag.

Testing follows the workspace conventions: `rstest-bdd` 0.2.0 powers
behaviour-driven development (BDD) scenarios defined in
`tests/features/weaver_syntax.feature`, while `insta` captures snapshot
expectations for language detection, parse error formatting, and validation
failure output. The combination of unit, behavioural, and end-to-end tests
exercises happy and unhappy paths across all supported languages.

## Response record admission

The daemon types crate owns response framing for the CLI and daemon.
`ResponseRecords` admits each serialized message, including the final LF,
through the shared framing budget before publication. Dispatch can transfer
only a buffer produced by that writer. The handler retains the buffer while
routing and publishes it outside the backend lock. Cache hits return domain
payloads through the same writer. No cache has a raw wire bypass.

A rejected record ends the response with a short stderr diagnostic and exit
status 1. Earlier complete records remain visible when the routed buffer is
published. Dispatch errors that discard the entire unpublished buffer retain
their existing error path. This transport limit is independent of task 13.2.3,
which owns product pagination, truncation markers, and narrowing hints.

The 8 MiB ceiling allows headroom for escaping and aggregated diagnostics. With
compact outer JSON and LF, re-encoding the stored successful stdout from
`graph_slice_python_property_decorator.snap` and `python_numpy_docstring.snap`
took 4,580 and 1,357 bytes respectively. Repeating the three cards 85 times in
the compact slice produced 169,998 bytes. An `ApplyPatchSummary` with 10,000
writes and 10,000 deletions took 113 bytes. A semantic `VerificationError` with
10,000 failures at `src/lib.rs` line 42 column 13 and message
`mismatch: "expected"\n` took 980,151 bytes. These last three are synthetic
size probes. They support an eightfold margin on the largest probe, without
claiming a bound on total output, domain allocations, or the aggregate routing
buffer.

The framing admission proof also applies to responses. Run
`kani --harness first_terminal_wins --unwind 5 crates/weaver-daemon-types/proofs/response.rs`
to check four symbolic transitions of the production response decision. The
first refusal or exit fixes the status, and later messages are ignored.
Serialization, writes, and transport failures remain outside that proof.
