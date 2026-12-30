# Architectural decision record (ADR) 0016: Human renderer presentation policy

## Status

Accepted, 2026-12-18. Weaver owns the runtime human-renderer policy, settings,
and safe-text rules for `definitions get`; the renderer metadata is declared
through the OrthoConfig documentation intermediate representation.

## Date

2026-12-18.

## Context and problem statement

Weaver's `definitions get` command serves both people and scripts. Its human
output must stay readable on a terminal, follow the operator's settings, and
never emit automatic terminal control output outside a terminal context (the
explicit-colour exception in D4 permits forced styling when the command line
supplies `--color always`), while machine output and the daemon request stay
byte-for-byte unchanged. The command-surface reset in ADR 0007 defines the
human and machine renderer contracts and the flags `--plain`, `--color`,
`--no-pager`, `--width`, and `--locale`, but leaves the runtime presentation
policy, the layered settings, and the proof obligations to this decision.

Several constraints interact. A configuration file may come from an untrusted
repository, so a file or environment layer must not be able to force colour or
supply a pager command that executes code. The output must be accessible to
screen readers, so a plain form exists and meaning never depends on colour
alone. Foreign text from source files, configuration files, and the daemon is
untrusted input that must not reach a terminal as control characters. The
renderer must be testable without a terminal and verifiable against a small
finite model.

## Decision drivers

- Keep human output localized, accessible, and terminal-aware.
- Keep machine output and the daemon request independent of presentation.
- Treat file and environment layers as potentially untrusted input.
- Prevent terminal escape injection and terminal state corruption.
- Keep the policy pure, total, and exhaustively checkable.
- Avoid duplicating OrthoConfig contracts while they remain unshipped.

## Requirements

### Functional requirements

- `definitions get` accepts `--plain`, `--color auto|always|never`,
  `--no-pager`, and `--width <columns>` after the operation.
- Plain mode emits labelled blocks and spoken source lines with no table, box
  drawing, caret, colour, pager, or animation.
- Decorated output uses a headed summary table when it fits, falls back to
  labelled blocks when it does not, and emits source context blocks with a
  caret.
- A pager runs only when the response succeeds, the document exceeds the
  terminal height, all three standard streams are terminals, `TERM` is usable,
  and paging is not disabled.
- Progress appears only while waiting for the first response byte, only on a
  terminal standard error, and in machine mode never.

### Technical requirements

- Settings layer through OrthoConfig as defaults, file, environment, and
  command line, with command line highest.
- Invalid values in any file or environment layer fail with the setting name,
  the accepted values, and the layer or file, even when a higher layer would
  override them.
- The policy is a pure function of layered settings, probed host facts, and the
  output format.
- Human output never carries an unsafe scalar except line feeds and, when
  styled, the bounded SGR sequences.

## Options considered

### Option A: Put presentation settings on `Config`

Adding the settings to the shared `Config` schema would reuse its loader
directly. It would also forward the fields to the daemon, and a bad colour or
width value would prevent `weaver daemon start` and `weaver --capabilities`
from working.

### Option B: A separate `PresentationConfig` loaded only for human output

A separate configuration type shares `Config`'s prefix, discovery order, and
file names, but is loaded only when human output is selected for an operation.
Its derived command-line flags are suppressed so clap owns the flags and keeps
them after the command domain.

### Option C: Read flags and environment directly in the renderer

Reading settings in the renderer would simplify loading but bypass OrthoConfig
layering, provenance, and validation, and would make the policy impure.

### Table 1: Settings ownership options

| Option | Layering | Untrusted input | Startup safety | Testability |
| ------ | -------- | --------------- | -------------- | ----------- |
| A      | shared   | shared          | poor           | good        |
| B      | shared   | validated       | good           | good        |
| C      | ad hoc   | ad hoc          | good           | poor        |

_Table 1: Comparison of settings ownership options._

## Decision outcome

Adopt option B. The presentation decisions are as follows.

