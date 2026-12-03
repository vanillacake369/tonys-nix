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

- `Alt+s → w`와 팔레트의 `Session Manager` 명령은 같은 내장 화면을 연다. Manager를 열고 취소한 뒤에도 `Alt+n`은 직전 작업 세션으로 간다. 작업 세션 A에서 Manager로 B에 연결했다면 두 번의 `Alt+n`으로 A를 거쳐 B로 돌아온다. 왕복 자체에 별도 팔레트를 띄우지 않는다. `Alt+Shift+N`은 직전 pane, `Alt+/` 도움말은 두 동작을 각각 이름 붙여 보여 준다.

### Agent 메뉴와 상태창

`Alt+a`(소문자)는 작은 floating 메뉴를 연다. 이어서 `s`를 누르면 같은 영역이 에이전트 상태 목록으로 바뀐다. `Esc`는 두 화면 어디서든 원래 작업으로 돌아간다. 메뉴에서 다른 키를 눌러도 명령은 실행되지 않는다.

```text
Agent
s  Status     Esc  Close

Agent status >
Enter  Open     Esc  Close

> Needs input (approval)   Claude Code   payments / review / agent
  Working                  Codex CLI     infra / deploy / agent
  Done                     Kiro CLI      tooling / tests / agent
```

상태 목록은 입력 필요 → 오류 → 실행 → 완료 → 대기 → 미확인 순으로 먼저 보여 준다. 입력을 시작하면 검색 순위를 적용한다. 보고 시점의 상태를 보여 주며 다시 열면 새로 조회한다. 에이전트만 식별됐으면 `Status unknown`, 최신 상태인지 확인할 수 없는 보고에는 `Last reported`를 쓴다. 조회한 세션에 에이전트가 없으면 `No agents found`라고 표시하고 일부 조회가 실패했다면 그 수도 함께 표시한다. 일반 팔레트에서도 같은 상태 문구를 쓴다. `Enter`는 기존 pane 이동 경로를 사용하고 목적지가 확인되지 않으면 실패 이유를 보여 준다.

### 완료를 알아차리는 흐름

후속 단계에서 다른 세션의 에이전트가 완료하면 현재 작업 화면에 확인 가능한 표식이 남고, `Alt+s → i`로 내장 Inbox를 연다. Inbox에서 항목을 선택하고 `Enter`를 누르면 원래 작업 pane으로 간다. 현재 화면을 빼앗는 팝업이나 자동 이동은 기본 흐름에 넣지 않는다. 현재 작업 화면의 내장 표식이 완료를 충분히 알려 주지 못하는 경우에는 `1 agent done`처럼 미확인 개수만 표시하는 방법을 검토한다. `Done`은 에이전트가 보고한 응답·실행 종료다. 후속 작업까지 모두 끝났다고 알리려면 별도의 명시적 종료 신호가 필요하다.

후속 단축키 후보 `Alt+a → i`는 같은 client에서 Inbox를 열 수 있다고 확인한 뒤 메뉴에 추가한다. 이 시나리오의 기본 Inbox 진입점은 `Alt+s → i`다.

## UI 수용 기준

- V1에서 80열과 120열, 색상 없는 환경, 한글·공백이 있는 중복 이름으로 대상 세션을 구분하고 선택할 수 있는지 확인한다.
- V3에서 부분 조회, 검색 결과 없음, 대상 종료를 서로 다른 안내로 확인한다. 미리보기를 열고 닫아도 검색어와 선택 행이 유지된다.
- V4에서 Manager 두 진입점과 `Alt+n`을 실제 키로 눌러 같은 PTY의 화면을 확인한다. V6에서는 색상 없이도 승인 대기와 상태 미확인을 구별한다.
- V6a에서 두 키를 연이어 누르면 floating 상태창이 하나만 보이고, 취소와 선택이 원래 client에서 동작하는지 확인한다. V8에서는 다른 세션의 완료를 현재 작업을 계속한 채 알아차리고 Inbox에서 찾을 수 있는지 확인한다.
- 첫 화면과 미리보기는 각각 [P1과 P4](performance.md)의 성능 기준을 따른다. Manager를 경유한 왕복은 P5를 사용한다.
