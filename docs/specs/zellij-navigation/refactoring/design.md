# Zellij 탐색 리팩터링 설계

[수용 기준](requirements.md) · [BEFORE/AFTER 실행 결과](verification.md) · [기능 설계](../design.md) · [M1–M3 로드맵](../milestones.md) · [기능 검증](../verification.md)

## 판단

Home Manager에서 관리 Zellij를 고르는 기존 배포 경계 위에 `nav`와 `nav-plugins`를 나란히 두고, 모듈을 설치·연결의 진입점으로 줄인다. Rust는 CLI와 WASM의 두 빌드를 유지하며, picker·프로세스·행 표현에서 실제로 섞인 책임을 정리한다. 첫 검토 시점은 **P1/M3 종료**다. 이때 파일 배치와 활성화 출력이 검증된 후보를 기준으로 Rust 작업에 들어갈 수 있다.

P는 Phase, M은 해당 Phase의 Milestone, S는 해당 Milestone의 Step이다. 예를 들어 `P1/M2/S1`은 이 문서의 ID다. 기존 M3 기능 작업 및 성능 문서의 P1–P6은 각 원문에서 쓰는 ID다.

## AS-IS

관찰 기준은 `feature/m3-agent-status`의 당시 HEAD `c0e7688c45cc35dc1119b787aaa89a7adbf044e9`와 작성 시점의 인덱스다. 이 인덱스는 실행 시작 시 기준 커밋 `57d910525a991941fae3d00120355f44c275a373`으로 고정했다. 표의 소스 링크는 현재 경로를 열며, 당시 내용은 해당 커밋에서 읽을 수 있다. 기존 스테이징에는 41개 경로가 있었고 unstaged 소스 변경은 없었다. 전체 staged diff의 SHA-256은 `cf6d76a4943c7e8c60ffacf12174e7a80cfd54ea62c11f1a9a39a492a1230dd0`이다. 재현용 빌드는 [실행 결과](verification.md)에 기록한다.

