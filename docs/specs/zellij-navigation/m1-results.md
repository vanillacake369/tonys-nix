# M1 전환 실증 및 기준선

[마일스톤](milestones.md) · [검증](verification.md) · [성능](performance.md)

기준 리비전은 `57e7b155af41852199d5d71b47672eddf77c83c0`이다. 2026-12-02에
Apple Silicon macOS에서 저장소의 Darwin KDL 생성기, 잠금된 Zellij 0.46.0 및
release `zellij-nav`로 검사했다. 0.46.1은 GitHub macOS arm64 no-web
릴리스의 SHA-256을 대조한 뒤 합성 세션에서 비교했다. 실제 사용자 세션과 홈을
분리한 PTY에서 기능·성능을 확인하고, 별도로 upstream과 저장소 코드를 리뷰했다.
기준선의 Rust 57건, Bats 48건, Darwin Nix 가드 67건이 통과했다.

## 실제 전환

| 검증 | 관찰 | 판단 |
| --- | --- | --- |
| V2 · 호출 client 귀속 | 두 client가 A의 각기 다른 탭에 연결된 상태에서 A1의 `Alt+Space`로 B를 선택했다. CLI 전환 직전에 A2에서 명령을 제출하자 A2만 B로 갔다. B의 기존 client는 B에 남았고, A1은 A에 있는데 picker는 이동 완료를 기록했다. 0.46.0과 0.46.1에서 재현됐다. | 실패 |
| V3 · 대상 종료 | A1에서 B를 선택한 뒤 전환 직전에 B를 종료했다. 활성 목록에서 B가 사라진 것을 확인한 후 요청을 재개하자 B가 새로 만들어졌고 A1이 연결됐다. 0.46.0과 0.46.1에서 재현됐다. | 실패 |
| V3 · 대상 교체 | 같은 지점에서 B를 종료하고 같은 이름으로 새 서버를 시작했다. 0.46.1에서 A1의 화면에 새 인스턴스의 고유 표식이 표시됐다. 0.46.0의 같은 실험에서는 교체 표식을 확정하지 못했다. | 0.46.1 실패 |
| V4 · 기존 `Alt+n` | 세 작업 세션을 준비했다. 두 Manager 진입점에서 B의 미리보기·취소 또는 Manager 포커스 직후 키 입력 시 B에 머물렀다. 두 진입점의 실제 A→B 연결 후에는 B→A→B가 됐다. Manager를 열 때 테스트용 이전 대상 파일이 바뀌었다. | 기준선 결함 재현 |
| V4 · `Alt+n`만 native 후보 | 두 진입점 각각에서 미리보기·취소 직후, Manager 포커스 중, A→B 실제 연결 직후의 B→A→B를 각 PTY에서 확인했다. 새 B client의 첫 키는 C로 가므로 이력 누락을 우연히 통과할 수 없는 조합이다. A와 B는 전환 후 살아 있었다. Manager를 열 때는 여전히 이전 대상 파일을 갱신했고 첫 native 키 입력 전후의 파일 바이트는 같았다. 실제 이름이 `Session Manager`인 작업 세션으로도 돌아갔다. | 해당 시나리오 통과 |
| V4 · 둘 이상의 client | B에서 서로 다른 이력을 가진 두 PTY의 native 키는 각각 A와 C로 갔다. `Alt+s → w`와 팔레트의 Manager 실행을 각각 CLI 직전에 멈추고 다른 탭에서 두 번째 client가 키를 입력했다. 두 경우 Manager가 두 번째 탭에서 열렸다. 팔레트 실험에서 두 번째 client가 검색어를 직접 입력해 포커스를 확인했다. | native 이력 분리는 확인. 기존 Manager 진입점 둘 다 실패 |

