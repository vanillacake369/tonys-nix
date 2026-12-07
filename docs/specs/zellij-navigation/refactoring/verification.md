# Zellij 탐색 리팩터링 BEFORE/AFTER

[요구사항](requirements.md) · [P/M/S 설계](design.md) · [M3 기능 검증](../verification.md)

## 비교 기준

`feature/m3-agent-status`의 기존 staged diff 41개 경로를 `57d910525a991941fae3d00120355f44c275a373`에 커밋했다. 기준 커밋의 diff SHA-256이 기존 staged diff와 일치한다. 최종 비교한 구현은 `b44231b42204f8adc75502f95431b036209f543d`이다. Darwin의 양쪽 `hm-vpplab-aarch64-darwin` 빌드 출력을 각각 `8703rkj…-home-manager-generation`, `d2rqpii…-home-manager-generation`으로 고정했다.

| 경계 | BEFORE | AFTER |
| --- | --- | --- |
| Home Manager | `modules/zellij.home.nix` 141줄에 권한 편집을 인라인으로 두고 같은 CLI의 별칭을 다섯 번 선언했다. | 116줄. 권한 등록은 `scripts/setup-plugin-permissions.sh`에서 실행한다. 선언은 관리 실행 경로와 다섯 별칭을 한 곳에 둔다. |
| Cargo / KDL | 두 WASM을 `nav/wasm/switcher/`에서 빌드하고 KDL 생성기가 메타데이터를 재귀 탐색했다. | `nav/`와 `nav-plugins/`가 형제 프로젝트다. switcher와 notifier가 각자 `src/bin/`에 있고 KDL 생성기는 TOML을 직접 읽는다. |
| 에이전트 단축키 | KDL `tmux`, 상태 표시줄 `AGENT`. | 도움말과 README에서 에이전트 모드로 설명한다. `Alt+a → s`, `Alt+a → n`의 동작과 Zellij 내부 `tmux` 값이 일치한다. |
| Rust I/O | 1,720줄의 `outbound/mod.rs`에 picker의 fzf 실행과 포커스 전달이 들어 있었다. 알림이 picker 조회의 캡처 함수를 사용했다. | `outbound/mod.rs`는 1,387줄이다. picker I/O는 `outbound/picker.rs`에 있고 picker·프리뷰·알림이 `outbound/process.rs`의 캡처를 공유한다. |
| Rust 표시 | 1,341줄의 `feature/picker.rs`에 수집·선택·프리뷰·행 포맷이 함께 있었다. | `feature/picker.rs`는 921줄이다. `feature/picker_rows.rs`가 후보 투영, 상태 순서, 중복 이름, TSV·Unicode 행을 담당한다. |

## 마일스톤별 확인

| 마일스톤 | 커밋 | 검증 |
| --- | --- | --- |
| P1/M1 | `57d9105` | 기준선 Rust 73개, Zellij Bats 64개, Nix 가드 3개 시스템에서 각각 77개. 이전 Darwin 세대 및 KDL 6개 고정. |
| P1/M2 | `7753034` | 권한 fixture 3개와 ShellCheck. Nix 가드 각각 79개. 평가된 Fish 함수에 두 버전 모두 5개 케이스 적용. 관리 활성화의 권한 단계만 추출해 임시 HOME에서 기준 → 후보 → 후보 → 기준 순으로 실행했다. 등록 순서와 권한, 다른 플러그인의 권한, 기존 위치 상태가 같았다. |
| P1/M3 | `21fc1a6`, `b44231b` | Cargo 목표는 네이티브 1개와 WASM 2개. Darwin 빌드의 외부 WASM 2개와 내장 WASM 2개를 확인했다. 관리 Zellij의 출력 및 SHA-256이 일치했다. 2개 프로필 × 3개 시스템 KDL은 에이전트 모드 주석을 제외하고 일치했다. 두 WASM의 설치 파일명과 nav 별칭 5개가 일치했다. 후속 커밋에서 Cargo 프로젝트의 기존 점파일 두 개도 같은 위치로 옮겼다. |
| P2/M1 | `48d8606` | Rust 73개. 최종 Darwin PTY와 Bats에서 picker 정상 진입점 및 선택·취소 경로를 다시 실행했다. |
| P2/M2 | `01c8e27` | Rust 73개. 제한 시간 초과와 구독 자식 회수 테스트를 process로 이동했다. 최종 Bats와 모의 알림을 재실행했다. |
| P2/M3 | `137b6fe` | Rust 73개. Bats에서 AGENTS 새로고침, 검색 결과 0건, 닫힌 pane 거절을 확인했다. |
| P3/M1 | `b44231b` | `just check all` 통과. Bats 103개, 포매터, Darwin 두 프로필의 Home Manager 빌드, 세 시스템의 Nix 가드 각각 78개. 평가 기반 테스트가 설치 문자열을 검사하던 테스트를 대체했고, 재귀 경로 테스트는 직접 경로로 전환하며 제거했다. |

