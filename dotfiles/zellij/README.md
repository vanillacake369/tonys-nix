# Zellij Navigation

이 디렉터리는 Zellij 키 설정, Rust 탐색 CLI와 플러그인의 패키징을 관리한다.

## Philosophy

- Zellij은 `Alt` direct binding과 native mode를 맡고, foreground TUI는 `Ctrl`과
  plain search input을 소유한다.
- 탐색 명령은 같은 Rust 바이너리를 실행한다. Bash는 Home Manager의 플러그인 권한 등록에만 쓴다.
- Navigation state는 "현재 위치"가 아니라 "돌아갈 위치"를 기록한다. 그래서 picker
  이동과 context toggle은 같은 `previous-target` 계약을 공유한다.
- Protected client는 기본적으로 보수적으로 다룬다. 장시간 실행 명령이 감지되면
  same-client CLI mutation은 막고, plugin/sidecar 경로는 명시적인 strategy일 때만
  사용한다.

## Structure

- `config.kdl.base`: key namespace와 Zellij plugin wiring의 source template.
- [`packages.nix`](packages.nix)는 관리 Zellij와 탐색 CLI, WASM 플러그인의 빌드를 선언한다.
  고정 버전에 적용하는 변경은 [네이티브](native.patch)와 [내장 UI](builtin-ui.patch) 빌드 단위로 둔다.
- `scripts/`: Home Manager의 WASM 권한 등록 스크립트.
- `nav/`: 탐색 정책과 Zellij·fzf 연동을 기능별 파일에 둔 Rust CLI.
- `nav-plugins/`: protected navigation의 switcher와 데스크톱 알림의 notifier를 빌드하는 Rust WASM 프로젝트.

패치는 Nix가 가져온 Zellij 0.46.0 소스에 빌드 전에 적용한다. 네이티브 패치는
세션 조회, 현재 WezTerm 클라이언트 전환, 알림 이벤트를 추가한다. 내장 UI 패치는
compact bar와 Session Manager에 적용한다.

## Project sessions

`zellij-nav projects --json`은 중앙 `projectRoots`에 선언된 root의 직계 디렉터리를 canonical path로
중복 제거해 `path`, `display_name`, `session_name`, `connect_session_name`, `layout`
모델을 출력한다.
`ZELLIJ_REPO_ROOTS`의 colon-separated roots로 탐색 위치를 덮어쓸 수 있다. 같은
세션 이름은 유일한 정규화 basename을 그대로 사용한다. 같은 basename이 여러 roots에
중복되거나 macOS Unix socket 경로 한도를 넘는 경우에만 canonical path의 안정적인 hash
suffix를 붙인다. `repo-to`에서 basename이
중복되면 임의로 첫 항목을 고르지 않고 후보를 포함한 ambiguity error를 반환한다.
프로젝트 목록 변경으로 충돌이 사라져도 활성 hash session은 종료될 때까지 재사용하고,
새 충돌이 생겼을 때 모호한 basename session이 활성 상태라면 작업 상태가 둘로 갈라지지
않도록 자동 생성을 중단한다. 해당 session을 종료한 다음 실행하면 경로별 hash session으로
전환된다.

프로젝트별 layout은 [Home Manager 모듈](../../modules/zellij.home.nix)의 중앙 `projectLayouts` attrset에
canonical path 또는 basename key로 선언한다. 저장소 안의 설정 파일이나 명령은 읽거나
실행하지 않는다. 매핑이 없으면 JSON `layout`은 `null`이며 새 세션은 프로젝트 cwd에서
전역 `default_layout`(현재 `compact`)을 그대로 따른다.

