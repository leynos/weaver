# Weaver CLI message catalogue for Scottish Gaelic (gd).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Bloc taic nan gairm lom a chithear nuair a thèid weaver a ruith gun argamaidean.
weaver-bare-help-command-domain-required = feumar raon na h-àithne a thoirt seachad
weaver-bare-help-usage = Cleachdadh: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Raointean:
weaver-bare-help-domain-observe = observe   Lorg structar a' chòid agus na dàimhean aige
weaver-bare-help-domain-act = act       Dèan atharrachaidhean air a' chòd
weaver-bare-help-domain-verify = verify    Dearbh ceartachd a' chòid
weaver-bare-help-pointer = Ruith 'weaver --help' airson barrachd fiosrachaidh.

# Stiùireadh raoin aig a' cheartachadh ro-làimh airson raointean neo-aithnichte no gnìomhan a tha a dhìth.
weaver-domain-guidance-missing-operation-error = tha gnìomh a dhìth airson an raoin '{$domain}'
weaver-domain-guidance-unknown-domain-error = raon neo-aithnichte '{$domain}'
weaver-domain-guidance-available-operations = Gnìomhan a tha rim faighinn:
weaver-domain-guidance-valid-domains = Raointean dligheach: {$domains}
weaver-domain-guidance-did-you-mean-domain = An robh thu a' ciallachadh '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Ruith 'weaver {$domain} {$hint_operation} --help' airson mion-fhiosrachadh mun ghnìomh.
weaver-domain-guidance-help-hint-unknown-domain = Ruith 'weaver {$hint_domain} {$hint_operation} --help' airson mion-fhiosrachadh mun ghnìomh.

# Meata-dàta àithne ath-chuairteach a chleachdas an taic agus reatadh duilleag an leabhair-làimhe.
weaver-command-root = Inneal eòlais chòd semantach airson còd a lorg, atharrachadh agus dearbhadh
weaver-command-definitions = Lorg mìneachaidhean shamhlaidean
weaver-command-definitions-get = Tillidh e àite a' mhìneachaidh airson suidheachadh sa chòd tùsail
weaver-command-definitions-get-uri = URI an sgrìobhainn anns a bheil suidheachadh an iomraidh
weaver-command-definitions-get-position = An suidheachadh line:column (le clàr-amais bho 1) a tha ri fhuasgladh
weaver-command-daemon = Ruithidh e àithnean cearcall-beatha an daemon
weaver-command-daemon-start = Tòisichidh e an daemon agus fanaidh e gus a bheil e deiseil
weaver-command-daemon-stop = Stadidh e an daemon gu socair
weaver-command-daemon-status = Clò-bhuailidh e fiosrachadh slàinte an daemon
weaver-command-domain-operation = Cuiridh e seann raon agus seann ghnìomh chun an daemon
weaver-command-domain-observe = Lorg structar a' chòid agus na dàimhean aige
weaver-command-domain-act = Dèan atharrachaidhean air a' chòd
weaver-command-domain-verify = Dearbh ceartachd a' chòid
weaver-doc-heading-name = AINM
weaver-doc-heading-synopsis = GEÀRR-CHUNNTAS
weaver-doc-heading-description = TUAIRISGEADH
weaver-doc-heading-options = ROGAINNEAN
weaver-doc-heading-environment = ÀRAINNEACHD
weaver-doc-heading-files = FAIDHLEAN
weaver-doc-heading-precedence = PRÌOMHACHD
weaver-doc-heading-exit-status = INBHE FÀGAIL
weaver-doc-heading-examples = EISIMPLEIREAN
weaver-doc-heading-see-also = FAIC MAR AN CEUDNA
weaver-doc-heading-commands = ÀITHNEAN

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