| 경계 | 현재 상태와 영향 | 근거 |
| --- | --- | --- |
| 저장소와 Nix | `modules/`는 평평한 모듈 자동 탐색을 사용한다. `dotfiles/zellij/packages.nix`는 pin·patch·WASM 자산을 조합하고 Home Manager가 관리 Zellij를 고른다. 이 배포 경계와 세 시스템 가드는 M3에 이미 있다. | [구조 관례](../../../../README.md#구성의-소유권), [탐색기](../../../../lib/discover-modules.nix), [패키지 정의](../../../../dotfiles/zellij/packages.nix), [배선 테스트](../../../../tests/zellij/package-wiring.nix) |
| Home Manager | 설치 선언 사이에 권한 캐시 조회·KDL 편집 셸 33줄, Fish 분기, 동일 CLI를 향하는 5개 `home.file` 선언이 있다. activation 이름은 switcher 전용처럼 보이지만 notifier의 권한도 쓴다. | [Home Manager 모듈](../../../../modules/zellij.home.nix) |
| Cargo와 KDL | `nav`는 네이티브 CLI, `nav/wasm/switcher`는 switcher와 notifier를 갖는 별도 Cargo 프로젝트다. 네이티브 소스 필터가 WASM 하위 트리를 거르고, KDL 생성기는 `dotfiles/zellij` 전체를 재귀 탐색해 유일한 `zellij-plugin.toml`을 찾는다. 테스트와 문서 여러 곳에 이전 경로가 들어 있다. | [CLI Cargo](../../../../dotfiles/zellij/nav/Cargo.toml), [WASM Cargo](../../../../dotfiles/zellij/nav-plugins/Cargo.toml), [KDL 생성기](../../../../lib/mk-zellij-config.nix), [경로 단언](../../../../tests/zellij/config-navigation.test.nix) |
| Rust | `outbound/mod.rs` 약 1,720줄에 picker I/O와 여러 feature 어댑터가 함께 있다. `feature/picker.rs` 약 1,341줄에는 수집과 선택 흐름, 프리뷰 분기, 행 포맷이 있다. `outbound/agent_notify.rs`가 `picker_query::capture`에 의존한다. | [런타임과 포트](../../../../dotfiles/zellij/nav/src/outbound/mod.rs), [picker](../../../../dotfiles/zellij/nav/src/feature/picker.rs), [알림](../../../../dotfiles/zellij/nav/src/outbound/agent_notify.rs) |
| 모드와 탐색 | `Alt+a`는 Zellij의 `tmux` 모드를 재사용하고 bar에서 `AGENT`로 표시한다. 현재 `Alt+n`은 `zellij-context-toggle`을 실행하고 `Alt+Shift+n`은 직전 pane을 연다. AGENTS의 다른 세션 행은 검색·프리뷰가 가능하고 Enter는 Session Manager를 안내한다. `on_force_close`는 `detach`이며 명시적 Quit는 별도 동작이다. | [기본 KDL](../../../../dotfiles/zellij/config.kdl.base), [bar 패치](../../../../dotfiles/zellij/patches/zellij-bars.patch), [M3 구현 기록](../m3-improvement-plan.md#구현-검토-요청) |

Zellij 0.46.0의 KDL 모드 블록과 `SwitchToMode`는 같은 `InputMode` 파서를 쓴다. upstream의 `Tmux`는 tmux 사용자에게 익숙한 기본 키 조합을 제공하기 위한 이름이다. 여기서는 기존 식별자를 재사용하고, 코드 주석과 문서에 에이전트 모드라는 실제 용도를 적는다. [0.46.0 모드 정의](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/data.rs#L1904-L1910) · [KDL 파서](https://github.com/zellij-org/zellij/blob/v0.46.0/zellij-utils/src/kdl/mod.rs#L5992-L6006) · [Tmux 모드 소개](https://zellij.dev/news/floating-panes-tmux-mode/)

### 대안

| 선택 | 얻는 점 | 비용과 판단 |
| --- | --- | --- |
| 현 구조에서 이름과 주석만 정리 | 변경량이 가장 적다. | Cargo 빌드가 중첩되고, 모듈의 권한 편집과 picker의 공통 프로세스 소유 문제가 계속 남는다. |
| 형제 Cargo 프로젝트와 기존 모듈 경계 활용 | 디렉터리에서 빌드 대상이 보이고, 각 동작과 검증의 위치를 예측할 수 있다. | Nix·테스트·문서 경로를 동시 갱신해야 한다. 런타임 계약을 단계별로 비교할 수 있어 이 안을 선택한다. |
| Cargo workspace와 공통 crate 신설 | 의존성과 공용 타입의 중앙 관리가 가능하다. | 서로 다른 타깃·빌드 도구체인과 현재 독립 lockfile을 재배선해야 한다. 실제 공유 코드의 필요 범위에서는 두 바이너리의 형제 배치와 기존 모듈 추출로 충분하다. |

## TO-BE

```text
modules/zellij.home.nix              Home Manager 설치와 연결
lib/mk-zellij-config.nix             플랫폼별 KDL 렌더링
dotfiles/zellij/
  config.kdl.base                   키맵과 플러그인 설정
  packages.nix                      관리 패키지와 빌드 입력
  patches/                          핀된 Zellij 패치
  scripts/setup-plugin-permissions.sh
  nav/                              네이티브 CLI, Cargo.lock
  nav-plugins/                      WASM Cargo 프로젝트, Cargo.lock
    zellij-plugin.toml
    src/bin/zellij-nav-switcher.rs
    src/bin/zellij-nav-notifier.rs
```

| 책임 | 변경 설계와 경계 |
| --- | --- |
| 설치와 활성화 | 모듈은 관리 실행 파일과 nav 실행 파일을 각각 한 이름으로 바인딩한다. Fish의 명시적 인자·비대화형 전달, 대화형 인자 없는 실행의 `auto-project`, 종료값 `2`의 원본 실행 fallback을 보존한다. 동일 바이너리 별칭은 명시한 이름 목록으로 연결하고 `argv[0]` 이름, 설정·상태·권한 경로는 호환성 기준으로 사용한다. |
| 플러그인 권한 | `zellijNavPluginPermissions` activation이 관리 바이너리와 두 WASM 경로를 전달한다. 스크립트가 캐시 위치를 읽고 두 항목에 대해 plain 경로와 `file:` URL 형식을 갱신한다. 기존 권한 범위와 관계없는 항목을 보존하고 수정이 끝난 파일을 같은 디렉터리에서 교체한다. 다른 플러그인의 캐시까지 activation과 동시에 쓸 때는 격리 fixture로 확인한 범위만 보장한다. |
| Cargo와 설정 | `nav-plugins`를 두 WASM의 소유 경계로 삼는다. Cargo 패키지 및 Nix derivation 표시 이름은 `zellij-nav-plugins`로 맞추고 두 `src/bin`의 산출물 이름은 그대로 쓴다. lockfile의 루트 이름 외 의존성은 현 기준과 비교한다. 소스 필터는 두 프로젝트의 `target`만 제외하고 KDL 생성기는 메타데이터 경로를 한 곳에서 직접 읽는다. 전용 `AGENT` 이름은 bar 매핑·도움말·문서에서 사용한다. |
| Rust feature | `feature/picker.rs`가 후보 수집·선택·새로고침을 조율한다. 행 모델·후보 투영·TSV/AGENTS 표시를 형제 `feature/picker_rows.rs`에 둔다. `agent_status`와 `tab_preview`는 기존 상태 해석과 화면 합성을 담당한다. 후보 순서, 키와 상태 표기, Unicode 셀 폭, 검색/선택 복원과 stale 판정은 fixture로 동등성을 검사한다. |
| Rust I/O | 기존 `Runtime`의 `PickerPort` 구현과 전용 fzf·focus 도우미를 `outbound/picker.rs`로 옮긴다. `outbound/picker_query.rs`가 batch/fallback 조회와 세션 문맥·미리보기를 담당한다. 공통 프로세스 수집과 종료·회수는 기존 `outbound/process.rs`에 둔다. 알림은 process 직접 호출로 연결하고 notifier의 필터·상태 이력·클릭 경로는 기존 구현을 사용한다. |
| 상태와 예외 | 이전 `previous-target.json`, 프로젝트 JSON·해시 세션, 완료 중복 억제 파일, 플러그인 URL 및 pipe ID·이벤트 버전이 호환되어야 한다. 전환·종료·락 정책은 기능 로드맵의 결정에 따른다. `ok:queued`는 접수 응답으로 다루며 실제 포커스는 PTY에서 별도로 관찰한다. |

파일 분리는 새 소유자가 읽고 고칠 정책이 명확할 때 한다. 이번 셸 추출은 activation의 선언과 권한 파일 편집을 분리한다. Rust 추출은 picker와 알림의 실제 공통 의존을 경계에 둔다. 권한 파일·프로세스·세션 상태의 실패 처리는 이동 전후 같은 동작으로 확인한다.

## 구현 단계와 완료 기준

모든 단계는 로컬에서 진행할 수 있다. 실 OS 배너 검증은 해당 플랫폼의 그래픽 세션을 사용할 수 있을 때 수행한다. 마일스톤마다 `기준 SHA/빌드 · 명령 또는 관찰 · PASS/FAIL/NOT_RUN/UNKNOWN · 남은 예외`를 기록한다.

### P1 구성과 패키지 위치 단순화

종료 조건은 세 지원 시스템에서 동일한 연결이 평가되고, 네이티브 CLI와 두 외부 WASM의 소스 위치가 형제로 드러나며, 권한 재실행 검증과 기존 단축키 확인이 끝나는 것이다.

| 마일스톤 | 선행 | Step과 산출물 | 완료 기준 |
| --- | --- | --- | --- |
| P1/M1 · 기준 후보 고정 | 사양 검토 | **S1** 앱·Nix·테스트 범위의 M3 소스 트리와 릴리스 산출물 식별자를 기록한다. **S2** Rust/Bats 및 플랫폼·프로필 가드를 실행하고 KDL/권한/Fish/CLI 출력 기준을 고정한다. **S3** 기존 문서 목표와 실제 동작의 차이를 기록한다. | 비교 대상이 HEAD 단독이나 다른 적용 세대로 바뀌지 않는다. 기존 실패와 후보 회귀를 분리할 수 있다. |
| P1/M2 · Home Manager 연결 축소 | P1/M1 | **S1** 권한 편집을 테스트 가능한 스크립트로 옮기고 activation 이름을 맞춘다. **S2** 동일한 nav 바이너리를 가리키는 별칭과 관리 Zellij 실행 경로를 모듈에서 한 번씩 정의한다. **S3** 셸 문자열 배치에 의존하던 단언을 평가된 경로·권한 fixture로 교체한다. | 다른 플러그인 권한, bare/`file:` 항목, 비어 있는 캐시·기존 캐시와 반복 실행을 검증한다. 관리 경로 일치와 Fish의 명시적 인자 전달 및 상태 `2` fallback이 통과한다. |
| P1/M3 · Cargo 형제 배치와 이름 정리 | P1/M2 | **S1** WASM 프로젝트를 옮기고 두 대상을 명시적인 `src/bin` 파일명으로 맞춘다. **S2** 소스 필터·직접 TOML 읽기와 패키징·테스트의 경로를 함께 갱신한다. **S3** 현행 README 구조와 오래된 module 경로를 고치고 `AGENT` 표기를 설명한다. | Cargo 대상 목록, 두 외부 WASM과 두 기존 내장 WASM, 관리 패키지 가드가 통과한다. 관리 출력의 store 경로 차이만 정규화하면 Darwin/Linux 생성 KDL은 동일하다. `Alt+a` 진입과 `s`·`n` 매핑이 일치한다. |

### P2 Rust 책임 정리

종료 조건은 `Runtime`과 기존 포트로 CLI가 동작하고, picker 화면의 행 표현과 외부 I/O를 각각 찾을 수 있으며, 알림 경로가 picker 프로토콜 구현에 의존하지 않는 것이다.

| 마일스톤 | 선행 | Step과 산출물 | 완료 기준 |
| --- | --- | --- | --- |
| P2/M1 · picker I/O 이동 | P1/M3 | **S1** `PickerPort` 구현과 picker 전용 fzf 도우미를 한 파일로 옮긴다. **S2** 일반 탐색과 AGENTS의 조회·프리뷰·선택·취소를 기존 `zellij-pane-picker` 진입점에서 비교한다. | 포트 호출 순서, `fzf` 인자와 종료 처리, helper 종료와 다른 세션 거절이 기준과 같은지 확인한다. |
| P2/M2 · 제한 시간 프로세스 경계 정리 | P2/M1 | **S1** 일반 수집과 준비 프레임까지 수집하는 코드를 기존 `process.rs`로 함께 옮긴다. **S2** 조회·미리보기·알림 호출자를 직접 연결하고 현재 timeout/바이트 한도·자식 회수 테스트를 옮긴다. **S3** 알림 백엔드 Bats와 느리거나 응답하지 않는 프로세스 fixture를 재실행한다. | 성공 결과와 비정상 종료 처리, 캡처 시한·출력 제한, 프로세스 그룹 소유 여부와 회수가 같다. notifier와 WezTerm 콜백은 picker 조회 모듈을 가져오지 않는다. |
| P2/M3 · 후보 행과 선택 흐름 정리 | P2/M2 | **S1** 후보 투영·행 포맷을 `picker_rows.rs`로 옮기고 선택 흐름은 `picker.rs`에 둔다. **S2** 기존 행 테스트와 입력 fixture로 한글·중복·빈 결과·상태 순서를 비교한다. **S3** 세션 지문, 선택 복원과 탭 프리뷰·오래된 행 거절을 회귀 확인한다. | S/T/P/Space/AGENTS 후보와 선택 출력이 기준과 동등하다. batch/fallback 호출 수, 시한, 검색과 refresh, 닫힌 pane 거절이 기존 계약을 만족한다. |

### P3 릴리스 동등성 확인

종료 조건은 정상 진입점의 동작, 세대 호환성, 성능과 롤백의 증거가 있고 관찰하지 못한 실제 플랫폼 조합이 명시되는 것이다.

| 마일스톤 | 선행 | Step과 산출물 | 완료 기준 |
| --- | --- | --- | --- |
| P3/M1 · 환경별 동등성 검증 | P2/M3 | **S1** `just check all`로 가능한 호스트 검증을 수행하고 `aarch64-darwin`, `aarch64-linux`, `x86_64-linux` 가드를 평가한다. **S2** 관리 Zellij와 두 WASM을 빌드하고 격리 PTY에서 상호 포커스, 알림, Manager, detach·Quit을 비교한다. **S3** 이전 서버↔새 CLI와 새 서버↔이전 CLI, 기존 배너 콜백, 테스트 세대 복원을 확인한다. | 설정·패키지 가드, Rust/Bats, 격리 PTY 결과가 기준과 동등하다. 잘못된 포커스나 새 세션 생성이 0건이다. 과거 aarch64 Linux 전체 HM의 Slack 빌드 제한이 재현되면 Zellij 구성 가드·패키지 결과와 함께 기록한다. |
| P3/M2 · 성능 비교와 검증 기록 | P3/M1 | **S1** 8·24세션과 무응답 소켓 fixture에서 같은 도구·호스트로 기준/후보를 교차 측정한다. **S2** 후보 전체 표시·실제 탭 프레임·유휴 추적과 플랫폼별 실측 상태를 기록한다. **S3** 실제 적용 시 확인할 파일·세대와 롤백 단위를 검증 문서에 연결한다. | 행 수, 미리보기, 성공률과 호출 수가 유지되고 p95 허용변동을 통과한다. 실제 macOS 배너 클릭 및 Linux 실행의 관찰 상태를 각각 기록한다. |

### 공통 검증과 롤백

- 단위·stub 검증(A)은 해당 단계의 완료 조건이다. 새 회귀 테스트는 현재의 단언으로 권한 보존·실제 활성화 연결·행 출력 동등성을 확인할 수 없는 경우에 추가한다. Nix 소스 경로와 원문 문자열보다 평가 값과 런타임 계약을 비교한다.
- 통합 검증(B)은 임시 HOME·XDG 경로와 격리 소켓·복수 PTY를 사용한다. 모의 OS 알림 백엔드에서 `Done → Idle → Done`, 읽음·음소거·Codex 훅 중복과 지정 TTY 연결을 확인한다. 실제 Notification Center 클릭과 Linux 알림은 해당 플랫폼에서 별도로 관찰한다.
- 성능은 [기존 패키지 인수 기준](../verification.md#관리-패키지-인수-기준)을 재사용한다. A/A 관찰 후 A/B/B/A로 버전별 40회 실행하고, p95 허용변동은 A/A 절대차와 기준 p95의 5% 중 큰 값으로 잡는다. 무응답 서버 1개를 추가한 별도 fixture에서 규모별 건강한 96·288행 및 실패 표시를 확인한다. AGENTS의 첫 목록·프리뷰 CLI 3회, 이후 60초 추가 0회도 확인한다. 누락·timeout은 지연 통계와 함께 보고한다.
- 소스 이동은 관련 import·테스트와 같은 작업 단위로 되돌린다. 테스트 세대 복원은 임시 프로필에서 파일과 활성화 출력으로 확인한다. 기존 세션 소켓과 상태·권한 캐시는 정리 대상에서 제외하며, 양방향 호환성 실패는 해당 마일스톤에서 해결한다.

## 작성 시점의 검증 상태

| 현재 M3 기준선 확인 | 결과 |
| --- | --- |
| 네이티브·WASM 프로젝트에 `cargo metadata --offline --locked --no-deps` | CLI 1개, WASM 빌드의 바이너리 대상 2개 확인 |
| `cargo test --locked --offline --manifest-path dotfiles/zellij/nav/Cargo.toml` | 73/73 통과 |
| `CARGO_NET_OFFLINE=true bats tests/hooks/zellij-navigation.bats` | 64/64 통과 |
| `nix eval --offline --no-update-lock-file --raw .#checks.<system>.guard-tests.buildCommand` | `aarch64-darwin`, `aarch64-linux`, `x86_64-linux` 각각 77/77 평가 |

위 결과는 구조 변경 전 기준선이다. 후보의 빌드·실제 OS 알림·PTY·성능 비교는 P1–P3 실행 시 기록한다. M3에 이미 남겨진 실제 macOS 배너 클릭, Linux 네이티브 실행, plugin 접수 직후 pane 소멸 시 최종 응답의 검증 한계는 [M3 개선안](../m3-improvement-plan.md#회귀-검증)과 [기능 검증](../verification.md#패키지-변경-검증-결과)을 따른다.
