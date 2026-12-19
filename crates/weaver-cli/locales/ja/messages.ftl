# Weaver CLI message catalogue for Japanese (ja).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# weaver を引数なしで実行したときに表示される、引数なし呼び出しのヘルプブロックです。
weaver-bare-help-command-domain-required = コマンドドメインを指定してください
weaver-bare-help-usage = 使用法：weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = ドメイン：
weaver-bare-help-domain-observe = observe   コードの構造と関係を照会します
weaver-bare-help-domain-act = act       コードを変更します
weaver-bare-help-domain-verify = verify    コードの正確性を検証します
weaver-bare-help-pointer = 詳細については 'weaver --help' を実行してください。

# 不明なドメインまたは不足している操作に対する起動前のドメイン案内です。
weaver-domain-guidance-missing-operation-error = ドメイン '{$domain}' には操作が必要です
weaver-domain-guidance-unknown-domain-error = ドメイン '{$domain}' は不明です
weaver-domain-guidance-available-operations = 使用可能な操作：
weaver-domain-guidance-valid-domains = 有効なドメイン： {$domains}
weaver-domain-guidance-did-you-mean-domain = '{$suggested_domain}' のことを指していますか？
weaver-domain-guidance-help-hint = 操作の詳細については 'weaver {$domain} {$hint_operation} --help' を実行してください。
weaver-domain-guidance-help-hint-unknown-domain = 操作の詳細については 'weaver {$hint_domain} {$hint_operation} --help' を実行してください。

# ヘルプとマニュアルページのレンダリングで使用される再帰的なコマンドメタデータです。
weaver-command-root = コードを照会、変更、検証するためのセマンティックコードインテリジェンスツールです
weaver-command-definitions = シンボル定義を照会します
weaver-command-definitions-get = ソース位置に対応する定義の場所を返します
weaver-command-definitions-get-uri = 参照位置を含むドキュメントの URI を表します
weaver-command-definitions-get-position = 解決する line:column 位置（1 から始まる）を示します
weaver-command-daemon = デーモンのライフサイクルコマンドを実行します
weaver-command-daemon-start = デーモンを起動し、準備が整うまで待機します
weaver-command-daemon-stop = デーモンを正常に停止します
weaver-command-daemon-status = デーモンのヘルス情報を出力します
weaver-command-domain-operation = 従来のドメインと操作をデーモンに渡します
weaver-command-domain-observe = コードの構造と関係を照会します
weaver-command-domain-act = コードを変更します
weaver-command-domain-verify = コードの正確性を検証します
weaver-doc-heading-name = 名前
weaver-doc-heading-synopsis = 概要
weaver-doc-heading-description = 説明
weaver-doc-heading-options = オプション
weaver-doc-heading-environment = 環境
weaver-doc-heading-files = ファイル
weaver-doc-heading-precedence = 優先順位
weaver-doc-heading-exit-status = 終了ステータス
weaver-doc-heading-examples = 例
weaver-doc-heading-see-also = 関連項目
weaver-doc-heading-commands = コマンド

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
