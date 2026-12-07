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
| V6a · R5 | 실제 PTY에서 `Alt+a → s`, 프리픽스 취소, 빠른 프리픽스 반복, 도움말 검색, 상태창 취소, 같은 세션과 다른 세션의 `Enter`를 시험한다. 이동 직전에 다른 클라이언트에서 키를 누른다. | 프리픽스에서는 화면이 유지되고 후보 조회는 0회다. `s`가 AGENTS를 열며 `Alt+/`에 AGENTS 키가 보인다. 취소하면 원래 작업과 이력이 유지된다. 이동하면 호출한 PTY에 대상의 고유 pane 표식이 나온다. 다른 클라이언트의 연결과 pane은 유지된다. |
| V7 · R6 | 1/8/24세션 fixture로 [성능 스펙](performance.md)을 실행한다. | 호출 수·수집 시한·p95·정확도 기준과 유휴 상태 무호출을 만족한다. |
| V8 · R7 | A에서 작업하는 동안 분리된 B에서 작업 제목과 완료·입력 대기·실패를 보고한다. 중복, 읽음, 음소거, child ID, 일반 벨을 시험한다. macOS의 알림 콜백과 A의 `Alt+a → n`을 각각 실행한다. | 배너에 에이전트·상태·작업 제목·세션·pane이 표시된다. 배너를 받는 동안 A의 작업 위치가 유지된다. 콜백은 기존 WezTerm 창·탭·pane을 유지하고 해당 Zellij 클라이언트만 B로 이동시킨다. B가 닫혔거나 포커스된 pane에 로컬 Zellij 클라이언트가 없으면 화면을 유지한다. 기존 세션 안에서 보낸 테스트 배너도 클릭할 수 있다. `Alt+a → n`은 다음 확인 대상 pane을 방문한다. 0.46.0이 `Done → Idle`이나 Bell의 우선순위로 이벤트를 생략한 경우를 기록한다. |
| V9 · R9 | 관심 상태가 있는 원격 세션을 만든 뒤 `Alt+s → w`와 팔레트의 `Session Manager`를 연다. `Tab`, 세션 미리보기, `Enter`, `Esc`를 확인한다. | Manager는 세션 목록과 미리보기를 제공한다. `Tab`을 눌러도 Inbox를 표시하지 않는다. `Enter`로 선택한 세션에 연결하고 `Esc`로 원래 화면을 복구한다. |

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

V6a는 80×24, 80×42, 120열에서 AGENTS 요약·다섯 열, 한글/중복의 정렬, `j/k`, `/` 이후 문자 검색, 필터 수, 기본 탭 프리뷰 및 `Tab` 토글을 확인한다. V8은 상태창을 닫은 채 알림을 받고 대응하는 사용 흐름을 시험한다. 합성 보고로 필터와 중복 억제를 검증하고, 에이전트 실험에서는 로컬 모델 응답으로 실제 완료 이벤트를 확인한다. OS 알림 백엔드 호출과 Notification Center 전달 여부를 각각 기록한다.

## 작성 시 확인한 기준선