- **D3.** Settings live in `weaver_config::PresentationConfig`, separate from
  `Config`, with the same prefix and discovery, loaded only when human output
  is selected for this operation and before connecting. Derived command-line
  flags are disabled with `skip_cli`; clap owns the flags and gives `no-pager`
  an explicit `id`.
- **D4.** `plain` removes all styling. Otherwise only `--color always` given on
  the command line forces styling over `NO_COLOR` or outside a terminal. In
  every other case styling needs a terminal on standard output, an empty or
  absent `NO_COLOR`, a usable `TERM`, and a colour other than `never`. An
  `always` from a file or the environment behaves as `auto`, because a file may
  come from an untrusted repository.
- **D5.** Nothing forces a pager or animation outside terminal contexts.
- **D6.** The pager is `PAGER`, or `less` when `PAGER` is unset, split on ASCII
  whitespace without quoting and run without a shell. Empty or `cat` disables
  it. When `LESS` is unset the child receives `LESS=FRX`. From before the pager
  starts until it has been waited for, Weaver holds conditional default
  handlers for interrupt and quit so the default action is restored afterwards
  and an ignored signal is not inherited. A pager that cannot start writes the
  text directly and prints one notice unless the missing program is the default
  `less`; a pager that fails prints one notice naming `--no-pager` and the text
  is not written again; a pager that closes its input early or ends by an
  interrupt, quit, or broken-pipe signal is treated as delivered. No pager
  outcome changes Weaver's exit status.
- **D7.** Progress appears only while waiting for the first response byte, only
  on standard error, and only when it is a terminal. It is animated on a
  capable terminal and one static line when `plain` is set, `TERM` is unusable,
  or the width is unknown. In machine mode there is none.
- **D8.** Unicode decoration needs a terminal on standard output, a UTF-8
  locale (`LC_ALL`, else `LC_CTYPE`, else `LANG`), a usable `TERM`, and plain
  mode off. Otherwise decoration is ASCII.
- **D9.** Width comes from the command line, then the settings layers, then the
  terminal attached to standard output, then a parseable `COLUMNS`, then 80.
  Outside a terminal and in plain mode output is unbounded unless a width was
  given explicitly. Explicit widths range from 20 to 65,535; smaller detected
  widths count as 20.
- **D10.** A headed summary table precedes source context blocks. If it does not
  fit, labelled blocks replace the table and context blocks remain, fitted to
  the width. Plain mode uses labelled blocks whose context lines carry spoken
  labels so nothing is lost to a screen reader.
- **D11.** Foreign text becomes `SafeText` one line at a time, except for
  streamed output under D17, which carries neutralization state across chunks.
  Control, format, separator, and over-wide characters are neutralized as
  visible `<U+XXXX>` spellings, with explicit exceptions for joiners and
  scripts that need them, and tabs expand to multiples of four cells.
  `SafeText` stores neutralized text once with one packed metadata byte per
  logical piece, and fitting and wrapping operate over that representation
  without descriptor structs per character or a full-line width vector, so a
  near-limit single-line source with mixed shapes remains bounded for narrow
  displays and bounded-width wrapping uses a forward cursor. Wrapped output is
  appended to one `Document` buffer as role-tagged spans arrive, and unstyled
  paint erases the role SGR sequences, so a near-limit tab-heavy line wrapped
  at a bounded width retains one output buffer rather than millions of line and
  span records.
- **D17.** In human mode this operation collects all standard-output text until
  the exit message, concatenates it, then renders and delivers it. The
  collected text is capped at 16 MiB; beyond it the held text is written
  neutralized and streaming continues unpaged. Chunked output beyond the cap is
  neutralized as one stream: the tab column, zero-width run, and a pending
  carriage return carry across chunks, and the neutralizer writes bounded
  buffers rather than per-character piece tables. One response line is bounded
  at 64 MiB for this human definitions collection only; machine output and
  other human modes keep the unbounded reader so their bytes remain unchanged
  (C1).
