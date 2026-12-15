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
