# Zellij 세션 간 탐색 및 에이전트 상태 검증 스펙

[요구사항](requirements.md) · [설계](design.md) · [성능](performance.md) · [마일스톤](milestones.md)

키 입력과 화면 관찰 시 [UI/UX 수용 기준](ui-ux.md#ui-수용-기준)을 함께 확인한다.

| 확인 | 시작 상태와 조작 | 관찰할 결과 |
| --- | --- | --- |
| V1 · R1 | A/B/C 활성 세션과 종료 세션 하나. 탭 이름, pane 이름과 숫자 ID 중복. 직접 `Alt+Shift+T/P/S`와 `Alt+Space`를 입력한다. | T/P는 로컬과 다른 활성 세션의 올바른 행을 함께 표시한다. S에는 활성 세션만 나온다. Space의 네 그룹과 기존 명령을 찾을 수 있다. 두 행의 세션·ID가 달라 각자 선택된다. 공백·유니코드 이름, 제어문자 표기, 종료·플러그인·helper pane 제외를 확인한다. |
| V2 · R2 | 실제 PTY에서 A1→B session/tab/pane 선택. A2와 B의 별도 client를 연결한다. A1의 Enter 뒤 전환 요청 직전에 멈추고 A2에서 키를 입력한 뒤 요청을 재개한다. 보호 명령과 WASM 경로도 시험한다. | 원래 A1 PTY의 실제 세션·탭·pane을 고유 화면 표식으로 확인한다. A2와 B의 기존 client는 유지된다. 세션마다 재사용될 수 있는 숫자 client ID, `exit 0`, plugin 접수, client 수는 단독 완료 근거로 쓰지 않는다. |
| V3 · R2 | 조회와 명령 사이에 대상 세션 종료·같은 이름과 숫자 ID로 재생성·이름 변경, 탭 재정렬·pane 닫기를 주입한다. 오염된 선택·조회 실패·취소도 검증한다. | 사라지거나 교체된 대상으로 이동을 성공 처리하지 않는다. 새 세션 생성·임의 client 생성·자동 하위 정밀도 fallback이 없다. 부분 조회는 에러를 표시하고 건강한 후보를 유지한다. helper는 자기 것만 안전하게 정리하고, 실패 안내를 읽을 수 있다. |
| V4 · R3, R3a | 같은 PTY에서 작업 세션을 실제로 오간 뒤 아래 Session Manager 이력 시나리오를 수행한다. | 실제 client와 세션을 기준으로 직전 작업으로 왕복한다. UI 조작, 같은 세션 내 포커스 변경, 다른 client의 이동은 이력을 바꾸지 않는다. |
| V5 · R4 | Darwin/Linux 생성 KDL을 파싱하고 이전·후보 Home Manager 세대의 설치를 비교한다. 격리 홈에서 전환·롤백한다. | 주요 키와 Ctrl/Kitty·클립보드·셸·`compact`·종료 정책 및 유효 background 플러그인 집합이 보존된다. `room`·`zestty` 관리 링크와 CLI가 제거되고 `zellij-forgot`, WASM switcher 권한과 사용자가 만든 파일은 남는다. 이전 세대에서 관리 링크와 CLI가 복원된다. |
| V6 · R5 | 합성 OSC 7501 fixture와 버전을 고정한 세 에이전트의 대화형 pane으로 대기·실행·입력 필요·완료·오류·clear를 가능한 범위에서 유발한다. | `program_status[]`의 출처·종류·상태가 기대와 일치한다. 확인된 상태만 UI에서 표시하고 권한·질문·인증을 실제 kind에 맞게 구분한다. 두 세션의 에이전트 pane을 상태창에서 찾고 정확히 이동한다. 미지원 버전, 여러 status ID, 오래된 보고, pane 종료·재시작, 일반 bell, 지원 시스템 동작을 각각 기록한다. |
| V6a · R5 | 실제 PTY에서 `Alt+a → s`, 첫 키 뒤 `Esc`, 상태창의 `Esc`와 `Enter`, 빠른 연속 입력과 중복 호출을 각각 시험한다. | 첫 키 뒤 메뉴, 둘째 키 뒤 같은 helper의 상태 목록이 보인다. 메뉴 전에는 상태 조회 0회다. helper가 중첩되거나 키가 원래 shell로 전달되지 않는다. 취소하면 원래 작업과 이력이 유지되고, 이동은 현재 client에서 요청한 pane으로만 간다. 기존 모드의 키도 확인한다. |
| V7 · R6 | 1/8/24세션 fixture로 [성능 스펙](performance.md)을 실행한다. | 호출 수·수집 시한·p95·정확도 기준과 유휴 상태 무호출을 만족한다. |
| V8 · R7 | A에서 작업을 계속하는 동안 B의 에이전트가 `working → done → idle`을 보고한다. pane 전체 보고, `id`를 붙인 작업별 보고, 동일 보고 반복, `clear`와 일반 bell을 따로 시험한다. | A의 화면에서 완료를 인지할 지점과 표시 시간을 기록한다. `idle` 뒤에도 읽지 않은 완료를 찾고 Inbox에서 올바른 작업으로 이동할 수 있는지 확인한다. 중복 보고 및 읽음 처리, 하위 작업과 일반 신호의 오탐, 원래 client 포커스 보존을 확인한다. |

### V4 · Session Manager 경유 이력

활성 세션을 셋 이상 사용한다. 작업 세션마다 실제 키로 합성 명령을 제출하고 전환 뒤에도 출발 세션이 살아 있음을 확인한다. 이력이 없는 별도 control client에서 `ToggleSession`의 다음 세션을 먼저 관찰한다. 핵심 검증에서는 직전 세션과 이 첫 전환 대상이 다른 조합을 선택해 이력 누락이 우연히 통과하는 것을 막는다. 원래 PTY의 연결과 작업 화면의 고유 표식을 대조한다. 확인할 수 있으면 0.46.0의 `SessionHistoryUpdate.previous`도 함께 기록한다. 화면의 `Session Manager` 제목만 보고 실제로 같은 이름의 세션에 연결됐다고 판정하지 않는다.

M1은 기존 `Alt+n`과 기존 Manager 진입점의 결과를 기준선으로 기록한다. 다음으로 Manager 진입점을 그대로 두고 `Alt+n`만 native로 바꾼 후보에서 실제 왕복과 키 처리를 확인한다. 기존 Manager 자체가 기록을 쓴 결과는 M1에서 관찰하고, 두 Manager 진입점 모두 레거시 기록을 쓰지 않는지는 M2 최종 후보에서 확인한다. 기준선의 실패는 재현 증거로, 최종 후보의 실패는 전환 보류 근거로 남긴다.

| 시나리오 | 예상 결과 |
| --- | --- |
| A→B로 이동한 뒤 B에서 `Alt+s → w`와 `Alt+Space`의 Manager 명령을 각각 사용. 미리 보기, 현재 세션의 다른 탭으로 이동, Esc, 닫기를 시도한 뒤 `Alt+n` 두 번 | B→A→B. Manager를 열었을 때와 닫았을 때 이전 세션이 유지된다. |
| B의 두 Manager 진입점 각각에서 normal 모드로 돌아온 뒤, Manager가 포커스된 채 `Alt+n` 입력 | B→A. 바인딩 누락, 플러그인의 키 소비, 이전 세션 부재를 구별해 기록한다. |
| A에서 Manager로 B에 같은 client를 연결한 뒤 `Alt+n` 두 번. 별도로 원래 연결을 유지하는 Manager의 ‘새 창에서 열기’를 실행 가능한 환경에서 시험 | 같은 client 전환은 B→A→B. 원래 PTY가 계속 A에 연결돼 있는 새 창 열기에서는 그 client의 이력이 유지된다. |
| 출발 세션에 명령 제출도 다른 client도 없게 하고 Manager로 B 연결 | 출발 세션이 실제로 닫혔으면 이를 기록한다. `Alt+n`은 남은 활성 세션 정책을 따르고 닫힌 세션을 복원하지 않는다. 살아 있는 출발 세션의 이력 누락과 구별한다. |
| 실제 활성 세션 이름을 `Session Manager`로 지정. 별도로 설치 설정에 welcome/전용 임시 UI 세션 경로가 있다면 그 경로로 B를 연다. | 실제 이름이 같은 작업 세션은 정상 왕복 대상이다. 확인된 UI 전용 임시 세션은 이전 작업으로 취급하지 않는다. 대상 세션이 없으면 첫 전환 또는 no-op 정책을 적용한다. |
| 과거 `previous-target.json`에 pane 대상과 Manager 모양의 레코드를 각각 넣어 반복. 파일에는 테스트용 데이터만 사용한다. | 후보의 두 Manager 진입점과 `Alt+n`은 레거시 파일을 갱신하지 않는다. 파일이 있어도 해당 client의 실제 이전 세션으로 왕복한다. |
| 기존 picker로 이동, 이력 없음, 이전 세션 삭제, 단일 세션, 같은 세션에 두 client 연결. Inbox 경유 이동은 attention을 활성화한 M3 fixture에서도 실행 | 각 client의 이전 세션으로 이동한다. 실제 이전 작업이 없으면 다음 활성 작업 세션을 사용하고 하나뿐이면 머문다. 종료가 반영된 세션은 건너뛴다. 키 입력 뒤 재연결 전에 닫히는 경쟁은 V3과 함께 관찰한다. `Alt+Shift+N`의 기존 동작도 확인한다. |

## 실행 방법

```sh
cargo test --locked --offline --manifest-path dotfiles/zellij/nav/Cargo.toml
CARGO_NET_OFFLINE=true bats tests/hooks/zellij-navigation.bats
check_out=$(nix build --offline --no-update-lock-file --no-link --print-out-paths .#checks.aarch64-darwin.guard-tests)
jq -e '.passed == .total' "$check_out"
just plan home
```

Rust/Bats는 세션·탭·pane ID, 파서, 호출 수·시간 초과, helper·보호 경로와 상태 데이터만으로 실행 가능한 분기를 검증한다. 실제 탐색 검증은 임시 HOME·XDG 경로·`ZELLIJ_SOCKET_DIR`에 만든 PTY에서만 한다. 쿠키나 사용자 서브프로세스를 상속하지 않고 실제 사용자 세션이 보이지 않는지 확인한다. 경쟁 케이스는 선택 직후 전환 API를 호출하기 전후에 대상 닫기·재정렬을 제어하는 fixture로 실행한다. sidecar 비교 시 테스트 전용 WezTerm mux/환경을 별도로 사용한다.

Nix에서 `hm-vpplab-<system>`의 `config.home.file`과 `config.home.packages`를 `aarch64-darwin`, `x86_64-linux`, `aarch64-linux`에 대해 평가한다. 실제 활성화 비교에는 동일 모듈을 가져온 임시 HOME·프로필 fixture나 테스트 계정을 사용한다. named output은 홈 디렉터리가 고정되어 있으므로 HOME만 덮어써 해당 출력을 활성화하지 않는다. 실제 적용에서 사용자 홈을 전환하는 작업은 별도로 수행한다.

에이전트 실험 결과에는 CLIs와 Zellij 버전, 테스트한 상태, 관찰한 출처 및 kind, 직접 관찰하기 어려웠던 상태를 기록한다. 문서에 있는 OSC 7501 지원과 로컬 전이를 개별 기록한다. 합성 상태는 native 전달 계약을 검증한다. `zjstatus` 실험 시 로컬 고정 버전·권한, pipe 전송 대상, 기본 레이아웃과의 공존 및 재시작·깨끗한 복귀를 확인한다.

각 CLI는 실제 PTY에서 출력한 상태 전이를 하나 이상 관찰한 경우에만 해당 버전을 지원으로 기록한다. 승인·질문·인증 등 특정 상태가 제공되지 않으면 그 항목은 미확인 또는 미지원으로 남기고, parser와 UI의 전체 상태 분기는 합성 fixture에서 확인한다.

V8은 상태창을 닫은 채 실제 작업 환경인 WezTerm과 Zellij 자체 터미널을 구분해서 실행한다. native Inbox 유지 여부, compact bar의 외부 세션 표식, 선택형 OS 배너를 각각 기록한다. 완료 직후 idle인 케이스를 포함해 `c`로 확인하기 전에 정보가 남는지 본다. native 표시만으로 놓치는 조합이 재현되면 이벤트 기반 표시 후보에서 같은 테스트를 다시 실행한다.

## 작성 시 확인한 기준선

- 기존 스펙 작성 시 `57e7b15` 작업 트리에서 Rust 57/57, Bats 48/48, Darwin Nix 가드 67/67이 통과했다. 이번 변경은 문서 수정이며 후속 구현의 기준선은 M1에서 다시 고정한다.
- 이번에 로컬 Zellij 0.46.0으로 `ToggleSession` KDL 파싱을 확인했다. 임시 소켓에서 합성 OSC 7501 `blocked:kind=permission:app=codex`가 `list-panes --all --json`의 `program_status[].state=Blocked`, `kind=Permission`, `attention.source=ProgramStatus`로 관찰됐다. 현상을 기록하고 합성 세션을 종료했다.
- `zellij setup --dump-config`에서 기본 background `zellij:bars`의 `link` 설정을 확인했다. 기존 KDL의 빈 블록에는 기본 로드를 덮어쓰는 의미가 있다.
- 별도 임시 소켓에서 실제 이름이 `Session Manager`인 합성 세션을 만들었다. Zellij 0.46.0의 `list-sessions --no-formatting` 출력에 전체 이름이 활성 세션으로 나왔고 fixture 명령 종료 후 목록에서 사라졌다. 같은 이름의 세션으로 실제 왕복하는 V4는 후속 검증이다.
- Zellij 0.46.0의 임시 소켓에서 같은 OSC 7501 `working → done → idle`을 두 합성 pane에 보냈다. `id`가 없는 pane 전체 보고는 완료 순간 `attention.status=Done`, `source=ProgramStatus`를 만들었다. `id=probe`를 붙인 보고는 `program_status`에만 들어갔다. pane 전체 보고도 `idle` 이후에는 pane JSON의 현재 상태와 `remembered`가 `Idle`로 바뀌었다. Inbox가 목록 자체에 완료를 남기는지와 다른 세션에서 실제로 보이는지는 V8에서 확인한다.
- 임시 PTY의 `Alt+n` 왕복 시도에서는 초기 client 관찰을 완료하지 못했다. 합성 세션·프로세스는 정리했다. 해당 왕복 시나리오는 `UNRESOLVED`다. 여러 client의 정확한 이동, 실제 Claude/Codex/Kiro 상태 전이, 성능 표본, 제거 세대 활성화는 `NOT_RUN`이다.
