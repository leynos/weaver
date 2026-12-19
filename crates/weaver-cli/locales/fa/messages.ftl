# Weaver CLI message catalogue for Persian (fa).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# بلوک راهنمای فراخوانی بدون آرگومان که هنگام اجرای weaver بدون آرگومان نمایش داده می‌شود.
weaver-bare-help-command-domain-required = دامنه دستور باید مشخص شود
weaver-bare-help-usage = کاربرد: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = دامنه‌ها:
weaver-bare-help-domain-observe = ‏observe   جست‌وجوی ساختار و روابط کد
weaver-bare-help-domain-act = ‏act       انجام تغییرات در کد
weaver-bare-help-domain-verify = ‏verify    اعتبارسنجی درستی کد
weaver-bare-help-pointer = برای اطلاعات بیشتر 'weaver --help' را اجرا کنید.

# راهنمای دامنه در بررسی پیش‌پرواز برای دامنه‌های ناشناخته یا عملیات‌های جاافتاده.
weaver-domain-guidance-missing-operation-error = برای دامنه '{$domain}' عملیات لازم است
weaver-domain-guidance-unknown-domain-error = دامنه ناشناخته '{$domain}'
weaver-domain-guidance-available-operations = عملیات‌های موجود:
weaver-domain-guidance-valid-domains = دامنه‌های معتبر: {$domains}
weaver-domain-guidance-did-you-mean-domain = آیا منظور شما '{$suggested_domain}' بود؟
weaver-domain-guidance-help-hint = برای جزئیات عملیات، 'weaver {$domain} {$hint_operation} --help' را اجرا کنید.
weaver-domain-guidance-help-hint-unknown-domain = برای جزئیات عملیات، 'weaver {$hint_domain} {$hint_operation} --help' را اجرا کنید.

# فراداده‌های بازگشتی دستورها که راهنما و رندر صفحه راهنما از آن استفاده می‌کنند.
weaver-command-root = ابزار هوش معنایی کد برای جست‌وجو، تغییر و اعتبارسنجی کد
weaver-command-definitions = جست‌وجوی تعریف‌های نمادها
weaver-command-definitions-get = مکان تعریف را برای یک موقعیت در کد منبع برمی‌گرداند
weaver-command-definitions-get-uri = نشانی URI سندی که موقعیت ارجاع را در بر دارد
weaver-command-definitions-get-position = موقعیت line:column (با نمایه‌گذاری از ۱) که باید حل شود
weaver-command-daemon = دستورهای چرخه عمر سرویس پس‌زمینه را اجرا می‌کند
weaver-command-daemon-start = سرویس پس‌زمینه را راه‌اندازی می‌کند و منتظر آمادگی می‌ماند
weaver-command-daemon-stop = سرویس پس‌زمینه را به‌آرامی متوقف می‌کند
weaver-command-daemon-status = اطلاعات سلامت سرویس پس‌زمینه را چاپ می‌کند
weaver-command-domain-operation = یک دامنه و عملیات قدیمی را به سرویس پس‌زمینه می‌فرستد
weaver-command-domain-observe = جست‌وجوی ساختار و روابط کد
weaver-command-domain-act = انجام تغییرات در کد
weaver-command-domain-verify = اعتبارسنجی درستی کد
weaver-doc-heading-name = نام
weaver-doc-heading-synopsis = خلاصه
weaver-doc-heading-description = شرح
weaver-doc-heading-options = گزینه‌ها
weaver-doc-heading-environment = محیط
weaver-doc-heading-files = فایل‌ها
weaver-doc-heading-precedence = اولویت
weaver-doc-heading-exit-status = وضعیت خروج
weaver-doc-heading-examples = نمونه‌ها
weaver-doc-heading-see-also = همچنین ببینید
weaver-doc-heading-commands = دستورها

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
