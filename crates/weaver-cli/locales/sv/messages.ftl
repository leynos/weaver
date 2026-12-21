# Weaver CLI message catalogue for Swedish (sv).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Hjälpblock för bart anrop som visas när weaver körs utan argument.
weaver-bare-help-command-domain-required = kommandodomänen måste anges
weaver-bare-help-usage = Användning: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domäner:
weaver-bare-help-domain-observe = observe   Fråga efter kodstruktur och relationer
weaver-bare-help-domain-act = act       Utför kodändringar
weaver-bare-help-domain-verify = verify    Validera kodens korrekthet
weaver-bare-help-pointer = Kör 'weaver --help' för mer information.

# Domänvägledning i förkontrollen för okända domäner eller saknade åtgärder.
weaver-domain-guidance-missing-operation-error = en åtgärd krävs för domänen '{$domain}'
weaver-domain-guidance-unknown-domain-error = okänd domän '{$domain}'
weaver-domain-guidance-available-operations = Tillgängliga åtgärder:
weaver-domain-guidance-valid-domains = Giltiga domäner: {$domains}
weaver-domain-guidance-did-you-mean-domain = Menade du '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Kör 'weaver {$domain} {$hint_operation} --help' för information om åtgärden.
weaver-domain-guidance-help-hint-unknown-domain = Kör 'weaver {$hint_domain} {$hint_operation} --help' för information om åtgärden.

# Rekursiva kommandometadata som används av hjälpen och renderingen av manualsidan.
weaver-command-root = Verktyg för semantisk kodintelligens för att fråga efter, ändra och validera kod
weaver-command-definitions = Fråga efter symboldefinitioner
weaver-command-definitions-get = Returnerar definitionsplatsen för en källkodsposition
weaver-command-definitions-get-uri = Dokument-URI:n som innehåller referenspositionen
weaver-command-definitions-get-position = Positionen line:column (1-indexerad) som ska lösas
weaver-command-daemon = Kör livscykelkommandon för demonen
weaver-command-daemon-start = Startar demonen och väntar på att den ska vara redo
weaver-command-daemon-stop = Stoppar demonen kontrollerat
weaver-command-daemon-status = Skriver ut information om demonens hälsa
weaver-command-domain-operation = Vidarebefordrar en äldre domän och åtgärd till demonen
weaver-command-domain-observe = Fråga efter kodstruktur och relationer
weaver-command-domain-act = Utför kodändringar
weaver-command-domain-verify = Validera kodens korrekthet
weaver-doc-heading-name = NAMN
weaver-doc-heading-synopsis = SYNOPSIS
weaver-doc-heading-description = BESKRIVNING
weaver-doc-heading-options = ALTERNATIV
weaver-doc-heading-environment = MILJÖ
weaver-doc-heading-files = FILER
weaver-doc-heading-precedence = PRIORITET
weaver-doc-heading-exit-status = AVSLUTNINGSSTATUS
weaver-doc-heading-examples = EXEMPEL
weaver-doc-heading-see-also = SE ÄVEN
weaver-doc-heading-commands = KOMMANDON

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
