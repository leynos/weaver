# Weaver CLI message catalogue for Portuguese, Portugal (pt-PT).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Bloco de ajuda da invocação simples apresentado quando weaver é executado sem argumentos.
weaver-bare-help-command-domain-required = o domínio do comando tem de ser fornecido
weaver-bare-help-usage = Utilização: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domínios:
weaver-bare-help-domain-observe = observe   Consultar a estrutura e as relações do código
weaver-bare-help-domain-act = act       Efetuar modificações no código
weaver-bare-help-domain-verify = verify    Validar a correção do código
weaver-bare-help-pointer = Execute 'weaver --help' para obter mais informações.

# Orientação de domínio na verificação prévia para domínios desconhecidos ou operações em falta.
weaver-domain-guidance-missing-operation-error = é necessária uma operação para o domínio '{$domain}'
weaver-domain-guidance-unknown-domain-error = domínio desconhecido '{$domain}'
weaver-domain-guidance-available-operations = Operações disponíveis:
weaver-domain-guidance-valid-domains = Domínios válidos: {$domains}
weaver-domain-guidance-did-you-mean-domain = Queria dizer '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Execute 'weaver {$domain} {$hint_operation} --help' para obter os detalhes da operação.
weaver-domain-guidance-help-hint-unknown-domain = Execute 'weaver {$hint_domain} {$hint_operation} --help' para obter os detalhes da operação.

# Metadados recursivos de comandos consumidos pela ajuda e pela renderização da página de manual.
weaver-command-root = Ferramenta de inteligência semântica de código para consultar, modificar e validar código
weaver-command-definitions = Consultar definições de símbolos
weaver-command-definitions-get = Devolve a localização da definição para uma posição no código-fonte
weaver-command-definitions-get-uri = O URI do documento que contém a posição de referência
weaver-command-definitions-get-position = A posição line:column (indexada a partir de 1) a resolver
weaver-command-daemon = Executa comandos de ciclo de vida do daemon
weaver-command-daemon-start = Inicia o daemon e aguarda que esteja pronto
weaver-command-daemon-stop = Para o daemon de forma ordenada
weaver-command-daemon-status = Imprime informações de saúde do daemon
weaver-command-domain-operation = Passa um domínio e uma operação antigos ao daemon
weaver-command-domain-observe = Consultar a estrutura e as relações do código
weaver-command-domain-act = Efetuar modificações no código
weaver-command-domain-verify = Validar a correção do código
weaver-doc-heading-name = NOME
weaver-doc-heading-synopsis = SÍNTESE
weaver-doc-heading-description = DESCRIÇÃO
weaver-doc-heading-options = OPÇÕES
weaver-doc-heading-environment = AMBIENTE
weaver-doc-heading-files = FICHEIROS
weaver-doc-heading-precedence = PRECEDÊNCIA
weaver-doc-heading-exit-status = ESTADO DE SAÍDA
weaver-doc-heading-examples = EXEMPLOS
weaver-doc-heading-see-also = VER TAMBÉM
weaver-doc-heading-commands = COMANDOS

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
