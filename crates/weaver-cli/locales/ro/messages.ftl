# Weaver CLI message catalogue for Romanian (ro).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Blocul de ajutor pentru invocarea simplă afișat când weaver este rulat fără argumente.
weaver-bare-help-command-domain-required = domeniul comenzii trebuie furnizat
weaver-bare-help-usage = Utilizare: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domenii:
weaver-bare-help-domain-observe = observe   Interogarea structurii și relațiilor codului
weaver-bare-help-domain-act = act       Efectuarea de modificări în cod
weaver-bare-help-domain-verify = verify    Validarea corectitudinii codului
weaver-bare-help-pointer = Rulați 'weaver --help' pentru mai multe informații.

# Îndrumări privind domeniul în verificarea prealabilă pentru domenii necunoscute sau operații lipsă.
weaver-domain-guidance-missing-operation-error = este necesară o operație pentru domeniul '{$domain}'
weaver-domain-guidance-unknown-domain-error = domeniu necunoscut '{$domain}'
weaver-domain-guidance-available-operations = Operații disponibile:
weaver-domain-guidance-valid-domains = Domenii valide: {$domains}
weaver-domain-guidance-did-you-mean-domain = Ați vrut să spuneți '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Rulați 'weaver {$domain} {$hint_operation} --help' pentru detalii despre operație.
weaver-domain-guidance-help-hint-unknown-domain = Rulați 'weaver {$hint_domain} {$hint_operation} --help' pentru detalii despre operație.

# Metadate recursive ale comenzilor folosite de ajutor și de redarea paginii de manual.
weaver-command-root = Instrument de inteligență semantică a codului pentru interogarea, modificarea și validarea codului
weaver-command-definitions = Interogarea definițiilor de simboluri
weaver-command-definitions-get = Returnează locația definiției pentru o poziție din codul sursă
weaver-command-definitions-get-uri = URI-ul documentului care conține poziția de referință
weaver-command-definitions-get-position = Poziția line:column (indexată de la 1) care trebuie rezolvată
weaver-command-daemon = Rulează comenzile de ciclu de viață ale serviciului
weaver-command-daemon-start = Pornește serviciul și așteaptă să fie gata
weaver-command-daemon-stop = Oprește serviciul în mod ordonat
weaver-command-daemon-status = Afișează informații despre starea serviciului
weaver-command-domain-operation = Transmite serviciului un domeniu și o operație vechi
weaver-command-domain-observe = Interogarea structurii și relațiilor codului
weaver-command-domain-act = Efectuarea de modificări în cod
weaver-command-domain-verify = Validarea corectitudinii codului
weaver-doc-heading-name = NUME
weaver-doc-heading-synopsis = SINOPSIS
weaver-doc-heading-description = DESCRIERE
weaver-doc-heading-options = OPȚIUNI
weaver-doc-heading-environment = MEDIU
weaver-doc-heading-files = FIȘIERE
weaver-doc-heading-precedence = PRECEDENȚĂ
weaver-doc-heading-exit-status = STARE DE IEȘIRE
weaver-doc-heading-examples = EXEMPLE
weaver-doc-heading-see-also = CONSULTAȚI ȘI
weaver-doc-heading-commands = COMENZI
