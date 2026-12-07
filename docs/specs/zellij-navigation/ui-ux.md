# Zellij 탐색 UI/UX 스펙

[요구사항](requirements.md) · [설계](design.md) · [검증](verification.md) · [성능](performance.md)

## 팔레트

기존 floating fzf를 검색창, 후보 목록, 한 줄 키 안내로 구성한다. 어느 세션의 탭이나 pane인지 각 행에서 바로 확인한다. 같은 키 조합으로 같은 종류의 검색을 여는 방식을 사용한다.

| 키 | 검색 범위 | 행에 표시할 정보 |
| --- | --- | --- |
| `Alt+Shift+S` | 활성 세션 | 세션 이름과 현재 세션 표시 |
| `Alt+Shift+T` | 모든 활성 세션의 탭 | 세션 / 탭 |
| `Alt+Shift+P` | 모든 활성 세션의 터미널 pane | 세션 / 탭 / pane, 확인된 에이전트와 상태 |
| `Alt+Space` | 세션, 탭, pane, 기존 명령 | `Session`, `Tab`, `Pane`, `Command` 구분과 각 후보의 정보 |

```text
Search all > review
Enter  Open     Ctrl+/  Preview     Esc  Close

> Pane  payments / review / Claude Code    Needs input (approval)
  Tab   payments / review
  Pane  infra / review / Codex CLI         Working
  Tab   infra / review
```

화면 문구와 데이터는 예시다. 키 입력은 기존 fzf 방식을 따른다. 검색은 세션·탭·pane 이름, 에이전트 이름과 표시되는 상태 텍스트에 걸쳐 동작한다. 좁은 화면에서 줄였더라도 검색은 원래 이름 전체에 적용한다. 같은 이름은 세션과 탭을 함께 보여 구분한다. 그래도 구분되지 않는 행에만 `#7`처럼 탭 또는 pane ID를 붙인다. 첫 화면에서는 같은 종류 안에 현재 세션의 후보를 먼저 두고, 입력을 시작하면 검색 순위를 적용한다.

## 미리보기와 작은 화면

- 팔레트를 열면 미리보기가 함께 표시된다. 세션 행은 메타데이터, 탭 행은 선택한 탭의 분할 배치와 pane 화면, pane 행은 해당 pane 화면을 표시한다. 탭 화면은 행을 선택할 때 캡처하며 미리보기 폭과 높이에 맞춰 각 pane의 내용을 잘라 낸다. 목록은 캡처 중에도 검색할 수 있다. 캡처 실패는 대상 이름과 함께 표시하고, 일부 pane만 받지 못했으면 해당 칸에 `Screen unavailable`을 표시한다. `Ctrl+/`로 미리보기를 숨기거나 다시 열 수 있고, 검색어·선택·포커스·이력은 유지된다.
- 넓은 helper에서는 오른쪽, 좁은 helper에서는 목록 아래에 미리보기를 배치한다. 초기 기준은 **helper 너비 100열**이다. 80열 터미널에서도 검색창, 대상 세션 구분, `Enter`와 `Esc` 안내를 읽을 수 있어야 한다. 같은 이름을 구분할 정보는 먼저 남기고 긴 경로를 줄인다. 전체 이름은 미리보기에서 확인할 수 있다.
- 선택은 `>`와 색상으로 표시하고 상태·현재 세션·오류는 텍스트로도 표기한다. 한글·공백·긴 경로가 있는 행에서도 선택 표시와 각 후보의 구분이 유지돼야 한다.

## 로딩, 빈 결과와 실패

| 상황 | 사용자에게 보이는 동작 |
| --- | --- |
| 목록 수집 중 | helper에 `Loading tabs…`처럼 현재 검색 종류별 안내를 한 줄 표시한다. |
| 일부 세션 조회 실패 | `2 sessions unavailable`을 표시하고 이미 받은 후보는 그대로 선택할 수 있다. 다음에 팔레트를 열면 목록을 새로 읽는다. |
| 검색어와 일치하는 후보 없음 | `No matches`를 표시한다. 검색어를 지우면 원래 후보로 돌아간다. |
| 활성 후보 없음 또는 목록 조회 자체가 실패 | `No active sessions`와 `Could not list sessions`를 구별한다. 활성 세션은 있지만 해당 모드의 후보가 없으면 `No tabs available`처럼 검색 종류를 표시한다. `Esc`로 원래 화면에 돌아간다. |
| 선택한 대상이 사라짐 또는 안전한 이동 불가 | `Pane closed · Reopen picker to refresh` 또는 `Could not switch this client`처럼 이유를 표시한다. 안내를 읽고 `Esc` 또는 `Enter`로 닫는다. |
| 정상 이동 또는 취소 | picker를 닫는다. 정상 이동은 대상 화면이, 취소는 원래 작업 화면이 보인다. |

## Session Manager와 에이전트 상태

