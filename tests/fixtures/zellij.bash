setup_file() {
  local target="${ZELLIJ_NAV_TEST_TARGET:-$BATS_RUN_TMPDIR/zellij-nav}"
  export ZELLIJ_NAV_TEST_BIN="$target/debug/zellij-nav"
  if [[ ! -x "$ZELLIJ_NAV_TEST_BIN" ]]; then
    cargo build --locked --target-dir "$target" --manifest-path "$BATS_TEST_DIRNAME/../dotfiles/zellij/nav/Cargo.toml"
  fi
}

setup() {
  WORK=$(mktemp -d)
  export TMPDIR="$WORK/tmp"
  mkdir -p "$TMPDIR" "$WORK/bin" "$WORK/state"
  export ZELLIJ_NAV_STATE_DIR="$WORK/state"
  export ZELLIJ_NAV_PROTECTED_COMMAND_PATTERN='(^|[[:space:]/])protected-shell([[:space:]]|$)'
  export ZELLIJ_STUB_LOG="$WORK/zellij.log"
  export ZELLIJ_STUB_CREATED_SESSIONS="$WORK/created-sessions"
  export ZELLIJ_STUB_LAYOUT_COPY="$WORK/sidecar-layout.kdl"
  export ZELLIJ_STUB_START_ATTACHED_FILE="$WORK/start-attached"
  PICKER="$WORK/bin/zellij-pane-picker"
  TOGGLE="$WORK/bin/zellij-context-toggle"
  DIAGNOSE="$WORK/bin/zellij-nav-diagnose-context"
  SIDECAR="$WORK/bin/zellij-nav-sidecar"
  PLUGIN_SWITCH="$WORK/bin/zellij-nav-plugin-switch"
  for alias in "$PICKER" "$TOGGLE" "$DIAGNOSE" "$SIDECAR" "$PLUGIN_SWITCH"; do
    ln -s "$ZELLIJ_NAV_TEST_BIN" "$alias"
  done

  cp "$BATS_TEST_DIRNAME/fixtures/zellij.stub" "$WORK/bin/zellij"
  chmod +x "$WORK/bin/zellij"

  cat >"$WORK/bin/project-sidecar" <<'EOF'
#!/usr/bin/env bash
printf 'project-sidecar %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
exit "${ZELLIJ_STUB_PROJECT_SIDECAR_STATUS:-0}"
EOF
  chmod +x "$WORK/bin/project-sidecar"

  cp "$BATS_TEST_DIRNAME/fixtures/wezterm.stub" "$WORK/bin/wezterm"
  chmod +x "$WORK/bin/wezterm"

  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
awk -F '\t' '$2 == "session" && $3 == "target" { print; found = 1; exit } END { exit found ? 0 : 1 }'
EOF
  chmod +x "$WORK/bin/fzf"

  export PATH="$WORK/bin:$PATH"
  export ZELLIJ_SESSION_NAME="current"
  export ZELLIJ_NAV_DEFER_DELAY="0"
}

teardown() { rm -rf "$WORK"; }

wait_for_log() {
  local pattern="$1"
  local log="$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  local attempts=0
  while [ "$attempts" -lt 50 ]; do
    if [ -f "$log" ] && grep -q "$pattern" "$log"; then
      return 0
    fi
    attempts=$((attempts + 1))
    sleep 0.05
  done
  [ -f "$log" ] && cat "$log" >&2
  return 1
}

write_previous_target() {
  cat >"$ZELLIJ_NAV_STATE_DIR/previous-target.json" <<'JSON'
{"kind":"session","session":"target","tab_id":null,"pane_id":null,"label":"target"}
JSON
}
