[한국어](README.md) · [English](README.en.md)

# tonys-nix

## 왜

새 기기를 켤 때마다 셸, 키맵, 언어 도구를 다시 맞추고 싶지 않아서 만들었습니다.
여러 기기에서 함께 쓰는 설정은 Git으로 관리하고, 호스트 바인딩과 하드웨어 정보는
각 기기에서 관리합니다. 비밀번호, 토큰, 개인키는 별도의 자격증명 저장소에 둡니다.

## 무엇을

NixOS, macOS(Apple Silicon), WSL, Linux에서 쓰는 개발 환경입니다.
[Flake](flake.nix)는 시스템과 사용자 홈 구성을 제공하고, Home Manager는 Fish,
Zellij, WezTerm, 키맵, CLI와 언어 도구를 연결합니다. 편집기 설정과 에이전트
런타임은 각각 [tonys-nvim](https://github.com/vanillacake369/tonys-nvim),
[tonys-agent-harness](https://github.com/vanillacake369/tonys-agent-harness)에서 관리합니다.

## 설치하고 사용하기

`git`과 `just`가 있는 기기에서 로그인 사용자로 실행합니다. 처음에는
`profiles/`에 내 로그인에 해당하는 프로필이 있는지 확인하세요. 새 프로필은
[기존 프로필](profiles/personal.nix)을 복사해 공개 가능한 값만 적고 Git에 추가합니다.
`limjihoon` 로그인은 `personal` 프로필에 연결됩니다.

```sh
git clone https://github.com/vanillacake369/tonys-nix.git
cd tonys-nix
just plan       # 대상과 빌드 가능 여부 확인
just            # 사전 검사, 핵심 검사, 시스템과 홈 적용
```

Nix가 없는 기기에서는 `just plan`에 앞서 `just setup nix`를 실행해
Nix와 `/etc/nix/nix.conf`를 준비합니다.
`just plan`은 Nix store에 빌드하고 대상과 출력 경로를 보여줍니다.
시스템 또는 홈을 활성화하려면 `just apply`를 사용하세요.

| 하려는 일 | 명령 |
| --- | --- |
| 지금 사용하는 홈 설정만 갱신 | `just apply home` |
| 이름으로 홈 프로필 선택 | `just plan home personal`, `just apply home personal` |
| 시스템만 빌드하거나 적용 | `just plan system`, `just apply system` |
| Mac의 Homebrew 앱을 선언과 맞추기 | `just sync brew` |
| 저장소 명령과 옵션 훑어보기 | `just --list` |
| 라이브 이미지 종류 확인 | `just image list` |

**macOS.** 첫 번째 계획에서 호스트 바인딩이 필요하면
`DARWIN_CONFIG=tonys-mac just plan`으로 대상을 지정합니다.
같은 방식으로 적용하면 `${XDG_CONFIG_HOME:-~/.config}/tonys-nix/hosts/<LocalHostName>/config-name`에
바인딩을 저장합니다. 기기 전용 nix-darwin 옵션은 같은 디렉터리의 `darwin.nix`에 둡니다.
로컬 모듈에 선언한 값도 Nix store에 남을 수 있습니다.

**NixOS.** [선언한 호스트](nodes/tony.nixos.nix)의 이름과 실제 hostname을 맞추고
`/etc/nixos/hardware-configuration.nix`를 먼저 준비합니다.
새 기기에서는 `sudo nixos-generate-config --show-hardware-config`로 출력을 생성해
디스크와 파일시스템을 확인한 뒤 해당 경로에 저장하세요.

## 아키텍처와 역할

`just`가 호스트와 프로필을 고르면 flake가 설정을 평가하고 Nix store에 빌드합니다.
적용 단계에서 시스템과 사용자 홈을 각각 활성화합니다.

| 위치 | 역할 |
| --- | --- |
| [`nodes/`](nodes) · [`profiles/`](profiles) | 시스템 호스트와 사용자 홈 프로필 |
| [`modules/`](modules) | `*.nixos.nix`와 `*.home.nix` 모듈 |
| [`pkgs/`](pkgs) · [`lib/`](lib) | 패키지 오버레이와 공유 구성 함수 |
| [`dotfiles/`](dotfiles) | 프로그램 설정 원본과 [Zellij 탐색 도구](dotfiles/zellij/README.md) |
| [`recipes/`](recipes) · [`tests/`](tests) | 설치·적용 명령과 회귀 테스트 |

설정을 바꿀 때는 그 동작을 소유한 모듈, 패키지 또는 설정 원본을 먼저 찾습니다.
프로필에는 사용자 선택을, 모듈에는 재사용할 설정을 둡니다.

## 테스트와 기여

설정을 적용하기 전에 동작을 검증합니다. 테스트는 호스트·프로필 선택, 키맵 생성,
Zellij 패키지 연결과 탐색·알림·권한 등록처럼 사용자에게 보이는 경계를 우선 확인합니다.

```sh
just test                # Nix 가드, Rust 단위 테스트, Bats 통합 테스트
just check all           # 위 테스트, 린트, 포맷, 현재 플랫폼의 flake 빌드
nix fmt                  # Nix 파일 포맷
bats tests/just.bats     # Just 동작만 확인할 때
```

기능 수정과 가장 가까운 [테스트](tests)를 함께 갱신하고,
호스트별 수정은 해당 프로필이나 기기 로컬 모듈에서 확인하세요.
CI는 [워크플로](.github/workflows/ci.yml)에서 같은 테스트 명령을 사용합니다.

## 라이선스

[MIT](LICENSE)