재현에는 임시 HOME·XDG 경로·TMPDIR·소켓 디렉터리, 실제 fzf, 그리고
CLI를 실행하기 직전에만 멈추는 fixture shim을 사용했다. 새 소켓의 활성
목록이 비어 있는 것을 먼저 확인했다. 각 PTY에서 세션·탭·합성 셸 표식을 대조했고,
단순한 CLI 반환 코드와 client 수는 완료 기준에서 제외했다. Manager 실험에서는
각 작업 세션에 명령을 제출해서 빈 출발 세션의 자동 종료와 구분했다. Darwin Kitty
입력의 `Alt+Space`와 `Alt+n`은 각각 `ESC[32;3u`, `ESC[110;3u`로 보냈다.
실험 소켓·프로세스는 해당 fixture만 정리했다.

보호된 WASM 경로, 탭 재정렬, 목적지 pane 종료, Manager의 새 창 열기와
빈 세션 자동 종료는 별도 PTY 합격 근거를 수집하지 않았다. 발견된 V2/V3 실패로
정확한 전역 이동은 게이트를 통과하지 않았다.

## 릴리스와 수정 범위 비교

- 0.46.1에서도 CLI는 마지막 입력 client를 우선하고, 이름으로 다시 연결하면서
  `create: true`를 사용한다. 새 이벤트 CLI는 이 두 전환 경로를 바꾸지 않는다.
  [CLI 라우팅](https://github.com/zellij-org/zellij/blob/v0.46.1/zellij-server/src/route.rs#L3248) ·
  [재연결](https://github.com/zellij-org/zellij/blob/v0.46.1/src/commands.rs#L794) ·
  [릴리스](https://github.com/zellij-org/zellij/releases/tag/v0.46.1)
- 재연결의 `create`만 끄는 수정에는 종료 세션 복원과 유일한 접두사 일치 경로가
  남는다. 현재 세션 ID도 복원에 재사용된다. 탭·pane 누락을 목적지에서 발견할
  때는 이미 client를 붙인 뒤이고, 현재 pane 포커스 처리에는 거부 응답이 없다.
  [접두사 연결](https://github.com/zellij-org/zellij/blob/v0.46.1/zellij-client/src/session_resolution.rs#L194) ·
  [종료 세션 복원](https://github.com/zellij-org/zellij/blob/v0.46.1/zellij-client/src/session_resolution.rs#L233) ·
  [세션 ID 등록](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/session_index.rs#L596) ·
  [client 추가](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/screen.rs#L13316)
- KDL의 native 액션은 키를 받은 client에 귀속된다. 기존 picker의 CLI→WASM
  pipe는 수신 플러그인 인스턴스와 호출 client를 고유하게 결합하지 않는다.
  `Alt+s → w`에만 native Manager 실행을 연결한 격리 후보에서는 다른 탭의
  두 번째 client가 키를 전후로 입력해도 첫 번째 client가 Manager 검색을
  받았고 이전 대상 파일도 유지됐다. 팔레트의 Manager 실행에는 별도 호출
  client 계약이 필요하다.
  [CLI pipe 라우팅](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/plugins/wasm_bridge.rs#L2338)
- native 이력의 활성 검사 역시 이름 기반 재연결보다 앞서기 때문에 두 단계
  사이에 대상이 사라질 수 있다. 목적지 인스턴스와 stable 탭·pane을 검증하고
  거부 시 출발 연결을 유지하는 전환 계약이 필요하다.
  [이력 이동](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-server/src/lib.rs#L6127)
- 저장소의 Room과 Zestty 참조는 관리 설치, 오버레이, Nix 단언에서 확인했다.
  현재 Zellij·Fish·WezTerm 설정에서 별도 소비 경로를 찾지 못했다. 패키지
  제거는 전환과 키맵 검증 이후의 단계에 남긴다.

## P1 기존 팔레트 열기

Mac16,1, Darwin 24.6.0 arm64, Rust 1.99.1, fzf 0.75.0, 140×42 PTY.
세션마다 탭 4개와 pane 12개를 만들었다. 같은 바이너리의 A/A 표본을
5회 워밍업 후 각각 40회 교차 수집했다. 수치는 ms이고 실패는 0건이다.
성능 fixture는 합성 pane에 `/bin/sh`를 쓰고 helper를 `sh -c`로 실행해 격리된
계측 PATH를 유지했다. 따라서 로그인 셸 초기화 비용은 측정에 포함되지 않는다.

| 모드와 세션 수 | A1 p50 / p95 / 최대 | A2 p50 / p95 / 최대 |
| --- | ---: | ---: |
| S · 1 | 87.96 / 102.50 / 109.40 | 90.78 / 107.70 / 111.55 |
| T · 1 | 92.97 / 111.21 / 115.40 | 91.71 / 117.27 / 120.14 |
| P · 1 | 91.66 / 124.10 / 232.93 | 94.29 / 131.80 / 142.06 |
| Space · 1 | 179.63 / 223.59 / 276.60 | 177.25 / 229.44 / 259.07 |
| S · 8 | 92.51 / 106.55 / 145.33 | 92.40 / 110.72 / 172.04 |

기존 S를 열고 화면이 안정된 시점에 `list-sessions` 3회, `list-panes` 1회,
`dump-screen` 1회를 관찰했다. 기본 미리보기 영역이 140열 PTY에서도
키 안내를 잘랐다. 이 표시와 조회 동작은 전환 계약에 손대지 않고 개선할 수 있다.

## P5 내장 세션 왕복

같은 PTY에서 fresh B→C와 이력이 있는 B→A를 구분했다. 5회 워밍업 후
경로별로 40회 교차 측정했다. 키 입력부터 작업 화면 표식까지의 시간은
아래와 같다. 잘못된 이동과 timeout은 0건이다.

| 이전 동작 | p50 / p95 / 최대 (ms) | Manager 없는 B→A 대비 p95 증가 (ms) |
| --- | ---: | ---: |
| Manager 없이 B→A | 72.46 / 110.48 / 121.56 | — |
| Manager 없이 A→B | 75.18 / 96.74 / 102.60 | — |
| 세션 키로 열고 닫기 | 76.94 / 120.20 / 238.40 | 9.72 |
| 세션 키로 열고 실제 전환 | 68.92 / 110.94 / 193.08 | 0.46 |
| 세션 키로 열고 Manager 포커스 | 112.50 / 162.05 / 229.37 | 51.57 |
| 팔레트로 열고 닫기 | 70.99 / 122.46 / 229.41 | 11.98 |
| 팔레트로 열고 실제 전환 | 73.98 / 116.86 / 650.83 | 6.38 |
| 팔레트로 열고 Manager 포커스 | 127.35 / 194.10 / 224.09 | 83.62 |

Manager가 없는 native 키의 양방향 왕복에는 외부 Zellij CLI 실행이 없었다.
별도의 계측에서 `previous-target.json`이 생기지 않았다. 두 Manager
포커스 경로는 p95 절대 한도 650ms 안에 들어왔으나 이 기준선에 대한
허용 증가량 30ms를 넘겼다. 초기 측정 때 다른 실험도 동시에 진행됐다.

다른 성능 실험을 멈춘 뒤 Manager에서 F1 도움말을 확인해 실제 포커스를
검증하고, 도움말을 닫은 뒤 120ms를 둔 상태로 다시 40회씩 쟀다. Manager
없는 B→A, 세션 키로 연 Manager, 팔레트에서 연 Manager의 p95는 각각
89.80ms, 80.41ms, 73.52ms였으며 실패는 0건이었다. 안정된 Manager 화면은
한도를 충족했다. 첫 화면에서 곧바로 왕복하는 경로는 앞선 결과와 조건이 달라
이 재측정으로 판정하지 않는다.

첫 Manager 화면에서 곧바로 키를 보내는 별도 교차 실험에 native
Manager 진입점을 추가했다. 5회 워밍업 후 경로별 40회였고 실패는
0건이었다. Manager 없는 B→A의 p95 152.91ms에 대해 팔레트는 153.22ms,
기존 세션 키는 214.64ms, native Manager 진입은 132.21ms였다. 기존
세션 키로 열린 Manager에서만 해당 실행의 증가 한도 30ms를 넘겼다.
native 진입은 기능 대조 실험에서도 호출 client를 보존했지만 팔레트
진입점과 이름 기반 재연결 경쟁을 해결하지 못한다.