- **D18.** `IoStreams::new` takes `HostFacts`; its non-interactive default has
  no terminal and no pager, so no in-process test can start a real pager.
- **D19.** When progress may appear, a 120-millisecond read timeout is set
  before the request is sent and never cleared. The reader treats `WouldBlock`,
  `TimedOut`, and `Interrupted` as ticks throughout the response. If the
  timeout cannot be set, Weaver waits without progress. Machine mode never sets
  it.
- **D20.** Source files are opened without blocking, must be regular files, and
  are read through a 16 MiB limit on the open handle. Each distinct path is
  read at most once, and only displayed lines are neutralized.
- **D21.** Invalid values in any file or environment layer are errors naming
  the setting, accepted values, and layer or file, even if a higher layer would
  override them. Booleans accept `true`, `false`, `1`, and `0` in every layer
  through one parser shared with the flags.
- **D22.** No table, pager, spinner, colour, or `miette` dependency is added.
  The renderer follows `miette`-style output without the dependency.

## Abstraction sweep and reuse policy

Searches for existing equivalents found the localizer setting, the existing
`OutputSettings` and `ConfigLoader` seams, and two fake daemons. No existing
terminal probe, table, wrapping, styling, pager, progress, or PTY helper
existed. The new abstractions are deliberately scoped:

- `presentation::HostFacts`, `Policy`, and `resolve` are pure presentation
  concerns and must not read the environment or write streams.
- `output::text` owns safe-text construction and fitting; callers pass foreign
  text through it rather than formatting raw payloads.
- The `Pager` port is owned by the CLI core; `ProcessPager` in `terminal/` is
  its only production adapter, and the public `run` constructs it. Test entry
  points receive a double, and `run_with_loader` accepts a pager rather than
  constructing one.
- `output::delivery::Deliverer` owns the single-sink rule; no caller writes
  collected definitions text to a stream itself.
- `SourceProvider` is the only seam for reading context files, and the
  `cap_std` implementation is its production adapter.

The renderer reuses the existing `ortho_config::Localizer` rather than adding a
second message system. Each new abstraction's scope and reuse boundary is
recorded here; promoting any of them to a shared workspace crate requires a
second consumer and a new decision.

## Proof-driven interface decisions

The interfaces were shaped by the invariants they must satisfy:

- Output is a typed document whose role SGR sequences are emitted as safe
  spans arrive and erased to recover the unstyled output exactly (`INV-ERASE`),
  keeping one output buffer instead of per-line span records.
- Foreign text is a distinct type, so a raw string cannot be painted without
  passing neutralization (`INV-SAFE`).
- "May page" is separate from "long enough to page", so policy stays a pure
  function of facts and the delivery decision reads the rendered row count.
- The pager reports an outcome instead of a bare error, so delivery can choose
  the single sink after `NotStarted` without duplicating error handling.
- Width resolution has an explicit floor and unbounded mode, so plain and
  redirected output stay unbounded while explicit widths remain honoured.

The renderer does not use Verus or Kani. The boolean policy kernel is
enumerated exhaustively, and layout arithmetic is checked exhaustively to a
stated bound and sampled beyond it. A proof would mirror the specification
rather than the production implementation, so the verified kernel of ADR 0005
does not change.

## Consequences

The presentation policy is testable without a terminal, and every control flow
decision is made in one place. The cost is a second configuration loader and
additional modules; they stay scoped to `weaver-config`, `weaver-cli`, and the
CLI's end-to-end tests.

Localization of renderer prose resolves through the injected localizer, but
locale selection and bootstrap remain blocked on OrthoConfig 11.3 and are
tracked as leynos/weaver#451. Localized parse errors and the full command help
remain in roadmap 13.3.3.

## Known risks and limitations

- Width measured per scalar can differ from a terminal that shapes joined emoji
  sequences.
- The pager's own display is trusted; its outcome classification does not
  inspect what it drew.
- Neutralization changes visible text for characters that were previously
  passed through; that behaviour is intentional.
