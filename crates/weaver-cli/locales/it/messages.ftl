# Weaver CLI message catalogue for Italian (it).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Blocco della guida per l'invocazione nuda visualizzato quando weaver viene eseguito senza argomenti.
weaver-bare-help-command-domain-required = è necessario fornire un dominio del comando
weaver-bare-help-usage = Utilizzo: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domini:
weaver-bare-help-domain-observe = observe   Interroga la struttura e le relazioni del codice
weaver-bare-help-domain-act = act       Apporta modifiche al codice
weaver-bare-help-domain-verify = verify    Convalida la correttezza del codice
weaver-bare-help-pointer = Eseguire 'weaver --help' per ulteriori informazioni.

# Indicazioni sul dominio nella verifica preliminare per domini sconosciuti o operazioni mancanti.
weaver-domain-guidance-missing-operation-error = è richiesta un'operazione per il dominio '{$domain}'
weaver-domain-guidance-unknown-domain-error = dominio sconosciuto '{$domain}'
weaver-domain-guidance-available-operations = Operazioni disponibili:
weaver-domain-guidance-valid-domains = Domini validi: {$domains}
weaver-domain-guidance-did-you-mean-domain = Si intendeva '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Eseguire 'weaver {$domain} {$hint_operation} --help' per i dettagli dell'operazione.
weaver-domain-guidance-help-hint-unknown-domain = Eseguire 'weaver {$hint_domain} {$hint_operation} --help' per i dettagli dell'operazione.

# Metadati ricorsivi dei comandi usati dalla guida e dal rendering della pagina di manuale.
weaver-command-root = Strumento di intelligenza semantica del codice per interrogare, modificare e convalidare il codice
weaver-command-definitions = Interroga le definizioni dei simboli
weaver-command-definitions-get = Restituisce la posizione della definizione per una posizione nel codice sorgente
weaver-command-definitions-get-uri = L'URI del documento che contiene la posizione di riferimento
weaver-command-definitions-get-position = La posizione line:column (indicizzata da 1) da risolvere
weaver-command-daemon = Esegue i comandi del ciclo di vita del demone
weaver-command-daemon-start = Avvia il demone e attende che sia pronto
weaver-command-daemon-stop = Arresta il demone in modo ordinato
weaver-command-daemon-status = Stampa le informazioni sullo stato del demone
weaver-command-domain-operation = Passa un dominio e un'operazione legacy al demone
weaver-command-domain-observe = Interroga la struttura e le relazioni del codice
weaver-command-domain-act = Apporta modifiche al codice
weaver-command-domain-verify = Convalida la correttezza del codice
weaver-doc-heading-name = NOME
weaver-doc-heading-synopsis = SINTASSI
weaver-doc-heading-description = DESCRIZIONE
weaver-doc-heading-options = OPZIONI
weaver-doc-heading-environment = AMBIENTE
weaver-doc-heading-files = FILE
weaver-doc-heading-precedence = PRECEDENZA
weaver-doc-heading-exit-status = STATO DI USCITA
weaver-doc-heading-examples = ESEMPI
weaver-doc-heading-see-also = VEDI ANCHE
weaver-doc-heading-commands = COMANDI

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
