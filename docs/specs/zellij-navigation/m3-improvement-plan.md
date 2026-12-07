# Zellij M3 재검토와 개선안

[요구사항](requirements.md) · [설계](design.md) · [성능](performance.md) · [검증](verification.md) · [마일스톤 결과](milestones.md)

**우선순위는 세션 보존과 정확한 이동, 조회 장애 격리, 알림 전달과 상태 가시성 순이다.** 8·24개 세션의 정상 AGENTS 목록 p95는 이번 재측정에서 144·312ms였다. 세션 하나가 응답을 멈추면 두 규모 모두 약 0.5초 뒤 건강한 후보까지 전부 사라졌다. 새 세션으로 잘못 연결되는 문제는 속도를 높이기 전에 해결해야 한다.

## 재검토 결과

검토 대상은 `feature/m3-agent-status`의 `c0e7688c45cc35dc1119b787aaa89a7adbf044e9`와 로컬 변경분이다. Zellij 코드·설정·테스트의 바이너리 diff SHA-256은 `023e1d424dc9e78dda2041a4f55b423762f381f9f8cbc360807010a9fbbd126f`다. 실측한 홈 세대는 `x46zwfjnp2bpp5kf3gzfaf4klimi0r04-home-manager-generation`이다. 앞선 검토에서 이 세대와 작업 트리의 네이티브 빌드 설정을 대조했을 때 내장 bars WASM 교체 경로가 달랐다. 최신 bars를 포함한 전체 세대의 런타임은 미확인이다. 아래 AFTER는 구현 후보와 합격 조건이다.

