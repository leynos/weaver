# Weaver CLI message catalogue for Finnish (fi).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Tyhjän kutsun ohjelohko, joka näytetään, kun weaver suoritetaan ilman argumentteja.
weaver-bare-help-command-domain-required = komentotoimialue on annettava
weaver-bare-help-usage = Käyttö: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Toimialueet:
weaver-bare-help-domain-observe = observe   Kysy koodin rakenteesta ja suhteista
weaver-bare-help-domain-act = act       Tee koodimuutoksia
weaver-bare-help-domain-verify = verify    Vahvista koodin oikeellisuus
weaver-bare-help-pointer = Aja 'weaver --help' saadaksesi lisätietoja.

# Toimialueen ohjeet esitarkistuksessa tuntemattomille toimialueille tai puuttuville toiminnoille.
weaver-domain-guidance-missing-operation-error = toimialueelle '{$domain}' vaaditaan toiminto
weaver-domain-guidance-unknown-domain-error = tuntematon toimialue '{$domain}'
weaver-domain-guidance-available-operations = Saatavilla olevat toiminnot:
weaver-domain-guidance-valid-domains = Kelvolliset toimialueet: {$domains}
weaver-domain-guidance-did-you-mean-domain = Tarkoititko toimialuetta '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Aja 'weaver {$domain} {$hint_operation} --help' saadaksesi toiminnon tiedot.
weaver-domain-guidance-help-hint-unknown-domain = Aja 'weaver {$hint_domain} {$hint_operation} --help' saadaksesi toiminnon tiedot.

# Toistuvat komentometatiedot, joita ohje ja käsikirjasivun renderöinti käyttävät.
weaver-command-root = Semanttisen koodiälyn työkalu koodin kyselyyn, muuttamiseen ja vahvistamiseen
weaver-command-definitions = Kysy symbolien määritelmiä
weaver-command-definitions-get = Palauttaa määritelmän sijainnin lähdekoodin sijainnille
weaver-command-definitions-get-uri = Viitesijainnin sisältävän asiakirjan URI
weaver-command-definitions-get-position = Ratkaistava line:column-sijainti (1-pohjainen)
weaver-command-daemon = Suorittaa taustapalvelun elinkaarikomentoja
weaver-command-daemon-start = Käynnistää taustapalvelun ja odottaa valmiutta
weaver-command-daemon-stop = Pysäyttää taustapalvelun hallitusti
weaver-command-daemon-status = Tulostaa taustapalvelun kuntoa koskevat tiedot
weaver-command-domain-operation = Välittää vanhentuneen toimialueen ja toiminnon taustapalvelulle
weaver-command-domain-observe = Kysy koodin rakenteesta ja suhteista
weaver-command-domain-act = Tee koodimuutoksia
weaver-command-domain-verify = Vahvista koodin oikeellisuus
weaver-doc-heading-name = NIMI
weaver-doc-heading-synopsis = YHTEENVETO
weaver-doc-heading-description = KUVAUS
weaver-doc-heading-options = VALITSIMET
weaver-doc-heading-environment = YMPÄRISTÖ
weaver-doc-heading-files = TIEDOSTOT
weaver-doc-heading-precedence = ENSISIJAISUUS
weaver-doc-heading-exit-status = POISTUMISTILA
weaver-doc-heading-examples = ESIMERKIT
weaver-doc-heading-see-also = KATSO MYÖS
weaver-doc-heading-commands = KOMENNOT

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
