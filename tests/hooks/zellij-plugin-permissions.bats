#!/usr/bin/env bats

setup() {
  export CACHE_DIR="$BATS_TEST_TMPDIR/cache with spaces"
  export CACHE_VISIBLE=1
  setup_permissions="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/setup-plugin-permissions.sh"
  zellij="$BATS_TEST_TMPDIR/zellij"
  switcher="$BATS_TEST_TMPDIR/zellij-nav-switcher.wasm"
  notifier="$BATS_TEST_TMPDIR/zellij-nav-notifier.wasm"
  cat > "$zellij" <<'SH'
#!/usr/bin/env bash
[[ "$*" == 'setup --check' ]] || exit 2
if [[ "$CACHE_VISIBLE" == 1 ]]; then
  printf ' [CACHE DIR]: "%s"\n' "$CACHE_DIR"
fi
SH
  chmod +x "$zellij"

  cat > "$BATS_TEST_TMPDIR/managed.kdl" <<KDL
"$switcher" {
    ChangeApplicationState
    ReadApplicationState
    ReadCliPipes
    RunCommands
}
"$notifier" {
    ReadApplicationState
    RunCommands
}
"file:$switcher" {
    ChangeApplicationState
    ReadApplicationState
    ReadCliPipes
    RunCommands
}
"file:$notifier" {
    ReadApplicationState
    RunCommands
}
KDL
}

@test "registers both managed plugins on first run" {
  run bash "$setup_permissions" "$zellij" "$switcher" "$notifier"
  [ "$status" -eq 0 ]
  diff -u "$BATS_TEST_TMPDIR/managed.kdl" "$CACHE_DIR/permissions.kdl"
}

@test "replaces stale managed entries, preserves other grants and is idempotent" {
  mkdir -p "$CACHE_DIR"
  cat > "$BATS_TEST_TMPDIR/other.kdl" <<'KDL'
"file:/other-plugin.wasm" {
    ReadApplicationState
}
KDL
  cat "$BATS_TEST_TMPDIR/other.kdl" "$BATS_TEST_TMPDIR/managed.kdl" > "$BATS_TEST_TMPDIR/expected.kdl"
  cat "$BATS_TEST_TMPDIR/other.kdl" > "$CACHE_DIR/permissions.kdl"
  for plugin in "$switcher" "$notifier" "file:$switcher" "file:$notifier"; do
    printf '"%s" {\n    FullHdAccess\n}\n' "$plugin" >> "$CACHE_DIR/permissions.kdl"
  done

  for _ in 1 2; do
    run bash "$setup_permissions" "$zellij" "$switcher" "$notifier"
    [ "$status" -eq 0 ]
    diff -u "$BATS_TEST_TMPDIR/expected.kdl" "$CACHE_DIR/permissions.kdl"
    [ -z "$(find "$CACHE_DIR" -name '.permissions.*' -print)" ]
  done
}

@test "leaves the filesystem alone when Zellij reports no cache path" {
  export CACHE_VISIBLE=0
  run bash "$setup_permissions" "$zellij" "$switcher" "$notifier"
  [ "$status" -eq 0 ]
  [ ! -e "$CACHE_DIR" ]
}
