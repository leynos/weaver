# Weaver CLI message catalogue for Czech (cs).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Blok nápovědy při holém vyvolání, který se zobrazí při spuštění weaver bez argumentů.
weaver-bare-help-command-domain-required = doména příkazu musí být zadána
weaver-bare-help-usage = Použití: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domény:
weaver-bare-help-domain-observe = observe   Dotazování na strukturu kódu a vztahy
weaver-bare-help-domain-act = act       Provádění úprav kódu
weaver-bare-help-domain-verify = verify    Ověřování správnosti kódu
weaver-bare-help-pointer = Spusťte 'weaver --help' pro další informace.

# Pokyny k doméně při předběžné kontrole pro neznámé domény nebo chybějící operace.
weaver-domain-guidance-missing-operation-error = pro doménu '{$domain}' je vyžadována operace
weaver-domain-guidance-unknown-domain-error = neznámá doména '{$domain}'
weaver-domain-guidance-available-operations = Dostupné operace:
weaver-domain-guidance-valid-domains = Platné domény: {$domains}
weaver-domain-guidance-did-you-mean-domain = Mysleli jste '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Podrobnosti o operaci zobrazíte příkazem 'weaver {$domain} {$hint_operation} --help'.
weaver-domain-guidance-help-hint-unknown-domain = Podrobnosti o operaci zobrazíte příkazem 'weaver {$hint_domain} {$hint_operation} --help'.

# Rekurzivní metadata příkazů spotřebovávaná nápovědou a vykreslováním manuálové stránky.
weaver-command-root = Nástroj pro sémantickou inteligenci kódu pro dotazování, úpravy a ověřování kódu
weaver-command-definitions = Dotazování na definice symbolů
weaver-command-definitions-get = Vrací umístění definice pro pozici ve zdrojovém kódu
weaver-command-definitions-get-uri = URI dokumentu obsahujícího pozici odkazu
weaver-command-definitions-get-position = Pozice line:column indexovaná od 1, kterou chcete vyřešit
weaver-command-daemon = Spouští příkazy životního cyklu démona
weaver-command-daemon-start = Spustí démona a čeká na připravenost
weaver-command-daemon-stop = Zastaví démona elegantně
weaver-command-daemon-status = Vypíše informace o stavu démona
weaver-command-domain-operation = Předá zastaralou doménu a operaci démonovi
weaver-command-domain-observe = Dotazování na strukturu kódu a vztahy
weaver-command-domain-act = Provádění úprav kódu
weaver-command-domain-verify = Ověřování správnosti kódu
weaver-doc-heading-name = NÁZEV
weaver-doc-heading-synopsis = PŘEHLED
weaver-doc-heading-description = POPIS
weaver-doc-heading-options = VOLBY
weaver-doc-heading-environment = PROSTŘEDÍ
weaver-doc-heading-files = SOUBORY
weaver-doc-heading-precedence = PŘEDNOST
weaver-doc-heading-exit-status = STAV UKONČENÍ
weaver-doc-heading-examples = PŘÍKLADY
weaver-doc-heading-see-also = VIZ TAKÉ
weaver-doc-heading-commands = PŘÍKAZY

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
