# Weaver CLI message catalogue for Arabic (ar).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# كتلة مساعدة الاستدعاء المجرد التي تظهر عند تشغيل weaver دون وسائط.
weaver-bare-help-command-domain-required = يجب توفير نطاق الأمر
weaver-bare-help-usage = الاستخدام: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = النطاقات:
weaver-bare-help-domain-observe = ‏observe   استعلام بنية الشيفرة وعلاقاتها
weaver-bare-help-domain-act = ‏act       تنفيذ تعديلات على الشيفرة
weaver-bare-help-domain-verify = ‏verify    التحقق من صحة الشيفرة
weaver-bare-help-pointer = يُرجى تشغيل 'weaver --help' لمزيد من المعلومات.

# إرشادات النطاق في مرحلة الفحص المسبق للنطاقات غير المعروفة أو العمليات المفقودة.
weaver-domain-guidance-missing-operation-error = العملية مطلوبة للنطاق '{$domain}'
weaver-domain-guidance-unknown-domain-error = نطاق غير معروف '{$domain}'
weaver-domain-guidance-available-operations = العمليات المتاحة:
weaver-domain-guidance-valid-domains = النطاقات الصالحة: {$domains}
weaver-domain-guidance-did-you-mean-domain = هل تقصد '{$suggested_domain}'؟
weaver-domain-guidance-help-hint = يُرجى تشغيل 'weaver {$domain} {$hint_operation} --help' لتفاصيل العملية.
weaver-domain-guidance-help-hint-unknown-domain = يُرجى تشغيل 'weaver {$hint_domain} {$hint_operation} --help' لتفاصيل العملية.

# بيانات وصفية متكررة للأوامر تستهلكها المساعدة وعرض صفحات الدليل.
weaver-command-root = أداة ذكاء دلالي للشيفرة للاستعلام والتعديل والتحقق من الشيفرة
weaver-command-definitions = استعلام تعريفات الرموز
weaver-command-definitions-get = يعيد موقع التعريف لموضع في الشيفرة المصدرية
weaver-command-definitions-get-uri = معرّف URI للمستند الذي يتضمن موضع المرجع
weaver-command-definitions-get-position = الموضع line:column (فهرس يبدأ من 1) المراد حلّه
weaver-command-daemon = يشغّل أوامر دورة حياة الخدمة الخلفية
weaver-command-daemon-start = يبدأ الخدمة الخلفية وينتظر جاهزيتها
weaver-command-daemon-stop = يوقف الخدمة الخلفية بسلاسة
weaver-command-daemon-status = يطبع معلومات صحة الخدمة الخلفية
weaver-command-domain-operation = يمرر نطاقًا وعملية قديمين إلى الخدمة الخلفية
weaver-command-domain-observe = استعلام بنية الشيفرة وعلاقاتها
weaver-command-domain-act = تنفيذ تعديلات على الشيفرة
weaver-command-domain-verify = التحقق من صحة الشيفرة
weaver-doc-heading-name = الاسم
weaver-doc-heading-synopsis = الملخص
weaver-doc-heading-description = الوصف
weaver-doc-heading-options = الخيارات
weaver-doc-heading-environment = البيئة
weaver-doc-heading-files = الملفات
weaver-doc-heading-precedence = الأسبقية
weaver-doc-heading-exit-status = حالة الخروج
weaver-doc-heading-examples = الأمثلة
weaver-doc-heading-see-also = انظر أيضًا
weaver-doc-heading-commands = الأوامر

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