| 우선순위 | BEFORE에서 확인한 동작 | 영향 |
| --- | --- | --- |
| P0 · 세션 수명 | 기존 기본값 `detach`에서 명시적 `on_force_close "quit"`로 변경됐다. 같은 합성 작업에서 마지막 client에 `SIGHUP`을 보내니 `detach`는 세션 유지, `quit`는 활성 세션 종료였다. [기본 KDL](../../../dotfiles/zellij/config.kdl.base#L699) · [Zellij 옵션](https://zellij.dev/documentation/options.html#on_force_close) | 터미널·연결이 비정상 종료되면 진행 중인 작업을 잃을 수 있다. R4/V5의 기존 종료 정책 보존과 충돌한다. |
| P0 · 대상 일치 | AGENTS의 기존 행을 두고 세션을 같은 이름과 같은 tab/pane ID로 다시 만들었다. 새 세션 정보가 반영된 뒤 Enter를 누르니 기존 PTY에 교체된 pane의 표식이 표시됐다. Rust는 이름과 숫자 ID를 다시 확인하고 WASM은 활성 이름을 확인한다. [Rust `open_agent`](../../../dotfiles/zellij/nav/src/outbound/picker.rs#L237) · [WASM 이동](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-switcher.rs#L69) | 선택 당시의 작업과 연결 대상이 달라질 수 있다. R2/V3 위반이다. |
| P1 · 일부 서버의 무응답 | `list-sessions`가 전체 소켓을 확인하다 멈추면 세션별 작업자에서 실패를 격리하기 전에 전체 조회가 끝난다. `--session`을 명시한 0.46.0 CLI action도 일반 경로에서는 활성 세션을 다시 훑는다. [수집 시작](../../../dotfiles/zellij/nav/src/outbound/picker_query.rs#L46) · [0.46.0 세션 조회](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/sessions.rs) · [0.46.0 action 라우팅](https://github.com/zellij-org/zellij/blob/v0.46.0/src/commands.rs) | 추가한 무응답 소켓 하나로 건강한 96·288개 행이 모두 누락됐다. P3의 부분 성공 조건을 위반한다. |
| P1 · 전역 탐색 완결성 | T/P/Space에서 다른 로컬 세션의 탭·pane을 검색하고 미리 볼 수 있다. Enter는 해당 행을 거절하고 Session Manager로 안내한다. AGENTS는 별도 WASM 경로로 이동한다. [picker 분기](../../../dotfiles/zellij/nav/src/feature/picker.rs#L409) · [Bats 계약](../../../tests/hooks/zellij-navigation.bats#L877) | 사용자가 같은 결과를 다시 찾아야 한다. R1의 전역 선택 요구가 부분 충족 상태다. |
| P1 · 완료 알림 누락 | 연결된 client가 없는 세션에서 `Done`만 보내면 모의 백엔드에 1회 전달됐다. 같은 출력 배치의 `Done → Idle`은 0회였다. 현재 notifier가 구독하는 것은 원본 상태 전이가 집계된 `PaneAttentionChanged`다. [notifier 구독](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-notifier.rs#L31) · [M3 관찰](milestones.md#m3-작업-중-데스크톱-알림) | 완료 보고가 유실될 수 있다. Codex 훅은 해당 제공자의 선택형 우회 경로다. |
| P2 · 상태 가시성과 알림 위치 | AGENTS를 열 때 행과 AGE를 계산한다. 열린 화면에서 상태가 바뀌면 재오픈해야 갱신된다. 배너 본문에는 pane이 있지만 클릭 payload의 탐색 대상은 세션이다. [AGENTS 행 생성](../../../dotfiles/zellij/nav/src/feature/picker.rs#L425) · [알림 콜백](../../../dotfiles/zellij/nav/src/outbound/agent_notify.rs#L195) | 완료·입력 대기 변화 발견이 늦고, 배너 클릭 후 해당 pane을 한 번 더 찾을 수 있다. pane 직접 이동은 R7에 추가할 UX 제안이다. |

## cmux와 Herdr에서 가져올 사용 흐름

| 사용자 작업 | 현재 Zellij M3 | cmux | Herdr TUI | Zellij 개선안 |
| --- | --- | --- | --- | --- |
| 작업 중 확인이 필요한 에이전트 발견 | `Alt+a → s`로 상태 스냅샷, `Alt+a → n`으로 다음 확인 대상 | 상시 사이드바에 상태와 작업 문맥, pane에 알림 링과 읽지 않은 알림 이동 | 사이드바와 에이전트 상태 집계, 연결된 SSH 머신의 에이전트 목록 | 기존 compact bar에 확인 필요 수를 연결하고 AGENTS에 수동 갱신 키를 둔다. 정확한 이동과 알림 전이 검증 뒤 적용한다. |
| 후보에서 작업 위치로 이동 | 로컬 세션 검색 및 실제 탭 분할 미리보기. AGENTS와 T/P/Space의 Enter 경로가 다름 | 워크스페이스·pane 중심 이동, 읽지 않은 알림에서 해당 pane으로 이동 | `Go To`와 에이전트 pane 직접 연결 | AGENTS, T/P/Space, 배너 클릭이 호출 client와 같은 목적지 검증을 공유하도록 한다. |
| 원격·작업 부가 문맥 | 로컬 소켓 네임스페이스. WezTerm과 현재 키맵으로 사용 | 브랜치·PR·포트, 내장 브라우저, 원격 연결 기능 | SSH 머신을 하나의 화면에서 오가고 상태를 집계 | 이번 후보는 로컬 세션과 기존 WezTerm을 기준으로 좁힌다. SSH 집계와 브라우저는 후속 범위다. |

제품 기능 근거는 공식 문서다. cmux의 GUI 응답과 제품별 CPU·메모리는 미측정이다. [cmux 기능](https://cmux.com/) · [cmux 사이드바](https://cmux.com/docs/changelog/0.61.0) · [cmux 알림](https://github.com/manaflow-ai/cmux/blob/main/docs/notifications.md) · [Herdr 에이전트](https://herdr.dev/tui/docs/agents/) · [Herdr SSH 연결](https://herdr.dev/tui/docs/connecting-machines/)

## AFTER 제안

1. **세션을 보존하고 선택한 대상만 연다.** KDL의 강제 종료 정책을 `detach`로 되돌린다. 후보에는 이름과 tab/pane ID 외에 조회에 응답한 서버의 실행 인스턴스 식별자를 보관한다. 같은 이름으로 다시 시작하거나 부활시킬 때도 구분할 수 있도록 서버 시작마다 새 값이 필요한지 핀된 upstream API에서 확인한다. 변경 가능한 탭 순번은 표시용으로 둔다. 호출 client의 전환 요청부터 목적지 서버가 최종 pane을 선택하는 시점까지 해당 인스턴스를 확인한다. 목적지 서버에서 세션 인스턴스와 tab/pane을 한 요청에서 확인하고, 확인 결과를 받기 전에는 출발 연결을 유지하는 경로를 우선 검토한다. 이 동작을 기존 전환 경로로 구현할 수 있는지는 PoC에서 확인한다. 수락·전환 중 실패하면 살아 있는 원래 세션에 남거나 같은 client로 복귀하고 재검색 안내를 표시한다. `ok:queued`는 내부 접수로만 집계한다. [기존 WezTerm reconnect 패치](../../../dotfiles/zellij/patches/zellij-wezterm-client.patch) · [0.46.0 client 전환](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-client/src/lib.rs)
2. **세션별 조회를 독립적으로 끝낸다.** 핀된 Zellij에서 소켓 후보 열거와 생존 확인을 분리한다. 검증한 로컬 네임스페이스 내 endpoint마다 기존 Zellij 소켓·인덱스 해석과 IPC를 사용해 필요한 뷰를 직접 요청한다. 시작안은 현행 4개 동시 처리, 요청당 최대 200ms와 전체 500ms를 유지한다. Space의 8개 초과는 현행 600ms를 사용한다. 정상 결과와 응답 불가 수를 반환하고 남은 작업은 취소·회수한다. 동일 키 입력의 목록, 선택 프리뷰, 최종 확인도 무관한 서버 재탐색을 피한다. 스트레스에서 누락이 남으면 실행 대기와 서버 응답을 별도 계측해 작업자 수나 시한을 조정한다. [후보 수집·시한](../../../dotfiles/zellij/nav/src/feature/picker.rs) · [picker 프리뷰 조회](../../../dotfiles/zellij/nav/src/outbound/picker_query.rs)
3. **검증한 이동을 일반 탐색과 알림에 연결한다.** AGENTS의 검증 경로를 V2/V3에서 통과시킨 뒤 T/P/Space의 로컬 세션 간 Enter에 같은 계약을 쓴다. 배너에는 발신 인스턴스와 확인 가능한 tab/pane을 담는다. 오래된 배너나 pane이 닫힌 배너는 현재 화면을 유지하고, 세션 전체를 대상으로 하는 테스트 배너에는 명시적 세션 이동을 적용한다. `Alt+a → n`과 `Alt+n`은 기존 경로를 회귀 검증한다. [R1–R3 및 R7](requirements.md) · [V2–V4 및 V8](verification.md)
4. **완료 전이를 집계 전에 확보하고 UI에 반영한다.** 핀된 upstream에서 root OSC 7501 상태 전이를 발생 순서대로 받는 지점을 먼저 확인한다. `Done → Idle` 두 전이가 도착한 상태에서 제목·읽음·음소거·중복 규칙을 다시 검증한다. upstream에 적합한 이벤트가 없으면 native 상태 입력부의 작은 패치로 전이를 전달하는 방식을 비교한다. 현재 공개된 0.46.1 `zellij events` 문서만으로 root 상태 전이 수신을 보장할 수 없다. Codex 훅 fallback과 native 이벤트는 같은 테스트에서 중복 발신을 확인한다. 이후 compact bar에는 기존 attention 이벤트를 재사용하고 AGENTS는 수동 갱신 때 검색어와 살아 있는 선택을 보존한다. [Zellij 이벤트](https://zellij.dev/documentation/zellij-events.html) · [Zellij 상태 통합](https://zellij.dev/documentation/inbox-integrations.html) · [기존 notifier](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-notifier.rs)

비교 후보는 세 가지다. **현행 수집에서 시한만 조정**하면 수정량은 작지만 전역 `list-sessions`와 action의 재탐색 때문에 무응답 서버의 영향이 남는다. **권장안은 기존 명령을 유지하면서 picker용 구조화 조회를 한 번 호출하고, Zellij 내부에서 endpoint별로 제한을 걸어 읽는 방식**이다. 먼저 직접 조회 경로의 장애 격리를 입증한다. 같은 경로에서 세션당 CLI 프로세스 제거 효과를 따로 재고, 단일 배치의 효과가 작으면 프로토콜과 명령 추가 범위를 줄인다. **상주 인덱스/이벤트 구독**은 반복 열기의 비용을 줄일 수 있으나 초기 동기화, 서버 재시작, 오래된 상태 제거와 유휴 자원 비용을 추가한다. 장애 격리 이후에도 성능 기준을 충족하지 못할 때 동일 실험으로 평가한다.

릴리스 단위는 종료 정책, 목적지 검증, 조회 변경, UX·알림 순으로 나눈다. 전환 경로의 호환성 또는 V2/V3 검증에 실패하면 기존 T/P/Space처럼 AGENTS에서도 다른 세션으로 이동하는 Enter를 막고 재검색 안내를 제공한다. 조회나 알림 변경을 롤백할 때 검증된 `detach` 정책과 목적지 검증은 유지한다. 네이티브 바이너리와 WASM 계약 버전이 다르면 지원하는 로컬 기능을 기준으로 동작하고 인스턴스 검증이 필요한 이동은 거절한다.

## BEFORE 측정값

Apple M4, macOS 15.8.3, Zellij 0.46.0, fzf 0.75.0, 140×42 PTY. 세션당 탭 4개와 터미널 pane 12개에 고유 표식과 합성 상태를 넣었다. 이번 정상 부하 재측정은 규모별 5회 워밍업 후 40회다. 화면에서 기대한 행 수와 프리뷰 표식을 모두 확인한 표본을 성공으로 집계했다. 프리뷰 시점은 **실제 pane 표식 하나가 처음 나타난 시점**이다. 모든 분할 pane의 렌더 완료는 별도로 측정해야 한다.

| 측정 | 8세션 | 24세션 |
| --- | --- | --- |
| AGENTS 목록 p50 / p95 / 최대 | 138.05 / 143.51 / 148.20ms | 296.25 / 312.42 / 315.89ms |
| 첫 실제 탭 프리뷰 p50 / p95 / 최대 | 212.42 / 218.94 / 226.19ms | 375.19 / 394.28 / 396.54ms |
| 정상 부하 성공 | 40/40 | 40/40 |
| 무응답 소켓 1개 추가, `picker-candidates --agents` 1회 | 506.1ms, 종료 코드 1, 0/96행 | 505.5ms, 종료 코드 1, 0/288행 |
| 이전 검토에서 네이티브 빌드와 동시 실행한 표본 | 전체 화면 성공 29/40, 성공 표본 목록 p95 416ms | 전체 화면 성공 27/40, 성공 표본 목록 p95 546ms |
| 이전 검토의 Herdr 0.9.5 `Go To` 첫 결과 p95 | 7.305ms, 터미널 96개 | 13.017ms, 터미널 288개 |

이번 PTY 러너는 `Alt+a`와 `s`를 연속 전송했다. 위의 목록·프리뷰 지연에는 해당 키 시퀀스가 포함되며 프리픽스와 `s` 지연을 따로 확보해야 P6를 정식 판정할 수 있다. 이전 검토의 호출 추적에서는 첫 목록과 프리뷰에 `list-sessions` 1회, `list-panes` 9회, `subscribe` 1회가 들었고 60.14초 유휴에 추가 CLI 호출은 0회였다. 네이티브 빌드와 동시 실행한 결과는 부하 민감도를 보여 주며, 부하가 고정된 A/B에서 다시 측정해야 한다. Herdr 실험에는 동일 수의 터미널을 만들었으나 인식된 합성 에이전트는 26개와 12개였고 전체 탭 프리뷰를 수행하지 않았다. Herdr 수치는 Go To 반응성의 관측값으로만 쓴다.

이번 소스 기준 Rust 72/72, Bats 59/59, Darwin Nix 가드 71/71이 통과했다. 위 PTY 재현은 세 테스트가 통과하는 상태에서도 수명, 정확한 대상, 실제 소켓 장애와 알림 유실을 별도로 확인해야 하는 이유를 보여 준다.

## BEFORE / AFTER 측정 방법

**비교선.** BEFORE는 변경 전의 현재 M3 전체 조합을 고정한다. AFTER는 ① `detach`, ② 대상 검증, ③ endpoint별 수집, ④ 배치 호출, ⑤ 알림·UI를 따로 빌드해 직전 통과 후보와 비교한다. 첫 A/B 전에 A/A를 실행해 표본 변동폭을 기록한다. 매 실행에 Git HEAD와 변경 patch 해시, `flake.lock` 해시, Zellij·nav·WASM·fzf의 경로와 SHA-256, 생성 KDL 해시, OS/CPU·도구 버전을 남긴다. 기준선 재빌드 후 현재의 세대와 달라진 바이너리는 다른 비교선으로 기록한다.

```sh
git rev-parse HEAD
git diff --binary --full-index --no-ext-diff HEAD -- \
  dotfiles/zellij pkgs/zellij.overlay.nix lib/mk-zellij-config.nix \
  modules/zellij.home.nix nodes/tonys-mac.darwin.nix \
  tests/hooks/zellij-navigation.bats tests/zellij/config-navigation.test.nix |
  shasum -a 256
shasum -a 256 flake.lock
nix build --offline --no-update-lock-file --no-link --print-out-paths \
  .#homeConfigurations.hm-vpplab-aarch64-darwin.activationPackage
cargo test --locked --offline --manifest-path dotfiles/zellij/nav/Cargo.toml
CARGO_NET_OFFLINE=true bats tests/hooks/zellij-navigation.bats
guard_out=$(nix build --offline --no-update-lock-file --no-link --print-out-paths \
  .#checks.aarch64-darwin.guard-tests)
jq -e '.passed == .total' "$guard_out"
```

**격리 fixture.** 각 빌드 출력을 짧은 임시 경로에 배치한다. 실제 사용자 세션이 보이지 않는 별도 HOME·XDG 경로·`ZELLIJ_SOCKET_DIR`를 사용하고 `ZELLIJ*` 및 `WEZTERM*`의 기존 세션 값을 상속하지 않는다. 생성 KDL의 플러그인 경로와 권한 캐시는 임시 디렉터리로 옮긴다. OS notifier는 호출 인자를 로그에 남기는 모의 실행 파일로 바꾼 뒤 실제 backend 경로가 설정에서 빠졌는지 검사한다. 각 규모에서 탭 4개·pane 12개를 `MARK_<session>_<tab>_<pane>`로 구분해 생성하고 상태는 `list-panes --all --json`으로 확인한다. 부하 실험에서는 동일 수의 시험용 CPU 작업과 같은 시작·종료 조건을 쓴다. 실제 WezTerm 알림 시나리오는 별도 테스트 mux에서 실행한다. 종료 때는 fixture가 시작한 PID와 소켓만 회수한다.

**계측.** 두 빌드와 각 부하를 같은 host에서 5회 워밍업하고 A/B/B/A 블록으로 교차해 각각 최소 40개 표본을 수집한다. 단조 시계로 입력 직전부터 PTY 화면 에뮬레이터의 같은 판정점까지 잰다. `Alt+a` 모드 전환을 확인한 다음 `s`의 시간을 따로 잰다. 목록 첫 쓰기 가능한 행, 건강한 후보 전체 완료, 첫 실제 프리뷰, 기대한 분할 pane이 전부 나타난 시점을 각각 저장한다. 오류·timeout·누락·다른 client 변경은 실패로 합산하며, 성공 표본만의 p50·p95·최대는 성공률과 함께 표시한다. 덤프와 호출 추적은 무계측 타이밍 런과 분리한다. 프로세스별 실행 수, 소켓 probe 수, 종료 후 자식 잔존 여부, 유휴 60초 누적 CPU 시간과 최대 RSS를 기록한다. 표본 CSV에는 `variant, scenario, sessions, trial, first_row_ms, complete_ms, preview_first_ms, preview_complete_ms, expected_rows, observed_rows, destination_ok, outcome`을 남긴다.

| 시나리오 | 주입 및 관찰 | AFTER 합격 기준 |
| --- | --- | --- |
| 세션 수명 · V5 | 마지막 client 및 두 client 중 하나에 각각 `SIGHUP`. 활성 세션과 원래 pane의 토큰·PID를 확인하고 다시 연결한다. 명시적 Quit도 별도 시험한다. | 비정상 종료 후 기존 작업과 명령 유지. 명시적 Quit은 현재 계약대로 종료. |
| 정확한 이동 · V2/V3 | A1/A2와 대상 세션 B의 client를 띄운다. B를 같은 이름·같은 숫자 ID로 교체, B 이름 변경, 탭 순서 변경, pane 종료를 각각 주입한다. 선택 직전과 최종 연결 직전에 각각 주입하고 A2에서 마지막 키를 누른다. | 정상 이동은 A1의 목적지 표식. 교체·종료·이름이 바뀐 오래된 행은 실패 안내와 A1의 원래 작업 위치. 탭 순서만 바뀐 경우 안정 ID로 같은 탭 확인. 오이동·자동 생성·다른 client 변경 0건. 정상 교차 세션 Enter p95 ≤650ms. |
| 정상 탐색 · P1/P2/P5/P6 | 1/8/24세션에서 S/T/P/Space/AGENTS와 Manager 경유 `Alt+n`을 기존 키 입력으로 실행한다. 목록에 검색할 표식을 시작 전에 고정한다. | 8세션 S ≤200ms. T/P/Space/AGENTS p95 8개 ≤350ms, 24개 ≤650ms. `Alt+a` 프리픽스 ≤150ms와 상태 CLI 0회. 기존 단일 세션·왕복 회귀는 [P1/P2/P5](performance.md)의 한도 적용. |
| 무응답 및 CPU 경합 · P3/P6 | 건강한 N개 옆에 연결을 수락하고 응답하지 않는 테스트 소켓 1개를 추가한다. 별도 케이스에서 N개 중 실제 서버 하나를 fixture가 일시 중지한다. 둘 다 목록·미리보기·Enter를 시험하고 CPU 경합 유무로 반복한다. | 첫 경우 N개, 둘째 N−1개의 건강한 세션·후보를 모두 보이고 실패 세션은 한 번 표시한다. 시작안의 작업자와 수집 시한을 지키고 timeout 자식을 회수한다. 빠른 부분 표시만으로 합격 처리하지 않는다. |
| 프리뷰 및 유휴 · P4 | 선택한 pane과 모든 보이는 분할에 고유 토큰을 둔다. floating 보임/숨김, 행 빠른 이동, 프리뷰 닫기, AGENTS를 열어 둔 60초로 반복한다. | 선택된 탭의 모든 보이는 분할과 실제 화면을 검증한다. 캡처 시한 300ms, pane 1회 및 탭의 메타데이터·구독 각 1회 이내에 해당하는 작업량. floating 표시 확인 1회 허용. 유휴 반복 CLI 0회. |
| 알림·가시성 · V6/V8 | 분리 세션에서 `Done`, 같은 쓰기의 `Done → Idle`, `Bell → Done`, `Working → Blocked/Failed`, 하위 ID, 중복, 음소거, 읽음, 훅 동시 사용을 보낸다. backend 호출·OS 수신·직접 클릭의 화면 결과를 각각 관찰한다. AGENTS 탐색은 80×24·80×42·140×42에서도 실행한다. | 유효 이벤트당 알림 1건, 제외 이벤트 0건. 배너 수신 중 포커스 회귀 0건. 클릭하면 기존 WezTerm pane의 같은 client가 원래 대상 pane 표식을 표시한다. stale 대상은 현재 작업 유지. 상태 신호→compact bar 관찰 p95 ≤500ms. 수동 갱신 후 검색어와 유효 선택 유지. |

개선으로 볼 최소 효과는 기존 스펙의 합격 조건에 더해 **목록 p95가 25ms·10%·관측된 A/A 차이 중 가장 큰 값 이상 감소**하는 것으로 제안한다. 효과가 경계에 걸리면 교차 표본을 추가한다. 호출 수가 줄어도 실제 화면 완결성이나 지연이 나빠지면 배치 최적화를 채택하지 않는다. 동일 제품 비교는 같은 규모에서 검색 첫 행, 지정 pane의 표식, 확인 필요 상태 발견까지를 각각 잰다. cmux는 GUI 화면 표식, Herdr/Zellij는 PTY 화면 표식을 이용하고, 세 제품 모두 동일한 결과를 수행한 항목에서만 수치 우열을 판단한다.

동일 Mac에 이전 임시 fixture가 남아 있으면 큐잉·수명·알림 기준선을 바로 재현할 수 있다. 이 파일들은 로컬 흔적이며 위 프로토콜을 따라 별도 호스트에서도 fixture를 다시 만들 수 있다.

```sh
review_dir=/tmp/zreview.lhRjPO
before_generation=/nix/store/x46zwfjnp2bpp5kf3gzfaf4klimi0r04-home-manager-generation
for fixture in force_fixture recreated notifier; do
  PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=/tmp/zperf.pimEnY/lib \
    python3 "$review_dir/$fixture.py" "$before_generation"
done
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=/tmp/zperf.pimEnY/lib \
  python3 "$review_dir/bench.py" "$before_generation" 8 24
```

## 파일별 변경 비교

| 파일 | BEFORE | AFTER 제안 및 검증 |
| --- | --- | --- |
| [기본 KDL](../../../dotfiles/zellij/config.kdl.base) | `on_force_close "quit"` | `on_force_close "detach"`를 명시. Darwin/Linux 생성 KDL 및 마지막 client `SIGHUP`으로 검증. |
| [picker 도메인](../../../dotfiles/zellij/nav/src/feature/picker.rs) | 세션 이름·탭·pane ID로 후보 보관. 일반 picker는 다른 세션 탭·pane Enter 거절. | 후보가 응답한 서버의 실행 식별자를 내부에서 보관. 처음 본 행과 같은 대상을 요청하고 공통 전환 계약을 통과한 경로에서 Enter를 활성화. 선택·취소 및 보호 모드 회귀 검증. |
| [picker I/O](../../../dotfiles/zellij/nav/src/outbound/picker_query.rs) | 전역 `list-sessions`와 세션마다 `list-tabs`/`list-panes`; 프리뷰가 이름 기반 CLI 경로를 다시 호출. | 제한 시간 내 구조화된 endpoint별 응답과 실패 정보를 받는다. 프리뷰도 같은 대상에 연결해 선택할 때만 실제 화면을 캡처하고, 오래된 행이면 화면을 비우고 갱신하도록 안내. |
| [picker 어댑터](../../../dotfiles/zellij/nav/src/outbound/picker.rs) · [WASM switcher](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-switcher.rs) | `open_agent`가 이름·ID 검증 후 pipe로 요청. WASM이 활성 이름을 확인하고 helper 종료 시 전환. | helper를 연 client에 요청을 귀속하고 인스턴스·탭·pane의 정확한 대상 계약을 네이티브 전환까지 전달. 접수와 연결 완료를 구별하고 실패를 원래 PTY에 표시. |
| [기존 네이티브 패치](../../../dotfiles/zellij/patches/zellij-wezterm-client.patch) · [Nix 패키징](../../../dotfiles/zellij/packages.nix) | tty로 기존 client를 찾고 `require_running`인 이름에 재연결. 내장 Manager/bars WASM을 패키징. | 기존 tty 바인딩을 사용하고 정확한 인스턴스와 선택 위치를 검증하는 공통 연결 계약 추가. 구조화 조회 IPC는 별도 작은 패치로 검토. Nix는 지원 버전과 빌드 시 API 일치를 검증. |
| [공유 notifier](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-notifier.rs) · [알림 I/O](../../../dotfiles/zellij/nav/src/outbound/agent_notify.rs) | 집계 attention을 받아 배너를 보낸다. 배너 클릭은 세션 이름으로 이동. | root 이벤트 순서를 보존해 유효 전이당 한 번 발신. 인스턴스와 pane을 클릭 payload에 전달. 읽음·음소거·훅 중복과 stale 콜백 검증. |
| [기본 KDL](../../../dotfiles/zellij/config.kdl.base) · [picker 어댑터](../../../dotfiles/zellij/nav/src/outbound/picker.rs) · [Nix의 bars 처리](../../../dotfiles/zellij/packages.nix) | compact bar와 AGENTS 스냅샷을 제공. | compact bar에 기존 이벤트 기반 확인 필요 수를 표시하고 AGENTS에 사용자 요청으로 목록을 갱신하는 동작을 추가. 현재 AGENT 모드 키와 좁은 화면에서 레이아웃 검증. |
| [Bats 탐색 테스트](../../../tests/hooks/zellij-navigation.bats) · [Nix 가드](../../../tests/zellij/config-navigation.test.nix) · [PTY 검증 계약](verification.md) | 스텁 위주로 전역 거절과 키 설정, 부분 실패 등을 검증. | 실제 PTY에서 같은 이름 재생성과 세션 하나의 무응답을 검증. 스텁은 오류 전달·작업자 제한을 검증하고, Nix 가드는 `detach`와 필요한 배경 플러그인·권한을 확인. |
| [사용 안내](../../../dotfiles/zellij/README.md) · [설계](design.md) · [성능 스펙](performance.md) | M3의 현재 키맵과 0.46.0 알림 한계를 기록. | 동작이 검증된 뒤 새 키·정확한 이동·알림 경로를 반영하고 측정 방법과 실제 AFTER 값을 기록. |

## 구현 검토 요청

이 후보는 terminal 연결 손실 시 작업 보존, picker 조회 장애 격리, root 상태 알림, AGENTS 새로고침과 compact bar 표시를 구현한다. 이전 문단의 BEFORE는 작업 시작 시점의 구현과 기존 비교 세대다.

| 변경 위치 | BEFORE | 이번 AFTER와 코드 의도 |
| --- | --- | --- |
| [기본 KDL](../../../dotfiles/zellij/config.kdl.base) | terminal 연결 손실이 마지막 클라이언트를 종료하면 세션까지 종료될 수 있었다. | `detach`로 복구했다. terminal이 닫혀도 기존 서버와 pane이 살아 있어 같은 작업을 다시 연다. |
| [Zellij 패키징](../../../dotfiles/zellij/packages.nix) · [조회 패치](../../../dotfiles/zellij/patches/zellij-picker-query.patch) | 첫 목록과 각 metadata action에서 활성 소켓을 전역 탐색했다. | Zellij의 세션 인덱스로 endpoint를 열거하고 작업자 최대 4개로 소켓별 요청을 보낸다. 연결과 각 읽기는 같은 150ms 시한을 공유한다. 읽기 결과를 한 CLI 응답에 담고 실패한 endpoint는 한 번 센다. 후보가 가진 소켓 지문을 프리뷰에 전달하고, 실제 조회·구독 연결 전후에 지문을 확인한다. |
| [picker 조회 어댑터](../../../dotfiles/zellij/nav/src/outbound/picker_query.rs) · [후보 수집](../../../dotfiles/zellij/nav/src/feature/picker.rs) | 세션마다 CLI 프로세스를 띄웠다. | 버전 1 batch 응답에 정상 행과 부분 실패 수를 담는다. 이전 Zellij의 텍스트 세션 목록은 기존 파서·제한된 작업자 경로로 읽는다. |
| [picker 실행](../../../dotfiles/zellij/nav/src/outbound/picker.rs) · [WASM switcher](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-switcher.rs) | AGENTS의 다른 세션 Enter가 이름과 숫자 ID를 재조회한 뒤 native 재연결했다. | AGENTS는 현재 세션에서 검증한 pane을 helper를 연 client에 포커스한다. 다른 세션의 행은 검색과 미리보기에 제공하고 Enter 시 Session Manager로 안내한다. upstream의 현재 전환은 목적지에서 연결을 확인하기 전에 출발 client를 종료하므로 승인한 안전 경로를 적용했다. |
| [AGENTS UI](../../../dotfiles/zellij/nav/src/feature/picker.rs) · [fzf 실행](../../../dotfiles/zellij/nav/src/outbound/picker.rs) | 열 때 얻은 행을 유지했다. | Ctrl+R로 같은 helper에서 목록을 다시 읽는다. 검색어와 같은 소켓에서 살아 있는 pane을 복구한다. pane이 다른 탭으로 옮겨도 선택을 따라가고, 결과가 0건이어도 갱신한다. |
| [공유 notifier](../../../dotfiles/zellij/nav-plugins/src/bin/zellij-nav-notifier.rs) · [조회 패치](../../../dotfiles/zellij/patches/zellij-picker-query.patch) · [알림 실행](../../../dotfiles/zellij/nav/src/outbound/agent_notify.rs) | 집계된 attention을 구독해 같은 배치의 중간 전이를 놓쳤다. | root 보고 당시의 상태, 제목, 읽음, 음소거를 생성 순서대로 전달한다. notifier가 반복 상태와 지원 제공자를 걸러낸다. Codex 훅을 선택한 경우에도 입력 대기와 실패는 native로 전달한다. |
| [WASM manifest](../../../dotfiles/zellij/nav-plugins/Cargo.toml) · [WASM lockfile](../../../dotfiles/zellij/nav-plugins/Cargo.lock) | notifier는 Zellij의 attention API를 직접 읽었다. | 이미 잠겨 있던 `serde_json`을 직접 의존성으로 선언해 버전이 붙은 root 보고를 읽는다. |
| [compact bar](../../../dotfiles/zellij/patches/zellij-bars.patch) | 확인 필요 수를 보려면 AGENTS를 열어야 했다. | 기존 탭의 attention 이벤트로 현재 세션의 입력 대기와 실패 합계를 `!N`으로 표시한다. |
| [Bats](../../../tests/hooks/zellij-navigation.bats) · [Nix 가드](../../../tests/zellij/config-navigation.test.nix) | 기존 picker·CLI 계약을 검증했다. | batch 우선, 다른 세션 Enter 제한, 새로고침과 0건 검색, Darwin/Linux 생성 KDL의 종료 정책을 회귀 테스트에 추가했다. |

### 리뷰에서 결정할 항목

- AGENTS에서 로컬 pane을 직접 열고 다른 세션은 Session Manager를 거치는 동작을 확인해 주세요. 실행 인스턴스와 최종 pane을 붙는 시점에 함께 검증하는 교차 세션 전환 및 배너의 pane 직접 이동은 이번 후보에 들어 있지 않다.
- 입력 대기와 실패만 합산하는 `!N` 표시와, 다른 세션의 완료는 AGENTS와 OS 알림에서 보는 UI 범위를 확인해 주세요.
- 0.46.0 세션 인덱스와 IPC에 맞춘 batch 경로는 관리되는 바이너리에 포함된다. 업스트림 버전을 올릴 때 적용을 검증해야 하는 경계는 패키지의 native patch와 versioned batch 응답이다.

### 독립 검토

| 검토 범위 | 발견과 반영 |
| --- | --- |
| 조회·성능 | 연결이 살아 있어도 프레임 중간의 지연이 전체 시한을 넘길 수 있다는 지적을 반영했다. 각 읽기에 남은 시간을 적용하고 한 프레임을 8MiB로 제한했다. 같은 이름의 교체 서버를 미리 보던 경로에는 batch에서 받은 소켓 지문 확인을 추가했다. |
| client·탐색 | fzf의 `load` 이벤트에서 선택 복원이 너무 일찍 실행되는 동작을 실제 PTY에서 확인했다. `--sync`와 한 번 실행되는 `start:pos` 조합으로 바꿨다. 새로고침 후 탭이 바뀐 pane 유지, 지문이 교체된 행의 선택 초기화, 다른 세션 Enter 거절을 독립 PTY에서 확인했다. |
| 알림·표시 | 공유 플러그인의 배치 중복 제거가 `Done → Idle → Done`의 두 번째 이벤트를 없애는 문제를 수정했다. 명시적 Idle·clear에서 중복 키를 초기화하고 app이 생략된 보고는 기존 키를 유지한다. |

### 회귀 검증

- Rust 73/73, Bats 64/64, Nix 가드 72/72가 통과했다. 가드는 Darwin 및 Linux 설정의 `detach`를 확인한다. 핀된 Zellij 0.46.0 소스에 네이티브 패치를 적용할 수 있는지와 Git whitespace도 검사했다.
- Darwin Home Manager 릴리스 세대가 빌드됐다. 패키징에 포함된 업스트림 테스트는 51개 통과, 5개 제외였다. 테스트에 사용한 네이티브 바이너리, nav, 두 WASM, 생성 KDL은 최종 세대의 해당 파일과 바이트 단위로 일치했다.
- 릴리스의 두 PTY를 같은 세션에 붙인 실험에서 AGENTS를 연 client의 입력은 선택한 가운데 pane에, 다른 client의 입력은 원래 왼쪽 pane에 도달했다. 80×24·80×42·140×42 PTY에서는 릴리스에서 새로고침 후 검색어와 단축키 안내를 확인했다.
- 마지막 client에 SIGHUP을 보내니 기준선은 세션이 종료됐고 후보는 기존 pane의 내용을 보존해 다시 붙을 수 있었다. Session 모드에서 Quit을 선택하고 확인하니 후보 세션이 종료됐다. 후보는 같은 이름과 숫자 ID로 다시 만든 세션의 오래된 미리보기와 Enter를 거절했다. 새로 조회한 행은 교체된 세션의 화면을 미리 보였다.
- 8세션에서 IPC 프레임을 여러 조각으로 지연시켜도 건강한 96행을 227.7ms에 반환했다. 기존 서버 하나를 `SIGSTOP`한 별도 실험에서는 건강한 84행을 215.1ms에 반환했다.
- 분리 세션의 모의 알림 백엔드에서 단일 Done은 1→1건, 같은 쓰기의 `Done → Idle`은 0→1건, `Done → Idle → Done`은 1→2건이었다. 반복 상태, app 생략 후 복원, 하위 ID, 화면에 표시 중인 pane, 음소거된 pane에서 추가 발신이 없었다. 음소거를 풀어도 기존 Done을 재발행하지 않았다. compact bar의 입력 대기 표시 p95는 40.9ms였다. 40회 동안 테스트용 쓰기 CLI를 호출하기 직전부터 화면에 `!1`이 보일 때까지 쟀다.
- 같은 세션에서도 포커스 요청이 플러그인에 접수된 직후 pane이 닫히면 최종 실패 응답을 받지 못한다. 실제 macOS 배너 클릭은 이번 격리 PTY에서 검증 범위 밖이며, 구현은 세션 이름 전환 경로를 사용한다.

### 릴리스 BEFORE / AFTER 실측

Apple M4, macOS 15.8.3, Zellij 0.46.0, fzf 0.75.0, 140×42 PTY에서 릴리스 바이너리를 비교했다. BEFORE는 `x46zwfjnp2bpp5kf3gzfaf4klimi0r04-home-manager-generation`, AFTER는 `5s11vyijy4n21whlyfz92rw075l7if3z-home-manager-generation`이다. AFTER의 Zellij·nav·WASM·KDL은 최종 세대와 일치하는 파일로 구성했다. 당시 Zellij 범위 diff SHA-256은 `7c9df298b3be76e72d098d0ba090b4f174a1ba3821ab9a5c47bb39d1065d1424`다.

규모별로 탭 4개·pane 12개와 합성 상태를 넣었다. 각 A/B/B/A 블록에서 5회 워밍업 뒤 20회씩 측정했다. `Alt+a`의 모드 표시를 확인하고 `s`를 입력했다. 기대한 행 수와 프리뷰 헤더의 탭에 속한 세 pane의 표식이 모두 떠야 한 표본을 성공으로 셌다. 앞서 실행한 A/A에서 목록 p95 차이는 8세션 4.2ms, 24세션 7.0ms였다.

| 측정 | 8세션 BEFORE → AFTER | 24세션 BEFORE → AFTER |
| --- | --- | --- |
| 전체 목록 p50 / p95 / 최대 | 142.49 / 148.40 / 159.47 → 130.95 / 137.77 / 147.25ms | 308.55 / 320.80 / 335.96 → 259.13 / 268.66 / 273.65ms |
| 탭 미리보기 완료 p50 / p95 / 최대 | 218.63 / 231.30 / 238.98 → 203.63 / 211.28 / 223.82ms | 390.39 / 405.62 / 423.28 → 334.41 / 344.29 / 347.90ms |
| 정상 부하 성공 | 40/40 → 40/40 | 40/40 → 40/40 |
| `Alt+a` 모드 표시 p95 | 7.77 → 7.83ms | 7.82 → 7.93ms |
| 무응답 소켓 1개 추가 때 AGENTS 후보 CLI p95 · 건강한 행 | 506.2ms · 0행 → 237.7ms · 96행 | 507.6ms · 0행 → 372.1ms · 288행 |

24세션의 목록 p95는 52.1ms(16.3%) 감소해 사전에 정한 최소 효과를 넘겼다. 8세션은 10.6ms(7.2%) 감소해 그 기준에는 미달했다. 무응답 CLI는 규모별로 각 빌드에서 10회 실행했다. 모든 AFTER 표본에서 건강한 행이 전부 반환됐다. 별도의 AFTER PTY에서 규모별 장애 시나리오를 두 번 실행했고, 두 규모 모두 unavailable 안내 한 줄과 건강한 행 및 전체 탭 미리보기가 표시됐다.

8세션의 별도 호출 추적에서 AGENTS를 열고 첫 프리뷰까지 드는 Zellij CLI 실행은 11회에서 3회로 줄었다. 양쪽의 `list-sessions`와 `subscribe`는 각각 1회였고, `list-panes`는 9회에서 1회가 됐다. 각 빌드에서 60초 유휴 중 추가 실행은 0회였다. 한 번씩 관찰한 107개 fixture 프로세스의 누적 CPU는 0.58→0.56초, 10초 간격 RSS 합계의 최대 표본은 626→648MiB였다. RSS 합계에는 공유 페이지가 중복될 수 있다.

24세션에서 CPU를 사용하는 시험 프로세스 2개를 고정해 AGENTS 후보 CLI를 각 조건에서 10회 실행했다. 무응답 소켓이 없을 때 p95는 291.7→182.8ms였다. 소켓 1개가 무응답일 때 p95는 507.0→342.7ms, 건강한 후보는 0→288행이었다. 후보의 세션·탭·pane·전체·AGENTS CLI는 1/8/24세션에서 기대 행 수를 각각 10/10회 반환했다.
