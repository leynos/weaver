# Weaver CLI message catalogue for Spanish, Latin America (es-419).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Bloque de ayuda de invocación simple que se muestra cuando se ejecuta weaver sin argumentos.
weaver-bare-help-command-domain-required = se debe proporcionar un dominio de comando
weaver-bare-help-usage = Uso: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Dominios:
weaver-bare-help-domain-observe = observe   Consultar la estructura y las relaciones del código
weaver-bare-help-domain-act = act       Realizar modificaciones en el código
weaver-bare-help-domain-verify = verify    Validar la corrección del código
weaver-bare-help-pointer = Ejecute 'weaver --help' para obtener más información.

# Orientación de dominio en la comprobación previa para dominios desconocidos u operaciones faltantes.
weaver-domain-guidance-missing-operation-error = se requiere una operación para el dominio '{$domain}'
weaver-domain-guidance-unknown-domain-error = dominio desconocido '{$domain}'
weaver-domain-guidance-available-operations = Operaciones disponibles:
weaver-domain-guidance-valid-domains = Dominios válidos: {$domains}
weaver-domain-guidance-did-you-mean-domain = ¿Quiso decir '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Ejecute 'weaver {$domain} {$hint_operation} --help' para ver los detalles de la operación.
weaver-domain-guidance-help-hint-unknown-domain = Ejecute 'weaver {$hint_domain} {$hint_operation} --help' para ver los detalles de la operación.

# Metadatos recursivos de comandos que consumen la ayuda y la representación de la página de manual.
weaver-command-root = Herramienta de inteligencia semántica de código para consultar, modificar y validar código
weaver-command-definitions = Consultar definiciones de símbolos
weaver-command-definitions-get = Devuelve la ubicación de la definición para una posición del código fuente
weaver-command-definitions-get-uri = El URI del documento que contiene la posición de referencia
weaver-command-definitions-get-position = La posición line:column (con índice desde 1) que se va a resolver
weaver-command-daemon = Ejecuta comandos del ciclo de vida del demonio
weaver-command-daemon-start = Inicia el demonio y espera a que esté listo
weaver-command-daemon-stop = Detiene el demonio de forma ordenada
weaver-command-daemon-status = Imprime información sobre el estado del demonio
weaver-command-domain-operation = Pasa un dominio y una operación heredados al demonio
weaver-command-domain-observe = Consultar la estructura y las relaciones del código
weaver-command-domain-act = Realizar modificaciones en el código
weaver-command-domain-verify = Validar la corrección del código
weaver-doc-heading-name = NOMBRE
weaver-doc-heading-synopsis = SINOPSIS
weaver-doc-heading-description = DESCRIPCIÓN
weaver-doc-heading-options = OPCIONES
weaver-doc-heading-environment = ENTORNO
weaver-doc-heading-files = ARCHIVOS
weaver-doc-heading-precedence = PRECEDENCIA
weaver-doc-heading-exit-status = ESTADO DE SALIDA
weaver-doc-heading-examples = EJEMPLOS
weaver-doc-heading-see-also = CONSULTE TAMBIÉN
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
