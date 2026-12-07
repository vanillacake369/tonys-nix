# Zellij 세션 간 탐색 및 에이전트 상태 설계

화면 구성, 키 동작, 오류 문구와 화면 검증 기준은 [UI/UX 스펙](ui-ux.md)에 둔다.

## 마일스톤 시작 시 구조

- [KDL 키맵](../../../dotfiles/zellij/config.kdl.base)에서 S는 이미 활성 세션 목록을 열고 T/P는 현재 세션을 조회한다. `Alt+Space`는 명령과 세 모드를 합친다. `Alt+n`은 floating helper와 `previous-target.json`을 통해 직전 탭·pane까지 다룬다. `attention`은 현재 꺼져 있다.
- [picker](../../../dotfiles/zellij/nav/src/feature/picker.rs)와 [런타임](../../../dotfiles/zellij/nav/src/outbound/mod.rs)은 기존 세션·탭·pane ID를 이미 사용한다. 다만 탭 조회는 현재 세션에 고정되어 있다. 현재 세션 조회와 후보 그룹에 필요한 활성 세션 조회가 중복된다. 탭·pane 경로에는 목적지 확인 실패 시 더 넓은 대상으로 이동하는 fallback과 helper에서 명령 접수를 이동 완료로 보는 분기가 있다.
- [WASM switcher](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-switcher.rs)는 세션과 탭 위치·pane ID를 넘겨 전환한다. 기존 [sidecar](../../../dotfiles/zellij/nav/src/feature/sidecar.rs)는 새 터미널 client를 열 수 있다. 플랫폼별 KDL은 [생성기](../../../lib/mk-zellij-config.nix)가 렌더링한다.

## 여러 세션의 후보와 이동

