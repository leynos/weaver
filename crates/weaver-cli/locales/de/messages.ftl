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
