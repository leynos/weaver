# Weaver CLI message catalogue for Greek (el).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Μπλοκ βοήθειας κενού αιτήματος που εμφανίζεται όταν το weaver εκτελείται χωρίς ορίσματα.
weaver-bare-help-command-domain-required = πρέπει να δοθεί τομέας εντολής
weaver-bare-help-usage = Χρήση: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Τομείς:
weaver-bare-help-domain-observe = observe   Αναζήτηση δομής κώδικα και σχέσεων
weaver-bare-help-domain-act = act       Πραγματοποίηση αλλαγών κώδικα
weaver-bare-help-domain-verify = verify    Επαλήθευση ορθότητας κώδικα
weaver-bare-help-pointer = Εκτελέστε 'weaver --help' για περισσότερες πληροφορίες.

# Καθοδήγηση τομέα κατά τον προέλεγχο για άγνωστους τομείς ή λειτουργίες που λείπουν.
weaver-domain-guidance-missing-operation-error = απαιτείται λειτουργία για τον τομέα '{$domain}'
weaver-domain-guidance-unknown-domain-error = άγνωστος τομέας '{$domain}'
weaver-domain-guidance-available-operations = Διαθέσιμες λειτουργίες:
weaver-domain-guidance-valid-domains = Έγκυροι τομείς: {$domains}
weaver-domain-guidance-did-you-mean-domain = Μήπως εννοούσατε '{$suggested_domain}';
weaver-domain-guidance-help-hint = Εκτελέστε 'weaver {$domain} {$hint_operation} --help' για λεπτομέρειες λειτουργίας.
weaver-domain-guidance-help-hint-unknown-domain = Εκτελέστε 'weaver {$hint_domain} {$hint_operation} --help' για λεπτομέρειες λειτουργίας.

# Αναδρομικά μεταδεδομένα εντολών που χρησιμοποιούνται από τη βοήθεια και την απόδοση της σελίδας εγχειριδίου.
weaver-command-root = Εργαλείο σημασιολογικής ευφυΐας κώδικα για αναζήτηση, αλλαγή και επαλήθευση κώδικα
weaver-command-definitions = Αναζήτηση ορισμών συμβόλων
weaver-command-definitions-get = Επιστρέφει τη θέση του ορισμού για μια θέση στον πηγαίο κώδικα
weaver-command-definitions-get-uri = Το URI του εγγράφου που περιέχει τη θέση αναφοράς
weaver-command-definitions-get-position = Η θέση line:column (με δείκτη από το 1) που θα επιλυθεί
weaver-command-daemon = Εκτελεί εντολές κύκλου ζωής του δαίμονα
weaver-command-daemon-start = Ξεκινά τον δαίμονα και περιμένει να είναι έτοιμος
weaver-command-daemon-stop = Σταματά τον δαίμονα με ομαλό τρόπο
weaver-command-daemon-status = Εκτυπώνει πληροφορίες υγείας του δαίμονα
weaver-command-domain-operation = Μεταβιβάζει έναν παλαιότερο τομέα και λειτουργία στον δαίμονα
weaver-command-domain-observe = Αναζήτηση δομής κώδικα και σχέσεων
weaver-command-domain-act = Πραγματοποίηση αλλαγών κώδικα
weaver-command-domain-verify = Επαλήθευση ορθότητας κώδικα
weaver-doc-heading-name = ΟΝΟΜΑ
weaver-doc-heading-synopsis = ΣΥΝΟΨΗ
weaver-doc-heading-description = ΠΕΡΙΓΡΑΦΗ
weaver-doc-heading-options = ΕΠΙΛΟΓΕΣ
weaver-doc-heading-environment = ΠΕΡΙΒΑΛΛΟΝ
weaver-doc-heading-files = ΑΡΧΕΙΑ
weaver-doc-heading-precedence = ΠΡΟΤΕΡΑΙΟΤΗΤΑ
weaver-doc-heading-exit-status = ΚΑΤΑΣΤΑΣΗ ΕΞΟΔΟΥ
weaver-doc-heading-examples = ΠΑΡΑΔΕΙΓΜΑΤΑ
weaver-doc-heading-see-also = ΔΕΙΤΕ ΕΠΙΣΗΣ
weaver-doc-heading-commands = ΕΝΤΟΛΕΣ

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
