# Weaver CLI message catalogue for Norwegian Bokmål (nb).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Hjelpeblokk for bart kall som vises når weaver kjøres uten argumenter.
weaver-bare-help-command-domain-required = kommandodomenet må angis
weaver-bare-help-usage = Bruk: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domener:
weaver-bare-help-domain-observe = observe   Spør etter kodestruktur og relasjoner
weaver-bare-help-domain-act = act       Utfør kodeendringer
weaver-bare-help-domain-verify = verify    Valider kodens korrekthet
weaver-bare-help-pointer = Kjør 'weaver --help' for mer informasjon.

# Domeneveiledning i forhåndssjekken for ukjente domener eller manglende operasjoner.
weaver-domain-guidance-missing-operation-error = det kreves en operasjon for domenet '{$domain}'
weaver-domain-guidance-unknown-domain-error = ukjent domene '{$domain}'
weaver-domain-guidance-available-operations = Tilgjengelige operasjoner:
weaver-domain-guidance-valid-domains = Gyldige domener: {$domains}
weaver-domain-guidance-did-you-mean-domain = Mente du '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Kjør 'weaver {$domain} {$hint_operation} --help' for detaljer om operasjonen.
weaver-domain-guidance-help-hint-unknown-domain = Kjør 'weaver {$hint_domain} {$hint_operation} --help' for detaljer om operasjonen.

# Rekursive kommandometadata som brukes av hjelp og gjengivelse av manualsiden.
weaver-command-root = Verktøy for semantisk kodeintelligens for å spørre etter, endre og validere kode
weaver-command-definitions = Spør etter symboldefinisjoner
weaver-command-definitions-get = Returnerer definisjonsplasseringen for en kildekodeposisjon
weaver-command-definitions-get-uri = Dokument-URI-en som inneholder referanseposisjonen
weaver-command-definitions-get-position = Posisjonen line:column (1-indeksert) som skal løses
weaver-command-daemon = Kjører livssykluskommandoer for demonen
weaver-command-daemon-start = Starter demonen og venter på at den er klar
weaver-command-daemon-stop = Stopper demonen på en kontrollert måte
weaver-command-daemon-status = Skriver ut informasjon om demonens tilstand
weaver-command-domain-operation = Videresender et eldre domene og en eldre operasjon til demonen
weaver-command-domain-observe = Spør etter kodestruktur og relasjoner
weaver-command-domain-act = Utfør kodeendringer
weaver-command-domain-verify = Valider kodens korrekthet
weaver-doc-heading-name = NAVN
weaver-doc-heading-synopsis = OVERSIKT
weaver-doc-heading-description = BESKRIVELSE
weaver-doc-heading-options = VALG
weaver-doc-heading-environment = MILJØ
weaver-doc-heading-files = FILER
weaver-doc-heading-precedence = PRIORITET
weaver-doc-heading-exit-status = AVSLUTNINGSSTATUS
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
