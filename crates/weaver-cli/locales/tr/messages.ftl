# Weaver CLI message catalogue for Turkish (tr).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# weaver bağımsız değişken olmadan çalıştırıldığında gösterilen çıplak çağrı yardım bloğu.
weaver-bare-help-command-domain-required = komut alanı belirtilmelidir
weaver-bare-help-usage = Kullanım: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Komut alanları:
weaver-bare-help-domain-observe = observe   Kod yapısını ve ilişkilerini sorgulayın
weaver-bare-help-domain-act = act       Kod değişiklikleri yapın
weaver-bare-help-domain-verify = verify    Kodun doğruluğunu doğrulayın
weaver-bare-help-pointer = Daha fazla bilgi için 'weaver --help' komutunu çalıştırın.

# Bilinmeyen alanlar veya eksik işlemler için ön kontrolde alan yönlendirmesi.
weaver-domain-guidance-missing-operation-error = '{$domain}' alanı için işlem gerekli
weaver-domain-guidance-unknown-domain-error = bilinmeyen alan '{$domain}'
weaver-domain-guidance-available-operations = Kullanılabilir işlemler:
weaver-domain-guidance-valid-domains = Geçerli alanlar: {$domains}
weaver-domain-guidance-did-you-mean-domain = '{$suggested_domain}' alanını mı kastettiniz?
weaver-domain-guidance-help-hint = İşlem ayrıntıları için 'weaver {$domain} {$hint_operation} --help' komutunu çalıştırın.
weaver-domain-guidance-help-hint-unknown-domain = İşlem ayrıntıları için 'weaver {$hint_domain} {$hint_operation} --help' komutunu çalıştırın.

# Yardım ve kılavuz sayfası oluşturma tarafından kullanılan yinelemeli komut meta verileri.
weaver-command-root = Kodu sorgulamak, değiştirmek ve doğrulamak için anlamsal kod zekâsı aracı
weaver-command-definitions = Sembol tanımlarını sorgulayın
weaver-command-definitions-get = Bir kaynak konumu için tanım konumunu döndürür
weaver-command-definitions-get-uri = Başvuru konumunu içeren belgenin URI'si
weaver-command-definitions-get-position = Çözülecek line:column konumu (1 tabanlı)
weaver-command-daemon = Servisin yaşam döngüsü komutlarını çalıştırır
weaver-command-daemon-start = Servisi başlatır ve hazır olmasını bekler
weaver-command-daemon-stop = Servisi düzgün biçimde durdurur
weaver-command-daemon-status = Servisin durum bilgilerini yazdırır
weaver-command-domain-operation = Eski bir alanı ve işlemi servise iletir
weaver-command-domain-observe = Kod yapısını ve ilişkilerini sorgulayın
weaver-command-domain-act = Kod değişiklikleri yapın
weaver-command-domain-verify = Kodun doğruluğunu doğrulayın
weaver-doc-heading-name = AD
weaver-doc-heading-synopsis = ÖZET
weaver-doc-heading-description = AÇIKLAMA
weaver-doc-heading-options = SEÇENEKLER
weaver-doc-heading-environment = ORTAM
weaver-doc-heading-files = DOSYALAR
weaver-doc-heading-precedence = ÖNCELİK
weaver-doc-heading-exit-status = ÇIKIŞ DURUMU
weaver-doc-heading-examples = ÖRNEKLER
weaver-doc-heading-see-also = AYRICA BAKIN
weaver-doc-heading-commands = KOMUTLAR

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