- 기존 스펙 작성 시 `57e7b15` 작업 트리에서 Rust 57/57, Bats 48/48, Darwin Nix 가드 67/67이 통과했다. 이번 변경은 문서 수정이며 후속 구현의 기준선은 M1에서 다시 고정한다.
- 이번에 로컬 Zellij 0.46.0으로 `ToggleSession` KDL 파싱을 확인했다. 임시 소켓에서 합성 OSC 7501 `blocked:kind=permission:app=codex`가 `list-panes --all --json`의 `program_status[].state=Blocked`, `kind=Permission`, `attention.source=ProgramStatus`로 관찰됐다. 현상을 기록하고 합성 세션을 종료했다.
- `zellij setup --dump-config`에서 기본 background `zellij:bars`의 `link` 설정을 확인했다. 기존 KDL의 빈 블록에는 기본 로드를 덮어쓰는 의미가 있다.
- 별도 임시 소켓에서 실제 이름이 `Session Manager`인 합성 세션을 만들었다. Zellij 0.46.0의 `list-sessions --no-formatting` 출력에 전체 이름이 활성 세션으로 나왔고 fixture 명령 종료 후 목록에서 사라졌다. 같은 이름의 세션으로 실제 왕복하는 V4는 후속 검증이다.
- Zellij 0.46.0의 임시 소켓에서 같은 OSC 7501 `working → done → idle`을 두 합성 pane에 보냈다. `id`가 없는 pane 전체 보고는 완료 순간 `attention.status=Done`, `source=ProgramStatus`를 만들었다. `id=probe`를 붙인 보고는 `program_status`에만 들어갔다. pane 전체 보고도 `idle` 이후에는 pane JSON의 현재 상태와 `remembered`가 `Idle`로 바뀌었다. Inbox가 목록 자체에 완료를 남기는지와 다른 세션에서 실제로 보이는지는 V8에서 확인한다.
- 임시 PTY의 `Alt+n` 왕복 시도에서는 초기 client 관찰을 완료하지 못했다. 합성 세션·프로세스는 정리했다. 해당 왕복 시나리오는 `UNRESOLVED`다. 여러 client의 정확한 이동, 실제 Claude/Codex/Kiro 상태 전이, 성능 표본, 제거 세대 활성화는 `NOT_RUN`이다.

## 관리 패키지 인수 기준

| 불변식 | 검증 |
| --- | --- |
| Home Manager만 커스텀 Zellij를 고른다. | 두 Home Manager 프로필에서 stock 래퍼와 unwrapped 패키지의 `drvPath`를 고정 nixpkgs와 비교한다. Fish 함수·완성, KDL picker PATH, 권한 등록, 스크립트 별칭이 한 관리 실행 파일 묶음을 참조하는지 평가한다. |
| 패치 이동은 Rust 코드나 Cargo 의존성을 바꾸지 않는다. | 기존과 후보의 실제 Nix 빌드 입력에서 네이티브, bars, Manager 패치 적용 결과를 각각 비교한다. 두 내장 WASM과 두 외부 WASM, 대상 아키텍처, 도구체인을 확인한다. |
| 상태·미리보기·포커스의 관찰 결과를 유지한다. | 기준은 Darwin M3 릴리스 `5s11vyij…`다. 별도 HOME과 소켓에서 AGENTS, Manager 및 bar, 알림 순서와 페이로드, 다중 클라이언트와 기존 tty 경로를 같은 fixture로 실행한다. 알림 OS 백엔드는 테스트 더블을 사용한다. |
| 같은 작업의 지연과 수집 성공률을 유지한다. | 세션 8·24개, 세션당 12 pane, 140×42 PTY에서 A/A 후 A/B/B/A를 실행한다. 각 블록 5회 예열, 버전별 40회다. 전체 결과 수와 프리뷰를 확인한 표본에서 p95를 비교한다. 허용변동은 같은 호스트 A/A의 절대차와 A/B 기준 p95의 5% 중 큰 값이다. silent endpoint에서 96·288개 정상 행을 확보하고, 첫 목록·프리뷰 CLI 3회와 60초 유휴 추가 호출 0회를 확인한다. |

### 패키지 변경 검증 결과

