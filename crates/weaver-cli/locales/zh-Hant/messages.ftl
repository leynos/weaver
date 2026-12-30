# Weaver CLI message catalogue for Chinese, Traditional (zh-Hant).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# 在不帶引數執行 weaver 時顯示的無引數呼叫說明區塊。
weaver-bare-help-command-domain-required = 必須提供命令領域
weaver-bare-help-usage = 用法：weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = 領域：
weaver-bare-help-domain-observe = observe   查詢程式碼結構與關係
weaver-bare-help-domain-act = act       執行程式碼修改
weaver-bare-help-domain-verify = verify    驗證程式碼正確性
weaver-bare-help-pointer = 執行 'weaver --help' 以取得更多資訊。

# 針對未知領域或缺少操作的預檢領域指引。
weaver-domain-guidance-missing-operation-error = 領域 '{$domain}' 需要操作
weaver-domain-guidance-unknown-domain-error = 未知領域 '{$domain}'
weaver-domain-guidance-available-operations = 可用操作：
weaver-domain-guidance-valid-domains = 有效領域：{$domains}
weaver-domain-guidance-did-you-mean-domain = 您是指 '{$suggested_domain}' 嗎？
weaver-domain-guidance-help-hint = 執行 'weaver {$domain} {$hint_operation} --help' 以查看操作詳細資料。
weaver-domain-guidance-help-hint-unknown-domain = 執行 'weaver {$hint_domain} {$hint_operation} --help' 以查看操作詳細資料。

# 供說明與手冊頁呈現使用的遞迴命令中繼資料。
weaver-command-root = 用於查詢、修改及驗證程式碼的語意程式碼智慧工具
weaver-command-definitions = 查詢符號定義
weaver-command-definitions-get = 傳回來源位置的定義位置
weaver-command-definitions-get-uri = 包含參照位置的文件的 URI
weaver-command-definitions-get-position = 要解析的 line:column 位置（從 1 開始索引）
weaver-command-daemon = 執行常駐程式生命週期命令
weaver-command-daemon-start = 啟動常駐程式並等待就緒
weaver-command-daemon-stop = 正常停止常駐程式
weaver-command-daemon-status = 列印常駐程式健康狀態資訊
weaver-command-domain-operation = 將舊版領域與操作傳遞給常駐程式
weaver-command-domain-observe = 查詢程式碼結構與關係
weaver-command-domain-act = 執行程式碼修改
weaver-command-domain-verify = 驗證程式碼正確性
weaver-doc-heading-name = 名稱
weaver-doc-heading-synopsis = 摘要
weaver-doc-heading-description = 說明
weaver-doc-heading-options = 選項
weaver-doc-heading-environment = 環境
weaver-doc-heading-files = 檔案
weaver-doc-heading-precedence = 優先順序
weaver-doc-heading-exit-status = 結束狀態
weaver-doc-heading-examples = 範例
weaver-doc-heading-see-also = 另請參閱
weaver-doc-heading-commands = 命令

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
