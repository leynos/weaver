# Weaver translator's guide

This guide explains how to translate Weaver's user-facing messages, how the
catalogue is loaded and validated, and what is still provisional in Weaver's
localization pipeline. It is the companion of the
[localization style guide](localization-styleguide.md), which owns voice and
writing mechanics, and the [localization glossary](localization-glossary.md),
which owns terminology and per-locale register.

## 1. Introduction

Weaver uses [Project Fluent](https://projectfluent.org/) through `ortho_config`
and its `ortho_l10n` dependency. The CLI builds a `FluentLocalizer`, resolves
message IDs from Fluent resources, and falls back to the English string
supplied at the call site when a message is missing.

The source locale is `en-US`. Its catalogue is
`crates/weaver-cli/locales/en-US/messages.ftl`. It defines the message ID set
every other catalogue must match and supplies the fallback text for anything a
translation has not covered.

Three CLI surfaces read the catalogue today:

1. Bare-invocation help, rendered by
   `crates/weaver-cli/src/actionable_guidance.rs` from the `bare_help`
   constants in `crates/weaver-cli/src/localizer.rs`.
2. Preflight domain guidance, rendered by
   `crates/weaver-cli/src/discoverability.rs`.
3. Recursive command metadata, applied by
   `crates/weaver-cli/src/help_metadata.rs` and rendered by
   `crates/weaver-cli/src/help.rs` and `build.rs`. The documentation IR also
   projects manual-page heading IDs (`weaver-doc-heading-*`); the current
   `clap_mangen` output supplies its own English headings, so those IDs are
   resolved by tests but not yet rendered.

Read the [style guide](localization-styleguide.md) and
[glossary](localization-glossary.md) before translating; this guide teaches
mechanics, not voice.

### Current selection status

`--locale`, `WEAVER_LOCALE`, and a configuration-file `locale` key are
validated and stored in `weaver_config::Config` as a `weaver_config::Locale` (a
BCP 47 (Best Current Practice 47) wrapper in
`crates/weaver-config/src/locale.rs`). They are **not yet used to select a
catalogue**. `localizer::build_localizer()` always calls
`FluentLocalizer::with_en_us_defaults([WEAVER_EN_US])`, and
`help::try_command()` always passes `metadata::EN_US_MESSAGES`.

Two consequences follow:

- Setting `--locale de` currently changes no output. It is validated as a
  configuration value and otherwise ignored.
- Catalogues under `crates/weaver-cli/locales/<tag>/` are prepared resources,
  not selectable locales, until the registry work described in §2 lands.

The forward design is recorded in
[design §2.1.11](weaver-design.md#2111-localized-help-and-reference-surfaces)
and in roadmap items 13.2.1 and 13.3.3. The bootstrap order the design records
is `--locale`, `WEAVER_LOCALE`, `LC_ALL`, `LC_MESSAGES`, `LANG`, then `en-US`,
with a second resolution after configuration loading. Only the configuration
field exists today.

## 2. The locale registry

Weaver has **no locale registry yet**. The only registered resource is the
single `en-US` catalogue, embedded twice:

- `WEAVER_EN_US` in `crates/weaver-cli/src/localizer.rs`.
- `EN_US_MESSAGES` in `crates/weaver-cli/src/help_metadata.rs`.

Both use `include_str!("../locales/en-US/messages.ftl")`. There is no
`define_locales!` macro, no `package.metadata.ortho_config.locales` array in
`crates/weaver-cli/Cargo.toml`, no expected-tags test, and no language-fallback
table. A catalogue file added to `crates/weaver-cli/locales/` is therefore not
compiled into the binary and is not selected by any code path.

Adding a selectable locale requires, in outline:

1. Embed the catalogue with `include_str!` and map its tag to the resource.
2. Extend `build_localizer` and `help::try_command` to select that resource.
3. Resolve the startup locale from `--locale`, `WEAVER_LOCALE`, the process
   locale variables, and the eventual configuration value, keeping malformed
   explicit inputs fatal and malformed inherited hints non-fatal, as the design
   requires.
4. Add a deliberate fallback rule for a language that ships more than one
   catalogue: `en-US`/`en-GB`, `es-419`/`es-ES`, `pt-BR`/`pt-PT`, and
   `zh-Hans`/`zh-Hant` are distinct variants and must not collapse onto each
   other.
5. Add tests for registry resolution, per-message fallback, and unsupported
   tags.

That work is not part of the catalogue preparation recorded in this
repository's history. The prepared catalogues use the same tag-to-directory
layout the registry will need, so registration is additive.

### Fallback policy

Two mechanisms apply once a catalogue is selected:

- **Per-message fallback.** `FluentLocalizer::lookup` tries the consumer
  bundle first, then the embedded defaults. A formatting error is reported and
  lookup continues. If no bundle yields a value, `Localizer::message` returns
  the English fallback passed by the caller. Bare help and domain guidance pass
  such fallbacks from `localizer::bare_help` and `discoverability.rs`.
- **Construction fallback.** `build_localizer` returns `NoOpLocalizer` when
  `FluentLocalizer` construction fails. `NoOpLocalizer` always returns the
  caller's English fallback, so a malformed catalogue degrades to English
  rather than crashing the CLI.

`FluentLocalizer::with_en_us_defaults` layers Weaver's consumer catalogue over
`ortho_l10n`'s embedded `en-US` defaults. `ortho_l10n` also embeds a `ja`
catalogue; Weaver does not select it. A future non-`en-US` localizer will need
`FluentLocalizer::builder(locale).disable_defaults()` (or a matching embedded
default) because `ortho_l10n` has no embedded default for an arbitrary tag.

There is no language-negotiation step. Exact-tag selection, script/region
matching, and the `no` → `nb` alias do not exist in Weaver today.

## 3. File structure

Catalogues live under the CLI crate, one directory per tag:

```plaintext
crates/weaver-cli/
├── locales/
│   ├── en-US/
│   │   └── messages.ftl
│   ├── cy/
│   │   └── messages.ftl
│   └── …
└── src/
```

Each locale has a single `messages.ftl` file. Comments start with `#` and
describe context for the next translator; blank lines separate logical
sections. Values may span lines when the source does. Fluent attributes
(`.label = …`) and terms (`-term = …`) are valid Fluent, but the current
catalogue uses neither, so a translation must not introduce them without a code
change.

Only `en-US` is embedded. Prepared catalogues are not read by the build; they
are validated by the catalogue test described in §11 once it is present.

`build.rs` currently declares
`cargo:rerun-if-changed=src/locales/en-US/messages.ftl`. The actual path is
`locales/en-US/messages.ftl`; the stale declaration is harmless because
`include_str!` makes Cargo track the file, but a future registry must update
the directive rather than copy it.

### FTL syntax essentials

```ftl
# Comment explaining the message context.
weaver-bare-help-header = Domains:

# Message with a variable.
weaver-domain-guidance-unknown-domain-error =
    unknown domain '{$domain}'
```

- Message IDs are lowercase words separated by hyphens, and start with
  `weaver-`.
- A value begins after `=`; leading whitespace on a continuation line is
  stripped by Fluent.
- `{ $name }` and `{$name}` are the same placeable. The source catalogue uses
  the compact form; either is accepted.
- `*` marks the default variant of a select expression. The current catalogue
  has no select expressions.

## 4. Message ID conventions

Weaver uses a flat, hyphenated namespace rather than dotted keys. Table 1 lists
the families.

Table 1: Message ID families

| Prefix                     | Purpose                                             | Example                                          |
| -------------------------- | --------------------------------------------------- | ------------------------------------------------ |
| `weaver-bare-help-*`       | Bare-invocation help block                          | `weaver-bare-help-usage`                         |
| `weaver-domain-guidance-*` | Preflight guidance for missing or unknown domains   | `weaver-domain-guidance-missing-operation-error` |
| `weaver-command-*`         | Recursive command metadata for help and manual page | `weaver-command-definitions-get`                 |
| `weaver-doc-heading-*`     | Manual page heading IDs in the documentation IR     | `weaver-doc-heading-exit-status`                 |

The code-facing constants live in:

- `crates/weaver-cli/src/localizer.rs` (`bare_help` module) for the bare-help
  IDs and their English fallbacks.
- `crates/weaver-cli/src/discoverability.rs` for the guidance IDs.
- `crates/weaver-cli/src/command_surface/tree.rs` and
  `crates/weaver-cli/src/command_ir/mod.rs` for command metadata IDs.
- `crates/weaver-cli/src/command_ir/mod.rs` for manual page heading IDs.

`localizer::bare_help` duplicates each bare-help English value so the CLI can
render without Fluent.
`bare_invocation::fluent_and_fallback_outputs_are_identical` guards that drift.
When a source message changes, change both the catalogue and the matching
constant.

Message IDs are not user-visible prose. Never translate or rename them.

## 5. Variable usage

Placeables use Fluent's `{ $name }` syntax. Table 2 lists every variable the
current catalogue passes.

Table 2: Catalogue variables

| Variable            | Type   | Passed by                             | Meaning                                  |
| ------------------- | ------ | ------------------------------------- | ---------------------------------------- |
| `$domain`           | String | `discoverability.rs` guidance writers | The domain token the operator supplied   |
| `$domains`          | String | `discoverability.rs`                  | Comma-separated list of valid domains    |
| `$suggested_domain` | String | `discoverability.rs`                  | Closest known domain to an unknown token |
| `$hint_operation`   | String | `discoverability.rs`                  | First operation of the selected domain   |
| `$hint_domain`      | String | `discoverability.rs`                  | Domain used in the unknown-domain hint   |

`crates/weaver-cli/src/discoverability.rs` inserts these with
`LocalizationArgs::insert(name, value.into())` where `value` is `&str`. Every
argument therefore reaches Fluent as a string, not as a number.

Rules:

- Keep the exact variable name, braces, and count from the source message.
  Dropping `{$domain}` loses the offending value; adding an undeclared variable
  makes Fluent report a formatting error and the message falls back to English.
- You may move a placeable to any position the target grammar needs.
- Do not wrap a placeable in additional text that changes what the operator is
  expected to type. Quotes and punctuation around a placeable are prose and may
  follow locale convention.
- `weaver-command-definitions-get-uri` and
  `weaver-command-definitions-get-position` contain no placeables;
  `LINE:COLUMN` and `line:column` are format descriptions, not substitutions.
- Paths, URIs, and endpoints are opaque values. Never translate or reformat
  them.

The catalogue test in §11 renders each message with sentinel values for every
variable in the source and fails if a translation drops, renames, or repeats
one.

## 6. Plural forms

The current catalogue contains **no plural select expressions and no numeric
arguments**. Every message is a plain value or a value with string placeables.
Nothing in the shipped CLI selects a CLDR (Common Locale Data Repository)
plural category today.

Fluent supports select expressions, and the runtime dependency chain is
`fluent-bundle` 0.16.0 with `intl_pluralrules` 7.0.2 (as recorded in
`Cargo.lock`). `intl_pluralrules` implements CLDR plural rules; its data
version may lag the newest CLDR release. Syntax support does not by itself
establish that a call site passes a number: `discoverability.rs` passes
`FluentValue::from(&str)` for all five variables, so a numeric selector added
to a message would not receive a numeric value unless the call site changes.

If a future message needs grammatical number:

1. Change the call site to pass a numeric `FluentValue` (not a formatted
   string).
2. Add the select expression using the categories the target language
   requires. English uses `one` and `other`; do not copy English categories
   into another locale.
3. Keep a `*` default variant. Fluent requires one.
4. Exercise representative reachable values, including zero and large values
   where the API permits them, before claiming the variant works.

Table 3 records the CLDR 49 cardinal categories associated with the prepared
locale tags, for reference while authoring. It is not evidence that Weaver
selects them today.

Table 3: CLDR 49 cardinal categories for the prepared locales

| Categories                                   | Locales                                                                                  |
| -------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `other`                                      | `id`, `ja`, `ko`, `th`, `zh-Hans`, `zh-Hant`                                             |
| `one`, `other`                               | `da`, `de`, `el`, `en-GB`, `en-US`, `fa`, `fi`, `hi`, `hu`, `nb`, `nl`, `sv`, `tr`, `vi` |
| `one`, `many`, `other`                       | `es-419`, `es-ES`, `fr`, `it`, `pt-BR`, `pt-PT`                                          |
| `one`, `few`, `other`                        | `ro`                                                                                     |
| `one`, `few`, `many`, `other`                | `cs`, `pl`, `ru`, `uk`                                                                   |
| `one`, `two`, `few`, `other`                 | `gd`                                                                                     |
| `one`, `two`, `other`                        | `he`                                                                                     |
| `zero`, `one`, `two`, `few`, `many`, `other` | `ar`, `cy`                                                                               |

`one` does not always mean "exactly one": in French and Hindi it also covers
zero. Hungarian and Turkish keep the noun singular after any numeral, so the
`one` and `other` variants may read alike; CLDR still defines `one` for them.
Consult the
[CLDR plural rules](https://cldr.unicode.org/index/cldr-spec/plural-rules) for
the target language.

## 7. Adding or updating a locale

### Adding a prepared catalogue

1. Create `crates/weaver-cli/locales/<tag>/messages.ftl`, using the exact BCP
   47 tag as the directory name.
2. Copy `crates/weaver-cli/locales/en-US/messages.ftl` as a scaffold. A copy
   that still carries English values is not a translation.
3. Translate every value. Keep every message ID and every placeable. Translate
   the section comments so the next translator has the same context.
4. Check the result against the [glossary](localization-glossary.md) and the
   [style guide](localization-styleguide.md).
5. Add the tag and an `include_str!` entry for the new file to `CATALOGUES` in
   `crates/weaver-cli/tests/localization_catalogues.rs`. The test checks only
   the catalogues in that list. Add the tag to `RTL_LOCALES` in the same file
   when the locale is right to left.
6. Run the catalogue test in §11 and the documentation gates.

A prepared catalogue is not selectable at runtime until the registry work in §2
lands. Do not claim a locale is supported merely because its directory exists.

### Making a locale selectable

The registration change must embed the catalogue and select it. Until that
change is authorised, treat it as a separate functional change with its own
tests and documentation, not as part of a translation contribution.

### Updating an existing catalogue

When the `en-US` source gains, removes, or changes a message:

1. Update every prepared catalogue in the same change, or record the missing
   key as an open finding.
2. Re-check the style guide and glossary if the change introduces a new
   concept.
3. Run the catalogue test; it reports missing and extra IDs, placeable
   mismatches, and untranslated copies.

Do not duplicate a locale registration that already exists. Do not delete a
catalogue to resolve a parity failure; fix the catalogue or record the decision.

## 8. Right-to-left locales

No right-to-left catalogue is selected at runtime today. Arabic, Persian, and
Hebrew catalogues are prepared alongside the other locales, so this section
records the policy they must satisfy and the gaps the runtime still has.

Three mechanisms are distinct:

- **Runtime interpolation isolation.** Fluent can wrap interpolated values in
  Unicode isolate controls. `build_localizer` and `try_build_localizer` in
  `crates/weaver-cli/src/localizer.rs` build the `en-US` localizer with
  `with_use_isolating(false)`, so Fluent adds neither U+2068 FIRST STRONG
  ISOLATE nor U+2069 POP DIRECTIONAL ISOLATE. Values supplied by callers are
  preserved verbatim, including any isolation controls they already contain. A
  future right-to-left localizer must keep isolation enabled to retain
  mixed-direction protection.
- **Paragraph direction.** A message whose first strong character is Latin
  renders left-to-right even in an otherwise right-to-left locale. Prefix such
  a value with U+200F RIGHT-TO-LEFT MARK. This applies to the three bare-help
  domain lines, whose first token is the Latin identifier `observe`, `act`, or
  `verify`. A value assembled only from placeables and punctuation needs the
  mark for the same reason.
- **Terminal rendering.** Whether the mark is invisible, a stray glyph, or
  correctly applied depends on the terminal. There is no Weaver test that
  covers this today.

Rules for prepared right-to-left catalogues:

- Every message value, and every select variant if one is added, must begin
  with either a strongly right-to-left character (Unicode bidirectional class
  `R` or `AL`) or U+200F.
- Put U+200F immediately before the first Latin token; do not insert invisible
  controls anywhere else.
- Do not double-wrap a value that Fluent already isolates. When a future
  right-to-left localizer enables isolation, let Fluent isolate interpolated
  values rather than adding U+2068 or U+2069 by hand.
- Do not carry an exception list from another project. Weaver's exceptions
  must be derived from Weaver's renderer and tests.

The catalogue test in §11 checks the first-strong-character rule for `ar`,
`fa`, and `he`. That check is a documentation-era guard, not proof of terminal
behaviour.

## 9. Quality checklist

Before submitting a translation:

- [ ] Every message ID from `en-US/messages.ftl` is present.
- [ ] No extra or orphaned IDs exist.
- [ ] Every placeable keeps its name, braces, and occurrence count.
- [ ] Terminology matches the glossary and the locale's own section.
- [ ] One address form is used consistently.
- [ ] Message families remain parallel.
- [ ] Manual page headings use the locale's conventional labels.
- [ ] Domain and operation tokens, flags, paths, and URIs are unchanged.
- [ ] No plural machinery was added to a message that has none.
- [ ] Right-to-left values satisfy §8.
- [ ] The catalogue test passes.
- [ ] The documentation gates pass.

Technical checks do not establish linguistic quality. A passing parser says
nothing about natural phrasing, and a fluent translation says nothing about
preserved placeables. Record both kinds of review separately.

## 10. Validation during build and CI

What exists today:

- `include_str!` embeds the `en-US` catalogue at compile time. Fluent parsing
  happens when `FluentLocalizer` is constructed at runtime; a malformed
  catalogue makes construction fail and `build_localizer` falls back to
  `NoOpLocalizer`. The help path instead reports a help-construction error,
  because it cannot project localised metadata without the catalogue.
- Manual-page generation also parses the source catalogue at build time.
  `build.rs` calls `help::try_command()?`, which constructs the Fluent
  localizer through `help_metadata::apply`. A malformed `en-US/messages.ftl`
  therefore fails the build; the runtime `NoOpLocalizer` fallback does not
  recover that build-time failure.
- `bare_invocation::fluent_and_fallback_outputs_are_identical` checks that the
  Fluent-resolved bare-help text equals the hardcoded English fallbacks.
- `command_ir::tests::every_projected_identifier_resolves_from_the_embedded_catalogue`
  checks that every projected metadata ID resolves from `EN_US_MESSAGES`.
- `crates/weaver-cli/tests/localization_catalogues.rs` parses every prepared
  catalogue, checks ID and placeable-occurrence parity against the source,
  checks that a catalogue is not a verbatim copy of the source, and checks the
  right-to-left first-strong rule.

What does not exist:

- No compile-time audit of catalogue keys, placeables, or plural categories.
- No registry drift check, because there is no registry.
- No test that selects a non-`en-US` catalogue through the CLI.
- No terminal-rendering test for bidirectional text.

Do not describe a supplementary script as an official compile-time gate. State
which check ran and what it covers.

## 11. Testing translations

Run the focused catalogue test:

```sh
cargo test -p weaver-cli --test localization_catalogues
```

It reports, per locale:

- Fluent parse failure.
- Missing or extra message IDs relative to `en-US`.
- Placeable occurrence counts that differ from `en-US`.
- A catalogue that is still an exact copy of the source.
- A right-to-left value whose first strong character is not right-to-left.

Run the full workspace suite before committing:

```sh
make check-fmt
make lint
make test
make markdownlint
```

`make test` runs every target in the workspace, including the catalogue test.
`make markdownlint` depends on the spelling gate.

Interpretation:

- A parse failure names the locale and the offending line; fix the FTL syntax.
- A missing ID means the translation is incomplete. Fix it; do not delete the
  source ID.
- A placeable mismatch means the rendered message would lose data or fail
  formatting. Restore the source placeable.
- A copy finding means the file is still scaffolding.

These checks are mechanical. They do not replace native-speaker review, and
this repository has not recorded such review for the prepared catalogues.

## 12. Resources

- [Project Fluent](https://projectfluent.org/) and the
  [Fluent syntax guide](https://projectfluent.org/fluent/guide/).
- [CLDR plural rules](https://cldr.unicode.org/index/cldr-spec/plural-rules).
- [Unicode isolation guidance](https://github.com/projectfluent/fluent.js/wiki/Unicode-Isolation)
  for background on U+2068 and U+2069.
- [Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides)
  as the reference corpus for per-locale register.
- `ortho_l10n` 0.12.0 source, especially
  `src/fluent.rs` for `FluentLocalizerBuilder`, embedded defaults, and
  isolation.
- Weaver sources: `crates/weaver-cli/src/localizer.rs`,
  `crates/weaver-cli/src/discoverability.rs`,
  `crates/weaver-cli/src/help_metadata.rs`,
  `crates/weaver-config/src/locale.rs`, and
  [design §2.1.11](weaver-design.md#2111-localized-help-and-reference-surfaces).
