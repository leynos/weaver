# Weaver CLI message catalogue for Vietnamese (vi).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Khối trợ giúp khi gọi không có đối số, hiển thị khi chạy weaver mà không có đối số.
weaver-bare-help-command-domain-required = phải cung cấp miền lệnh
weaver-bare-help-usage = Cách dùng: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Miền:
weaver-bare-help-domain-observe = observe   Truy vấn cấu trúc và quan hệ của mã
weaver-bare-help-domain-act = act       Thực hiện các thay đổi đối với mã
weaver-bare-help-domain-verify = verify    Xác thực tính đúng đắn của mã
weaver-bare-help-pointer = Chạy 'weaver --help' để biết thêm thông tin.

# Hướng dẫn miền trong bước kiểm tra trước cho miền không xác định hoặc thao tác bị thiếu.
weaver-domain-guidance-missing-operation-error = cần có thao tác cho miền '{$domain}'
weaver-domain-guidance-unknown-domain-error = miền không xác định '{$domain}'
weaver-domain-guidance-available-operations = Các thao tác khả dụng:
weaver-domain-guidance-valid-domains = Các miền hợp lệ: {$domains}
weaver-domain-guidance-did-you-mean-domain = Có phải bạn muốn nói '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Chạy 'weaver {$domain} {$hint_operation} --help' để xem chi tiết thao tác.
weaver-domain-guidance-help-hint-unknown-domain = Chạy 'weaver {$hint_domain} {$hint_operation} --help' để xem chi tiết thao tác.

# Siêu dữ liệu lệnh đệ quy được trợ giúp và quá trình kết xuất trang hướng dẫn sử dụng.
weaver-command-root = Công cụ trí tuệ mã ngữ nghĩa để truy vấn, sửa đổi và xác thực mã
weaver-command-definitions = Truy vấn định nghĩa ký hiệu
weaver-command-definitions-get = Trả về vị trí định nghĩa cho một vị trí trong mã nguồn
weaver-command-definitions-get-uri = URI của tài liệu chứa vị trí tham chiếu
weaver-command-definitions-get-position = Vị trí line:column (đánh chỉ số từ 1) cần phân giải
weaver-command-daemon = Chạy các lệnh vòng đời của dịch vụ nền
weaver-command-daemon-start = Khởi động dịch vụ nền và chờ sẵn sàng
weaver-command-daemon-stop = Dừng dịch vụ nền một cách nhẹ nhàng
weaver-command-daemon-status = In thông tin tình trạng của dịch vụ nền
weaver-command-domain-operation = Chuyển miền và thao tác cũ cho dịch vụ nền
weaver-command-domain-observe = Truy vấn cấu trúc và quan hệ của mã
weaver-command-domain-act = Thực hiện các thay đổi đối với mã
weaver-command-domain-verify = Xác thực tính đúng đắn của mã
weaver-doc-heading-name = TÊN
weaver-doc-heading-synopsis = TÓM TẮT
weaver-doc-heading-description = MÔ TẢ
weaver-doc-heading-options = TÙY CHỌN
weaver-doc-heading-environment = MÔI TRƯỜNG
weaver-doc-heading-files = TỆP
weaver-doc-heading-precedence = THỨ TỰ ƯU TIÊN
weaver-doc-heading-exit-status = TRẠNG THÁI THOÁT
weaver-doc-heading-examples = VÍ DỤ
weaver-doc-heading-see-also = XEM THÊM
weaver-doc-heading-commands = LỆNH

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
