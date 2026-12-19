# Weaver CLI message catalogue for Korean (ko).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# weaver를 인수 없이 실행할 때 표시되는 인수 없는 호출 도움말 블록입니다.
weaver-bare-help-command-domain-required = 명령 도메인을 제공해야 합니다
weaver-bare-help-usage = 사용법: weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = 도메인:
weaver-bare-help-domain-observe = observe   코드 구조와 관계를 조회합니다
weaver-bare-help-domain-act = act       코드를 수정합니다
weaver-bare-help-domain-verify = verify    코드의 정확성을 검증합니다
weaver-bare-help-pointer = 자세한 내용은 'weaver --help'를 실행하십시오.

# 알 수 없는 도메인이나 누락된 작업에 대한 사전 점검 도메인 안내입니다.
weaver-domain-guidance-missing-operation-error = 도메인 '{$domain}'에는 작업이 필요합니다
weaver-domain-guidance-unknown-domain-error = 알 수 없는 도메인 '{$domain}'
weaver-domain-guidance-available-operations = 사용 가능한 작업:
weaver-domain-guidance-valid-domains = 유효한 도메인: {$domains}
weaver-domain-guidance-did-you-mean-domain = '{$suggested_domain}'을(를) 의미하셨습니까?
weaver-domain-guidance-help-hint = 작업 세부 정보는 'weaver {$domain} {$hint_operation} --help'를 실행하십시오.
weaver-domain-guidance-help-hint-unknown-domain = 작업 세부 정보는 'weaver {$hint_domain} {$hint_operation} --help'를 실행하십시오.

# 도움말 및 매뉴얼 페이지 렌더링에서 사용하는 재귀 명령 메타데이터입니다.
weaver-command-root = 코드를 조회, 수정 및 검증하기 위한 시맨틱 코드 인텔리전스 도구
weaver-command-definitions = 심볼 정의를 조회합니다
weaver-command-definitions-get = 소스 위치에 대한 정의 위치를 반환합니다
weaver-command-definitions-get-uri = 참조 위치를 포함하는 문서의 URI
weaver-command-definitions-get-position = 확인할 line:column 위치(1부터 시작)
weaver-command-daemon = 데몬 수명 주기 명령을 실행합니다
weaver-command-daemon-start = 데몬을 시작하고 준비될 때까지 기다립니다
weaver-command-daemon-stop = 데몬을 정상적으로 중지합니다
weaver-command-daemon-status = 데몬 상태 정보를 출력합니다
weaver-command-domain-operation = 레거시 도메인과 작업을 데몬에 전달합니다
weaver-command-domain-observe = 코드 구조와 관계를 조회합니다
weaver-command-domain-act = 코드를 수정합니다
weaver-command-domain-verify = 코드의 정확성을 검증합니다
weaver-doc-heading-name = 이름
weaver-doc-heading-synopsis = 개요
weaver-doc-heading-description = 설명
weaver-doc-heading-options = 옵션
weaver-doc-heading-environment = 환경
weaver-doc-heading-files = 파일
weaver-doc-heading-precedence = 우선 순위
weaver-doc-heading-exit-status = 종료 상태
weaver-doc-heading-examples = 예제
weaver-doc-heading-see-also = 참고 항목
weaver-doc-heading-commands = 명령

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
