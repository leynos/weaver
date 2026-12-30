# Weaver CLI message catalogue for Thai (th).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# บล็อกความช่วยเหลือเมื่อเรียกโดยไม่มีอาร์กิวเมนต์ ซึ่งแสดงเมื่อรัน weaver โดยไม่มีอาร์กิวเมนต์
weaver-bare-help-command-domain-required = ต้องระบุโดเมนของคำสั่ง
weaver-bare-help-usage = การใช้งาน: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = โดเมน:
weaver-bare-help-domain-observe = observe   สอบถามโครงสร้างและความสัมพันธ์ของโค้ด
weaver-bare-help-domain-act = act       ดำเนินการแก้ไขโค้ด
weaver-bare-help-domain-verify = verify    ตรวจสอบความถูกต้องของโค้ด
weaver-bare-help-pointer = รัน 'weaver --help' เพื่อดูข้อมูลเพิ่มเติม

# คำแนะนำโดเมนในการตรวจสอบล่วงหน้าสำหรับโดเมนที่ไม่รู้จักหรือการดำเนินการที่หายไป
weaver-domain-guidance-missing-operation-error = ต้องระบุการดำเนินการสำหรับโดเมน '{$domain}'
weaver-domain-guidance-unknown-domain-error = ไม่รู้จักโดเมน '{$domain}'
weaver-domain-guidance-available-operations = การดำเนินการที่ใช้ได้:
weaver-domain-guidance-valid-domains = โดเมนที่ถูกต้อง: {$domains}
weaver-domain-guidance-did-you-mean-domain = คุณหมายถึง '{$suggested_domain}' หรือไม่
weaver-domain-guidance-help-hint = รัน 'weaver {$domain} {$hint_operation} --help' เพื่อดูรายละเอียดการดำเนินการ
weaver-domain-guidance-help-hint-unknown-domain = รัน 'weaver {$hint_domain} {$hint_operation} --help' เพื่อดูรายละเอียดการดำเนินการ

# เมทาดาทาคำสั่งแบบเรียกซ้ำที่ใช้โดยความช่วยเหลือและการเรนเดอร์หน้าคู่มือ
weaver-command-root = เครื่องมือวิเคราะห์โค้ดเชิงความหมายสำหรับสอบถาม แก้ไข และตรวจสอบโค้ด
weaver-command-definitions = สอบถามคำจำกัดความของสัญลักษณ์
weaver-command-definitions-get = ส่งคืนตำแหน่งของคำจำกัดความสำหรับตำแหน่งในซอร์สโค้ด
weaver-command-definitions-get-uri = URI ของเอกสารที่มีตำแหน่งอ้างอิง
weaver-command-definitions-get-position = ตำแหน่ง line:column (เริ่มนับที่ 1) ที่ต้องค้นหาคำจำกัดความ
weaver-command-daemon = รันคำสั่งวงจรชีวิตของบริการเบื้องหลัง
weaver-command-daemon-start = เริ่มบริการเบื้องหลังและรอจนพร้อม
weaver-command-daemon-stop = หยุดบริการเบื้องหลังอย่างราบรื่น
weaver-command-daemon-status = พิมพ์ข้อมูลสุขภาพของบริการเบื้องหลัง
weaver-command-domain-operation = ส่งโดเมนและการดำเนินการแบบเดิมไปยังบริการเบื้องหลัง
weaver-command-domain-observe = สอบถามโครงสร้างและความสัมพันธ์ของโค้ด
weaver-command-domain-act = ดำเนินการแก้ไขโค้ด
weaver-command-domain-verify = ตรวจสอบความถูกต้องของโค้ด
weaver-doc-heading-name = ชื่อ
weaver-doc-heading-synopsis = สรุปย่อ
weaver-doc-heading-description = คำอธิบาย
weaver-doc-heading-options = ตัวเลือก
weaver-doc-heading-environment = สภาพแวดล้อม
weaver-doc-heading-files = ไฟล์
weaver-doc-heading-precedence = ลำดับความสำคัญ
weaver-doc-heading-exit-status = สถานะการออก
weaver-doc-heading-examples = ตัวอย่าง
weaver-doc-heading-see-also = ดูเพิ่มเติม
weaver-doc-heading-commands = คำสั่ง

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
