# Weaver CLI message catalogue for Dutch (nl).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Helpblok bij een kale aanroep dat wordt getoond wanneer weaver zonder argumenten wordt uitgevoerd.
weaver-bare-help-command-domain-required = het opdrachtdomein moet worden opgegeven
weaver-bare-help-usage = Gebruik: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domeinen:
weaver-bare-help-domain-observe = observe   Codestructuur en relaties opvragen
weaver-bare-help-domain-act = act       Codewijzigingen aanbrengen
weaver-bare-help-domain-verify = verify    De juistheid van de code valideren
weaver-bare-help-pointer = Voer 'weaver --help' uit voor meer informatie.

# Domeinrichtlijnen in de voorafgaande controle voor onbekende domeinen of ontbrekende bewerkingen.
weaver-domain-guidance-missing-operation-error = voor domein '{$domain}' is een bewerking vereist
weaver-domain-guidance-unknown-domain-error = onbekend domein '{$domain}'
weaver-domain-guidance-available-operations = Beschikbare bewerkingen:
weaver-domain-guidance-valid-domains = Geldige domeinen: {$domains}
weaver-domain-guidance-did-you-mean-domain = Bedoelde u '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Voer 'weaver {$domain} {$hint_operation} --help' uit voor details over de bewerking.
weaver-domain-guidance-help-hint-unknown-domain = Voer 'weaver {$hint_domain} {$hint_operation} --help' uit voor details over de bewerking.

# Recursieve opdrachtmetadata die door de help en het renderen van de manpagina worden gebruikt.
weaver-command-root = Hulpmiddel voor semantische code-intelligentie om code op te vragen, te wijzigen en te valideren
weaver-command-definitions = Symbooldefinities opvragen
weaver-command-definitions-get = Retourneert de definitielocatie voor een positie in de broncode
weaver-command-definitions-get-uri = De document-URI die de referentiepositie bevat
weaver-command-definitions-get-position = De line:column-positie (1-geïndexeerd) die moet worden opgelost
weaver-command-daemon = Voert levenscyclusopdrachten voor de daemon uit
weaver-command-daemon-start = Start de daemon en wacht tot deze gereed is
weaver-command-daemon-stop = Stopt de daemon op een gecontroleerde manier
weaver-command-daemon-status = Drukt informatie over de status van de daemon af
weaver-command-domain-operation = Geeft een verouderd domein en een verouderde bewerking door aan de daemon
weaver-command-domain-observe = Codestructuur en relaties opvragen
weaver-command-domain-act = Codewijzigingen aanbrengen
weaver-command-domain-verify = De juistheid van de code valideren
weaver-doc-heading-name = NAAM
weaver-doc-heading-synopsis = SYNOPSIS
weaver-doc-heading-description = BESCHRIJVING
weaver-doc-heading-options = OPTIES
weaver-doc-heading-environment = OMGEVING
weaver-doc-heading-files = BESTANDEN
weaver-doc-heading-precedence = VOORRANG
weaver-doc-heading-exit-status = AFSLUITSTATUS
weaver-doc-heading-examples = VOORBEELDEN
weaver-doc-heading-see-also = ZIE OOK
weaver-doc-heading-commands = OPDRACHTEN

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
