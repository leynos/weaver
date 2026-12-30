# Weaver CLI message catalogue for Hebrew (he).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# בלוק עזרה לקריאה ללא ארגומנטים שמוצג כאשר weaver מופעל ללא ארגומנטים.
weaver-bare-help-command-domain-required = יש לספק תחום פקודה
weaver-bare-help-usage = שימוש: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = תחומים:
weaver-bare-help-domain-observe = ‏observe   שאילת מבנה הקוד והקשרים בו
weaver-bare-help-domain-act = ‏act       ביצוע שינויים בקוד
weaver-bare-help-domain-verify = ‏verify    אימות נכונות הקוד
weaver-bare-help-pointer = יש להריץ 'weaver --help' לקבלת מידע נוסף.

# הנחיות תחום בבדיקה המקדימה עבור תחומים לא מוכרים או פעולות חסרות.
weaver-domain-guidance-missing-operation-error = נדרשת פעולה עבור התחום '{$domain}'
weaver-domain-guidance-unknown-domain-error = תחום לא מוכר '{$domain}'
weaver-domain-guidance-available-operations = פעולות זמינות:
weaver-domain-guidance-valid-domains = תחומים חוקיים: {$domains}
weaver-domain-guidance-did-you-mean-domain = האם התכוונתם ל-'{$suggested_domain}'?
weaver-domain-guidance-help-hint = יש להריץ 'weaver {$domain} {$hint_operation} --help' לפרטי הפעולה.
weaver-domain-guidance-help-hint-unknown-domain = יש להריץ 'weaver {$hint_domain} {$hint_operation} --help' לפרטי הפעולה.

# מטא-נתוני פקודות רקורסיביים שבהם משתמשים העזרה ורינדור עמוד המדריך.
weaver-command-root = כלי אינטליגנציה סמנטית לקוד לשאילתה, שינוי ואימות של קוד
weaver-command-definitions = שאילת הגדרות של סמלים
weaver-command-definitions-get = מחזיר את מיקום ההגדרה עבור מיקום בקוד המקור
weaver-command-definitions-get-uri = ה-URI של המסמך שמכיל את מיקום ההפניה
weaver-command-definitions-get-position = מיקום line:column (באינדקס החל מ-1) שיש לפתור
weaver-command-daemon = מריץ פקודות מחזור חיים של שירות הרקע
weaver-command-daemon-start = מפעיל את שירות הרקע וממתין למוכנות
weaver-command-daemon-stop = עוצר את שירות הרקע באופן מסודר
weaver-command-daemon-status = מדפיס מידע על בריאות שירות הרקע
weaver-command-domain-operation = מעביר תחום ופעולה מדור קודם לשירות הרקע
weaver-command-domain-observe = שאילת מבנה הקוד והקשרים בו
weaver-command-domain-act = ביצוע שינויים בקוד
weaver-command-domain-verify = אימות נכונות הקוד
weaver-doc-heading-name = שם
weaver-doc-heading-synopsis = תקציר
weaver-doc-heading-description = תיאור
weaver-doc-heading-options = אפשרויות
weaver-doc-heading-environment = סביבה
weaver-doc-heading-files = קבצים
weaver-doc-heading-precedence = קדימות
weaver-doc-heading-exit-status = מצב יציאה
weaver-doc-heading-examples = דוגמאות
weaver-doc-heading-see-also = ראו גם
weaver-doc-heading-commands = פקודות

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
