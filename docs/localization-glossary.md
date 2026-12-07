# Weaver localization glossary

This glossary records the source terminology Weaver uses in its user-facing
messages, the invariants translators must preserve, the localizability hazards
that make some terms difficult, and the working terminology for each prepared
locale. It is the companion of the
[localization style guide](localization-styleguide.md), which owns voice and
writing mechanics, and the [translator's guide](translators-guide.md), which
owns catalogue mechanics, selection, and validation.

The glossary is a terminology authority, not a dictionary. A term appears here
because Weaver distinguishes it, because a tempting translation would mislead,
or because a locale must make a deliberate choice. Product names and command
tokens are recorded once as invariants rather than repeated in every locale
table.

## Status and evidence

The source locale is `en-US` and the source catalogue is
`crates/weaver-cli/locales/en-US/messages.ftl`. The catalogue is small: it
covers bare-invocation help, preflight domain guidance, command metadata, and
manual page headings. Terminology below is derived from that catalogue, the
command tree in `crates/weaver-cli/src/command_surface/tree.rs`, and
[the design document](weaver-design.md).

The per-locale sections are **working drafts**. Each preferred form is the
decision the prepared catalogue uses, so the glossary and the catalogues stay
consistent. No native-speaker review, vendor terminology review, or paid
translation audit has been recorded for these forms. A preferred form in this
revision therefore means "use this for consistency in this repository", not
"linguistically approved". Where the
[Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides)
or established developer-tool usage settle a form, that is the provenance
recorded in prose; otherwise the form is a working draft. Open questions are
listed outside the normative tables where they exist.

## Schema

Every terminology table uses exactly these four columns, in this order.

| title       | preferred     | allowed              | forbidden               |
| ----------- | ------------- | -------------------- | ----------------------- |
| Source term | Required form | Accepted alternative | Observed confusing form |

- `title` is the canonical source term or concept key. Locale tables reuse the
  same key so a reviewer can trace each mapping to its source record.
- `preferred` is the form translators must use in the stated context.
- `allowed` lists acceptable alternatives separated by semicolons, with any
  limited context qualified.
- `forbidden` lists observed misspellings, interface-breaking variants, or
  collisions between distinct concepts, separated by semicolons.

The em dash (U+2014) marks an empty set in `allowed` and `forbidden`. An empty
cell, a hyphen, or `N/A` is not an empty set. `title` and `preferred` are never
empty.

## Source terminology (en-US)

Group terms by the domain they belong to. The preferred forms below are
English; they exist so translators know which concept a locale term must map
to, not to preserve English wording in another language.

### Product and interface names

| title         | preferred                         | allowed | forbidden                     |
| ------------- | --------------------------------- | ------- | ----------------------------- |
| `Weaver`      | `Weaver`                          | —       | `weaver` as a product name    |
| `weaver`      | `weaver`                          | —       | `Weaver` as an executable     |
| `weaverd`     | `weaverd`                         | —       | `weaver-daemon`; `Weaverd`    |
| `OrthoConfig` | `OrthoConfig`                     | —       | `ortho_config` in prose       |
| `Fluent`      | `Fluent`                          | —       | `fluent` as the system name   |
| `Sempai`      | `Sempai`                          | —       | —                             |
| `Tree-sitter` | `Tree-sitter`                     | —       | `tree sitter`                 |
| `JSONL`       | `JSON Lines`; `JSONL`             | —       | `jsonl` as prose              |
| `LSP`         | `Language Server Protocol`; `LSP` | —       | `Lsp`                         |
| `URI`         | `URI`                             | —       | `URL` when the value is a URI |

### Command-surface concepts

| title         | preferred              | allowed                    | forbidden                              |
| ------------- | ---------------------- | -------------------------- | -------------------------------------- |
| `domain`      | `domain`               | `command domain`           | `scope`; `namespace` for the CLI sense |
| `operation`   | `operation`            | `verb`                     | `command` when meaning an operation    |
| `command`     | `command`              | —                          | `operation` when meaning a command     |
| `subcommand`  | `subcommand`           | —                          | `command`                              |
| `capability`  | `capability`           | `capability identifier`    | `feature`                              |
| `provider`    | `provider`             | `language-server provider` | `plugin` when meaning a provider       |
| `selector`    | `selector`             | —                          | `query` when meaning a selector        |
| `graph slice` | `graph slice`          | —                          | `graph excerpt`                        |
| `card`        | `card`                 | `symbol card`              | `card view`                            |
| `workspace`   | `workspace`            | `project root`             | `repository` as a synonym              |
| `daemon`      | `daemon`               | `background service`       | `server`                               |
| `definition`  | `definition`           | `definition location`      | `declaration`                          |
| `reference`   | `reference`            | `reference position`       | `usage`                                |
| `position`    | `position`             | `source position`          | `offset`                               |
| `symbol`      | `symbol`               | —                          | `identifier`                           |
| `line:column` | `line:column`          | `LINE:COLUMN`              | `line-column`                          |
| `diagnostics` | `diagnostics`          | —                          | `errors` when warnings are included    |
| `1-indexed`   | `1-indexed`; `1-based` | —                          | `zero-indexed`                         |

### Diagnostic and guidance vocabulary

| title        | preferred    | allowed                                      | forbidden                                 |
| ------------ | ------------ | -------------------------------------------- | ----------------------------------------- |
| `error`      | `error`      | —                                            | `failure` as a label                      |
| `warning`    | `warning`    | —                                            | `alert`                                   |
| `hint`       | `hint`       | `suggestion`                                 | `tip`                                     |
| `guidance`   | `guidance`   | `instructions`                               | `advice`                                  |
| `valid`      | `valid`      | `allowed`                                    | `legal`                                   |
| `unknown`    | `unknown`    | `unrecognised`                               | `invalid` when the value is unknown       |
| `required`   | `required`   | `needed`                                     | `mandatory`                               |
| `available`  | `available`  | `supported`                                  | `possible`                                |
| `fallback`   | `fallback`   | `default` only where the source says default | `reserve`                                 |
| `legacy`     | `legacy`     | `old-style`                                  | `deprecated` unless deprecation is stated |
| `gracefully` | `gracefully` | `cleanly`                                    | `silently`                                |

### Localization concepts

| title           | preferred       | allowed             | forbidden                         |
| --------------- | --------------- | ------------------- | --------------------------------- |
| `catalogue`     | `catalogue`     | `message catalogue` | `catalog` in en-GB-oxendict prose |
| `locale`        | `locale`        | `locale tag`        | `language` when meaning the tag   |
| `source locale` | `source locale` | `base locale`       | `default language`                |
| `message ID`    | `message ID`    | `message key`       | `key`                             |
| `placeable`     | `placeable`     | `placeholder`       | `variable`                        |
| `register`      | `register`      | —                   | `tone` when meaning register      |
| `translation`   | `translation`   | —                   | `localisation` in this repository |

## Invariants

These forms never translate, in any locale:

- The product name `Weaver`, the CLI executable `weaver`, and the daemon
  executable `weaverd`.
- The domain tokens `observe`, `act`, and `verify`, and every operation token
  such as `get-definition`, `find-references`, `rename-symbol`, and
  `graph-slice`.
- Flags, including `--help`, `--locale`, `--config-path`, `--daemon-socket`,
  `--log-filter`, `--log-format`, and `--capability-overrides`.
- Message IDs, attribute names, and placeable names such as `{$domain}`.
- The usage skeleton `weaver <DOMAIN> <OPERATION> [ARG]...` and the
  `line:column` / `LINE:COLUMN` format descriptions.
- JSON field names, schema versions, reason codes, capability identifiers,
  exit classes, and protocol values.
- Paths, URIs, and endpoints quoted in a diagnostic.

A prose annotation around an invariant may translate. A locale table that names
an invariant records only whether it stays in Latin script, and why; it must
not assign a conflicting translation.

## Localizability notes

### `domain`

Weaver uses *domain* in the CLI sense: the top-level command group `observe`,
`act`, or `verify`. The same English word also means a DNS domain and, in
design prose, a problem domain. A locale that reuses its usual word for "DNS
domain" is usually making the right choice because it is the established
computing term; a locale that would read it as an academic field should choose
the command-group sense explicitly. The invariant is that the value printed for
`{$domain}` is one of the three lowercase tokens or an operator's unknown
token, never a translated word.

### `operation`, `command`, and `subcommand`

An *operation* is an action inside a domain, such as `get-definition`. A
*command* is the path the operator types, such as `definitions get`. A
*subcommand* is a structured child of a command. Several languages can render
both "operation" and "command" with one word. Do not collapse them in the
glossary: the catalogue uses the distinction in guidance, and a reader must be
able to tell that `get-definition` is an operation of `observe`, not a
standalone command.

### `definition` and `reference`

A *definition* is where a symbol is introduced; a *reference* is a use of that
symbol. A tempting translation pair such as "declaration" and "usage" shifts
the technical meaning: a declaration is not always the definition a language
server reports, and a usage is not always a reference the provider returns.
Keep the definition/reference distinction.

### `position`, `offset`, and `line:column`

Weaver takes a `line:column` position, indexed from one. The source also uses
the words "position", "source position", and "reference position". An *offset*
is a byte or character index, not a line-and-column position. Do not translate
`line:column` into prose that suggests a different format; the operator must
type it as shown.

### `daemon`

A *daemon* is the long-running background process that serves CLI requests.
Some locales have an established Unix term (`démon`, `dæmon`, `demon`, `데몬`,
`デーモン`, `常駐程式`); others prefer a descriptive phrase such as "background
service". Either is acceptable if used consistently. Do not call it a "server"
in a way that implies a network service; on Unix the default transport is a
Unix socket, and Windows uses a loopback TCP endpoint.

### `workspace` and `repository`

A *workspace* is the directory tree the daemon serves. A *repository* is a
version-control concept and can contain more than one workspace, or none. Do
not use "repository" as the translation of workspace.

### `provider`, `plugin`, and `capability`

A *provider* supplies a language service; a *plugin* is an extension package; a
*capability* is a feature a provider reports. Weaver's diagnostics distinguish
capability identifiers from prose. Keep the three concepts distinct even where
a locale would use one word for two of them.

### `selector` and `query`

A *selector* is a structured record that identifies code entities; a *query* is
a Sempai expression that produces selectors. A translation that renders both as
"query" loses the pipeline contract. In user-facing text, prefer the locale's
term for a selection or identifier over a generic search word.

### `card` and `graph slice`

A *card* is a compact symbol summary; a *graph slice* is an enumerated graph
region bounded by the request. Neither is a full graph. Do not translate either
as "summary" in a way that erases the bounded object.

### `guidance`, `hint`, and `hint_operation`

*Guidance* is the three-part actionable message block. A *hint* is a
constructive suggestion, including the `Did you mean` line. `$hint_operation`
is the first operation of the selected domain, used to build a copyable
command. Keep the guidance/hint distinction; both are helpful, but only one is
a placeholder name.

### `catalogue` and `catalog`

The repository convention, including its en-GB prose, is `catalogue`. Code
identifiers and external API names may use `catalog`; prose does not.

### `locale` and `language`

A *locale* is the BCP 47 (Best Current Practice 47) tag that selects a
catalogue, including region and script subtags. A *language* is the broader
human language. Do not reduce `pt-BR` and `pt-PT` to "Portuguese", or `zh-Hans`
and `zh-Hant` to "Chinese".

### `placeable`

A *placeable* is a Fluent interpolation such as `{$domain}`. `placeholder` is
an acceptable English alternative; `variable` alone is ambiguous because it
also names the value passed at the call site. In locale prose, use the locale's
technical term or keep the loan word, but never rename the placeable itself.

### `fallback`

A *fallback* is the value used when a translation is missing or fails to
format. A *default* is a configured value. They are different mechanisms; do
not translate both with one word in a context that confuses them.

### `1-indexed`

"1-indexed" and "1-based" mean the first line or column is `1`. A locale that
uses a native phrase should keep the number explicit; do not say "indexed from
zero" and do not omit the number, because the operator must know whether `0:0`
is valid.

## Locale terminology

Each section records the register decision, loan-word and script choices, the
principal hazards, and a four-column table for the difficult term subset. The
table is not a duplication of every invariant name. Titles map to the source
records above.

The working forms were chosen for consistency with the prepared catalogue in
`crates/weaver-cli/locales/<tag>/messages.ftl`. They require review.

### Arabic (`ar`)

Use Modern Standard Arabic, never a regional dialect, with a formal
professional register. Address the operator with the plural second person
(`أنتم`) or, more naturally for interface text, an impersonal construction.
Avoid the singular familiar forms.

Technical nouns split between native Arabic terms and transliterated loans.
Keep identifiers in Latin script. A value that would open with a Latin token
needs U+200F so the terminal starts the line right-to-left.

| title        | preferred    | allowed           | forbidden              |
| ------------ | ------------ | ----------------- | ---------------------- |
| `domain`     | `نطاق`       | `مجال`            | —                      |
| `operation`  | `عملية`      | —                 | `أمر` for an operation |
| `command`    | `أمر`        | —                 | `عملية` for a command  |
| `symbol`     | `رمز`        | —                 | —                      |
| `definition` | `تعريف`      | —                 | `إعلان`                 |
| `daemon`     | `خدمة خلفية` | `برنامج خفي`      | `خادم`                 |
| `workspace`  | `مساحة عمل`  | —                 | `مستودع`               |
| `guidance`   | `إرشادات`    | —                 | `نصيحة`                |
| `locale`     | `اللغة`      | `الإعداد المحلي`   | —                      |
| `fallback`   | `الاحتياطي`   | `الرجوع الاحتياطي` | —                      |

### Czech (`cs`)

Use the formal second person plural (`vy`, vykání) and impersonal or passive
constructions for system messages. Prefer infinitives for action labels, as
Czech interface convention does. Do not use first-person or personified
phrasing.

Core computing nouns have settled Czech forms; keep them rather than borrowing
English. Write identifiers in Latin script and preserve their case.

| title        | preferred          | allowed              | forbidden                       |
| ------------ | ------------------ | -------------------- | ------------------------------- |
| `domain`     | `doména`           | —                    | `oblast` for the CLI sense      |
| `operation`  | `operace`          | —                    | `příkaz` for an operation       |
| `command`    | `příkaz`           | —                    | `operace` for a command         |
| `symbol`     | `symbol`           | —                    | —                               |
| `definition` | `definice`         | —                    | `deklarace`                     |
| `daemon`     | `démon`            | `služba`             | `server`                        |
| `workspace`  | `pracovní prostor` | —                    | `repozitář`                     |
| `guidance`   | `pokyny`           | `nápověda`           | `rada`                          |
| `locale`     | `locale`           | `jazykové nastavení` | —                               |
| `fallback`   | `náhradní`         | `záložní`            | `výchozí` when meaning fallback |

### Welsh (`cy`)

Address the reader with the formal second-person plural `chi`, not the familiar
`ti`. Use the `-wch` imperative ending for instructions, and avoid mixing
address forms.

Several technical words are established English loans in Welsh writing,
including `locale`, which stays unmutated even grammatically. Product names
must not undergo initial-consonant mutation; phrase a sentence so the name does
not sit in a mutating position.

| title        | preferred      | allowed              | forbidden                      |
| ------------ | -------------- | -------------------- | ------------------------------ |
| `domain`     | `parth`        | `maes`               | —                              |
| `operation`  | `gweithrediad` | `gweithred`          | —                              |
| `command`    | `gorchymyn`    | —                    | `gweithrediad`                 |
| `symbol`     | `symbol`       | —                    | —                              |
| `definition` | `diffiniad`    | —                    | `datganiad`                    |
| `daemon`     | `daemon`       | `gwasanaeth cefndir` | `gweinydd`                     |
| `workspace`  | `gweithle`     | —                    | `storfa`                       |
| `guidance`   | `arweiniad`    | `canllaw`            | `cyngor`                       |
| `locale`     | `locale`       | `tag iaith`          | —                              |
| `fallback`   | `wrth gefn`    | `cyflenwol`          | `diofyn` when meaning fallback |

### Danish (`da`)

Address the reader as `du`; the formal `De` is obsolete in software Danish.
Prefer imperative or impersonal phrasing and keep sentences short.

Danish technical writing borrows English terms freely. Use established loans
where they are the normal developer word, and write them in the ordinary Latin
alphabet with Danish inflection.

| title        | preferred       | allowed             | forbidden                   |
| ------------ | --------------- | ------------------- | --------------------------- |
| `domain`     | `domæne`        | —                   | `område` for the CLI sense  |
| `operation`  | `handling`      | `operation`         | `kommando` for an operation |
| `command`    | `kommando`      | —                   | `handling`                  |
| `symbol`     | `symbol`        | —                   | —                           |
| `definition` | `definition`    | —                   | `deklaration`               |
| `daemon`     | `dæmon`         | `baggrundstjeneste` | `server`                    |
| `workspace`  | `arbejdsområde` | —                   | `arkiv`                     |
| `guidance`   | `vejledning`    | `hjælp`             | `råd`                       |
| `locale`     | `locale`        | `sprogindstilling`  | —                           |
| `fallback`   | `reserve`       | `standard`          | `tilbagefald`               |

### German (`de`)

Address the reader with the formal `Sie`, the near-universal convention for
developer tools and operating-system interfaces. Do not use `du`. Keep
imperatives finite and direct.

English technical nouns such as `Cache`, `Build`, and `Daemon` are common as
capitalized loans. Established German compounds win where they are the normal
term. Identifiers stay in Latin script.

| title        | preferred        | allowed             | forbidden                        |
| ------------ | ---------------- | ------------------- | -------------------------------- |
| `domain`     | `Domäne`         | `Bereich`           | `Gebiet` for the CLI sense       |
| `operation`  | `Operation`      | `Vorgang`           | `Befehl` for an operation        |
| `command`    | `Befehl`         | `Kommando`          | `Operation`                      |
| `symbol`     | `Symbol`         | —                   | —                                |
| `definition` | `Definition`     | —                   | `Deklaration`                    |
| `daemon`     | `Daemon`         | `Hintergrunddienst` | `Server`                         |
| `workspace`  | `Arbeitsbereich` | `Workspace`         | `Repository`                     |
| `guidance`   | `Hinweise`       | `Anleitung`         | `Rat`                            |
| `locale`     | `Gebietsschema`  | `Locale`            | —                                |
| `fallback`   | `Ersatz`         | `Rückfall`          | `Standard` when meaning fallback |

### Greek (`el`)

Address the reader with the formal second-person plural (`εσείς`), not the
informal singular (`εσύ`). Avoid the impersonal third-person «ο χρήστης».
Imperatives in the plural form are the natural instruction style.

Several build and infrastructure terms are conventional English loans written
in Latin script, while established Greek terms exist for others. Keep
identifiers in Latin script and do not transliterate them.

| title        | preferred           | allowed                | forbidden                          |
| ------------ | ------------------- | ---------------------- | ---------------------------------- |
| `domain`     | `τομέας`            | `πεδίο`                | —                                  |
| `operation`  | `λειτουργία`        | `πράξη`                | `εντολή` for an operation          |
| `command`    | `εντολή`            | —                      | `λειτουργία`                       |
| `symbol`     | `σύμβολο`           | —                      | —                                  |
| `definition` | `ορισμός`           | —                      | `δήλωση`                           |
| `daemon`     | `δαίμονας`          | `υπηρεσία παρασκηνίου` | `διακομιστής`                      |
| `workspace`  | `χώρος εργασίας`    | —                      | `αποθετήριο`                       |
| `guidance`   | `καθοδήγηση`        | `οδηγίες`              | `συμβουλή`                         |
| `locale`     | `τοπικές ρυθμίσεις` | `locale`               | —                                  |
| `fallback`   | `εφεδρικό`          | `εναλλακτικό`          | `προεπιλογή` when meaning fallback |

### English, United Kingdom (`en-GB`)

`en-GB` is a dialect variant of the `en-US` source, not a translation. Register
is identical: second person "you", the same imperative and declarative shapes,
and no added formality. Only spelling and a handful of vocabulary items change.

The repository's prose already uses British-leaning forms such as "catalogue"
and "artefact", and the source catalogue contains no American spelling that
differs in `en-GB`. The prepared `en-GB` catalogue therefore matches the source
textually; the catalogue test exempts it from the copy check. When a future
source message contains an American spelling, use the Oxford spelling: `-ize`
(as in `localization`), `-our` (as in `colour` and `behaviour`), and `-re` (as
in `centre`). Keep spelling examples in prose rather than inventing source
concepts for them.

| title        | preferred    | allowed | forbidden |
| ------------ | ------------ | ------- | --------- |
| `domain`     | `domain`     | —       | —         |
| `operation`  | `operation`  | —       | —         |
| `command`    | `command`    | —       | —         |
| `symbol`     | `symbol`     | —       | —         |
| `definition` | `definition` | —       | —         |
| `daemon`     | `daemon`     | —       | —         |
| `workspace`  | `workspace`  | —       | —         |
| `guidance`   | `guidance`   | —       | —         |
| `locale`     | `locale`     | —       | —         |
| `fallback`   | `fallback`   | —       | —         |

### English, United States (`en-US`)

`en-US` is the source locale. Its terminology is the source terminology
recorded above; the locale table would duplicate that authority, so it is
omitted.

Register is second person "you" or the imperative, with no honorifics and no
T–V distinction. Use American spelling in this catalogue; the repository's
documentation otherwise uses Oxford spelling. Identifiers and message IDs
remain exactly as the code defines them.

### Spanish, Latin America (`es-419`)

Use neutral Latin American Spanish. Prefer impersonal constructions (`se` plus
a third-person verb) for errors and status text, and reserve direct address for
instructions where the reader must act. Avoid regionalisms that belong to one
country.

`URI` and other protocol names stay in Latin script. `Demonio` is the
established Unix term for a daemon; a descriptive phrase is acceptable if it is
used consistently.

| title        | preferred                | allowed                     | forbidden                              |
| ------------ | ------------------------ | --------------------------- | -------------------------------------- |
| `domain`     | `dominio`                | —                           | `campo` for the CLI sense              |
| `operation`  | `operación`              | —                           | `comando` for an operation             |
| `command`    | `comando`                | —                           | `operación`                            |
| `symbol`     | `símbolo`                | —                           | —                                      |
| `definition` | `definición`             | —                           | `declaración`                          |
| `daemon`     | `demonio`                | `servicio en segundo plano` | `servidor`                             |
| `workspace`  | `espacio de trabajo`     | —                           | `repositorio`                          |
| `guidance`   | `indicaciones`           | `orientación`               | `consejo`                              |
| `locale`     | `configuración regional` | `locale`                    | —                                      |
| `fallback`   | `reserva`                | `alternativa`               | `predeterminado` when meaning fallback |

### Spanish, Spain (`es-ES`)

Use the formal, impersonal register of Spanish technical software. Avoid the
literal pronoun `usted`; prefer impersonal or third-person phrasing, and use
the imperative for instructions. Do not mix in Latin American regionalisms.

Terms follow the same concept split as `es-419`, with Spain's spelling and
vocabulary. `URI` and identifiers stay in Latin script.

| title        | preferred                | allowed                     | forbidden                              |
| ------------ | ------------------------ | --------------------------- | -------------------------------------- |
| `domain`     | `dominio`                | —                           | `campo` for the CLI sense              |
| `operation`  | `operación`              | —                           | `comando` for an operation             |
| `command`    | `comando`                | —                           | `operación`                            |
| `symbol`     | `símbolo`                | —                           | —                                      |
| `definition` | `definición`             | —                           | `declaración`                          |
| `daemon`     | `demonio`                | `servicio en segundo plano` | `servidor`                             |
| `workspace`  | `espacio de trabajo`     | —                           | `repositorio`                          |
| `guidance`   | `indicaciones`           | `orientación`               | `consejo`                              |
| `locale`     | `configuración regional` | `locale`                    | —                                      |
| `fallback`   | `reserva`                | `alternativa`               | `predeterminado` when meaning fallback |

### Persian (`fa`)

Address the reader with `شما` (*shomâ*), taking plural verb agreement, even for
a single reader. `تو` is reserved for intimate speech and never appears in a
software message. Use a formal professional register.

Technical nouns split between native Persian terms and loans written in Persian
script or Latin script. Keep identifiers in Latin script. A value that opens
with a Latin token needs U+200F.

| title        | preferred       | allowed   | forbidden                      |
| ------------ | --------------- | --------- | ------------------------------ |
| `domain`     | `دامنه`         | `حوزه`    | `محدوده` for the CLI sense     |
| `operation`  | `عملیات`        | `عملکرد`  | `دستور` for an operation       |
| `command`    | `دستور`         | —         | `عملیات`                       |
| `symbol`     | `نماد`          | —         | —                              |
| `definition` | `تعریف`         | —         | `اعلان`                         |
| `daemon`     | `سرویس پس‌زمینه` | `دیمن`    | `سرور`                         |
| `workspace`  | `فضای کاری`     | —         | `مخزن`                         |
| `guidance`   | `راهنمایی`      | `راهنما`  | `توصیه`                        |
| `locale`     | `تنظیمات محلی`  | `زبان`    | —                              |
| `fallback`   | `پشتیبان`       | `جایگزین` | `پیش‌فرض` when meaning fallback |

### Finnish (`fi`)

Avoid addressing the reader directly. Use the imperative for instructions and
impersonal phrasing for statements. Do not use the passive to describe a
non-human system's action, because Finnish passive implies a human actor.

Finnish favours native compounds over bare English loans in official
localization. Keep identifiers in Latin script. `Toimialue` is the command
domain; `verkkotunnus` is the DNS domain and is not a synonym here.

| title        | preferred        | allowed      | forbidden                        |
| ------------ | ---------------- | ------------ | -------------------------------- |
| `domain`     | `toimialue`      | —            | `verkkotunnus` for the CLI sense |
| `operation`  | `toiminto`       | `operaatio`  | `komento` for an operation       |
| `command`    | `komento`        | —            | `toiminto`                       |
| `symbol`     | `symboli`        | —            | —                                |
| `definition` | `määritelmä`     | —            | `deklaraatio`                    |
| `daemon`     | `taustapalvelu`  | `daemon`     | `palvelin`                       |
| `workspace`  | `työtila`        | —            | `tietovarasto`                   |
| `guidance`   | `ohjeet`         | `opastus`    | `neuvo`                          |
| `locale`     | `kieliasetus`    | `locale`     | —                                |
| `fallback`   | `varavaihtoehto` | `oletusarvo` | `vara`                           |

### French (`fr`)

Address the reader with the formal `vous` throughout; reserve `tu` for narrow
casual contexts that do not occur in this catalogue. Use the imperative for
instructions and apply French spacing before `:`, `;`, `?`, and `!`.

`Démon` is the established Unix term for a daemon. `URI` and identifiers stay
in Latin script. Do not render both `operation` and `command` as `commande`;
the catalogue distinguishes them.

| title        | preferred              | allowed                   | forbidden                                 |
| ------------ | ---------------------- | ------------------------- | ----------------------------------------- |
| `domain`     | `domaine`              | —                         | `champ` for the CLI sense                 |
| `operation`  | `opération`            | —                         | `commande` for an operation               |
| `command`    | `commande`             | —                         | `opération`                               |
| `symbol`     | `symbole`              | —                         | —                                         |
| `definition` | `définition`           | —                         | `déclaration`                             |
| `daemon`     | `démon`                | `service en arrière-plan` | `serveur`                                 |
| `workspace`  | `espace de travail`    | —                         | `dépôt`                                   |
| `guidance`   | `instructions`         | `indications`             | `conseil`                                 |
| `locale`     | `paramètres régionaux` | `locale`                  | —                                         |
| `fallback`   | `solution de repli`    | `valeur de repli`         | `valeur par défaut` when meaning fallback |

### Scottish Gaelic (`gd`)

Address the reader with the informal second-person singular `thu`, not the
polite plural `sibh`. Use the singular imperative for instructions and keep
sentences short.

Most core vocabulary has a native or nativized Gaelic term. Keep product names
and identifiers in Latin script, and phrase sentences so a product name does
not sit in a mutating position. `Daemon` is kept as a loan word.

| title        | preferred     | allowed              | forbidden                            |
| ------------ | ------------- | -------------------- | ------------------------------------ |
| `domain`     | `raon`        | `raon-àithne`        | `farsaingeachd` for the CLI sense    |
| `operation`  | `gnìomh`      | `obraich`            | `àithne` for an operation            |
| `command`    | `àithne`      | `òrdugh`             | `gnìomh`                             |
| `symbol`     | `samhla`      | —                    | `comharra`                           |
| `definition` | `mìneachadh`  | —                    | `aithris`                            |
| `daemon`     | `daemon`      | `seirbheis chùlaibh` | `frithealaiche`                      |
| `workspace`  | `àite-obrach` | —                    | `stòr`                               |
| `guidance`   | `stiùireadh`  | `treòrachadh`        | `comhairle`                          |
| `locale`     | `taga cànain` | `locale`             | —                                    |
| `fallback`   | `cùl-taic`    | `roghainn eile`      | `bun-roghainn` when meaning fallback |

### Hebrew (`he`)

Hebrew has no T–V distinction; the hazard is grammatical gender. Verbs,
adjectives, and the second-person pronoun inflect for the addressee's gender.
Prefer plural or impersonal constructions that avoid assuming the reader's
gender. Do not mix singular and plural address within the catalogue.

Technical nouns are a mix of native Hebrew terms and transliterated loans. Keep
identifiers in Latin script. A value that opens with a Latin token needs U+200F.
`הגדרה` (definition) and `הגדרות` (settings) share a root; context must keep
them apart.

| title        | preferred        | allowed      | forbidden                          |
| ------------ | ---------------- | ------------ | ---------------------------------- |
| `domain`     | `תחום`           | `תחום פקודה` | `שדה` for the CLI sense            |
| `operation`  | `פעולה`          | —            | `פקודה` for an operation           |
| `command`    | `פקודה`          | —            | `פעולה`                            |
| `symbol`     | `סמל`            | `סימבול`     | —                                  |
| `definition` | `הגדרה`          | —            | `הצהרה`                            |
| `daemon`     | `שירות רקע`      | `דימון`      | `שרת`                              |
| `workspace`  | `סביבת עבודה`    | —            | `מאגר`                             |
| `guidance`   | `הנחיות`         | `הדרכה`      | `עצה`                              |
| `locale`     | `הגדרות אזוריות` | `לוקאל`      | —                                  |
| `fallback`   | `גיבוי`          | `חלופי`      | `ברירת מחדל` when meaning fallback |

### Hindi (`hi`)

Use the formal `आप` register with the corresponding polite verb forms (`करें`,
`चलाएँ`). Never use the familiar `तुम` or intimate `तू`. Prefer direct
instructions in the polite imperative.

Hindi technical writing keeps many English terms as Devanagari loans,
especially for concepts without a settled native term. Use the established loan
rather than inventing a Sanskritic calque. Identifiers stay in Latin script.

| title        | preferred  | allowed      | forbidden                      |
| ------------ | ---------- | ------------ | ------------------------------ |
| `domain`     | `डोमेन`     | `क्षेत्र`       | `कार्यक्षेत्र` for the CLI sense   |
| `operation`  | `ऑपरेशन`    | `कार्य`       | `कमांड` for an operation        |
| `command`    | `कमांड`     | `आदेश`        | `ऑपरेशन`                        |
| `symbol`     | `प्रतीक`    | `सिंबल`       | —                              |
| `definition` | `परिभाषा`  | —            | `घोषणा`                        |
| `daemon`     | `डेमन`      | `पृष्ठभूमि सेवा` | `सर्वर`                         |
| `workspace`  | `कार्यक्षेत्र` | —            | `भंडार`                         |
| `guidance`   | `मार्गदर्शन` | `निर्देश`      | `सलाह`                         |
| `locale`     | `लोकेल`     | `भाषा सेटिंग`  | —                              |
| `fallback`   | `फ़ॉलबैक`    | `वैकल्पिक`     | `डिफ़ॉल्ट` when meaning fallback |

### Hungarian (`hu`)

Use an impersonal third-person register or the formal `önözés` form. Avoid the
informal `tegezés`. Prefer the formal imperative (`futtassa`) for instructions.

Hungarian borrows some developer terms directly and attaches case endings
without a hyphen. Use the established form rather than inventing a calque, and
keep identifiers in Latin script.

| title        | preferred            | allowed              | forbidden                             |
| ------------ | -------------------- | -------------------- | ------------------------------------- |
| `domain`     | `tartomány`          | —                    | `mező` for the CLI sense              |
| `operation`  | `művelet`            | `operáció`           | `parancs` for an operation            |
| `command`    | `parancs`            | —                    | `művelet`                             |
| `symbol`     | `szimbólum`          | —                    | —                                     |
| `definition` | `definíció`          | —                    | `deklaráció`                          |
| `daemon`     | `démon`              | `háttérszolgáltatás` | `szerver`                             |
| `workspace`  | `munkaterület`       | —                    | `tároló`                              |
| `guidance`   | `útmutatás`          | `útmutató`           | `tanács`                              |
| `locale`     | `területi beállítás` | `locale`             | —                                     |
| `fallback`   | `tartalék`           | `alapértelmezett`    | `tartalékérték` when meaning fallback |

### Indonesian (`id`)

Address the reader with `Anda`, capitalized wherever it occurs. Do not use the
informal `kamu`. Instructions use the imperative (`Jalankan`), and status text
may be impersonal.

English loans are common in Indonesian developer writing and are written in
unmodified Latin script. Keep identifiers unchanged. `Perintah` is a command;
`operasi` is an operation, not a synonym.

| title        | preferred          | allowed                  | forbidden                      |
| ------------ | ------------------ | ------------------------ | ------------------------------ |
| `domain`     | `domain`           | —                        | `bidang` for the CLI sense     |
| `operation`  | `operasi`          | —                        | `perintah` for an operation    |
| `command`    | `perintah`         | `komando`                | `operasi`                      |
| `symbol`     | `simbol`           | —                        | —                              |
| `definition` | `definisi`         | —                        | `deklarasi`                    |
| `daemon`     | `daemon`           | `layanan latar belakang` | `server`                       |
| `workspace`  | `ruang kerja`      | —                        | `repositori`                   |
| `guidance`   | `panduan`          | `petunjuk`               | `nasihat`                      |
| `locale`     | `pengaturan lokal` | `locale`                 | —                              |
| `fallback`   | `cadangan`         | `alternatif`             | `bawaan` when meaning fallback |

### Italian (`it`)

Avoid direct address. Italian technical writing prefers impersonal
constructions, the passive voice, or the infinitive for instructions
(`Eseguire`, `Selezionare`). Do not mix these forms within the catalogue.

`Cache` and a few other terms remain English loans, but Weaver's core concepts
have settled Italian words. Keep identifiers in Latin script. `Comando` is a
command; `operazione` is an operation.

| title        | preferred             | allowed                  | forbidden                           |
| ------------ | --------------------- | ------------------------ | ----------------------------------- |
| `domain`     | `dominio`             | —                        | `campo` for the CLI sense           |
| `operation`  | `operazione`          | —                        | `comando` for an operation          |
| `command`    | `comando`             | —                        | `operazione`                        |
| `symbol`     | `simbolo`             | —                        | —                                   |
| `definition` | `definizione`         | —                        | `dichiarazione`                     |
| `daemon`     | `demone`              | `servizio in background` | `server`                            |
| `workspace`  | `area di lavoro`      | —                        | `repository`                        |
| `guidance`   | `indicazioni`         | `istruzioni`             | `consiglio`                         |
| `locale`     | `impostazioni locali` | `locale`                 | —                                   |
| `fallback`   | `riserva`             | `fallback`               | `predefinito` when meaning fallback |

### Japanese (`ja`)

Use teineigo throughout: the desu-masu style for prose, and `…してください` for
instructions. Do not use dearu style or bare noun endings for message bodies;
noun endings are acceptable in headings.

Katakana loans dominate for borrowed developer concepts. Use full-width
punctuation in prose (`。`, `、`, `：`) and no space before or after Japanese
text. Keep identifiers in Latin script with their exact case.

| title        | preferred        | allowed          | forbidden                      |
| ------------ | ---------------- | ---------------- | ------------------------------ |
| `domain`     | `ドメイン`       | `領域`           | `範囲` for the CLI sense       |
| `operation`  | `操作`           | `オペレーション` | `コマンド` for an operation    |
| `command`    | `コマンド`       | —                | `操作`                         |
| `symbol`     | `シンボル`       | `記号`           | —                              |
| `definition` | `定義`           | —                | `宣言`                         |
| `daemon`     | `デーモン`       | `常駐プロセス`   | `サーバー`                     |
| `workspace`  | `ワークスペース` | —                | `リポジトリ`                   |
| `guidance`   | `ガイダンス`     | `案内`           | `助言`                         |
| `locale`     | `ロケール`       | `言語設定`       | —                              |
| `fallback`   | `フォールバック` | `代替`           | `既定値` when meaning fallback |

### Korean (`ko`)

Use the formal, impersonal polite register (합니다체 and 하십시오체). End
statements in `-습니다`/`-ㅂ니다` and instructions in `-십시오`. Do not adopt a
conversational first- or second-person stance.

English loans are written in Hangul according to Korean loanword orthography.
Keep identifiers in Latin script. `명령` is a command; `작업` is the operation
sense used here, not a synonym for command.

| title        | preferred   | allowed             | forbidden                      |
| ------------ | ----------- | ------------------- | ------------------------------ |
| `domain`     | `도메인`    | `영역`              | `범위` for the CLI sense       |
| `operation`  | `작업`      | `오퍼레이션`        | `명령` for an operation        |
| `command`    | `명령`      | —                   | `작업`                         |
| `symbol`     | `심볼`      | `기호`              | —                              |
| `definition` | `정의`      | —                   | `선언`                         |
| `daemon`     | `데몬`      | `백그라운드 서비스` | `서버`                         |
| `workspace`  | `작업 공간` | —                   | `저장소`                       |
| `guidance`   | `지침`      | `안내`              | `조언`                         |
| `locale`     | `로캘`      | `언어 설정`         | —                              |
| `fallback`   | `대체`      | `폴백`              | `기본값` when meaning fallback |

### Norwegian Bokmål (`nb`)

Address the reader with the informal second person `du`; the formal `De` is
obsolete in software. Use the imperative for instructions and keep message
families parallel.

Most vocabulary translates rather than borrowing. `Manifest` and a few other
established loans keep their English form. Keep identifiers in Latin script.
`Domene` also means a DNS domain; context must make the CLI sense clear.

| title        | preferred          | allowed             | forbidden                   |
| ------------ | ------------------ | ------------------- | --------------------------- |
| `domain`     | `domene`           | —                   | `område` for the CLI sense  |
| `operation`  | `operasjon`        | `handling`          | `kommando` for an operation |
| `command`    | `kommando`         | —                   | `operasjon`                 |
| `symbol`     | `symbol`           | —                   | —                           |
| `definition` | `definisjon`       | —                   | `deklarasjon`               |
| `daemon`     | `demon`            | `bakgrunnstjeneste` | `server`                    |
| `workspace`  | `arbeidsområde`    | —                   | `arkiv`                     |
| `guidance`   | `veiledning`       | `hjelp`             | `råd`                       |
| `locale`     | `språkinnstilling` | `locale`            | —                           |
| `fallback`   | `reserve`          | `standardverdi`     | `tilbakefall`               |

### Dutch (`nl`)

Address the reader with the formal `u`, not the informal `je`. Developer-tool
text favours a formal, informative tone. Use the imperative with `u` forms
(`Voer … uit`) for instructions.

English loans are normal in Dutch developer writing, but Weaver's core concepts
have settled Dutch words. Keep identifiers in Latin script. `Opdracht` is a
command; `bewerking` is an operation.

| title        | preferred          | allowed             | forbidden                         |
| ------------ | ------------------ | ------------------- | --------------------------------- |
| `domain`     | `domein`           | —                   | `gebied` for the CLI sense        |
| `operation`  | `bewerking`        | `operatie`          | `opdracht` for an operation       |
| `command`    | `opdracht`         | `commando`          | `bewerking`                       |
| `symbol`     | `symbool`          | —                   | —                                 |
| `definition` | `definitie`        | —                   | `declaratie`                      |
| `daemon`     | `daemon`           | `achtergronddienst` | `server`                          |
| `workspace`  | `werkruimte`       | —                   | `opslagplaats`                    |
| `guidance`   | `richtlijnen`      | `begeleiding`       | `advies`                          |
| `locale`     | `landinstellingen` | `locale`            | —                                 |
| `fallback`   | `terugval`         | `reserve`           | `standaard` when meaning fallback |

### Polish (`pl`)

Prefer impersonal constructions for diagnostics and status text. Direct address
is acceptable in short instructions (`Uruchom`), but do not mix forms within
one family. Avoid personified first-person phrasing.

English loans are common, but established Polish equivalents are preferred for
core concepts. Keep identifiers in Latin script. `Polecenie` is a command;
`operacja` is an operation.

| title        | preferred               | allowed        | forbidden                        |
| ------------ | ----------------------- | -------------- | -------------------------------- |
| `domain`     | `domena`                | —              | `obszar` for the CLI sense       |
| `operation`  | `operacja`              | —              | `polecenie` for an operation     |
| `command`    | `polecenie`             | `komenda`      | `operacja`                       |
| `symbol`     | `symbol`                | —              | —                                |
| `definition` | `definicja`             | —              | `deklaracja`                     |
| `daemon`     | `demon`                 | `usługa w tle` | `serwer`                         |
| `workspace`  | `obszar roboczy`        | —              | `repozytorium`                   |
| `guidance`   | `wskazówki`             | `instrukcje`   | `porada`                         |
| `locale`     | `ustawienia regionalne` | `locale`       | —                                |
| `fallback`   | `zapasowy`              | `rezerwowy`    | `domyślny` when meaning fallback |

### Portuguese, Brazil (`pt-BR`)

Address the reader directly with `você`, often carried only by the verb
inflection, in an informal-but-professional register. Avoid both excessive
formality and slang.

Brazilian technical writing retains some English loans, especially `build` and
`cache`. Weaver's core concepts are translated. Keep identifiers in Latin
script. `Comando` is a command; `operação` is an operation.

| title        | preferred            | allowed                    | forbidden                      |
| ------------ | -------------------- | -------------------------- | ------------------------------ |
| `domain`     | `domínio`            | —                          | `campo` for the CLI sense      |
| `operation`  | `operação`           | —                          | `comando` for an operation     |
| `command`    | `comando`            | —                          | `operação`                     |
| `symbol`     | `símbolo`            | —                          | —                              |
| `definition` | `definição`          | —                          | `declaração`                   |
| `daemon`     | `daemon`             | `serviço em segundo plano` | `servidor`                     |
| `workspace`  | `espaço de trabalho` | —                          | `repositório`                  |
| `guidance`   | `orientação`         | `instruções`               | `conselho`                     |
| `locale`     | `localidade`         | `configuração regional`    | —                              |
| `fallback`   | `reserva`            | `alternativa`              | `padrão` when meaning fallback |

### Portuguese, Portugal (`pt-PT`)

Avoid the second-person pronoun `você`, which reads as blunt or regionally
marked in Portugal. Prefer impersonal or passive constructions and the
imperative for instructions. Use European Portuguese vocabulary, such as
`ficheiro` rather than `arquivo`.

Keep identifiers in Latin script. `Comando` is a command; `operação` is an
operation, and `daemon` stays a loan word.

| title        | preferred              | allowed                    | forbidden                            |
| ------------ | ---------------------- | -------------------------- | ------------------------------------ |
| `domain`     | `domínio`              | —                          | `campo` for the CLI sense            |
| `operation`  | `operação`             | —                          | `comando` for an operation           |
| `command`    | `comando`              | —                          | `operação`                           |
| `symbol`     | `símbolo`              | —                          | —                                    |
| `definition` | `definição`            | —                          | `declaração`                         |
| `daemon`     | `daemon`               | `serviço em segundo plano` | `servidor`                           |
| `workspace`  | `área de trabalho`     | —                          | `repositório`                        |
| `guidance`   | `indicações`           | `orientações`              | `conselho`                           |
| `locale`     | `definições regionais` | `locale`                   | —                                    |
| `fallback`   | `alternativa`          | `reserva`                  | `predefinição` when meaning fallback |

### Romanian (`ro`)

Address the reader with the formal second-person plural `dumneavoastră` (or
`dvs.`), carried by plural verb forms such as `rulați` and `verificați`. Use
the imperative for instructions.

Some developer terms stay as English loans; `șablon` is the normal Romanian
word for a template. Keep identifiers in Latin script. `Comandă` is a command;
`operație` is an operation, and `serviciu` is the daemon's background service.

| title        | preferred          | allowed              | forbidden                        |
| ------------ | ------------------ | -------------------- | -------------------------------- |
| `domain`     | `domeniu`          | —                    | `câmp` for the CLI sense         |
| `operation`  | `operație`         | —                    | `comandă` for an operation       |
| `command`    | `comandă`          | —                    | `operație`                       |
| `symbol`     | `simbol`           | —                    | —                                |
| `definition` | `definiție`        | —                    | `declarație`                     |
| `daemon`     | `serviciu`         | `serviciu de fundal` | `server`                         |
| `workspace`  | `spațiu de lucru`  | —                    | `depozit`                        |
| `guidance`   | `indicații`        | `îndrumări`          | `sfat`                           |
| `locale`     | `setări regionale` | `locale`             | —                                |
| `fallback`   | `alternativă`      | `rezervă`            | `implicit` when meaning fallback |

### Russian (`ru`)

Address the reader with the formal plural `вы`, written lowercase in software
interface text. Prefer impersonal constructions for system messages, and use
the plural imperative for instructions.

Core structural concepts translate rather than borrow. `Кэш` and `шаблон` are
established in developer Russian. Keep identifiers in Latin script. `Команда`
is a command but also means a team; `операция` is an operation.

| title        | preferred                | allowed          | forbidden                            |
| ------------ | ------------------------ | ---------------- | ------------------------------------ |
| `domain`     | `домен`                  | —                | `область` for the CLI sense          |
| `operation`  | `операция`               | —                | `команда` for an operation           |
| `command`    | `команда`                | —                | `операция`                           |
| `symbol`     | `символ`                 | —                | —                                    |
| `definition` | `определение`            | —                | `объявление`                         |
| `daemon`     | `демон`                  | `фоновая служба` | `сервер`                             |
| `workspace`  | `рабочая область`        | —                | `репозиторий`                        |
| `guidance`   | `подсказки`              | `рекомендации`   | `совет`                              |
| `locale`     | `региональные параметры` | `локаль`         | —                                    |
| `fallback`   | `резервный`              | `запасной`       | `по умолчанию` when meaning fallback |

### Swedish (`sv`)

Address the reader with the informal second person `du` throughout. Modern
Swedish IT prose has no working T–V distinction. Use the imperative for
instructions.

English loans take Swedish inflection endings directly, without an apostrophe
or space. Keep identifiers in Latin script. `Domän` also means a DNS domain;
`åtgärd` is the operation sense used here.

| title        | preferred          | allowed           | forbidden                   |
| ------------ | ------------------ | ----------------- | --------------------------- |
| `domain`     | `domän`            | —                 | `område` for the CLI sense  |
| `operation`  | `åtgärd`           | `operation`       | `kommando` for an operation |
| `command`    | `kommando`         | —                 | `åtgärd`                    |
| `symbol`     | `symbol`           | —                 | —                           |
| `definition` | `definition`       | —                 | `deklaration`               |
| `daemon`     | `demon`            | `bakgrundstjänst` | `server`                    |
| `workspace`  | `arbetsyta`        | —                 | `arkiv`                     |
| `guidance`   | `vägledning`       | `hjälp`           | `råd`                       |
| `locale`     | `språkinställning` | `locale`          | —                           |
| `fallback`   | `reserv`           | `standardvärde`   | `återgång`                  |

### Thai (`th`)

Address the reader with the neutral-polite `คุณ` (*khun*). Thai has no T–V verb
conjugation; social distance is carried by pronouns and particles. Use a
polite, professional register without ceremonial forms.

Technical terms are often English loans written in Thai script, while some core
concepts have native terms. Keep identifiers in Latin script. Thai prose does
not use full stops; do not add them to translated messages.

| title        | preferred      | allowed               | forbidden                       |
| ------------ | -------------- | --------------------- | ------------------------------- |
| `domain`     | `โดเมน`        | `ขอบเขต`              | `พื้นที่` for the CLI sense         |
| `operation`  | `การดำเนินการ`  | `การทำงาน`; `ปฏิบัติการ` | `คำสั่ง` for an operation         |
| `command`    | `คำสั่ง`         | —                     | `การดำเนินการ`                   |
| `symbol`     | `สัญลักษณ์`       | —                     | —                               |
| `definition` | `นิยาม`         | `คำจำกัดความ`          | `ประกาศ`                        |
| `daemon`     | `บริการเบื้องหลัง` | `ดีมอน`                | `เซิร์ฟเวอร์`                      |
| `workspace`  | `พื้นที่ทำงาน`     | —                     | `คลังเก็บ`                        |
| `guidance`   | `คำแนะนำ`      | `แนวทาง`              | `คำปรึกษา`                       |
| `locale`     | `การตั้งค่าภาษา`  | `โลแคล`               | —                               |
| `fallback`   | `สำรอง`        | `ทางเลือก`             | `ค่าเริ่มต้น` when meaning fallback |

### Turkish (`tr`)

Address the reader with the formal second-person plural `siz`, carried by
plural imperatives such as `çalıştırın` and `yapın`. Reserve `sen` for
marketing or child-directed text, neither of which applies here.

Keep identifiers in Latin script with their exact case. Turkish casing maps `i`
to `İ` and `I` to `ı`; never case-fold an identifier, flag, or message ID.
`Komut` is a command; `işlem` is an operation.

| title        | preferred       | allowed                      | forbidden                          |
| ------------ | --------------- | ---------------------------- | ---------------------------------- |
| `domain`     | `komut alanı`   | `alan`                       | `etki alanı` for the CLI sense     |
| `operation`  | `işlem`         | `operasyon`                  | `komut` for an operation           |
| `command`    | `komut`         | —                            | `işlem`                            |
| `symbol`     | `sembol`        | —                            | —                                  |
| `definition` | `tanım`         | —                            | `bildirim`                         |
| `daemon`     | `servis`        | `arka plan hizmeti`; `demon` | `sunucu`                           |
| `workspace`  | `çalışma alanı` | —                            | `depo`                             |
| `guidance`   | `yönlendirme`   | `kılavuz`                    | `tavsiye`                          |
| `locale`     | `yerel ayar`    | `locale`                     | —                                  |
| `fallback`   | `yedek`         | `alternatif`                 | `varsayılan` when meaning fallback |

### Ukrainian (`uk`)

Address the reader with the formal plural `ви`, written lowercase in running
interface text. Prefer impersonal constructions for system messages and the
plural imperative for instructions.

Core nouns stay Ukrainian rather than becoming loans. Keep identifiers in Latin
script. `Команда` is a command but also means a team; `визначення` is a
definition, not a declaration.

| title        | preferred               | allowed         | forbidden                       |
| ------------ | ----------------------- | --------------- | ------------------------------- |
| `domain`     | `домен`                 | —               | `область` for the CLI sense     |
| `operation`  | `операція`              | —               | `команда` for an operation      |
| `command`    | `команда`               | —               | `операція`                      |
| `symbol`     | `символ`                | —               | —                               |
| `definition` | `визначення`            | —               | `оголошення`                    |
| `daemon`     | `демон`                 | `фонова служба` | `сервер`                        |
| `workspace`  | `робоча область`        | —               | `репозиторій`                   |
| `guidance`   | `підказки`              | `рекомендації`  | `порада`                        |
| `locale`     | `регіональні параметри` | `локаль`        | —                               |
| `fallback`   | `резервний`             | `запасний`      | `типовий` when meaning fallback |

### Vietnamese (`vi`)

Address the reader as `bạn`, the established neutral-friendly second person in
software localization. Avoid gendered pronouns and honorific kinship terms. Use
the imperative for instructions.

Technical writing retains some English loans with no diacritics added. Keep
identifiers in Latin script. `Miền` also means a region or a DNS domain;
`thao tác` is an operation, not a command.

| title        | preferred             | allowed      | forbidden                        |
| ------------ | --------------------- | ------------ | -------------------------------- |
| `domain`     | `miền`                | `miền lệnh`  | `vùng` for the CLI sense         |
| `operation`  | `thao tác`            | `hoạt động`  | `lệnh` for an operation          |
| `command`    | `lệnh`                | —            | `thao tác`                       |
| `symbol`     | `ký hiệu`             | `biểu tượng` | —                                |
| `definition` | `định nghĩa`          | —            | `khai báo`                       |
| `daemon`     | `dịch vụ nền`         | `daemon`     | `máy chủ`                        |
| `workspace`  | `không gian làm việc` | —            | `kho lưu trữ`                    |
| `guidance`   | `hướng dẫn`           | `chỉ dẫn`    | `lời khuyên`                     |
| `locale`     | `cài đặt ngôn ngữ`    | `locale`     | —                                |
| `fallback`   | `dự phòng`            | `thay thế`   | `mặc định` when meaning fallback |

### Chinese, Simplified (`zh-Hans`)

Address the reader as `你`, the modern Microsoft voice. Omit the pronoun when
the meaning stays clear, because Chinese tolerates pronoun drop. Do not use the
formal `您`. Use full-width punctuation in prose.

Most identifiers stay in Latin script. Translate genuinely technical nouns that
have an established Chinese term rather than borrowing English. `命令` is a
command; `操作` is an operation.

| title        | preferred  | allowed    | forbidden                      |
| ------------ | ---------- | ---------- | ------------------------------ |
| `domain`     | `域`       | `领域`     | `范围` for the CLI sense       |
| `operation`  | `操作`     | —          | `命令` for an operation        |
| `command`    | `命令`     | —          | `操作`                         |
| `symbol`     | `符号`     | —          | —                              |
| `definition` | `定义`     | —          | `声明`                         |
| `daemon`     | `守护进程` | `后台服务` | `服务器`                       |
| `workspace`  | `工作区`   | —          | `仓库`                         |
| `guidance`   | `指引`     | `指导`     | `建议`                         |
| `locale`     | `区域设置` | `语言设置` | —                              |
| `fallback`   | `回退`     | `后备`     | `默认值` when meaning fallback |

### Chinese, Traditional (`zh-Hant`)

Target the Taiwan software register. Address the reader with the polite `您`
throughout. Use full-width punctuation in prose and Taiwan's technical
vocabulary, such as `程式碼`, `檔案`, and `資訊`.

Core concepts take Han-script calques rather than English loans. Keep
identifiers in Latin script. `領域` is the command domain; `網域` is a DNS
domain and is not a synonym here.

| title        | preferred  | allowed    | forbidden                      |
| ------------ | ---------- | ---------- | ------------------------------ |
| `domain`     | `領域`     | —          | `網域` for the CLI sense       |
| `operation`  | `操作`     | —          | `命令` for an operation        |
| `command`    | `命令`     | —          | `操作`                         |
| `symbol`     | `符號`     | —          | —                              |
| `definition` | `定義`     | —          | `宣告`                         |
| `daemon`     | `常駐程式` | `背景服務` | `伺服器`                       |
| `workspace`  | `工作區`   | —          | `儲存庫`                       |
| `guidance`   | `指引`     | `指導`     | `建議`                         |
| `locale`     | `地區設定` | `語言設定` | —                              |
| `fallback`   | `後備`     | `回復`     | `預設值` when meaning fallback |

## Maintenance

A terminology change is a reviewed change, not an edit in passing.

1. Propose the change with evidence: the affected messages, the reason the
   current form is wrong or ambiguous, and a primary reference or a recorded
   reviewer decision.
2. Check whether the term is also a source-term record. A change to a source
   concept affects every locale table and every catalogue.
3. Update the locale table and the catalogues that use the term together. The
   catalogue test reports missing IDs and placeables, not terminology drift;
   review the affected message families by hand.
4. Keep invariants out of locale tables. If a proposal would translate a
   product name, command token, flag, or message ID, it is out of scope.
5. Record the review performed. A form without evidence stays a proposal
   outside the normative table.

Do not rewrite catalogues under a documentation-only request. Do not add a term
to the glossary merely to make a translation check pass; fix the catalogue
instead. When a required term is genuinely unresolved, leave the locale section
in place, mark the gap as an open decision in prose, and keep the unapproved
form out of the `preferred` column.

The `en-US` source catalogue and the locale catalogues are the operational
authority for the text that ships. This glossary is the terminology authority
that explains those choices and keeps the next translator consistent.
