# Run quality gates. Targets: all, core, flake, hooks, lint.
check target="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case {{ quote(target) }} in
      all) just lint && just test && just _test-builds ;;
      core)
        just _bootstrap-core
        just lint
        just _test-guard
        ;;
      flake) just _test-guard && just _test-builds ;;
      hooks) just test-hooks ;;
      lint) just lint ;;
      *) echo "[x] Expected: just check {all|core|flake|hooks|lint}" >&2; exit 2 ;;
    esac

# Run Nix guards, Rust unit tests and shell integration tests.
test: _test-guard
    just _test-runtime all

# Guard 빌드는 테스트 요약을 생성한다.
# 요약의 총계와 통과 개수를 비교해 recipe의 종료 상태를 결정한다.
[private]
_test-guard:
    #!/usr/bin/env bash
    set -euo pipefail
    if command -v jq >/dev/null 2>&1; then
      jq_cmd=(jq)
    else
      jq_cmd=(nix run nixpkgs#jq --)
    fi

    out=$(nix build --print-out-paths ".#checks.{{ SYSTEM_ARCH }}.guard-tests" --no-link)
    "${jq_cmd[@]}" -r '"[→] guard-tests \(.passed)/\(.total)"' "$out"
    "${jq_cmd[@]}" -e '(.total | type == "number") and .passed == .total' "$out" >/dev/null

# Build every flake check for the current system.
[private]
_test-builds:
    #!/usr/bin/env bash
    set -euo pipefail
    if command -v jq >/dev/null 2>&1; then
      jq_cmd=(jq)
    else
      jq_cmd=(nix run nixpkgs#jq --)
    fi

    nix eval .#checks.{{ SYSTEM_ARCH }} --apply builtins.attrNames --json \
      | "${jq_cmd[@]}" -r '.[] | select(. != "guard-tests")' \
      | while IFS= read -r check; do
          echo "[→] Flake check: $check"
          nix build ".#checks.{{ SYSTEM_ARCH }}.$check" --no-link
        done

# Run only the shell integration tests.
[private]
test-hooks:
    just _test-runtime shell

[private]
_test-runtime suite:
    #!/usr/bin/env bash
    set -euo pipefail
    for tool in bats cargo rustc fish jq rg; do
      if ! command -v "$tool" >/dev/null; then
        exec nix shell --inputs-from . nixpkgs#{bats,cargo,rustc,fish,jq,ripgrep} \
          --command bash tests/run.sh {{ quote(suite) }}
      fi
    done
    exec bash tests/run.sh {{ quote(suite) }}

# Run linters and the flake's configured formatter check.
[private]
lint:
    #!/usr/bin/env bash
    set -euo pipefail
    run_tool() {
      local tool="$1"
      shift
      echo "[→] $tool"
      if command -v "$tool" >/dev/null 2>&1; then
        "$tool" "$@"
      else
        nix run "nixpkgs#${tool}" -- "$@"
      fi
    }

    run_tool deadnix --fail .
    run_tool statix check .
    echo "[→] formatting"
    nix build ".#checks.{{ SYSTEM_ARCH }}.formatting" --no-link
