# Weaver CLI message catalogue for German (de).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Hilfe block bei leerem Aufruf, der angezeigt wird, wenn weaver ohne Argumente ausgeführt wird.
weaver-bare-help-command-domain-required = Befehlsdomäne muss angegeben werden
weaver-bare-help-usage = Verwendung: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domänen:
weaver-bare-help-domain-observe = observe   Codestruktur und Beziehungen abfragen
weaver-bare-help-domain-act = act       Codeänderungen vornehmen
weaver-bare-help-domain-verify = verify    Codekorrektheit überprüfen
weaver-bare-help-pointer = Führen Sie 'weaver --help' aus, um weitere Informationen zu erhalten.

# Domänenhinweise in der Vorabprüfung für unbekannte Domänen oder fehlende Operationen.
weaver-domain-guidance-missing-operation-error = für Domäne '{$domain}' ist eine Operation erforderlich
weaver-domain-guidance-unknown-domain-error = unbekannte Domäne '{$domain}'
weaver-domain-guidance-available-operations = Verfügbare Operationen:
weaver-domain-guidance-valid-domains = Gültige Domänen: {$domains}
weaver-domain-guidance-did-you-mean-domain = Meinten Sie '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Führen Sie 'weaver {$domain} {$hint_operation} --help' aus, um Details zur Operation zu erhalten.
weaver-domain-guidance-help-hint-unknown-domain = Führen Sie 'weaver {$hint_domain} {$hint_operation} --help' aus, um Details zur Operation zu erhalten.

# Rekursive Befehlmetadaten, die von der Hilfe und der Handbuchseitendarstellung verwendet werden.
weaver-command-root = Werkzeug für semantische Codeintelligenz zum Abfragen, Ändern und Überprüfen von Code
weaver-command-definitions = Symboldefinitionen abfragen
weaver-command-definitions-get = Gibt den Definitionsort für eine Quellposition zurück
weaver-command-definitions-get-uri = Die Dokument-URI, die die Referenzposition enthält
weaver-command-definitions-get-position = Die 1-basierte Position line:column, die aufgelöst werden soll
weaver-command-daemon = Führt Lebenszyklusbefehle für den Daemon aus
weaver-command-daemon-start = Startet den Daemon und wartet auf Bereitschaft
weaver-command-daemon-stop = Beendet den Daemon ordnungsgemäß
weaver-command-daemon-status = Gibt Informationen zum Zustand des Daemons aus
weaver-command-domain-operation = Übergibt eine veraltete Domäne und Operation an den Daemon
weaver-command-domain-observe = Codestruktur und Beziehungen abfragen
weaver-command-domain-act = Codeänderungen vornehmen
weaver-command-domain-verify = Codekorrektheit überprüfen
weaver-doc-heading-name = NAME
weaver-doc-heading-synopsis = ÜBERSICHT
weaver-doc-heading-description = BESCHREIBUNG
weaver-doc-heading-options = OPTIONEN
weaver-doc-heading-environment = UMGEBUNG
weaver-doc-heading-files = DATEIEN
weaver-doc-heading-precedence = RANGFOLGE
weaver-doc-heading-exit-status = EXIT-STATUS
weaver-doc-heading-examples = BEISPIELE
weaver-doc-heading-see-also = SIEHE AUCH
weaver-doc-heading-commands = BEFEHLE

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
