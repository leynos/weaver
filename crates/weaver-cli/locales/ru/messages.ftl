# Weaver CLI message catalogue for Russian (ru).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Блок справки для вызова без аргументов, отображаемый при запуске weaver без аргументов.
weaver-bare-help-command-domain-required = необходимо указать домен команды
weaver-bare-help-usage = Использование: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Домены:
weaver-bare-help-domain-observe = observe   Запрос структуры кода и связей
weaver-bare-help-domain-act = act       Внесение изменений в код
weaver-bare-help-domain-verify = verify    Проверка корректности кода
weaver-bare-help-pointer = Запустите 'weaver --help', чтобы получить дополнительную информацию.

# Подсказки по домену при предварительной проверке для неизвестных доменов или отсутствующих операций.
weaver-domain-guidance-missing-operation-error = для домена '{$domain}' требуется операция
weaver-domain-guidance-unknown-domain-error = неизвестный домен '{$domain}'
weaver-domain-guidance-available-operations = Доступные операции:
weaver-domain-guidance-valid-domains = Допустимые домены: {$domains}
weaver-domain-guidance-did-you-mean-domain = Вы имели в виду '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Запустите 'weaver {$domain} {$hint_operation} --help', чтобы получить сведения об операции.
weaver-domain-guidance-help-hint-unknown-domain = Запустите 'weaver {$hint_domain} {$hint_operation} --help', чтобы получить сведения об операции.

# Рекурсивные метаданные команд, используемые справкой и отрисовкой страницы руководства.
weaver-command-root = Инструмент семантического анализа кода для запроса, изменения и проверки кода
weaver-command-definitions = Запрос определений символов
weaver-command-definitions-get = Возвращает расположение определения для позиции в исходном коде
weaver-command-definitions-get-uri = URI документа, содержащего позицию ссылки
weaver-command-definitions-get-position = Позиция line:column (с индексом от 1), которую нужно разрешить
weaver-command-daemon = Выполняет команды жизненного цикла демона
weaver-command-daemon-start = Запускает демона и ожидает готовности
weaver-command-daemon-stop = Останавливает демона корректно
weaver-command-daemon-status = Выводит сведения о состоянии демона
weaver-command-domain-operation = Передаёт устаревший домен и операцию демону
weaver-command-domain-observe = Запрос структуры кода и связей
weaver-command-domain-act = Внесение изменений в код
weaver-command-domain-verify = Проверка корректности кода
weaver-doc-heading-name = ИМЯ
weaver-doc-heading-synopsis = СИНТАКСИС
weaver-doc-heading-description = ОПИСАНИЕ
weaver-doc-heading-options = ПАРАМЕТРЫ
weaver-doc-heading-environment = ОКРУЖЕНИЕ
weaver-doc-heading-files = ФАЙЛЫ
weaver-doc-heading-precedence = ПРИОРИТЕТ
weaver-doc-heading-exit-status = СОСТОЯНИЕ ВЫХОДА
weaver-doc-heading-examples = ПРИМЕРЫ
weaver-doc-heading-see-also = СМ. ТАКЖЕ
weaver-doc-heading-commands = КОМАНДЫ
