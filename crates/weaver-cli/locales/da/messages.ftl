# Weaver CLI message catalogue for Danish (da).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Hjælpeblok ved bart påkald, der vises, når weaver køres uden argumenter.
weaver-bare-help-command-domain-required = kommandodomænet skal angives
weaver-bare-help-usage = Anvendelse: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domæner:
weaver-bare-help-domain-observe = observe   Forespørg om kodestruktur og relationer
weaver-bare-help-domain-act = act       Udfør kodeændringer
weaver-bare-help-domain-verify = verify    Validér kodens korrekthed
weaver-bare-help-pointer = Kør 'weaver --help' for at få flere oplysninger.

# Domænevejledning før konfiguration for ukendte domæner eller manglende handlinger.
weaver-domain-guidance-missing-operation-error = der kræves en handling for domænet '{$domain}'
weaver-domain-guidance-unknown-domain-error = ukendt domæne '{$domain}'
weaver-domain-guidance-available-operations = Tilgængelige handlinger:
weaver-domain-guidance-valid-domains = Gyldige domæner: {$domains}
weaver-domain-guidance-did-you-mean-domain = Mente du '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Kør 'weaver {$domain} {$hint_operation} --help' for at få oplysninger om handlingen.
weaver-domain-guidance-help-hint-unknown-domain = Kør 'weaver {$hint_domain} {$hint_operation} --help' for at få oplysninger om handlingen.

# Rekursive kommandometadata, der bruges af hjælp og gengivelse af manualsiden.
weaver-command-root = Værktøj til semantisk kodeintelligens til at forespørge om, ændre og validere kode
weaver-command-definitions = Forespørg om symboldefinitioner
weaver-command-definitions-get = Returnerer definitionsplaceringen for en kildekodeposition
weaver-command-definitions-get-uri = Dokument-URI'en, der indeholder referencepositionen
weaver-command-definitions-get-position = Positionen line:column (1-indekseret), der skal løses
weaver-command-daemon = Kører livscykluskommandoer for dæmonen
weaver-command-daemon-start = Starter dæmonen og venter på, at den er klar
weaver-command-daemon-stop = Stopper dæmonen kontrolleret
weaver-command-daemon-status = Udskriver oplysninger om dæmonens tilstand
weaver-command-domain-operation = Videresender et ældre domæne og en ældre handling til dæmonen
weaver-command-domain-observe = Forespørg om kodestruktur og relationer
weaver-command-domain-act = Udfør kodeændringer
weaver-command-domain-verify = Validér kodens korrekthed
weaver-doc-heading-name = NAVN
weaver-doc-heading-synopsis = OVERSIGT
weaver-doc-heading-description = BESKRIVELSE
weaver-doc-heading-options = VALGMULIGHEDER
weaver-doc-heading-environment = MILJØ
weaver-doc-heading-files = FILER
weaver-doc-heading-precedence = PRIORITERING
weaver-doc-heading-exit-status = AFSLUTNINGSSTATUS
weaver-doc-heading-examples = EKSEMPLER
weaver-doc-heading-see-also = SE OGSÅ
weaver-doc-heading-commands = KOMMANDOER

# Human renderer for `definitions get`.
# PENDING TRANSLATION: these values are carried in English so the catalogue
# contract (ID and placeable parity) holds. `PENDING_TRANSLATION` in
# tests/localization_catalogues.rs names them, so the right-to-left leading
# character rule and the copy-ratio ratchet skip them until they are
# translated. Translating a value means removing its ID from that list.
weaver-render-count-one = 1 definition
weaver-render-count-many = {$count} definitions
weaver-render-ordinal = Definition {$index} of {$count}
weaver-render-file-label = File:
weaver-render-line-label = Line:
weaver-render-column-label = Column:
weaver-render-target-marker = (definition)
weaver-render-source-line = Source line
weaver-render-none-found = No definitions found.
weaver-render-caret-label = definition
weaver-render-source-unreadable = the source file could not be read
weaver-render-source-not-utf8 = the source file is not valid UTF-8
weaver-render-source-too-large = the source file is larger than the renderer reads
weaver-render-source-not-regular = the source path is not a regular file
weaver-command-definitions-get-plain = Emit labelled plain text with no decoration, colour, or pager
weaver-render-table-number = No.
weaver-render-table-file = File
weaver-render-table-line = Line
weaver-render-table-column = Column
weaver-render-note-label = note:
weaver-render-source-line-out-of-range = the target line is outside the file
weaver-render-source-empty = the source file is empty
weaver-command-definitions-get-width = Fix the render width in terminal columns
weaver-command-definitions-get-color = When colour is used for human output: auto, always, or never

weaver-render-progress-waiting = Waiting for the daemon response...

weaver-command-definitions-get-no-pager = Disable the pager for human output
weaver-render-pager-not-started = Could not start the pager; wrote the output directly.
weaver-render-pager-failed = The pager exited abnormally; use --no-pager to write the output directly.
weaver-render-payload-malformed = Could not parse the definitions payload; showing its neutralized text.
