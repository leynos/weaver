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
