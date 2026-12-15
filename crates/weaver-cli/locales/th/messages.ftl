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
