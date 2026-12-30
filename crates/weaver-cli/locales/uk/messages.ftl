# Weaver CLI message catalogue for Ukrainian (uk).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Блок довідки для виклику без аргументів, що показується під час запуску weaver без аргументів.
weaver-bare-help-command-domain-required = потрібно вказати домен команди
weaver-bare-help-usage = Використання: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Домени:
weaver-bare-help-domain-observe = observe   Запит структури коду та зв'язків
weaver-bare-help-domain-act = act       Внесення змін до коду
weaver-bare-help-domain-verify = verify    Перевірка правильності коду
weaver-bare-help-pointer = Запустіть 'weaver --help', щоб отримати додаткові відомості.

# Підказки щодо домену під час попередньої перевірки для невідомих доменів або відсутніх операцій.
weaver-domain-guidance-missing-operation-error = для домену '{$domain}' потрібна операція
weaver-domain-guidance-unknown-domain-error = невідомий домен '{$domain}'
weaver-domain-guidance-available-operations = Доступні операції:
weaver-domain-guidance-valid-domains = Дійсні домени: {$domains}
weaver-domain-guidance-did-you-mean-domain = Ви мали на увазі '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Запустіть 'weaver {$domain} {$hint_operation} --help', щоб отримати відомості про операцію.
weaver-domain-guidance-help-hint-unknown-domain = Запустіть 'weaver {$hint_domain} {$hint_operation} --help', щоб отримати відомості про операцію.

# Рекурсивні метадані команд, які використовує довідка та відтворення сторінки посібника.
weaver-command-root = Інструмент семантичного аналізу коду для запиту, зміни та перевірки коду
weaver-command-definitions = Запит визначень символів
weaver-command-definitions-get = Повертає розташування визначення для позиції у вихідному коді
weaver-command-definitions-get-uri = URI документа, що містить позицію посилання
weaver-command-definitions-get-position = Позиція line:column (з індексом від 1), яку потрібно розв'язати
weaver-command-daemon = Виконує команди життєвого циклу демона
weaver-command-daemon-start = Запускає демона і чекає на готовність
weaver-command-daemon-stop = Зупиняє демона коректно
weaver-command-daemon-status = Виводить відомості про стан демона
weaver-command-domain-operation = Передає застарілий домен і операцію демону
weaver-command-domain-observe = Запит структури коду та зв'язків
weaver-command-domain-act = Внесення змін до коду
weaver-command-domain-verify = Перевірка правильності коду
weaver-doc-heading-name = ІМ'Я
weaver-doc-heading-synopsis = СИНТАКСИС
weaver-doc-heading-description = ОПИС
weaver-doc-heading-options = ПАРАМЕТРИ
weaver-doc-heading-environment = СЕРЕДОВИЩЕ
weaver-doc-heading-files = ФАЙЛИ
weaver-doc-heading-precedence = ПРІОРИТЕТ
weaver-doc-heading-exit-status = СТАН ВИХОДУ
weaver-doc-heading-examples = ПРИКЛАДИ
weaver-doc-heading-see-also = ДИВ. ТАКОЖ
weaver-doc-heading-commands = КОМАНДИ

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