Darwin 격리 PTY에서 다중 client 포커스, 알림 페이로드와 완료 전이, Session Manager, 정확한 세션 이름 및 TTY 연결, detach와 명시적 Quit, AGENTS 새로고침과 다른 세션 대상 거절을 기준과 후보에서 각각 6개 시나리오로 확인했다. 이전 서버 ↔ 후보 CLI와 후보 서버 ↔ 이전 CLI의 두 조합에서 batch 목록, 실제 탭 프리뷰, 정확한 이름 연결, 지문과 부분 이름 거절을 확인했다. 2세션의 후보 행은 명령·세션·탭·pane·통합·AGENTS 6개 모드에서 같은 stdout과 stderr를 반환했다.

## P3/M2 · 8·24세션 실측

Apple M4, macOS 15.8.3, Zellij 0.46.0, fzf 0.75.0에서 140×42 PTY와 세션당 탭 4개·pane 12개를 사용했다. 같은 기준 빌드로 A/A 변동을 측정한 뒤 A/B/B/A를 수행했다. 블록당 예열 5회, 빌드별 정상 표본 40회다. 프리뷰 종료점은 선택한 탭의 pane 표식 세 개가 전부 표시된 시점이다.

| 세션·순서 | 전체 후보 p95 | 전체 탭 프리뷰 p95 | 정상 표본 BEFORE / AFTER |
| --- | --- | --- | --- |
| 8 · A/B/B/A | 143.04 → 157.07 ms (+14.03 ms, 허용 18.90 ms) | 252.35 → 256.74 ms (+4.39 ms, 허용 29.77 ms) | 40/40 · 40/40 |
| 24 · A/B/B/A | 250.36 → 290.27 ms (+39.91 ms, 허용 56.00 ms) | 329.84 → 387.69 ms (+57.86 ms, 허용 40.27 ms) | 40/40 · 40/40 |
| 24 · B/A/A/B 재측정 | 252.72 → 258.95 ms (+6.23 ms, 허용 56.00 ms) | 328.41 → 335.84 ms (+7.43 ms, 허용 40.27 ms) | 40/40 · 40/40 |

첫 24세션 비교는 프리뷰 p95 허용폭을 넘었다. 순서를 뒤집어 다시 측정했을 때 허용폭 초과가 재현되지 않았다. 두 비교에서 무응답 소켓을 추가해도 각 빌드가 규모별 10/10으로 정상 96·288행을 반환했다. 후보 UI에서도 규모별 2/2로 실패 표시와 전체 탭 프리뷰를 확인했다. 8세션 추적에서 두 빌드의 첫 목록과 프리뷰는 CLI 호출 3회였고, 이후 60초간 추가 호출은 각각 0회였다.

별도 행 검사는 무응답 소켓을 둔 8·24세션에서 S/T/P/Space/AGENTS의 정상 행 집합을 확인했다. 앞선 동시 실행 중에는 두 빌드의 fixture 시작에서 비 JSON 응답이 있었고, 별도 빌드와 겹친 기준 실행에서는 8세션의 Space 일부 행이 누락됐다. 다른 검증이 끝난 뒤 기준과 최종 후보를 순서대로 실행했을 때 두 현상은 재현되지 않았다.

## 적용과 복원 범위

양쪽 빌드의 `config.kdl`, `scripts/zellij`, nav 별칭, 두 WASM의 설치 이름 및 `permissions.kdl`을 비교했다. 임시 경로에서 기준 세대와 후보 세대를 바꿀 때도 플러그인 grant와 `previous-target.json` 표식이 일치했다. 운영에서 복원할 때는 Home Manager 세대가 배포 단위다. 이미 실행 중인 서버는 자신이 시작된 바이너리를 사용하므로 새 세대 CLI와의 호환을 양방향으로 검사한다. 기존에 전달된 배너의 콜백도 기준 → 후보, 후보 → 기준 CLI로 모의 WezTerm과 Zellij 명령을 사용해 실행했다.

실제 사용자 Home Manager 세대 활성화, macOS Notification Center의 물리 클릭, 두 Linux 시스템의 네이티브 실행은 **NOT_RUN**이다. Linux 증거는 프로필별 KDL과 가드 평가까지다. GUI 알림의 페이로드와 콜백 라우팅 증거는 별도 HOME 및 모의 백엔드에서 수집했다.

실행 호스트의 로그와 성능 CSV는 `/tmp/tonys-zellij-refactor.jgNdkNof`에 있다. `aa/measurements.csv`, `final-bench/measurements.csv`, `final-bench/summary.log`, `24-repeat/measurements.csv`, `check-final.log`, `pty-final.log` 순으로 측정 원본과 요약을 확인할 수 있다.
