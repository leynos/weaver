# Weaver CLI message catalogue for Hindi (hi).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# बिना आर्ग्युमेंट के weaver चलाने पर दिखाया जाने वाला बेयर-इनवोकेशन सहायता ब्लॉक।
weaver-bare-help-command-domain-required = कमांड डोमेन प्रदान करना आवश्यक है
weaver-bare-help-usage = उपयोग: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = डोमेन:
weaver-bare-help-domain-observe = observe   कोड संरचना और संबंधों की जाँच करें
weaver-bare-help-domain-act = act       कोड में परिवर्तन करें
weaver-bare-help-domain-verify = verify    कोड की सत्यता सत्यापित करें
weaver-bare-help-pointer = अधिक जानकारी के लिए 'weaver --help' चलाएँ।

# अज्ञात डोमेन या अनुपलब्ध ऑपरेशन के लिए प्रीफ़्लाइट डोमेन मार्गदर्शन।
weaver-domain-guidance-missing-operation-error = डोमेन '{$domain}' के लिए ऑपरेशन आवश्यक है
weaver-domain-guidance-unknown-domain-error = अज्ञात डोमेन '{$domain}'
weaver-domain-guidance-available-operations = उपलब्ध ऑपरेशन:
weaver-domain-guidance-valid-domains = मान्य डोमेन: {$domains}
weaver-domain-guidance-did-you-mean-domain = क्या आपका मतलब '{$suggested_domain}' था?
weaver-domain-guidance-help-hint = ऑपरेशन विवरण के लिए 'weaver {$domain} {$hint_operation} --help' चलाएँ।
weaver-domain-guidance-help-hint-unknown-domain = ऑपरेशन विवरण के लिए 'weaver {$hint_domain} {$hint_operation} --help' चलाएँ।

# सहायता और मैनपेज रेंडरिंग द्वारा उपयोग किया जाने वाला पुनरावर्ती कमांड मेटाडेटा।
weaver-command-root = कोड की जाँच, परिवर्तन और सत्यापन के लिए सिमैंटिक कोड इंटेलिजेंस टूल
weaver-command-definitions = सिंबल परिभाषाओं की जाँच करें
weaver-command-definitions-get = स्रोत स्थिति के लिए परिभाषा का स्थान लौटाता है
weaver-command-definitions-get-uri = संदर्भ स्थिति वाले दस्तावेज़ का URI
weaver-command-definitions-get-position = हल की जाने वाली line:column स्थिति (1-आधारित)
weaver-command-daemon = डेमन के जीवनचक्र कमांड चलाता है
weaver-command-daemon-start = डेमन शुरू करता है और तैयार होने की प्रतीक्षा करता है
weaver-command-daemon-stop = डेमन को सुचारु रूप से रोकता है
weaver-command-daemon-status = डेमन की स्वास्थ्य जानकारी प्रिंट करता है
weaver-command-domain-operation = पुराना डोमेन और ऑपरेशन डेमन को भेजता है
weaver-command-domain-observe = कोड संरचना और संबंधों की जाँच करें
weaver-command-domain-act = कोड में परिवर्तन करें
weaver-command-domain-verify = कोड की सत्यता सत्यापित करें
weaver-doc-heading-name = नाम
weaver-doc-heading-synopsis = संक्षिप्त विवरण
weaver-doc-heading-description = विवरण
weaver-doc-heading-options = विकल्प
weaver-doc-heading-environment = पर्यावरण
weaver-doc-heading-files = फ़ाइलें
weaver-doc-heading-precedence = प्राथमिकता
weaver-doc-heading-exit-status = निर्गम स्थिति
weaver-doc-heading-examples = उदाहरण
weaver-doc-heading-see-also = यह भी देखें
weaver-doc-heading-commands = कमांड

# Human renderer for `definitions get`.
# PENDING TRANSLATION: these values are carried in English so the catalogue
# contract (ID and placeable parity) holds. `PENDING_TRANSLATION` in
# tests/localization_catalogues.rs names them, so the right-to-left leading
# character rule and the copy-ratio ratchet skip them until they are
# translated. Translating a value means removing its ID from that list; because
# the list covers every catalogue, translate `ar`, `fa`, and `he` in the same
# change before removing any ID, or their right-to-left check fails.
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