- RED는 기준선에서 전역 패키지 격리 단언, 패키지 이동 직후에는 Rust 소스 패치 단언으로 확인했다. 최종 Nix 가드는 세 시스템에서 77/77로 평가됐으며 Darwin 가드 산출물도 빌드했다. Rust 73/73, Zellij Bats 64/64는 기준과 후보 모두 통과했다.
- 배선만 옮긴 단계에서는 세 시스템의 관리 패키지와 설정·권한 경로가 모두 동일했다. 최종 후보에서는 관리 실행 파일과 소비자의 참조 경로가 바뀌었다. 생성 KDL, Fish 함수·완성, 플러그인 권한은 그 경로 차이를 반영한 뒤 기준선과 일치했다.
- 네이티브·bars·Session Manager 빌드에 적용된 소스와 Cargo 입력은 기준선과 일치했다. 재빌드한 두 내장 WASM은 Nix가 기록한 임시 빌드 경로를 정규화한 뒤 바이트 단위로 일치했다. Native Mach-O의 기계어 섹션은 정규화 없이 동일했고, 전체 파일은 임시 빌드 경로·UUID·코드 서명을 정규화한 뒤 일치했다.
- Darwin 릴리스 세대 `8703rkj…`의 upstream 테스트는 51개 통과, 5개 ignored였다. 두 Linux 아키텍처의 관리 패키지와 x86_64 Linux Home Manager는 빌드 계획을 통과했다. aarch64 Linux 전체 Home Manager는 양쪽에서 같은 Slack 아키텍처 미지원 오류를 냈다. Linux 네이티브 실행과 실제 macOS 배너 클릭은 이번 검증 범위에서 실행하지 않았다.
- 독립 기능 검증은 Darwin 격리 PTY 10/10과 기존 서버↔후보 CLI 양방향 2/2를 통과했다. AGENTS 포커스 격리, 숨긴 bar의 `AGENT`, Inbox가 없는 Manager, 알림 전이·필터·페이로드, TTY 지정 왕복, detach/quit, 정확한 attach를 포함한다. 교차 조합에서 일치하는 목록·프리뷰와 잘못된 지문·부분 세션 이름 거절을 확인했다.

### 관리 패키지 리팩터 실측

Apple M4, macOS 15.8.3, Zellij 0.46.0, fzf 0.75.0의 동일 호스트에서 측정했다. 목록은 전체 AGENTS 후보, 프리뷰는 선택 탭의 세 pane이 모두 표시된 시점이다.

| 세션 | 전체 목록 p95 | 전체 탭 프리뷰 p95 | 정상 표본 기준 → 후보 |
| --- | ---: | ---: | ---: |
| 8 · A/B/B/A | 151.39 → 141.17 ms | 242.88 → 216.15 ms | 40/40 → 40/40 |
| 24 · 저부하 B/A/A/B 재측정 | 285.25 → 281.69 ms | 364.58 → 359.07 ms | 39/40 → 40/40 |

첫 24세션 비교는 후보 구간의 VM 부하 상승과 겹쳤다. 목록 p95는 280.15 → 383.27ms, 프리뷰는 363.47 → 471.13ms였고 후보 silent endpoint 사례 10회 중 1회는 시간 초과로 0행을 반환했다. 별도 A/A에서도 24세션 정상 표본 1회를 놓쳤다. VM 부하가 낮아진 뒤 순서를 바꿔 반복했을 때 후보의 p95 증가와 silent endpoint 누락이 재현되지 않았다. 재측정의 기준선 표본 1회는 288행을 표시했고 프리뷰를 표시하지 못했다. 두 버전 모두 재측정의 silent endpoint 10회에서 정상 행 288개를 반환했다. 8세션의 silent endpoint도 두 버전이 모두 10회에서 96행을 반환했다.

세션·탭·pane·에이전트·통합 목록에서 기준과 후보의 결과 키 집합이 각각 같았다. 무응답 소켓을 추가하면 두 버전 모두 실패 1개를 보고하고 동일한 정상 행을 유지했다.

8세션에서 AGENTS 열기와 첫 프리뷰는 두 버전 모두 `list-sessions`, `list-panes`, `subscribe` 각 1회였다. 이후 60초 동안 추가 CLI 호출은 0회였다. 관찰한 107개 프로세스의 합산 유휴 CPU 시간은 1.38초 → 1.36초였다.

같은 60초 표본의 합산 peak RSS는 585,664 → 648,880 KiB였다. 8세션을 새로 만들고 12.5초씩 B/A/A/B로 두 번 반복했을 때 증가는 재현되지 않았다. VM CPU가 3.8% 이하였던 두 번째 반복에서 기준 peak는 649,888·648,128 KiB, 후보 peak는 559,136·566,288 KiB였다. 합산 RSS는 공유 페이지를 중복으로 셀 수 있으므로 이 표본으로 물리 메모리 사용량의 차이를 확정할 수 없다.
