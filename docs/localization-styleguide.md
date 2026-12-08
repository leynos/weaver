# Weaver localization style guide

This guide defines Weaver's house style for user-facing text and explains how
that style carries into every localization. It applies to the human-readable
strings that Weaver resolves through its Fluent catalogue and to the command
help and manual-page text that Weaver projects from the same message IDs. The
per-locale terminology and register decisions live in the
[localization glossary](localization-glossary.md); the catalogue mechanics,
locale registry, fallback policy, and contribution workflow live in the
[translator's guide](translators-guide.md).

The organization is the standard distinction between voice and tone: voice is
the product's constant character, while tone varies with context.[^1]
Translators keep the voice fixed and adapt the tone to the target culture's
expectations.

## Scope and current implementation

The source locale is `en-US`. Its catalogue is
`crates/weaver-cli/locales/en-US/messages.ftl`, embedded into the CLI by
`crates/weaver-cli/src/localizer.rs` and
`crates/weaver-cli/src/help_metadata.rs`. The message families currently in the
catalogue are the bare-invocation help block, preflight domain guidance, the
recursive command metadata used by help and manual-page rendering, and the
manual-page heading IDs projected into the documentation IR.

Three boundaries matter when reading this guide:

- **The catalogue is not every user-facing string.** The three-part actionable
  guidance template, daemon lifecycle advice, and transport error prose in
  `crates/weaver-cli/src/actionable_guidance.rs` are still assembled from
  hardcoded English. Do not assume a string is translatable because it reaches
  a terminal.
- **The machine-readable protocol is out of scope.** JSON Lines (JSONL)
  selector streams, daemon reason codes, field names, schema versions, enum
  values, capability identifiers, and exit classes remain stable and
  non-localized, as required by
  [the design document](weaver-design.md#2111-localized-help-and-reference-surfaces).
  A human-readable field inside an envelope may translate.
- **Only `en-US` is selected at runtime today.** The `--locale` and
  `WEAVER_LOCALE` inputs are validated and stored in configuration, but
  `build_localizer` always constructs an `en-US` localizer. Additional
  catalogues are prepared content until the locale registry and selection work
  described in the translator's guide lands. This guide describes the target
  style for that prepared content; it does not claim those locales are
  selectable.

## Voice

Weaver's voice is clear, calm, capable, precise, and respectful. It is
human-first and agent-consistent: the same message should help a developer at a
terminal and help automation predict what the human will read.

In practice this means:

- Messages state facts. They do not blame the operator, dramatize failure, pad
  with filler, or make claims the source cannot support.
- Diagnostics are concise and actionable. They state the condition, retain the
  relevant domain, operation, path, command, or value, and give a correction
  only when the source provides one.
- The product never jokes in diagnostics and never adopts marketing language
  anywhere. Weaver is a code-intelligence tool; its copy is operational, not
  promotional.

This voice is invariant. A translation that reads as bossy, jokey, apologetic,
or ceremonial has changed the product, not just the language.

## Tone by content type

Tone shifts with context while the voice stays fixed. The source catalogue
contains these content types, each with its own expectation:

- **Bare-invocation help** (`weaver-bare-help-*`): compact, neutral orientation
  for the operator who ran `weaver` with no arguments. The usage line, the
  `Domains:` header, and the three domain lines form one aligned block.
  Translate the descriptive prose; keep the literal command skeleton and the
  domain tokens exactly as the runtime prints them.
- **Preflight domain guidance** (`weaver-domain-guidance-*`): direct and
  specific. Name the offending domain, list the valid domains or the operations
  for a known domain, and keep the suggested command in a form the operator can
  copy. The `Did you mean` line is constructive, never scolding.
- **Command metadata** (`weaver-command-*`): neutral descriptions consumed by
  command help and the generated manual page. The source mixes noun phrases
  (`Semantic code intelligence tool for observing, acting on, and verifying code`)
  with third-person verb phrases
  (`Starts the daemon and waits for readiness`). Keep the shape of each entry:
  a noun phrase stays a noun phrase, and an action description stays an action
  description.
- **Manual page heading IDs** (`weaver-doc-heading-*`): fixed section labels
  such as `NAME`, `SYNOPSIS`, `DESCRIPTION`, `OPTIONS`, `ENVIRONMENT`, `FILES`,
  `PRECEDENCE`, `EXIT STATUS`, `EXAMPLES`, `SEE ALSO`, and `COMMANDS`. These
  IDs are projected into the documentation IR for the manual-page and help
  renderers. The current `clap_mangen` output supplies its own English
  headings, so the catalogue values are not yet rendered; keep them translated
  and consistent because the catalogue contract requires them. Use the target
  locale's conventional manual-page heading where one exists; otherwise
  translate the label concisely. Do not add terminal punctuation, reorder the
  sections, or rename the concepts they introduce.
- **Human renderer and lifecycle prose** (future catalogue entries): when more
  of `actionable_guidance.rs` or the human renderer moves into the catalogue,
  use the same calm, factual voice. A problem statement stays a problem
  statement, an alternatives block stays a list of real alternatives, and the
  `Next command:` label stays a literal label followed by a copyable command.

Pair every example in review with its source location. Examples in this guide
that are not copied from the catalogue are illustrative and non-normative.

## Formality and register

The base register is professional plain language with moderate formality.
Prefer short sentences and direct instructions. Avoid slang, jokes, idioms,
culturally specific metaphors, and needlessly ceremonial phrasing.

Register does not translate literally; each locale renders the same
professional distance using its own conventions.[^2] The rules are:

- Use the natural professional register of the target locale for developer
  tools, not a literal translation of English formality markers.
- Where the language distinguishes formal and informal address, use the form
  that established software convention uses in that locale. The per-locale
  sections of the [glossary](localization-glossary.md) record the choice.
- Never mix address forms within the catalogue. One locale, one form.
- Prefer constructions that avoid gendering the reader or third parties. Where
  the language forces grammatical gender, prefer the locale's accepted neutral
  or generic convention over invented forms, and never assume the gender of the
  operator.
- Honorific systems follow the same rule: use the standard polite register of
  technical documentation, without humble or exalted forms.

The quoted examples in each glossary section preserve the original wording,
including any English `you`, only to document the decision. They are not
instructions to translate literally.

## Usage rules

Do:

- Keep messages concise, concrete, and useful at the point of action.
- Translate explanatory prose naturally while preserving its meaning and
  diagnostic order: condition first, then the relevant value, then the
  suggested command.
- Preserve code, paths, identifiers, option names, command fragments, message
  IDs, and Fluent placeables exactly. That includes `{$domain}`, `{$domains}`,
  `{$suggested_domain}`, `{$hint_operation}`, `{$hint_domain}`, `--help`,
  `--locale`, `observe`, `act`, `verify`, and every operation token such as
  `get-definition` and `rename-symbol`.
- Follow the [glossary](localization-glossary.md) for product names, technical
  terminology, and the per-locale term mappings.
- Keep message families parallel. Translate the bare-help domain lines, the
  guidance problem statements, and the `Did you mean` family consistently.

Don't:

- Do not translate the product name `Weaver`, the executables `weaver` and
  `weaverd`, crate names, Rust paths, protocol identifiers, command names,
  option names, or domain and operation tokens. Operators type those.
- Do not add, remove, rename, or change the type of a Fluent placeable.
- Do not turn an actionable diagnostic into a vague status message or invent a
  prompt, warning, remediation, or guarantee absent from the source.
- Do not replace a precise technical term with a near-synonym when Weaver
  distinguishes the concepts. In particular, a *domain*, an *operation*, and a
  *command* are different things in this catalogue.
- Do not add humour, idioms, gender assumptions, or culturally specific
  metaphors.
- Do not expand or contract meaning to fit the target language's rhythm;
  fidelity to the diagnostic content outranks elegance.

## Grammar and mechanics across locales

- **Word order and agreement.** Placeables move with the target language's
  syntax. A placeable is never locked to its English position, but its name and
  braces are literal. The source currently places `{$domain}` inside single
  quotes in guidance messages; the quotes delimit a displayed value, not a
  binding rule.
- **Grammar around placeables.** Do not assume the pronunciation or
  grammatical properties of an arbitrary substituted value. Domain names are
  lowercase ASCII identifiers; an article, case ending, or particle placed
  before `{$domain}` must still read correctly when the value is `observe`,
  `act`, `verify`, or an unknown token.
- **Sentence shape.** The source favours one condition per sentence. Keep that
  structure; do not merge sentences even where the target language would
  tolerate a longer period.
- **Text expansion.** Translations may legitimately run longer than the
  source, but the bare-help block and status-style labels should stay as
  compact as the language allows. Do not state a numeric expansion rate.
- **Punctuation.** Apply the target locale's rules for quotation marks,
  spacing, and terminal punctuation, except inside code, paths, identifiers,
  placeables, and literal commands, whose punctuation is frozen. If the locale
  requires a different quotation mark for the displayed domain value, apply it
  around the placeable without changing the placeable itself.
- **Numbers, dates, and units.** The current catalogue carries no numeric
  values. Every placeable receives a string from
  `crates/weaver-cli/src/discoverability.rs`; the program does not format them
  by locale. When a future message carries a number, let the runtime format it
  and do not pre-format it in the catalogue.
- **Capitalization.** Follow the target language's rules rather than mirroring
  English casing. Identifiers keep their exact case in every script, including
  in locales such as Turkish whose casing rules would otherwise alter `i`/`I`.
  `LINE:COLUMN` and `line:column` are format descriptions, not prose.
- **Plurals.** No shipped message currently uses a select expression or a
  numeric plural selector. Do not add plural machinery to a message whose
  source has none. When a future message does, use the target language's
  required CLDR (Common Locale Data Repository) categories and follow the
  plural guidance in the [translator's guide](translators-guide.md).
- **Scripts and transliteration.** Keep loan words in the script the locale's
  technical writing conventionally uses. Never transliterate identifiers,
  message IDs, keys, or code. The glossary records the loan-word decision for
  each locale.

## Locale integrity

- Treat `crates/weaver-cli/locales/en-US/messages.ftl` as the source catalogue.
  Every catalogue must preserve each message ID and the names of its placeables.
  `crates/weaver-cli/src/tests/unit/bare_invocation.rs` guards the `en-US`
  values against the hardcoded fallbacks in
  `crates/weaver-cli/src/localizer.rs`; that test does not substitute for
  catalogue review.
- Preserve meaningful BCP 47 (Best Current Practice 47) variants. `en-GB` is
  a distinct catalogue from the `en-US` source, and `es-419` is not a synonym
  for `es-ES`, `pt-BR` is not a synonym for `pt-PT`, nor `zh-Hans` for
  `zh-Hant`. Their vocabulary, orthography, or register genuinely differ.
- Do not translate locale tags, message IDs, or literal option values. The
  command list in the bare-help block, the usage skeleton, and the `--help`
  example commands are interface, not prose.
- For right-to-left languages, follow the direction policy in the
  [translator's guide](translators-guide.md). At present that policy is
  provisional: no right-to-left catalogue is selected at runtime, and the
  command surfaces apply no first-strong-character rule.

## Machine-readable output

Automation consumes Weaver's JSONL protocol, daemon health payloads, and
command output. Translations must never alter:

- JSON field names, structure, schema versions, or literal values.
- Message IDs, Fluent placeable names, or the variables passed to them.
- Reason codes, capability identifiers, option names, exit-status
  conventions, or command syntax shown for the operator to run.
- Paths, URIs, or endpoints quoted in a diagnostic.

Prose inside a human-readable envelope (for example a `message` field) may
translate under all the rules above. The `--json` renderer remains stable and
non-localized even when `--locale` is set.

## Quality checklist

Before submitting a locale, confirm:

1. Every message ID from the source catalogue is present and translated.
2. Every placeable survives with its exact name, braces, and arity.
3. Terminology matches the glossary, including the locale's own section.
4. One address form is used consistently throughout.
5. Message families remain parallel: the three bare-help domain lines, the
   guidance problem statements, and the `Did you mean` family read as one
   family.
6. The bare-help block stays compact and aligned.
7. Manual page headings are the locale's conventional headings and carry no
   terminal punctuation.
8. No humour, idiom, metaphor, or invented content has crept in.
9. Punctuation, quotation marks, and spacing follow the locale, except inside
   frozen literals.
10. Domain tokens, operation tokens, flags, and placeables are byte-for-byte
    unchanged.
11. Right-to-left values begin with the required direction marker where the
    translator's guide requires one.
12. JSON field names and other machine-readable identifiers are untouched.

When a source message is ambiguous, inspect its call site and record the
question for review instead of guessing or silently broadening its meaning.

[^1]: The voice/tone split is standard localization practice; see, for
    example, [POEditor's guidance on voice and tone guides for localization
    teams](https://poeditor.com/blog/voice-and-tone-guide/).

[^2]: Per-language register conventions for software are documented in the
    [Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides),
    which this project uses as its reference corpus for locale register.
