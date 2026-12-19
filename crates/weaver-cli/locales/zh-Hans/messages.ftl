# Weaver CLI message catalogue for Chinese, Simplified (zh-Hans).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# 在不带参数运行 weaver 时显示的空参调用帮助块。
weaver-bare-help-command-domain-required = 必须提供命令域
weaver-bare-help-usage = 用法：weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = 域：
weaver-bare-help-domain-observe = observe   查询代码结构与关系
weaver-bare-help-domain-act = act       执行代码修改
weaver-bare-help-domain-verify = verify    验证代码正确性
weaver-bare-help-pointer = 运行 'weaver --help' 获取更多信息。

# 针对未知域或缺少操作的预检域指引。
weaver-domain-guidance-missing-operation-error = 域 '{$domain}' 需要操作
weaver-domain-guidance-unknown-domain-error = 未知域 '{$domain}'
weaver-domain-guidance-available-operations = 可用操作：
weaver-domain-guidance-valid-domains = 有效域：{$domains}
weaver-domain-guidance-did-you-mean-domain = 你是说 '{$suggested_domain}' 吗？
weaver-domain-guidance-help-hint = 运行 'weaver {$domain} {$hint_operation} --help' 查看操作详情。
weaver-domain-guidance-help-hint-unknown-domain = 运行 'weaver {$hint_domain} {$hint_operation} --help' 查看操作详情。

# 供帮助和手册页渲染使用的递归命令元数据。
weaver-command-root = 用于查询、修改和验证代码的语义代码智能工具
weaver-command-definitions = 查询符号定义
weaver-command-definitions-get = 返回源代码位置的定义位置
weaver-command-definitions-get-uri = 包含引用位置的文档 URI
weaver-command-definitions-get-position = 要解析的 line:column 位置（从 1 开始索引）
weaver-command-daemon = 运行守护进程生命周期命令
weaver-command-daemon-start = 启动守护进程并等待就绪
weaver-command-daemon-stop = 正常停止守护进程
weaver-command-daemon-status = 打印守护进程健康信息
weaver-command-domain-operation = 将旧式域和操作传递给守护进程
weaver-command-domain-observe = 查询代码结构与关系
weaver-command-domain-act = 执行代码修改
weaver-command-domain-verify = 验证代码正确性
weaver-doc-heading-name = 名称
weaver-doc-heading-synopsis = 摘要
weaver-doc-heading-description = 描述
weaver-doc-heading-options = 选项
weaver-doc-heading-environment = 环境
weaver-doc-heading-files = 文件
weaver-doc-heading-precedence = 优先级
weaver-doc-heading-exit-status = 退出状态
weaver-doc-heading-examples = 示例
weaver-doc-heading-see-also = 另请参阅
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
