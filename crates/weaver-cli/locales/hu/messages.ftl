# Weaver CLI message catalogue for Hungarian (hu).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# A csupasz hívás súgóblokkja, amely akkor jelenik meg, amikor a weaver argumentumok nélkül fut.
weaver-bare-help-command-domain-required = meg kell adni a parancstartományt
weaver-bare-help-usage = Használat: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Tartományok:
weaver-bare-help-domain-observe = observe   Kódstruktúra és kapcsolatok lekérdezése
weaver-bare-help-domain-act = act       Kódmódosítások végrehajtása
weaver-bare-help-domain-verify = verify    A kód helyességének ellenőrzése
weaver-bare-help-pointer = További információért futtassa a 'weaver --help' parancsot.

# Tartományi útmutatás az előzetes ellenőrzésben ismeretlen tartományokhoz vagy hiányzó műveletekhez.
weaver-domain-guidance-missing-operation-error = a(z) '{$domain}' tartományhoz művelet szükséges
weaver-domain-guidance-unknown-domain-error = ismeretlen tartomány: '{$domain}'
weaver-domain-guidance-available-operations = Elérhető műveletek:
weaver-domain-guidance-valid-domains = Érvényes tartományok: {$domains}
weaver-domain-guidance-did-you-mean-domain = A(z) '{$suggested_domain}' tartományra gondolt?
weaver-domain-guidance-help-hint = A művelet részleteiért futtassa a 'weaver {$domain} {$hint_operation} --help' parancsot.
weaver-domain-guidance-help-hint-unknown-domain = A művelet részleteiért futtassa a 'weaver {$hint_domain} {$hint_operation} --help' parancsot.

# Rekurzív parancs-metaadatok, amelyeket a súgó és a kézikönyvoldal renderelése használ.
weaver-command-root = Szemantikus kódintelligencia-eszköz kód lekérdezéséhez, módosításához és ellenőrzéséhez
weaver-command-definitions = Szimbólumdefiníciók lekérdezése
weaver-command-definitions-get = Visszaadja a definíció helyét egy forráskód-pozícióhoz
weaver-command-definitions-get-uri = A hivatkozási pozíciót tartalmazó dokumentum URI-ja
weaver-command-definitions-get-position = A feloldandó line:column pozíció (1-alapú)
weaver-command-daemon = A démon életciklus-parancsait futtatja
weaver-command-daemon-start = Elindítja a démont, és megvárja, hogy készen álljon
weaver-command-daemon-stop = Szabályosan leállítja a démont
weaver-command-daemon-status = Kinyomtatja a démon állapotára vonatkozó információkat
weaver-command-domain-operation = Egy örökölt tartományt és műveletet ad át a démonnak
weaver-command-domain-observe = Kódstruktúra és kapcsolatok lekérdezése
weaver-command-domain-act = Kódmódosítások végrehajtása
weaver-command-domain-verify = A kód helyességének ellenőrzése
weaver-doc-heading-name = NÉV
weaver-doc-heading-synopsis = SZINOPSZIS
weaver-doc-heading-description = LEÍRÁS
weaver-doc-heading-options = BEÁLLÍTÁSOK
weaver-doc-heading-environment = KÖRNYEZET
weaver-doc-heading-files = FÁJLOK
weaver-doc-heading-precedence = ELSŐBBSÉG
weaver-doc-heading-exit-status = KILÉPÉSI ÁLLAPOT
weaver-doc-heading-examples = PÉLDÁK
weaver-doc-heading-see-also = LÁSD MÉG
weaver-doc-heading-commands = PARANCSOK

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