interactive Fish에서 인자 없이 `zellij`을 실행하면 `auto-project`가 먼저 현재 cwd에
해당하는 프로젝트 하나를 고른 뒤 그 session만 생성하거나 연결한다. sibling 프로젝트는
미리 만들지 않으며, root 자체나 그 밖의 경로에서는 session을 만들지 않고 실제 Zellij의
일반 동작을 그대로 따른다.
명시적 subcommand와 option이 있는 호출도 항상 원본 Zellij으로 전달한다. 기존 Zellij
안에서 재호출하면 선택된 project session을 background로 만든 뒤 sidecar가 별도 TTY
client를 연결하며, foreground Zellij을 중첩하지 않는다. 사용자가 sidecar 명령을 직접
실행할 필요는 없다. `zellij-nav repo`와
`repo-to`는 동일한 discovery/model을 사용하는 수동 CLI fallback이다.
`Alt-s`, `r` 또는 `zellij-nav reload-projects`는 선언된 프로젝트 전체를 명시적으로
background 생성한다. 이미 실행 중인 session은 그대로 두고, attach·switch·kill은 하지
않는다. 개별 생성 실패가 있어도 나머지를 계속 처리한 뒤 실패를 모아 반환한다.

## Principles

- 기능별 파일은 데이터 모델과 정책을 함께 둔다. 외부 호출은 기능별 인터페이스로 주입해 테스트한다.
- 상태 갱신은 짧은 filesystem lease lock 안에서 수행한다. 외부 store보다 atomic
  directory lock이 이 문제의 실패 범위를 작게 만든다.
- Helper pane은 검증된 경우에만 self-close한다. 불확실한 상황에서는 사용자 작업 pane을
  닫는 것보다 helper가 남는 편이 낫다.
- Persistent status/layout 경로에서는 Zellij CLI를 반복 호출하지 않는다. navigation
  command는 사용자의 명시적 key action에 의해 실행된다.

## AGENTS와 완료 알림

`just apply home` 이후 시작한 Zellij 세션에서 `Alt+a`를 누르면 상태 표시줄과
도구 설명에 `AGENT`가 표시된다. 설정 화면도 `AGENT`로 표시하며, KDL에는
Zellij의 내장 모드 식별자 `tmux`를 저장한다. 기존 서버의 표시를 갱신하려면
pane 작업을 마친 뒤 새 관리 서버를 시작한다. `Alt+a → s`로 실행 중인 세션의
에이전트를 검색하고 미리 볼 수 있다. `j/k`로 행을 옮기고 `/`로 검색하고
`Tab`으로 미리보기를 토글한다.
`Ctrl+r`로 목록을 새로고침하면 검색어와 계속 선택할 수 있는 행을 유지한다.
`Enter`는 현재 세션의 pane을 열고 `Esc`는 원래 화면으로 돌아간다. 다른 세션을
열려면 `Alt+s → w`로 세션을 선택한 뒤 AGENTS를 다시 연다. 팔레트의
`Session Manager`도 같은 목록을 연다. compact bar의 `!N`은 현재 세션에서
입력 대기 또는 실패 상태인 pane 수를 표시한다.

관리되는 Zellij로 새로 시작한 세션은 완료·입력 대기·실패를 보고한
백그라운드 에이전트에 OS 배너를 보낸다. 같은 출력 묶음에서 완료 상태가
대기 상태로 바뀌어도 완료 신호를 전달한다.
배너에는 에이전트 이름, 상태, AGENTS에서 쓰는 작업 제목과 세션·pane 번호가
표시된다. 제목이 비어 있으면 해당 에이전트의 마지막 작업 제목이나 pane 이름을
사용한다. 작업 제목을 확인할 수 없으면 `—`를 표시한다. macOS에서 배너를
클릭하면 현재 포커스된 WezTerm pane의 Zellij 클라이언트가 알림의 실행 중인
세션으로 이동한다. `Alt+a → n`은 다음 확인 대상 pane을 열고 `Alt+a → s`는
에이전트를 찾고 미리 본다.

1. 적용 전에 열어 둔 WezTerm의 Zellij는 같은 pane에서 `Alt+s → d`로 분리한
   뒤 `~/.config/zellij/scripts/zellij attach '기존-세션-이름'`으로 다시 연결한다.
2. 그 세션에서 `~/.config/zellij/scripts/zellij-nav agent-notify test`를 실행한다.
   다른 macOS 앱에 있다가 배너를 클릭하면 기존 WezTerm으로 돌아간다.
3. 이미 사용 중인 세션이 둘이면 첫 세션에서 테스트를 보낸 뒤 `Alt+s → w`로
   두 번째 세션을 열고 배너를 클릭한다. 같은 WezTerm pane에서 첫 세션이 보여야 한다.

