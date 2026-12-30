# Weaver CLI message catalogue for Polish (pl).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Blok pomocy dla wywołania bez argumentów wyświetlany, gdy weaver jest uruchamiany bez argumentów.
weaver-bare-help-command-domain-required = należy podać domenę polecenia
weaver-bare-help-usage = Użycie: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domeny:
weaver-bare-help-domain-observe = observe   Odpytywanie struktury kodu i relacji
weaver-bare-help-domain-act = act       Wprowadzanie zmian w kodzie
weaver-bare-help-domain-verify = verify    Sprawdzanie poprawności kodu
weaver-bare-help-pointer = Uruchom 'weaver --help', aby uzyskać więcej informacji.

# Wskazówki dotyczące domeny w kontroli wstępnej dla nieznanych domen lub brakujących operacji.
weaver-domain-guidance-missing-operation-error = dla domeny '{$domain}' wymagana jest operacja
weaver-domain-guidance-unknown-domain-error = nieznana domena '{$domain}'
weaver-domain-guidance-available-operations = Dostępne operacje:
weaver-domain-guidance-valid-domains = Prawidłowe domeny: {$domains}
weaver-domain-guidance-did-you-mean-domain = Czy chodziło o '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Uruchom 'weaver {$domain} {$hint_operation} --help', aby uzyskać szczegóły operacji.
weaver-domain-guidance-help-hint-unknown-domain = Uruchom 'weaver {$hint_domain} {$hint_operation} --help', aby uzyskać szczegóły operacji.

# Rekurencyjne metadane poleceń używane przez pomoc i renderowanie strony podręcznika.
weaver-command-root = Narzędzie semantycznej inteligencji kodu do odpytywania, modyfikowania i sprawdzania kodu
weaver-command-definitions = Odpytywanie definicji symboli
weaver-command-definitions-get = Zwraca lokalizację definicji dla pozycji w kodzie źródłowym
weaver-command-definitions-get-uri = URI dokumentu zawierającego pozycję odwołania
weaver-command-definitions-get-position = Pozycja line:column (indeksowana od 1) do rozwiązania
weaver-command-daemon = Uruchamia polecenia cyklu życia demona
weaver-command-daemon-start = Uruchamia demona i czeka na gotowość
weaver-command-daemon-stop = Zatrzymuje demona w kontrolowany sposób
weaver-command-daemon-status = Wyświetla informacje o stanie demona
weaver-command-domain-operation = Przekazuje starszą domenę i operację do demona
weaver-command-domain-observe = Odpytywanie struktury kodu i relacji
weaver-command-domain-act = Wprowadzanie zmian w kodzie
weaver-command-domain-verify = Sprawdzanie poprawności kodu
weaver-doc-heading-name = NAZWA
weaver-doc-heading-synopsis = SKŁADNIA
weaver-doc-heading-description = OPIS
weaver-doc-heading-options = OPCJE
weaver-doc-heading-environment = ŚRODOWISKO
weaver-doc-heading-files = PLIKI
weaver-doc-heading-precedence = PIERWSZEŃSTWO
weaver-doc-heading-exit-status = STAN WYJŚCIA
weaver-doc-heading-examples = PRZYKŁADY
weaver-doc-heading-see-also = ZOBACZ TAKŻE
weaver-doc-heading-commands = POLECENIA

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
