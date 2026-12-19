# Weaver CLI message catalogue for Indonesian (id).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Blok bantuan pemanggilan kosong yang ditampilkan saat weaver dijalankan tanpa argumen.
weaver-bare-help-command-domain-required = domain perintah harus disediakan
weaver-bare-help-usage = Penggunaan: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domain:
weaver-bare-help-domain-observe = observe   Kueri struktur dan hubungan kode
weaver-bare-help-domain-act = act       Lakukan modifikasi kode
weaver-bare-help-domain-verify = verify    Validasi kebenaran kode
weaver-bare-help-pointer = Jalankan 'weaver --help' untuk informasi selengkapnya.

# Panduan domain pada pemeriksaan awal untuk domain tidak dikenal atau operasi yang hilang.
weaver-domain-guidance-missing-operation-error = operasi diperlukan untuk domain '{$domain}'
weaver-domain-guidance-unknown-domain-error = domain tidak dikenal '{$domain}'
weaver-domain-guidance-available-operations = Operasi yang tersedia:
weaver-domain-guidance-valid-domains = Domain yang valid: {$domains}
weaver-domain-guidance-did-you-mean-domain = Apakah maksud Anda '{$suggested_domain}'?
weaver-domain-guidance-help-hint = Jalankan 'weaver {$domain} {$hint_operation} --help' untuk detail operasi.
weaver-domain-guidance-help-hint-unknown-domain = Jalankan 'weaver {$hint_domain} {$hint_operation} --help' untuk detail operasi.

# Metadata perintah rekursif yang digunakan oleh bantuan dan perenderan halaman manual.
weaver-command-root = Alat intelijen kode semantik untuk mengueri, memodifikasi, dan memvalidasi kode
weaver-command-definitions = Kueri definisi simbol
weaver-command-definitions-get = Mengembalikan lokasi definisi untuk posisi dalam kode sumber
weaver-command-definitions-get-uri = URI dokumen yang berisi posisi referensi
weaver-command-definitions-get-position = Posisi line:column (berbasis 1) yang akan diselesaikan
weaver-command-daemon = Menjalankan perintah siklus hidup daemon
weaver-command-daemon-start = Memulai daemon dan menunggu hingga siap
weaver-command-daemon-stop = Menghentikan daemon dengan rapi
weaver-command-daemon-status = Mencetak informasi kesehatan daemon
weaver-command-domain-operation = Meneruskan domain dan operasi lama ke daemon
weaver-command-domain-observe = Kueri struktur dan hubungan kode
weaver-command-domain-act = Lakukan modifikasi kode
weaver-command-domain-verify = Validasi kebenaran kode
weaver-doc-heading-name = NAMA
weaver-doc-heading-synopsis = SINOPSIS
weaver-doc-heading-description = DESKRIPSI
weaver-doc-heading-options = OPSI
weaver-doc-heading-environment = LINGKUNGAN
weaver-doc-heading-files = BERKAS
weaver-doc-heading-precedence = PRIORITAS
weaver-doc-heading-exit-status = STATUS KELUAR
weaver-doc-heading-examples = CONTOH
weaver-doc-heading-see-also = LIHAT JUGA
weaver-doc-heading-commands = PERINTAH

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