- `Alt+s → w`와 팔레트의 `Session Manager` 명령은 Inbox 탭을 숨긴 같은 내장 세션 관리 화면을 연다. Manager를 열고 취소한 뒤에도 `Alt+n`은 직전 작업 세션으로 간다. 작업 세션 A에서 Manager로 B에 연결했다면 두 번의 `Alt+n`으로 A를 거쳐 B로 돌아온다. `Alt+Shift+N`은 직전 pane, `Alt+/` 도움말은 두 동작을 각각 이름 붙여 보여 준다.

### AGENTS

`Alt+a`를 누르면 상태 표시줄에 `AGENT`가 표시되고 현재 작업 화면에서 다음 키를 기다린다. `s`가 AGENTS를 열고 `Esc`는 원래 작업으로 돌아간다. 두 단축키는 `Alt+/`에서 `AGENTS`로 찾을 수 있다. 좁은 화면에는 표 아래, 넓은 화면에는 오른쪽에 선택한 탭의 화면을 열린 상태로 배치한다.

```text
AGENTS   8 total   ALL SESSIONS
! 0 Wait   ✓ 2 Done   ● 2 Run   ○ 4 Idle
Search agents…                                                8/8
  STATE     AI          SESSION            TASK                AGE
› ✓ Done    Codex       FV458-RTU          리뷰 수정 반영      2m
  ✓ Done    Codex       KNOWLEDGE          v10 발표자료 변환   5m
  ● Run     Codex       DV148-EPHEMERAL    M2 검증 및 커밋     3m
  ○ Idle    Claude Code KNOWLEDGE          —                   21m
────────────────────────── Tab Preview ───────────────────────────
FV458-RTU / Tab 1 · FV-458
[선택한 탭의 분할 화면]
↵ Open   j/k Move   / Find   Tab Preview   Esc Close
```

요약에는 전체 조회 결과를, 검색창 오른쪽에는 필터 결과를 표시한다. 오류와 미확인 건수는 있을 때 추가한다. 행은 입력 필요 → 오류 → 실행 → 완료 → 대기 → 미확인 순이다. 입력이 필요한 사유는 승인·질문·로그인으로 구별한다. `AI` 열에는 `Codex`, `Claude Code`, `Kiro CLI`를 표시한다. `AGE`는 화면을 연 시점 기준 마지막 pane 전체 보고의 상대 시간이다. 보고가 없으면 `—`를 표시한다. 작업 제목과 브랜치도 확인 가능한 값만 표시한다.

처음에는 `j/k` 또는 ↑/↓로 이동하고 바로 검색어를 입력할 수 있다. `/` 뒤에는 j·k·/도 검색 문자로 입력되며, ↑/↓로 옮긴다. 잘린 세션·탭·작업 이름도 검색할 수 있다. `Tab`과 `Ctrl+/`로 프리뷰를 토글한다. 검색어와 선택 행은 유지한다. 빈 목록, 검색 결과 없음, 조회 일부 실패, 탭 프리뷰 실패를 구분한다. `Enter`는 이 클라이언트를 선택한 세션의 탭과 pane으로 이동한다. pane이 이미 닫혔으면 화면을 새로 열도록 안내한다.

### 완료를 알아차리는 흐름

에이전트가 완료·입력 대기·실패를 보고하면 작업 포커스를 유지한 채 OS 배너를 보낸다. 예를 들어 제목은 `Claude Code · Needs input`, 본문은 `Zellij session · feature-x · pane 2`다. macOS에서는 배너를 클릭해 지금 포커스된 WezTerm pane 안에서 해당 세션으로 이동한다. 입력 대기에는 `Alt+a → n`으로 확인할 pane도 열 수 있다. 여러 완료를 비교할 때는 `Alt+a → s`에서 세션 이름으로 검색하고 탭을 미리 본 뒤 `Enter`로 이동한다. 프롬프트·응답·작업 경로는 배너에 싣지 않는다.

## UI 수용 기준

- V1에서 80열과 120열, 색상 없는 환경, 한글·공백이 있는 중복 이름으로 대상 세션을 구분하고 선택할 수 있는지 확인한다.
- V3에서 부분 조회, 검색 결과 없음, 대상 종료를 서로 다른 안내로 확인한다. 미리보기를 열고 닫아도 검색어와 선택 행이 유지된다.
- V4에서 Manager 두 진입점과 `Alt+n`을 실제 키로 눌러 같은 PTY의 화면을 확인한다. V6에서는 색상 없이도 승인 대기와 상태 미확인을 구별한다.
- V6a에서 두 키를 연이어 누르면 floating 상태창이 하나만 보이고, 취소와 선택이 원래 client에서 동작하는지 확인한다. V8에서는 다른 세션의 완료를 OS 배너로 알아차리고 `Alt+a → n`으로 돌아가는 흐름을 확인한다.
- 첫 화면과 미리보기는 각각 [P1과 P4](performance.md)의 성능 기준을 따른다. Manager를 경유한 왕복은 P5를 사용한다.