1. 대화형 picker 시작 시 활성 세션 목록을 한 번 읽는다. 0.46.0의 `list-sessions --short`는 종료 표식을 없애므로 `--no-formatting` 결과의 타임스탬프·상태 접미부를 뒤에서 분리해 공백·유니코드 이름을 보존하고 종료 세션을 뺀다. 목록 조회 실패와 알려진 빈 목록 응답을 구분한다. 원래 세션은 키 입력을 받은 helper가 시작된 세션이다. 환경값과 명령 결과가 충돌하거나 호출 client를 고유하게 찾지 못하면 포커스를 변경하지 않고 원인을 표시한다. [0.46.0 세션 출력 구현](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/sessions.rs#L316)
2. S는 세션 목록만 읽는다. T는 대상별로 탭 목록, P는 pane 목록, Space는 두 목록을 각각 한 번씩 요청한다. 소수의 작업자와 전체 후보 수집 기한을 둔다. 현재 세션을 먼저 조회하고 정상 응답에서 후보를 조립한다. 실패하거나 시간 초과한 세션의 수를 헤더에 표시하며 늦은 프로세스를 정리한다. 실행 중인 picker에는 조회 시점의 목록이 표시되고, 다시 열면 갱신된다.
3. 탭의 식별자는 `(session, tab_id)`, pane은 `(session, tab_id, terminal_pane_id)`다. 목록에서 현재 helper와 플러그인·종료 pane을 제외한다. fzf에는 세션·탭·pane 및 에이전트 표식을 포함한 검색 문자열과 내부 선택 키를 넘긴다. 공백·탭·줄바꿈·제어문자로 표시가 깨지지 않게 하고, 선택 키는 그 실행에서 내보낸 후보와 대조한다. 기존 `picker-candidates`·`picker-target`의 TSV/JSON 형식을 유지하되 모드별 대상 범위 변경은 문서화한다. 미리보기는 기본 표시하며 세션에는 메타데이터, pane에는 해당 화면을 표시한다.
4. 전환의 입력은 호출 client와 live 세션 인스턴스, 대상 탭·pane ID다. 같은 이름으로 재생성된 세션이나 재사용된 ID는 이전 후보로 선택할 수 없어야 한다. 이름 기반 사전 확인과 위치 계산을 두 번 하는 방식은 조회와 전환 사이 경쟁을 막지 못한다. 목적지에서 살아 있는 세션 인스턴스 및 대상 ID를 검증하고 전환을 거부할 수 있는 계약이 필요하다. 다른 세션의 탭은 가능한 경우 그 탭 소속 stable pane ID를 앵커로 삼고, 앵커가 없는 탭은 stable tab ID를 지원하는 경로를 검증한다. 위치 인수만 쓸 경우 재정렬 경쟁에서 올바른 목적지 또는 명시적 실패가 서버에서 보장되는지 확인한다.
5. 0.46.0 CLI action의 서버 라우팅은 마지막으로 키를 누른 client를 우선한다. 다중 client의 focus/switch를 이 CLI 경로로 처리할 수 없다. 같은 버전의 이름 기반 재연결은 `create: true`이므로 조회 직후 대상이 닫히는 경쟁에서 새 세션을 열 수 있다. 기존 [WASM 경로](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-switcher.rs)도 동일 재연결을 쓰므로 그대로는 이 조건을 만족하지 않는다. M1은 client에 귀속된 진입점과 이미 실행 중인 세션에만 연결하는 경로를 찾는다. 지원되는 경로가 없으면 해당 조합에서 이동을 실패 처리하고, 세션·대상 식별을 포함한 upstream 릴리스 또는 최소 패치의 도입을 검토한다. 조회만 하는 picker 동작은 별개로 검증할 수 있다. [0.46.0 서버 라우팅](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/route.rs#L3214) · [0.46.0 재연결 구현](https://github.com/zellij-org/zellij/blob/v0.46.0/src/commands.rs#L738-L755)
6. 이동 완료는 원래 client의 실제 목적지로 확인한다. 명령 접수나 client 수 증가만으로 완료 처리하지 않는다. 전역 picker에서 sidecar를 자동 호출하거나 탭→세션, pane→탭으로 목적지를 자동 완화하지 않는다. 실패·부분 이동의 결과를 사용자에게 알리고 기존 검증 함수로 자기 helper만 정리한다. 대화형 오류는 helper에서 읽고 닫을 수 있게 한다. 새 경로는 기존 `zr` 등의 sidecar 동작과 구분한다.

### 탭 화면 미리보기

탭 행을 선택하면 해당 세션의 `list-panes --all --json`에서 stable `tab_id`로 배치를 찾는다. floating pane이 있는 탭은 `list-tabs --json`으로 표시 여부도 확인한다. 표시할 pane ID를 한 번의 `subscribe --format json --ansi`에 넘기고 첫 viewport를 받은 뒤 프로세스를 회수한다. 메타데이터와 화면 수집은 하나의 300ms 기한을 공유한다. 서버 연결은 읽기 전용이며 원래 client와 목적지에 포커스 액션을 보내지 않는다. [Zellij Subscribe](https://zellij.dev/documentation/zellij-subscribe.html)

미리보기 크기에 배치를 맞추고, pane의 글자 크기는 유지한 채 좌상단부터 터미널 셀 단위로 잘라 낸다. ANSI 스타일만 전달한다. 서버가 플러그인 viewport를 돌려주지 않는 경우처럼 일부 화면을 못 받으면 해당 칸에 안내를 표시한다. Zellij 0.46.0의 CLI는 고정 floating 여부와 전체 앞뒤 순서를 제공하지 않으므로 숨겨진 floating 레이어는 생략하고 보이는 레이어에서는 포커스된 pane을 앞에 그린다. 배치 조회와 화면 수집 사이에 pane을 이동하거나 크기를 바꾸면 다음 미리보기에서 배치가 갱신된다.

## 세션 전용 Alt+n과 기본 설정

**현재 기록 경로.** `Alt+s → w`와 팔레트의 Session Manager 명령은 [picker의 같은 분기](../../../dotfiles/zellij/nav/src/feature/picker.rs#L126)로 들어간다. 이 분기는 Manager를 열기 **전에** `record_current("session-manager")`를 호출한다. [기록 코드](../../../dotfiles/zellij/nav/src/feature/record_current.rs#L13)는 실제 전환 없이도 `previous-target.json`을 포커스된 터미널 pane 또는 현재 세션으로 덮어쓸 수 있다. [대상 수집](../../../dotfiles/zellij/nav/src/outbound/mod.rs#L248)에서 플러그인 pane 자체는 제외된다. Zellij 0.46.0 Manager는 플러그인 pane에 `Session Manager`라는 제목을 붙이고, 서버의 내장 이력은 실제 이전 세션 이름을 기록한다. 레거시 이력 덮어쓰기, Manager 포커스 중 키 처리, native 전환 이력 누락을 각각 관찰해야 한다. [0.46.0 Manager pane 제목](https://github.com/zellij-org/zellij/blob/v0.46.0/default-plugins/session-manager/src/main.rs#L194) · [0.46.0 세션 이력 소스](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/session_history.rs) · [서버의 이력 기록](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/lib.rs#L6207)

**제안 경로.** V4가 통과하면 `Alt+n`은 KDL의 `ToggleSession`에 직접 연결한다. `Alt+s → w`는 내장 Manager를 여는 KDL 액션으로 줄이고 팔레트의 Manager 명령도 Manager만 연다. 일반 UI 진입에서 `record_current("session-manager")`를 제거한다. 호환용 CLI를 유지하는 경우 명시적으로 호출하는 `record-current`·`toggle`과 기존 파일 형식은 별개로 유지한다. `Alt+n`이 그 파일을 읽거나 쓰는 경로는 제거한다. 이전 pane은 `Alt+Shift+N`이 담당한다.

- A에서 Manager를 열고 미리 보기·취소·닫기만 하면 A의 직전 세션은 그대로다. A의 다른 탭·pane으로 이동해도 같다. A의 Manager에서 B로 실제 전환하면 동일 client의 왕복 쌍은 A↔B다. 다른 창에서 열기를 선택한 경우에는 원래 client에 전환이 없으므로 해당 이력도 그대로다.
- 0.46.0 Manager는 명령을 제출하지 않은 세션에서 전환하면서 현재 세션 닫기를 요청할 수 있다. 서버는 실제로 다른 세션으로 가고, 실행한 명령과 다른 접속 client가 없을 때 이를 닫을 수 있다. A↔B 왕복은 살아 있는 두 작업 세션으로 판정한다. 빈 세션이 정상적으로 닫혔다면 남은 활성 이력과 최초 전환 규칙을 적용하며, 닫힌 세션을 복원하지 않는다. [0.46.0 Manager 전환 구현](https://github.com/zellij-org/zellij/blob/v0.46.0/default-plugins/session-manager/src/main.rs#L3165) · [서버의 종료 조건](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/lib.rs#L4724)
- 두 Manager 진입점에서 normal 모드로 돌아온 뒤 Manager에 포커스를 둔 채 `Alt+n`을 실제로 입력한다. 이때 플러그인이나 helper의 pane 제목을 세션 ID로 사용하지 않는다. 실제 이름이 `Session Manager`인 사용자 세션은 일반 대상으로 처리한다. 별도 welcome/Manager 전용 임시 세션에서 재현될 경우, 생성 경로와 UI 역할을 확인해 작업 세션 이력에서 제외할 수 있어야 한다. 이름이나 탭 모양으로 일괄 제외하지 않는다.
- 내장 동작은 이력이 없는 client에서 다음 활성 세션으로 갈 수 있다. 이미 종료된 세션과 키 입력 직후 닫히는 경쟁은 구분한다. 후자는 0.46.0 공통 재연결 문제로 전역 picker와 함께 M1에서 검증한다. Manager 경유에서 이력이 유실되거나 키가 소비돼 V4가 실패하면 native 키로 교체하는 결정을 보류한다. 원인에 따라 클라이언트에 귀속된 Manager 열기/키 전달 수정이나 해당 문제를 고친 Zellij 버전·최소 패치를 비교한다. 다른 활성 세션으로 우연히 이동하거나 레거시 pane 이력으로 돌아가는 경우는 합격으로 보지 않는다. [Zellij의 세션 전환](https://zellij.dev/documentation/inbox.html) · [Manager의 열기·전환 동작](https://zellij.dev/documentation/session-manager-alias.html)

`clear-defaults=true`를 유지해 기본 Ctrl 바인딩이 앱으로 새어 들어오지 않게 한다. 실제 사용하는 모드·키만 KDL에 남기고 동일 액션의 키 그룹은 합친다. 중복 내장 별칭과 배포 KDL의 기본값 설명 주석을 걷는다. 빈 `load_plugins`는 0.46.0 기본 background `zellij:bars`의 `link` 역할을 비활성화하는 설정이므로 보존한다. 생성기는 Fish 경로, 플랫폼별 클립보드와 Kitty 입력, 로컬 WASM 경로처럼 실제 치환만 맡긴다. 기존 `on_force_close "quit"`, `compact` 레이아웃, 사용자 모드와 도움말은 기능 수용 기준에 포함한다. 사용 확인 없이 단축키를 제거하지 않고, 도움말의 `Alt+n` 설명과 필요한 테스트를 갱신한다.

[Home Manager](../../../modules/zellij.home.nix)에서 `room.wasm`, `zestty.wasm`, `zestty` CLI/config를 정리하고 [패키지 정의](../../../dotfiles/zellij/packages.nix)의 대응 정의를 삭제한다. [Nix 테스트](../../../tests/zellij/config-navigation.test.nix)의 room 설치 단언을 관리 설치 제거 단언으로 바꾼다. 외부 pipe나 사용자 zestty 자동화가 발견되면 대체 진입점이나 영향 확인 후 제거한다. 캐시·사용자 파일·개인 세션은 유지한다.

## 에이전트 상태와 공개 사례

로컬 버전은 Zellij 0.46.0, Claude Code 2.1.326, Codex CLI 0.169.0, Kiro CLI 3.6.2다. Zellij 문서는 Claude Code 2.1.295 이상과 Codex CLI 0.163.0 이상을 명시하고, Codex 0.164.0부터 완료·실패·대기 사유를 설명한다. Kiro에 대해서는 Zellij 표의 확인 상태가 제한적이지만 Kiro 자체 문서는 V2/V3의 OSC 7501 출력을 명시한다. 세 도구에서 실제로 받는 이벤트는 V6에서 관찰한다. [Zellij 통합 문서](https://zellij.dev/documentation/inbox-integrations.html) · [Kiro 터미널 상태](https://kiro.dev/docs/cli/terminal-ui/)

| 기능 | 근거와 결정 |
| --- | --- |
| 에이전트 식별 | `program_status[].app`의 확인된 값으로 구별한다. app이 없으면 정확히 알려진 실행 파일 메타데이터 또는 사용자의 명시적 라벨만 식별 근거로 쓴다. 프로세스 이름이나 현재 보호 명령 판정으로 작업 상태를 추론하지 않는다. |
| 작업 상태 | pane 전체의 `program_status`에서 `Idle/Working/Blocked/Done/Error`를 읽고, `kind`가 있으면 승인·질문·인증을 구별한다. `id`가 붙은 작업별 보고는 pane 전체 상태 판단과 완료 알림에 사용하지 않는다. 출처가 일반 알림이면 에이전트 상태로 바꾸지 않는다. `clear`, pane 종료·재시작, 상태 정보 부재에서는 이전 배지를 재사용하지 않는다. 에이전트가 내려갔는지 판별할 수 없는 마지막 이벤트는 마지막 보고로 표시한다. `Done`은 보고한 작업/턴 종료를 뜻한다. |
| 어디서 무엇을 하는지 | 팔레트의 pane 행에 에이전트·상태와 세션/탭을 표시하고 검색할 수 있게 한다. 작업 이름은 pane 전체 보고의 명시적 제목이나 pane에 지정된 제목으로 제공한다. 상태 메시지 본문·프롬프트·스크롤백은 상태 판정이나 저장에 쓰지 않는다. |
| 실시간 확인 | 관리 설정에서 `attention`을 켜고 에이전트 상태 변경을 데스크톱 배너로 전달한다. Session Manager의 `sessions_only` 설정으로 Inbox 탭을 숨긴다. 초기 화면 카드와 내장 데스크톱 배너는 끈다. AGENTS는 열 때 상태를 조회한다. [Zellij Inbox](https://zellij.dev/documentation/inbox.html) |
| 선택형 `zjstatus` | `pipe` 위젯은 외부에서 제공한 마지막 텍스트를 그리고 `command` 위젯은 간격마다 명령을 실행한다. 내장 Inbox에 없는 집중 요약이 필요하면 별도 opt-in 레이아웃에 로컬 고정 WASM과 이벤트 기반 `pipe`만 실험한다. 먼저 0.46.0 WASM의 attention 이벤트로 상태 개수 집계와 초기·clear 처리가 가능한지 확인한다. provider별 상세 정보는 이벤트에서 직접 확인될 때만 표시한다. 기본 설정에는 polling·외부 WASM을 추가하지 않는다. `events` CLI는 0.46.1 이상이다. [zjstatus 위젯](https://github.com/dj95/zjstatus/wiki/4-%E2%80%90-Widgets) · [0.46.0 이벤트 타입](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/data.rs#L1358-L1366) · [Zellij CLI 이벤트 버전](https://zellij.dev/documentation/zellij-events.html) |
| 훅과 참고 사례 | `claude-zellij-whip`의 알림에서 정확한 pane으로 이동하는 패턴을 참고한다. Claude Code와 Kiro 훅으로 일부 생명주기 신호를 보완할 수 있지만 버전·승인 종류와 훅 실패 시 동작이 다르다. 기본은 앱이 보고한 상태이며, 누락이 재현된 이벤트에 한해 후속으로 검토한다. [whip 구현 사례](https://github.com/rvcas/claude-zellij-whip) · [Claude Code 훅](https://code.claude.com/docs/en/hooks) · [Kiro 훅 변환](https://kiro.dev/docs/cli/v3/hooks-migration/) |

### AGENTS와 탭 미리보기

기존 floating picker, fzf 및 탭 프리뷰를 재사용한다. `Alt+a`는 미사용 Zellij 입력 모드인 `tmux`로 전환한다. `s` 키가 해당 클라이언트의 플러그인 인스턴스를 시작하면 네이티브 배치 조회 한 번으로 후보를 수집한다. 화면에는 터미널 셀 폭으로 정렬한 다섯 열을 그리고 전체 검색 값은 선택 레코드에 둔다. 같은 표시가 겹치면 pane 번호를 붙이고 선택한 pane을 프리뷰 테두리에서 표시한다. 작업은 검증된 pane 전체 보고의 `title` 또는 pane 제목, 시간은 Zellij 0.46.0의 `updated_ms`에서 읽는다. `msg`는 사용하지 않는다. 선택한 행의 세션 지문을 확인한 뒤 해당 탭의 분할 화면을 300ms 안에 읽는다. 현재 브랜치 확인은 선택된 pane의 절대 cwd에서 기한을 둔 로컬 조회로 처리한다.

picker는 Enter 시 현재 세션의 대상 pane과 tab ID를 다시 확인하고, 인스턴스 ID로 지정한 플러그인에 helper ID와 이동 위치를 전달한다. 플러그인은 자기 helper의 종료를 받아 정리한 뒤 해당 클라이언트에서 pane 포커스를 이동한다. 다른 세션의 행은 검색과 미리보기에 제공하고 Enter 시 Session Manager로 안내한다. 같은 이름으로 다시 시작한 서버에도 붙을 수 있던 경로를 제한한 결정은 [M3 개선안](m3-improvement-plan.md)에 기록한다.

### 완료 알림

Zellij 서버가 OSC 7501 pane 전체 상태의 변화를 집계 전에 `zellij-nav-root-report-v1` 이벤트로 발행한다. 한 쓰기에 `Done → Idle → Done`이 들어와도 순서가 보존된다. 세션마다 백그라운드 공유 플러그인 하나가 클라이언트 연결 여부와 무관하게 이벤트를 받는다. 이전 상태는 플러그인 메모리에 두며 같은 상태 반복, 읽음, 음소거, 하위 작업과 일반 명령 결과는 배너를 만들지 않는다. `Alt+a → n`은 키를 누른 클라이언트의 `GoToNextAttention`을 호출한다.

- claude-zellij-whip은 알림에 세션·탭·pane을 보존하고 클릭 시 해당 작업으로 돌아간다. Herdr는 완료와 입력 대기를 알리고 돌아가기 키를 제공한다. 이 구현은 같은 흐름을 위해 배너에 출처를 표시하고 사용자의 명시적 키 입력으로 전환한다. [claude-zellij-whip](https://github.com/rvcas/claude-zellij-whip) · [Herdr 알림 설정](https://github.com/herdrdev/herdr/blob/master/docs/versions/0.9.5/website/src/content/docs/configuration.mdx)
- WezTerm의 OSC 사용자 변수 사례는 토스트와 pane 전환을 결합한다. Zellij의 OSC 알림은 에이전트가 실행된 세션에 연결된 WezTerm에만 전달된다. 분리된 세션을 지원하기 위해 Home Manager가 선택한 로컬 OS 백엔드를 호출한다. [WezTerm hook 사례](https://zenn.dev/khasegawa/articles/3eb5a8d7c3e3cb) · [Zellij 알림 전달](https://zellij.dev/documentation/compatibility.html#desktop-notifications)

pane 전체 상태가 `Done`, `Blocked`, `Error`에 진입하면 로컬 배너에 에이전트, 상태, 작업 제목, 세션·pane을 표시한다. 현재 보고의 제목, 같은 작업의 직전 제목, AGENTS와 동일한 규칙의 pane 제목 순으로 사용한다. 프롬프트·응답·하위 작업 본문을 읽거나 전달하지 않는다. 배너 실행에는 macOS의 `terminal-notifier` 또는 Linux 데스크톱의 `notify-send`를 쓴다. macOS 클릭 콜백은 알림의 세션 이름과 소켓 설정을 전달한다. WezTerm의 `list-clients`와 `list`에서 가장 최근에 포커스된 pane의 tty를 얻고, 그 tty에 연결된 Zellij 클라이언트가 기존 `SwitchSession`으로 전환한다. 같은 세션이면 포커스만 복원한다. 재연결 시에는 정확히 같은 이름의 활성 세션을 요구한다. [Zellij OSC 7501 통합](https://zellij.dev/documentation/inbox-integrations.html) · [terminal-notifier 클릭 동작](https://github.com/julienxx/terminal-notifier#click-actions) · [WezTerm list-clients](https://wezterm.org/cli/cli/list-clients.html)

- tmux는 클라이언트를 지정해 기존 터미널의 세션을 바꾼다. Zellij에서는 로컬 클라이언트가 자신의 tty에 대한 요청을 받아 기존 전환을 실행하므로, 같은 소켓의 다른 클라이언트가 최근에 입력했어도 알림 경로를 가로채지 않는다. 재접속한 새 클라이언트는 이전 버전의 로컬 세션 서버와 기존 전환 메시지를 사용한다. [tmux switch-client](https://github.com/tmux/tmux/blob/master/cmd-switch-client.c) · [Zellij 클라이언트 지정 제안](https://github.com/zellij-org/zellij/issues/5624)
- wezterm-claude-notify는 기존 WezTerm pane으로 돌아간다. Zellij Session Manager와 noren은 기존 클라이언트에서 세션을 전환한다. 여기서는 발신 세션에 붙은 터미널이 없어도 클릭 시점의 WezTerm tty를 사용한다. [wezterm-claude-notify](https://github.com/julbr/wezterm-claude-notify/blob/main/docs/DESIGN.md) · [Zellij Session Manager](https://zellij.dev/documentation/session-manager-alias.html) · [noren](https://github.com/MaySeikatsu/noren)

Codex의 선택형 `UserPromptSubmit` 훅은 사용자 턴의 식별자를 등록하고 `notify`가 그 턴의 종료를 보고하면 로컬 배너를 보낸다. 자동 제목 생성처럼 훅이 실행되지 않는 내부 턴과 이미 보낸 턴은 건너뛴다. `Stop` 콜백은 다른 훅의 계속 실행 결정보다 먼저 도착할 수 있어서 완료 시점으로 사용하지 않는다. 최근 128개 식별자의 해시와 전달 여부만 로컬에 보관한다. 훅 경로에서는 세션과 확인 가능한 pane 위치를 표시한다. [Codex 훅](https://developers.openai.com/codex/hooks)

| 단계 | 완료 기준 |
| --- | --- |
| AGENTS | 80·120열 실제 PTY에서 상태 요약, 정렬, 한글 제목 검색, 선택과 키보드 포커스, 기본 프리뷰와 토글, 부분 결과를 확인한다. |
| 완료 | 다른 탭·세션에서 생산한 native 상태와 작업 제목을 배너로 확인한다. `Done → Idle`, 중복, 하위 작업/일반 알림을 관찰한다. 실행 중인 세션과 종료된 세션의 클릭 동작을 검증한다. 설치된 공식 완료 훅의 입력 계약을 합성 fixture로 검증한다. |
| 성능 | 이전 M3와 같은 8·24세션으로 메뉴와 목록을 비교하고, 프리뷰 지연과 60초 유휴 호출을 별도로 측정한다. |

## 다음 구현 단계

[M1–M3 및 완료 조건](milestones.md) · [수용 시나리오](verification.md) · [성능 한도](performance.md)

## 관리 패키지 경계 정리

`dotfiles/zellij/packages.nix`가 고정된 nixpkgs 원본, Cargo 의존성, Rust 도구체인, 패치와 WASM 자산을 조합한다. `modules/zellij.home.nix`가 이를 한 번 가져와 실행 파일, Fish 함수와 자동완성, 설정과 플러그인 링크, 기존 권한 등록에 연결한다. 관리 래퍼는 nixpkgs의 `zellij.override`에 관리 네이티브 패키지를 넘겨 조합한다. Darwin의 WASM 의존성은 기존 최종 stdenv의 OpenSSL을 가리키는 `openssl_3_5`를 사용한다.

네이티브 패치는 조회와 endpoint 지문, 순서가 보존되는 root attention, WezTerm client 및 exact attach로 나눈다. `bars`와 `session-manager`는 각각의 패치로 빌드하고 기존 `zellij:` 경로에 내장한다. upstream 로더가 내장 WASM을 우선하고 숨긴 bar도 `zellij:bars`를 조회하기 때문이다. R1–R9의 장기 목표 중 현재 구현 범위는 [M3 구현 결과](m3-improvement-plan.md#구현-검토-요청)에 따른다.

| Step | 작업 | 완료 기준 |
| --- | --- | --- |
| 1 | 기준선 및 RED 고정 | 현재 인덱스와 M3 릴리스를 기록한다. stock 격리와 패치 연결 단언이 각각 현 구현에서 실패하고 기존 가드는 통과한다. |
| 2 | 패키지 소유권 이동 | 원래 빌드 동작으로 세 시스템의 패키지·Home Manager 연결을 비교한다. stock과 관리 래퍼가 구분되고 Fish 완성, 스크립트, 권한 등록이 관리 바이너리를 가리킨다. |
| 3 | Rust 패치 분리 | 고정 소스의 기존 postPatch 결과와 파일 단위로 비교한다. Cargo 의존성과 WASM 대상은 유지하고, Nix는 내장 WASM 배치만 맡는다. |
| 4 | 독립 인수 검증 및 리뷰 | Darwin 릴리스, 격리 기능 테스트, 8·24세션 A/A와 A/B, Linux 평가를 확인한다. 사용자 리뷰에는 변경 의도, 측정값, 직접 확인이 남은 항목을 함께 전달한다. |

두 개의 코드 변경을 각각 입증할 수 있어 위 Step으로 진행한다. A 등급 검증은 Nix 평가, postPatch 트리 비교, Rust 단위 테스트와 Bats다. B 등급 검증은 Darwin 실제 릴리스의 격리 PTY, 반복 측정, macOS GUI 클릭 및 Linux 네이티브다. 성능은 같은 워크로드의 p95, 전체 결과 수와 CLI 호출 수로 비교한다. 활성화 후 롤백이 필요하면 이전 Home Manager 세대를 단위로 복원한다.
