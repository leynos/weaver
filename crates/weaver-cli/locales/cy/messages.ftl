# Weaver CLI message catalogue for Welsh (cy).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Bloc cymorth galw noeth a ddangosir pan fydd weaver yn cael ei redeg heb ddadleuon.
weaver-bare-help-command-domain-required = rhaid darparu parth gorchymyn
weaver-bare-help-usage = Defnydd: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Parthau:
weaver-bare-help-domain-observe = observe   Holi strwythur a chysylltiadau'r cod
weaver-bare-help-domain-act = act       Gwneud addasiadau i'r cod
weaver-bare-help-domain-verify = verify    Dilysu cywirdeb y cod
weaver-bare-help-pointer = Rhedwch 'weaver --help' am ragor o wybodaeth.

# Canllaw parth cyn-gyflunio ar gyfer parthau anhysbys neu weithrediadau ar goll.
weaver-domain-guidance-missing-operation-error = mae angen gweithrediad ar gyfer y parth '{$domain}'
weaver-domain-guidance-unknown-domain-error = parth anhysbys '{$domain}'
weaver-domain-guidance-available-operations = Gweithrediadau ar gael:
weaver-domain-guidance-valid-domains = Parthau dilys: {$domains}
weaver-domain-guidance-did-you-mean-domain = A oeddech chi'n golygu '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Rhedwch 'weaver {$domain} {$hint_operation} --help' am fanylion y gweithrediad.
weaver-domain-guidance-help-hint-unknown-domain = Rhedwch 'weaver {$hint_domain} {$hint_operation} --help' am fanylion y gweithrediad.

# Metadata gorchmynion ailadroddus a ddefnyddir gan y cymorth a rendro tudalen llawlyfr.
weaver-command-root = Offeryn deallusrwydd cod semantig ar gyfer holi, addasu, a dilysu cod
weaver-command-definitions = Holi diffiniadau symbolau
weaver-command-definitions-get = Yn dychwelyd lleoliad y diffiniad ar gyfer safle yn y ffynhonnell
weaver-command-definitions-get-uri = URI y ddogfen sy'n cynnwys safle'r cyfeiriad
weaver-command-definitions-get-position = Y safle line:column (1-fynegai) i'w ddatrys
weaver-command-daemon = Yn rhedeg gorchmynion cylch bywyd y daemon
weaver-command-daemon-start = Yn cychwyn y daemon ac yn aros am barodrwydd
weaver-command-daemon-stop = Yn atal y daemon yn raslon
weaver-command-daemon-status = Yn argraffu gwybodaeth iechyd y daemon
weaver-command-domain-operation = Yn trosglwyddo parth a gweithrediad etifeddol i'r daemon
weaver-command-domain-observe = Holi strwythur a chysylltiadau'r cod
weaver-command-domain-act = Gwneud addasiadau i'r cod
weaver-command-domain-verify = Dilysu cywirdeb y cod
weaver-doc-heading-name = ENW
weaver-doc-heading-synopsis = CRYNODEB
weaver-doc-heading-description = DISGRIFIAD
weaver-doc-heading-options = OPSIYNAU
weaver-doc-heading-environment = AMGYLCHEDD
weaver-doc-heading-files = FFEILIAU
weaver-doc-heading-precedence = BLAENORIAETH
weaver-doc-heading-exit-status = STATWS YMADAEL
weaver-doc-heading-examples = ENGHREIFFTIAU
weaver-doc-heading-see-also = GWELER HEFYD
weaver-doc-heading-commands = GORCHMYNION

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
