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