현재 WezTerm pane이 일반 셸이거나 알림을 보낸 세션이 종료된 경우 그 화면을 유지한다.
같은 이름으로 시작한 새 세션도 이전 알림의 대상에서 제외한다. 전환 요청이 접수된 뒤
연결 전에 대상이 사라지면 살아 있는 출발 세션으로 돌아간다.
macOS 시스템 설정에서 `terminal-notifier` 알림을 허용한다. Linux의 데스크톱
알림은 로컬 알림 서비스를 사용한다. 새 관리 Zellij는 인스턴스 정보가 없는
예전 배너에서 받은 전환 요청을 거절한다. 이전 서버에서도 배너는 표시되며,
자동 알림에서 클릭 이동을 사용하려면 새 관리 서버와 클라이언트를 시작한다.

### Codex 훅을 쓰는 경우

Codex 완료 배너는 사용자 턴 종료 훅으로 받을 수 있다. 이 훅을 등록했다면 완료
배너가 겹치지 않도록 새 세션을 `ZELLIJ_NAV_CODEX_NOTIFY=hook zellij -s notify-work`로
시작한다. Codex의 입력 대기와 실패, 다른 에이전트의 상태는 native 보고를 사용한다.

Codex의 사용자 설정 `config.toml`에 다음 항목을 추가한다. 기존 `notify`가 있으면
기존 동작과 함께 두 명령을 호출하는 래퍼를 사용한다. 예시의 절대경로는
`command -v zellij-nav`의 출력으로 바꾼다.

```toml
notify = ["/absolute/path/zellij-nav", "agent-notify", "codex"]
```

같은 설정 디렉터리의 `hooks.json`에서 기존 훅과 함께 다음 항목을 등록한다.
Codex를 다시 열고 `/hooks`로 사용자 훅을 확인 및 승인한 다음, 응답이 돌아오는
작은 요청을 보낸다. 공유 daemon을 쓰는 환경에서는 이번 확인을
`codex --no-daemon`으로 실행한다. 사용 중인 Agent Harness가 설정을 관리하면
같은 두 항목을 Harness의 Codex 설정 소스에 추가한다.

```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/absolute/path/zellij-nav agent-notify codex-prompt",
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

기본 배너는 에이전트가 터미널에 쓰는 OSC 7501 상태를 사용한다. 클라이언트가
분리돼 있어도 세션의 백그라운드 플러그인이 pane 전체의 `Done`, `Blocked`,
`Error` 상태 변경을 받아 전달한다. 음소거·읽음·중복 상태와 내부 하위 작업 보고는
건너뛴다. 작업 제목만 전달하며 프롬프트와 답변 본문은 사용하지 않는다.
Zellij 0.46.0이 `Done → Idle`을 한 번에 처리하거나 벨을 우선 표시하면 완료
이벤트가 생략될 수 있다. 위 Codex 훅은 사용자 턴 ID로 이 경우를 보완한다.
훅 알림은 제목 없이도 해당 Zellij 세션으로 연결할 수 있다. 기본 배너에는 사용 중인 에이전트 빌드의 OSC 7501 상태 전송이 필요하다.
[Zellij Inbox](https://zellij.dev/documentation/inbox.html) ·
[Codex hooks](https://developers.openai.com/codex/hooks)

## 검증

`just test`는 생성 KDL, Home Manager 배선, Rust 정책과 Zellij CLI의 통합 흐름을 확인한다.
변경 범위가 좁으면 `bats tests/zellij-picker.bats`처럼 해당 테스트 파일을 실행한다.

관리 Zellij를 실제로 빌드한 뒤 UI나 패키징을 확인할 때는 사용자 홈·캐시·소켓과 분리한
PTY에서 두 세션과 두 클라이언트를 쓴다. 선택을 요청한 클라이언트만 움직이는지, 선택
직전에 대상이 사라져도 이력이 보존되는지, 분리된 세션의 완료 보고가 알림으로 전달되는지
확인한다. 데스크톱 알림은 테스트용 백엔드로 페이로드와 중복 호출을 확인할 수 있다.
