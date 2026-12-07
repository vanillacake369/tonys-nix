#!/usr/bin/env bats
# Zellij navigation helper lifecycle tests with stubbed zellij/fzf commands.

setup_file() {
  export ZELLIJ_NAV_TEST_TARGET="${BATS_FILE_TMPDIR:-/tmp}/zellij-nav-cargo-target"
  CARGO_TARGET_DIR="$ZELLIJ_NAV_TEST_TARGET" cargo build --manifest-path "$BATS_TEST_DIRNAME/../../dotfiles/zellij/nav/Cargo.toml"
  export ZELLIJ_NAV_TEST_BIN="$ZELLIJ_NAV_TEST_TARGET/debug/zellij-nav"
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
  export ZELLIJ_NAV_COMMAND="$ZELLIJ_NAV_TEST_BIN"

  PICKER="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/zellij-pane-picker"
  TOGGLE="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/zellij-context-toggle"
  DIAGNOSE="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/zellij-nav-diagnose-context"
  SIDECAR="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/zellij-nav-sidecar"
  PLUGIN_SWITCH="$BATS_TEST_DIRNAME/../../dotfiles/zellij/scripts/zellij-nav-plugin-switch"

  cat >"$WORK/bin/zellij" <<'EOF'
#!/usr/bin/env bash
printf 'zellij %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"

session="${ZELLIJ_SESSION_NAME:-current}"
if [ "${1:-}" = "--session" ]; then
  session="$2"
  shift 2
fi

if [ "${1:-}" = "list-sessions" ]; then
  if [ "${ZELLIJ_STUB_BATCH:-}" = "1" ] && [ "${ZELLIJ_NAV_PICKER_QUERY:-}" = "panes" ]; then
    printf '%s\n' '{"version":1,"unavailable":1,"sessions":[{"name":"healthy","tabs":null,"panes":[{"id":14,"tab_id":0,"title":"surviving-pane","is_selectable":true,"is_plugin":false,"exited":false}]}]}'
    exit 0
  fi
  cat <<'SESSIONS'
current [Created 1s ago] (current)
target [Created 1s ago]
old [Created 1s ago] (EXITED - attach to resurrect)
SESSIONS
  [ -f "${ZELLIJ_STUB_CREATED_SESSIONS:?}" ] && cat "$ZELLIJ_STUB_CREATED_SESSIONS"
  exit 0
fi

if [ "$session" = "${ZELLIJ_STUB_PICKER_FAILED_SESSION:-}" ] &&
   [ "${1:-}" = action ] &&
   [[ "${2:-}" == list-tabs || "${2:-}" == list-panes ]]; then
  exit 1
fi

if [ "${1:-}" = "attach" ] && [ "${2:-}" = "--create-background" ]; then
  if [ -n "${ZELLIJ_STUB_CREATE_FAIL_PATTERN:-}" ] && [[ "$3" == *"$ZELLIJ_STUB_CREATE_FAIL_PATTERN"* ]]; then
    exit 1
  fi
  printf '%s [Created 0s ago]\n' "$3" >>"${ZELLIJ_STUB_CREATED_SESSIONS:?}"
  exit 0
fi

if [ "${1:-}" = "action" ] && [ "${2:-}" = "list-panes" ]; then
  if [ "${ZELLIJ_STUB_AGENTS:-0}" = "1" ]; then
    if [ -n "${WORK_AGENT_GONE:-}" ] && [ -e "$WORK_AGENT_GONE" ]; then
      printf '[]\n'
      exit 0
    fi
    cat <<'JSON'
[
  {"id":1,"tab_id":0,"tab_name":"Work","title":"agent","is_selectable":true,"is_plugin":false,"exited":false,
   "program_status":[{"app":"codex","id":null,"state":"Working","title":"리뷰 수정 반영"}]},
  {"id":2,"tab_id":0,"tab_name":"Work","title":"agent","is_selectable":true,"is_plugin":false,"exited":false,
   "program_status":[{"app":"claude","id":null,"state":"Blocked","kind":"Question","msg":"fixture-secret-message"}]},
  {"id":3,"tab_id":0,"tab_name":"Work","title":"agent","is_selectable":true,"is_plugin":false,"exited":false,
   "terminal_command":"/path/kiro-cli chat","program_status":[{"app":"kiro","id":"child","state":"Done"}]},
  {"id":4,"tab_id":0,"tab_name":"Work","title":"shell","is_selectable":true,"is_plugin":false,"exited":false,
   "attention":{"status":"NeedsYou","source":"Bell"}}
]
JSON
    exit 0
  fi

  if [ "${ZELLIJ_STUB_HELPER_SELF:-0}" = "1" ]; then
    cat <<JSON
[
  {
    "id": 42,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "zellij-context-toggle",
    "pane_command": "zellij-context-toggle",
    "terminal_command": "zellij-context-toggle",
    "pane_cwd": "/tmp",
    "is_focused": true,
    "is_floating": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": true
  },
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "underlying",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_floating": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    exit 0
  fi

  if [ "${ZELLIJ_STUB_PROTECTED_SELF:-0}" = "1" ]; then
    cat <<JSON
[
  {
    "id": 1,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "protected-shell",
    "pane_command": "protected-shell",
    "terminal_command": "protected-shell",
    "pane_cwd": "/work",
    "is_focused": true,
    "is_floating": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    exit 0
  fi

  if [ "${ZELLIJ_STUB_PROTECTED_TERMINAL_COMMAND:-0}" = "1" ]; then
    cat <<JSON
[
  {
    "id": 1,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "sleep 1",
    "pane_command": "sleep 1",
    "terminal_command": "protected-shell",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_floating": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 2,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "zellij-pane-picker",
    "pane_command": "zellij-pane-picker",
    "terminal_command": "zellij-pane-picker",
    "pane_cwd": "/tmp",
    "is_focused": true,
    "is_floating": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    exit 0
  fi

  if [ "${ZELLIJ_STUB_MULTI_FOCUS:-0}" = "1" ]; then
    cat <<JSON
[
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "other-focused",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/other",
    "is_focused": true,
    "is_floating": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 9,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "self",
    "pane_command": "protected-shell",
    "terminal_command": "protected-shell",
    "pane_cwd": "/self",
    "is_focused": true,
    "is_floating": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    exit 0
  fi

  if [ "${ZELLIJ_STUB_HELPER_FOCUS:-0}" = "1" ]; then
    if grep -q "zellij action focus-previous-pane" "${ZELLIJ_STUB_LOG:?}" 2>/dev/null; then
      cat <<JSON
[
  {
    "id": 42,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "helper",
    "pane_command": "zellij-context-toggle",
    "terminal_command": "zellij-context-toggle",
    "pane_cwd": "/tmp",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "underlying",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/work",
    "is_focused": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    else
      cat <<JSON
[
  {
    "id": 42,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "helper",
    "pane_command": "zellij-context-toggle",
    "terminal_command": "zellij-context-toggle",
    "pane_cwd": "/tmp",
    "is_focused": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "underlying",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    fi
    exit 0
  fi

  if [ "${ZELLIJ_STUB_HELPER_FOCUS_WITH_UNFOCUSED_CDX:-0}" = "1" ]; then
    if grep -q "zellij action focus-previous-pane" "${ZELLIJ_STUB_LOG:?}" 2>/dev/null; then
      cat <<JSON
[
  {
    "id": 42,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "helper",
    "pane_command": "zellij-context-toggle",
    "terminal_command": "zellij-context-toggle",
    "pane_cwd": "/tmp",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "underlying",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/work",
    "is_focused": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 9,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "cdx",
    "pane_command": "cdx",
    "terminal_command": "cdx",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    else
      cat <<JSON
[
  {
    "id": 42,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "helper",
    "pane_command": "zellij-context-toggle",
    "terminal_command": "zellij-context-toggle",
    "pane_cwd": "/tmp",
    "is_focused": true,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 7,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "underlying",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  },
  {
    "id": 9,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "cdx",
    "pane_command": "cdx",
    "terminal_command": "cdx",
    "pane_cwd": "/work",
    "is_focused": false,
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
    fi
    exit 0
  fi

  floating_self=false
  [ "${ZELLIJ_STUB_FLOATING_SELF:-0}" = "1" ] && floating_self=true
  cat <<JSON
[
  {
    "id": 1,
    "tab_id": 0,
    "tab_name": "Main",
    "title": "${session}-shell",
    "pane_command": "bash",
    "terminal_command": "bash",
    "pane_cwd": "/tmp",
    "is_focused": true,
    "is_floating": ${floating_self},
    "is_plugin": false,
    "is_selectable": true,
    "exited": false
  }
]
JSON
  exit 0
fi

if [ "${1:-}" = "action" ] && [ "${2:-}" = "pipe" ] &&
   [ "${4:-}" = zellij-nav-agent-open ]; then
  printf 'ok:queued\n'
  exit 0
fi

if [ "${1:-}" = "action" ] && [ "${2:-}" = "list-tabs" ]; then
  printf '[{"tab_id":0,"position":0,"name":"Main"},{"tab_id":9,"position":1,"name":"Second"}]\n'
  exit 0
fi

if [ "${1:-}" = "action" ] && [ "${2:-}" = "list-clients" ]; then
  if [ "$session" = "target" ]; then
    if [ -f "${ZELLIJ_STUB_START_ATTACHED_FILE:?}" ]; then
      cat <<'CLIENTS'
CLIENT_ID ZELLIJ_PANE_ID RUNNING_COMMAND
2         terminal_99    zellij attach target
CLIENTS
    else
      cat <<'CLIENTS'
CLIENT_ID ZELLIJ_PANE_ID RUNNING_COMMAND
CLIENTS
    fi
    exit 0
  fi
  if [ "${ZELLIJ_STUB_PROTECTED_SELF:-0}" = "1" ]; then
    cat <<'CLIENTS'
CLIENT_ID ZELLIJ_PANE_ID RUNNING_COMMAND
1         terminal_1     protected-shell --test-mode
CLIENTS
  else
    cat <<'CLIENTS'
CLIENT_ID ZELLIJ_PANE_ID RUNNING_COMMAND
1         terminal_1     bash
CLIENTS
  fi
  exit 0
fi

if [ "${1:-}" = "action" ] && [ "${2:-}" = "dump-screen" ]; then
  if [ -n "${ZELLIJ_STUB_PREVIEW_DELAY:-}" ]; then
    exec sleep "$ZELLIJ_STUB_PREVIEW_DELAY"
  fi
  if [ "${ZELLIJ_STUB_PREVIEW_STALE:-}" = "$session" ]; then
    printf 'unrelated session\n'
    printf 'Session %s not found.\n' "$session" >&2
    exit 0
  fi
  printf 'preview for %s\n' "$session"
  exit 0
fi

if [ "${1:-}" = "action" ]; then
  if [ "${2:-}" = "start-or-reload-plugin" ]; then
    if [ "${ZELLIJ_STUB_PLUGIN_FAIL:-0}" = "1" ]; then
      printf 'stub plugin failed\n' >&2
      exit 1
    fi
    printf 'plugin_55\n'
  fi
  exit 0
fi

exit 0
EOF
  chmod +x "$WORK/bin/zellij"

  cat >"$WORK/bin/project-sidecar" <<'EOF'
#!/usr/bin/env bash
printf 'project-sidecar %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
exit "${ZELLIJ_STUB_PROJECT_SIDECAR_STATUS:-0}"
EOF
  chmod +x "$WORK/bin/project-sidecar"

cat >"$WORK/bin/wezterm" <<'EOF'
#!/usr/bin/env bash
printf 'wezterm %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"

write_sidecar_status_from_layout_args() {
  layout=""
  prev=""
  for arg in "$@"; do
    if [ "$prev" = "--new-session-with-layout" ]; then
      layout="$arg"
      break
    fi
    prev="$arg"
  done
  if [ -n "$layout" ] && [ -f "$layout" ]; then
    cp "$layout" "${ZELLIJ_STUB_LAYOUT_COPY:?}"
    status_file="$(awk -F '"' '/args "--runner"/ { print $6; exit }' "$layout")"
    [ -n "$status_file" ] && printf 'ok\n' > "$status_file"
  fi
}

if [ "${1:-}" = "cli" ] && [ "${2:-}" = "spawn" ]; then
  if [ "${ZELLIJ_STUB_WEZTERM_CLI_FAIL:-0}" = "1" ]; then
    printf 'stub cli spawn failed\n' >&2
    exit 1
  fi
  previous=""
  for arg in "$@"; do
    if [ "$previous" = "attach" ] && [ "$arg" = "target" ]; then
      touch "${ZELLIJ_STUB_START_ATTACHED_FILE:?}"
      break
    fi
    previous="$arg"
  done
  write_sidecar_status_from_layout_args "$@"
  printf '99\n'
  exit 0
fi

if [ "${1:-}" = "start" ]; then
  prev=""
  status_file=""
  for arg in "$@"; do
    if [ "$prev" = "zellij-nav-attach" ]; then
      status_file="$arg"
      break
    fi
    prev="$arg"
  done
  [ -n "$status_file" ] && printf 'ok\n' > "$status_file"
  touch "${ZELLIJ_STUB_START_ATTACHED_FILE:?}"
  exit 0
fi

exit 1
EOF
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

@test "helper picker navigates synchronously even when ZELLIJ_PANE_ID is absent" {
  run env -u ZELLIJ_PANE_ID ZELLIJ_NAV_HELPER=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "helper context toggle runs synchronously even when ZELLIJ_PANE_ID is absent" {
  write_previous_target

  run env -u ZELLIJ_PANE_ID ZELLIJ_NAV_HELPER=1 bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "toggle swapped previous-target"
  run grep -q "deferred toggle scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "context toggle delegates full helper lifecycle to installed rust command" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
exit 0
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    ZELLIJ_STUB_HELPER_SELF=1 \
    bash "$TOGGLE"
  [ "$status" -eq 0 ]

  run grep -q "rust context-toggle-run" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij --session current action close-pane --pane-id terminal_42" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "picker wrapper delegates to installed rust command when available" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
exit 0
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  run grep -q "rust picker-run --sessions" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "picker run uses rust core when configured" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
case "$1" in
  picker-run)
    exit 0
    ;;
esac
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_NAV_PICKER_COMMAND="$WORK/bin/zellij-nav" \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  run grep -q "rust picker-run --sessions" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "picker command dispatch delegates to rust run when configured" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
awk -F '\t' '$2 == "command" && $6 == "new-pane" { print; found = 1; exit } END { exit found ? 0 : 1 }'
EOF
  chmod +x "$WORK/bin/fzf"

  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
case "$1" in
  picker-run)
    exit 0
    ;;
esac
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    bash "$PICKER" --commands
  [ "$status" -eq 0 ]

  run grep -q "rust picker-run --commands" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij action new-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "picker opens with preview visible and a key to toggle it" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-args"
cat >/dev/null
exit 130
EOF
  chmod +x "$WORK/bin/fzf"

  run bash "$PICKER" --sessions
  [ "$status" -eq 0 ]
  grep -Fxq -- '--preview-window=right,50%,border-left,noinfo,wrap,<50(down,50%,border-top,noinfo,wrap)' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  grep -Fxq -- '--bind=ctrl-/:toggle-preview' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
}

@test "picker uses the batch's healthy rows without rediscovering sessions" {
  run env ZELLIJ_STUB_BATCH=1 "$ZELLIJ_NAV_TEST_BIN" picker-candidates --panes
  [ "$status" -eq 0 ]
  [[ "$output" == *$'\tpane\thealthy\t0\t14\t'* ]]
  ! grep -q 'action list-panes' "$ZELLIJ_STUB_LOG"
}

@test "cancelling AGENTS makes no movement request" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-args"
cat >/dev/null
exit 130
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_STUB_AGENTS=1 ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 bash "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fxq -- 'AGENTS   6 total   ALL SESSIONS' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  ! grep -Eq 'action (pipe|switch-session|focus-pane|close-pane)' "$ZELLIJ_STUB_LOG"
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/previous-target.json" ]
}

@test "refreshing AGENTS keeps the search and reselects a surviving pane" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
if [[ "$*" == *--filter=* ]]; then
  awk -F '\t' '$6 == "current" && $8 == 2 { print }'
elif [ -f "$ZELLIJ_NAV_STATE_DIR/refreshed" ]; then
  printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
  cat >/dev/null
  exit 130
else
  touch "$ZELLIJ_NAV_STATE_DIR/refreshed"
  printf 'Claude\nctrl-r\n'
  awk -F '\t' '$6 == "current" && $8 == 2 { print }'
fi
EOF
  chmod +x "$WORK/bin/fzf"
  run env ZELLIJ_SESSION_NAME=current ZELLIJ_STUB_AGENTS=1 ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 bash "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fxq -- '--query=Claude' "$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
  grep -Fxq -- '--bind=start:pos(1)' "$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
  [ "$(grep -c 'zellij list-sessions ' "$ZELLIJ_STUB_LOG")" -eq 2 ]
  ! grep -q 'action pipe' "$ZELLIJ_STUB_LOG"
}

@test "AGENTS can refresh a search with zero matches" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
cat >/dev/null
if [ -f "$ZELLIJ_NAV_STATE_DIR/refreshed" ]; then
  printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
  exit 130
fi
touch "$ZELLIJ_NAV_STATE_DIR/refreshed"
printf 'unmatched\nctrl-r\n'
exit 1
EOF
  chmod +x "$WORK/bin/fzf"
  run env ZELLIJ_SESSION_NAME=current ZELLIJ_STUB_AGENTS=1 ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 bash "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fxq -- '--query=unmatched' "$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
}

@test "agent status uses native pane reports, sorts attention first and keeps partial results" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-args"
cat >"$ZELLIJ_NAV_STATE_DIR/fzf-rows"
exit 130
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_NAV_HELPER=1 ZELLIJ_PANE_ID=42 ZELLIJ_STUB_AGENTS=1 \
    ZELLIJ_STUB_PICKER_FAILED_SESSION=target bash "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fxq -- 'AGENTS   3 total   ALL SESSIONS' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  grep -Fxq -- '--bind=tab:toggle-preview,ctrl-/:toggle-preview' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  grep -Fq -- '--render-preview agent-tab' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  grep -Fxq '1 session unavailable' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  [[ "$(sed -n '1p' "$ZELLIJ_NAV_STATE_DIR/fzf-rows")" == 'STATE'*'SESSION'*'TASK'*'AGE'* ]]
  local table="$ZELLIJ_NAV_STATE_DIR/fzf-rows"
  [[ "$(sed -n '2p' "$table" | cut -f1)" =~ ^'! Ask'[[:space:]]+'Claude Code'[[:space:]]+current[[:space:]] ]]
  [[ "$(sed -n '3p' "$table" | cut -f1)" =~ ^'● Run'[[:space:]]+Codex[[:space:]]+current[[:space:]]+'리뷰 수정 반영' ]]
  [[ "$(sed -n '4p' "$table" | cut -f1)" =~ ^'? Unknown'[[:space:]]+'Kiro CLI'[[:space:]]+current[[:space:]] ]]
  grep -Fq 'Needs input (question) · Claude Code' "$table"
  grep -Fq 'Status unknown · Kiro CLI' "$table"
  [ "$(wc -l <"$ZELLIJ_NAV_STATE_DIR/fzf-rows")" -eq 4 ]
  ! grep -Eq 'fixture-secret-message|dump-screen|list-tabs|close-pane' "$ZELLIJ_NAV_STATE_DIR/fzf-rows" "$ZELLIJ_STUB_LOG"
  [ "$(grep -c 'zellij list-sessions ' "$ZELLIJ_STUB_LOG")" -eq 1 ]
  [ "$(grep -c 'action list-panes ' "$ZELLIJ_STUB_LOG")" -eq 2 ]
}

@test "AGENTS keeps the current client when a pane belongs to another session" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '\n\n'
awk -F '\t' '$6 == "target" && $8 == 2 { print }'
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_SESSION_NAME=current ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 bash "$PICKER" --agents
  [ "$status" -eq 1 ]
  [[ "$output" == *"Use Session Manager"* ]]
  ! grep -q 'action pipe --name zellij-nav-agent-open' "$ZELLIJ_STUB_LOG"
}

@test "AGENTS sends the selected local pane to the launching plugin and rejects a closed pane" {
  export WORK_AGENT_GONE="$WORK/agent-gone"
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '\n\n'
awk -F '\t' '$6 == "current" && $8 == 2 { print }'
if [ "${CLOSE_SELECTED_AGENT:-0}" = 1 ]; then
  touch "$WORK_AGENT_GONE"
fi
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_SESSION_NAME=current ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 bash "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fq $'action pipe --name zellij-nav-agent-open --plugin nav-agents --plugin-configuration _zellij_id=fixture -- 42\t2\tcurrent\tcurrent' "$ZELLIJ_STUB_LOG"
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/previous-target.json" ]

  run env ZELLIJ_SESSION_NAME=current ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 CLOSE_SELECTED_AGENT=1 bash "$PICKER" --agents
  [ "$status" -eq 1 ]
  [[ "$output" == *"Agent pane changed or closed"* ]]
  [ "$(grep -c 'action pipe --name zellij-nav-agent-open' "$ZELLIJ_STUB_LOG")" -eq 1 ]
}

@test "codex completion reaches a local desktop notifier once without sending the hook body" {
  cat >"$WORK/bin/terminal-notifier" <<'EOF'
#!/bin/sh
printf '%s\n' "$@" >>"$ZELLIJ_NAV_STATE_DIR/toast"
EOF
  chmod +x "$WORK/bin/terminal-notifier"
  cp "$WORK/bin/terminal-notifier" "$WORK/bin/notify-send"
  local event='{"type":"agent-turn-complete","thread-id":"thread","turn-id":"turn1","last-assistant-message":"private-hook-body"}'
  local prompt='{"hook_event_name":"UserPromptSubmit","session_id":"thread","turn_id":"turn1","prompt":"private-hook-body"}'
  "$ZELLIJ_NAV_TEST_BIN" agent-notify codex "$event"
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/toast" ]
  printf '%s' "$prompt" | "$ZELLIJ_NAV_TEST_BIN" agent-notify codex-prompt
  "$ZELLIJ_NAV_TEST_BIN" agent-notify codex "$event" &
  local first=$!
  "$ZELLIJ_NAV_TEST_BIN" agent-notify codex "$event" &
  wait "$first" "$!"
  [ "$(grep -c '^Codex · Turn complete$' "$ZELLIJ_NAV_STATE_DIR/toast")" -eq 1 ]
  grep -Fq 'Zellij session · current' "$ZELLIJ_NAV_STATE_DIR/toast"
  ! grep -q 'private-hook-body' "$ZELLIJ_NAV_STATE_DIR/toast" "$ZELLIJ_NAV_STATE_DIR/completion-turns"
  "$ZELLIJ_NAV_TEST_BIN" agent-notify codex "${event/thread/utility-thread}"
  run env -u ZELLIJ_SESSION_NAME "$ZELLIJ_NAV_TEST_BIN" agent-notify codex "${event/turn1/turn2}"
  [ "$status" -eq 0 ]
  [ "$(grep -c '^Codex · Turn complete$' "$ZELLIJ_NAV_STATE_DIR/toast")" -eq 1 ]
}

@test "using the Codex completion hook preserves native needs-input and failure notices" {
  cat >"$WORK/bin/codex-toasts" <<'EOF'
#!/bin/sh
printf '%s\n' "$@" >>"$ZELLIJ_NAV_STATE_DIR/toast"
EOF
  chmod +x "$WORK/bin/codex-toasts"
  export ZELLIJ_NAV_NOTIFIER="$WORK/bin/codex-toasts" ZELLIJ_NAV_CODEX_NOTIFY=hook ZELLIJ_SESSION_NAME=current
  run "$ZELLIJ_NAV_TEST_BIN" agent-notify native $'codex\tdone\t7'
  [ "$status" -eq 0 ]
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/toast" ]
  run "$ZELLIJ_NAV_TEST_BIN" agent-notify native $'codex\tblocked\t7'
  [ "$status" -eq 0 ]
  run "$ZELLIJ_NAV_TEST_BIN" agent-notify native $'codex\terror\t7'
  [ "$status" -eq 0 ]
  grep -Fxq 'Codex · Needs input' "$ZELLIJ_NAV_STATE_DIR/toast"
  grep -Fxq 'Codex · Failed' "$ZELLIJ_NAV_STATE_DIR/toast"
}

@test "macOS notification targets the focused existing WezTerm terminal without spawning" {
  [ "$(uname -s)" = Darwin ] || skip "macOS notification click action"
  export HOME="$WORK/home"
  mkdir -p "$HOME"
  export NOTIFICATION_LOG="$WORK/notification"
  export SWITCH_LOG="$WORK/switch"
  export WEZTERM_LOG="$WORK/wezterm"
  export ZELLIJ_SOCKET_DIR="$WORK/origin socket"
  export ZELLIJ_NAV_NOTIFIER="$WORK/bin/terminal-notifier"
  export ZELLIJ_NAV_WEZTERM="$WORK/bin/wezterm"
  export ZELLIJ_REAL_BINARY="$WORK/bin/notification-zellij"
  export TEST_SESSION="-agent' \$(touch \"\$SWITCH_LOG.unexpected\")"
  cat >"$ZELLIJ_NAV_NOTIFIER" <<'EOF'
#!/bin/sh
printf '%s\n' "$@" >"$NOTIFICATION_LOG"
EOF
  cat >"$ZELLIJ_NAV_WEZTERM" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$WEZTERM_LOG"
case "$*" in
  'cli --no-auto-start list-clients --format json')
    printf '%s\n' '[{"pid":2147483647,"idle_time":{"secs":11,"nanos":0},"focused_pane_id":3},
      {"pid":2147483647,"idle_time":{"secs":2,"nanos":0},"focused_pane_id":6}]'
    ;;
  'cli --no-auto-start list --format json')
    if [ "${PLAIN_PANE:-}" = 1 ]; then
      printf '%s\n' '[{"pane_id":3,"tty_name":"/dev/ttys031"},{"pane_id":6,"tty_name":null}]'
    else
      printf '%s\n' '[{"pane_id":3,"tty_name":"/dev/ttys031"},{"pane_id":6,"tty_name":"/dev/ttys042"}]'
    fi
    ;;
  *) exit 9 ;;
esac
EOF
  cat >"$ZELLIJ_REAL_BINARY" <<'EOF'
#!/bin/sh
[ "$ZELLIJ_SOCKET_DIR" = "${SWITCH_LOG%/*}/origin socket" ] || exit 3
[ -z "$ZELLIJ_SESSION_NAME" ] || exit 4
[ "$1" = action ] && [ "$2" = switch-wezterm-client ] || exit 5
if [ "${STALE_ALERT:-}" = 1 ]; then
  printf '%s\n' "The notification's Zellij session is no longer running." >&2
  exit 1
fi
printf '%s\n' "$@" >"$SWITCH_LOG"
EOF
  chmod +x "$ZELLIJ_NAV_NOTIFIER" "$ZELLIJ_NAV_WEZTERM" "$ZELLIJ_REAL_BINARY"
  run env ZELLIJ_SESSION_NAME="$TEST_SESSION" "$ZELLIJ_NAV_TEST_BIN" agent-notify native \
    $'Claude Code\tdone\t7\t리뷰 수정 반영\t'
  [ "$status" -eq 0 ]
  grep -Fxq 'Claude Code · Turn complete' "$NOTIFICATION_LOG"
  grep -Fxq 'Task · 리뷰 수정 반영' "$NOTIFICATION_LOG"
  grep -Fxq "Zellij session · $TEST_SESSION · pane 7" "$NOTIFICATION_LOG"
  local callback
  callback=$(awk '$0 == "-execute" { getline; print; exit }' "$NOTIFICATION_LOG")
  [ -n "$callback" ]
  run env -u ZELLIJ_SOCKET_DIR ZELLIJ_SESSION_NAME=unrelated PATH=/usr/bin:/bin /bin/sh -c "$callback"
  [ "$status" -eq 0 ]
  [ "$(cat "$SWITCH_LOG")" = $'action\nswitch-wezterm-client\n--tty\n/dev/ttys042\n'"--session=$TEST_SESSION" ]
  [ "$(cat "$WEZTERM_LOG")" = $'cli --no-auto-start list-clients --format json\ncli --no-auto-start list --format json' ]
  [ ! -e "$SWITCH_LOG.unexpected" ]
  rm "$SWITCH_LOG"

  run env STALE_ALERT=1 /bin/sh -c "$callback"
  [ "$status" -eq 1 ]
  [[ "$output" == *"Zellij session is no longer running"* ]]
  [ ! -e "$SWITCH_LOG" ]

  run env PLAIN_PANE=1 /bin/sh -c "$callback"
  [ "$status" -eq 1 ]
  [[ "$output" == *"has no local terminal"* ]]
  [ ! -e "$SWITCH_LOG" ]
}

@test "global picker lists tabs and panes with session-scoped IDs" {
  run "$ZELLIJ_NAV_TEST_BIN" picker-candidates --all
  [ "$status" -eq 0 ]
  [[ "$output" == *$'[TAB] current / Main\ttab\tcurrent\t0'* ]]
  [[ "$output" == *$'[TAB] target / Main\ttab\ttarget\t0'* ]]
  [[ "$output" == *$'[PANE] current / Main / current-shell\tpane\tcurrent\t0\t1'* ]]
  [[ "$output" == *$'[PANE] target / Main / target-shell\tpane\ttarget\t0\t1'* ]]
  [[ "$output" != *$'\tsession\told\t'* ]]

  [ "$(grep -c 'zellij list-sessions ' "$ZELLIJ_STUB_LOG")" -eq 1 ]
  [ "$(grep -c 'action list-tabs ' "$ZELLIJ_STUB_LOG")" -eq 2 ]
  [ "$(grep -c 'action list-panes ' "$ZELLIJ_STUB_LOG")" -eq 2 ]
}

@test "selecting a cross-session pane reports the limit without switching or recording history" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
awk -F '\t' '$2 == "pane" && $3 == "target" && !found++ { print } END { exit !found }'
EOF
  chmod +x "$WORK/bin/fzf"

  run "$ZELLIJ_NAV_TEST_BIN" picker-run --panes "$PICKER"
  [ "$status" -eq 1 ]
  [[ "$output" == *"Could not switch this client"* ]]
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/previous-target.json" ]
  run grep -E 'action (switch-session|go-to-tab|focus-pane)|zellij attach' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 1 ]
}

@test "picker keeps available rows and reports failed session queries" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-args"
cat >"$ZELLIJ_NAV_STATE_DIR/fzf-rows"
exit 130
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_STUB_PICKER_FAILED_SESSION=target "$ZELLIJ_NAV_TEST_BIN" picker-run --tabs "$PICKER"
  [ "$status" -eq 0 ]
  grep -Fxq '1 session unavailable' "$ZELLIJ_NAV_STATE_DIR/fzf-args"
  grep -Fq $'[TAB] current / Main\ttab\tcurrent\t0' "$ZELLIJ_NAV_STATE_DIR/fzf-rows"
  run grep -F $'\ttab\ttarget\t' "$ZELLIJ_NAV_STATE_DIR/fzf-rows"
  [ "$status" -eq 1 ]
}

@test "picker render preview uses rust core when configured" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
if [ "$1" = "picker-preview" ]; then
  printf 'preview from rust\n'
fi
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    bash "$PICKER" --render-preview session target - - - target
  [ "$status" -eq 0 ]
  [ "$output" = "preview from rust" ]

  run grep -q "rust picker-preview session target - - - target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "session manager wrapper delegates to installed rust command when available" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
exit 0
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" \
    bash "$PICKER" --session-manager
  [ "$status" -eq 0 ]

  run grep -q "rust picker-command session-manager" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij action launch-or-focus-plugin --floating --move-to-focused-tab session-manager" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "session manager helper command closes its floating launcher pane" {
  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_STUB_HELPER_SELF=1 \
    bash "$PICKER" --session-manager
  [ "$status" -eq 0 ]

  wait_for_log "command executed command_id=session-manager"
  wait_for_log "closing helper pane session=current pane=terminal_42"
  wait_for_log "closed helper pane session=current pane=terminal_42"
  run grep -q "zellij action launch-or-focus-plugin --floating --move-to-focused-tab session-manager" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij --session current action close-pane --pane-id terminal_42" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "diagnose context uses installed rust command when available" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
printf 'rust diagnose output\n'
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" bash "$DIAGNOSE"
  [ "$status" -eq 0 ]
  [ "$output" = "rust diagnose output" ]

  run grep -q "rust diagnose" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "plugin switch uses installed rust command when available" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
printf 'rust plugin output\n'
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" bash "$PLUGIN_SWITCH" target tab 9 ""
  [ "$status" -eq 0 ]
  [ "$output" = "rust plugin output" ]

  run grep -q "rust plugin-switch target tab 9" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "sidecar validates target through installed rust command when available" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
printf 'route=cli-spawn session=%s kind=%s tab=%s pane=%s\n' "$2" "$3" "$4" "$5"
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" bash "$SIDECAR" target pane 0 7
  [ "$status" -eq 0 ]

  run grep -q "rust sidecar-run target pane 0 7" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "zellij --session target action focus-pane-id terminal_7" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "sidecar stops before effects when rust target validation fails" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
printf 'invalid pane id: %s\n' "$5" >&2
exit 64
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" bash "$SIDECAR" target pane 0 7
  [ "$status" -eq 64 ]

  run grep -q "rust sidecar-run target pane 0 7" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "zellij --session target action focus-pane-id" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "sidecar propagates rust launch failure without bash fallback" {
  cat >"$WORK/bin/zellij-nav" <<'EOF'
#!/usr/bin/env bash
printf 'rust %s\n' "$*" >>"${ZELLIJ_STUB_LOG:?}"
printf 'launch failed\n' >&2
exit 1
EOF
  chmod +x "$WORK/bin/zellij-nav"

  run env ZELLIJ_NAV_COMMAND="$WORK/bin/zellij-nav" bash "$SIDECAR" target pane 0 7
  [ "$status" -eq 1 ]

  run grep -q "rust sidecar-run target pane 0 7" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "legacy focus-underlying context toggle is treated as helper" {
  write_previous_target

  run env ZELLIJ_PANE_ID=20 ZELLIJ_NAV_FOCUS_UNDERLYING=1 bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "toggle helper inferred reason=legacy-focus-underlying-marker"
  wait_for_log "toggle swapped previous-target"
  run grep -q "deferred toggle scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "legacy floating picker is treated as helper" {
  run env ZELLIJ_PANE_ID=1 ZELLIJ_STUB_FLOATING_SELF=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker helper inferred reason=legacy-floating-pane"
  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "helper context toggle focuses underlying pane before capture" {
  write_previous_target

  run env ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_FOCUS_UNDERLYING=1 ZELLIJ_STUB_HELPER_FOCUS=1 bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "underlying pane focused for capture self_pane=42"
  wait_for_log "toggle swapped previous-target"
  run grep -q "zellij action focus-previous-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run jq -e '.kind == "pane" and .session == "current" and .pane_id == 7' "$ZELLIJ_NAV_STATE_DIR/previous-target.json"
  [ "$status" -eq 0 ]
}

@test "helper context toggle ignores unfocused cdx panes in same session" {
  write_previous_target

  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_FOCUS_UNDERLYING=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=plugin \
    ZELLIJ_STUB_HELPER_FOCUS_WITH_UNFOCUSED_CDX=1 \
    bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "underlying pane focused for capture self_pane=42"
  wait_for_log "toggle swapped previous-target"
  run grep -q "protected context detected route=plugin" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij action start-or-reload-plugin" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "protected helper context toggle falls back from plugin to sidecar" {
  write_previous_target

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=plugin-sidecar \
    ZELLIJ_NAV_PLUGIN_SWITCH_COMMAND="$PLUGIN_SWITCH" \
    ZELLIJ_NAV_SIDECAR_COMMAND="$SIDECAR" \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_STUB_PLUGIN_FAIL=1 \
    bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "protected context detected route=plugin-sidecar"
  wait_for_log "plugin navigation failed reason=command-failed"
  wait_for_log "protected fallback starting from=plugin to=sidecar"
  wait_for_log "sidecar navigation accepted session=target"
  wait_for_log "protected fallback completed route=sidecar"
  wait_for_log "toggle swapped previous-target"
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "navigation log rotates when threshold is exceeded" {
  printf 'already too large\n' > "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"

  run env \
    ZELLIJ_NAV_LOG_ROTATE_BYTES=8 \
    ZELLIJ_NAV_LOG_ROTATE_FILES=2 \
    ZELLIJ_PANE_ID=1 \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  [ -f "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log.1" ]
  run grep -q "already too large" "$ZELLIJ_NAV_STATE_DIR"/zellij-navigation.log.*
  [ "$status" -eq 0 ]
  wait_for_log "picker navigation completed"
}

@test "non-helper picker keeps synchronous navigation path" {
  run env ZELLIJ_PANE_ID=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "non-helper current target prefers its own pane id over other focused clients" {
  run env ZELLIJ_PANE_ID=9 ZELLIJ_STUB_MULTI_FOCUS=1 ZELLIJ_NAV_PROTECTED_COMMAND_PATTERN='a^' bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run jq -e '.kind == "pane" and .session == "current" and .pane_id == 9' "$ZELLIJ_NAV_STATE_DIR/previous-target.json"
  [ "$status" -eq 0 ]
}

@test "protected command context blocks picker navigation by default" {
  run env ZELLIJ_PANE_ID=1 ZELLIJ_STUB_PROTECTED_SELF=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "protected context blocked reason=no-client-scoped-zellij-mutation"
  wait_for_log "navigation transaction aborted reason=focus-failed"
  wait_for_log "picker navigation failed"
  run grep -q "picker navigation completed" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "zellij action start-or-reload-plugin" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "unfocused cdx pane does not make helper context protected" {
  run env ZELLIJ_PANE_ID=2 ZELLIJ_STUB_PROTECTED_TERMINAL_COMMAND=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run grep -q "protected context blocked reason=no-client-scoped-zellij-mutation" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "protected command context can explicitly try plugin strategy but requires confirmation" {
  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=plugin \
    ZELLIJ_NAV_PLUGIN_SWITCH_COMMAND="$PLUGIN_SWITCH" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "protected context detected route=plugin"
  wait_for_log "plugin navigation failed reason=unconfirmed"
  wait_for_log "picker navigation failed"
  run grep -q "zellij action start-or-reload-plugin" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "file:.*zellij-nav-switcher.wasm" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q -- "--configuration session=target,kind=session" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "protected plugin navigation failure preserves previous target history" {
  write_previous_target

  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=plugin \
    ZELLIJ_NAV_PLUGIN_SWITCH_COMMAND="$WORK/missing-plugin-switch" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "plugin navigation failed reason=missing-command"
  wait_for_log "navigation transaction aborted reason=focus-failed"
  run jq -e '.kind == "session" and .session == "target"' "$ZELLIJ_NAV_STATE_DIR/previous-target.json"
  [ "$status" -eq 0 ]
  run grep -q "picker navigation completed" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "plugin switch converts tab id to tab position before plugin configuration" {
  run bash "$PLUGIN_SWITCH" target tab 9 ""
  [ "$status" -eq 0 ]

  run grep -q -- "--configuration session=target,kind=tab,tab_id=1,pane_id=" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "projects json deduplicates canonical paths and defaults layout to null" {
  mkdir -p "$WORK/dev/api"
  ln -s "$WORK/dev/api" "$WORK/dev/api-link"

  run env HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" "$ZELLIJ_NAV_TEST_BIN" projects --json
  [ "$status" -eq 0 ]
  run jq -e 'length == 1 and .[0].display_name == "api" and .[0].session_name == "api" and .[0].layout == null' <<<"$output"
  [ "$status" -eq 0 ]
}

@test "projects json applies only the central layout mapping" {
  mkdir -p "$WORK/dev/api" "$WORK/.config/zellij"
  printf '{"api":"backend"}\n' >"$WORK/.config/zellij/project-layouts.json"

  run env HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" "$ZELLIJ_NAV_TEST_BIN" projects --json
  [ "$status" -eq 0 ]
  run jq -e '.[0].layout == "backend"' <<<"$output"
  [ "$status" -eq 0 ]
}

@test "auto project launches declared project descendants with global default layout" {
  mkdir -p "$WORK/dev/api/src" "$WORK/work" "$WORK/.config/zellij"
  printf '["%s/dev","%s/work"]\n' "$WORK" "$WORK" >"$WORK/.config/zellij/project-roots.json"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/dev/api/src" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create api$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q -- '--default-layout' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "auto project applies an explicit central layout" {
  mkdir -p "$WORK/work/api" "$WORK/.config/zellij"
  printf '{"api":"backend"}\n' >"$WORK/.config/zellij/project-layouts.json"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev:$WORK/work" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/work/api" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create api options --default-layout backend$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "auto project outside declared roots creates no sessions" {
  mkdir -p "$WORK/dev/api" "$WORK/work/web" "$WORK/other/ignored"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev:$WORK/work" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/other" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 2 ]
  run grep -q 'zellij attach --create' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "auto project creates only the cwd project and never its sibling" {
  mkdir -p "$WORK/dev/api/src" "$WORK/dev/web"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/dev/api/src" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create api$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q 'web' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q 'zellij attach --create-background' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "auto project surfaces target creation failure without touching siblings" {
  mkdir -p "$WORK/dev/api" "$WORK/dev/web"

  run env HOME="$WORK" ZELLIJ=0 ZELLIJ_SESSION_NAME=current ZELLIJ_REPO_ROOTS="$WORK/dev" \
    ZELLIJ_REAL_BINARY="$WORK/bin/zellij" ZELLIJ_NAV_SIDECAR_COMMAND="$WORK/bin/project-sidecar" \
    ZELLIJ_STUB_CREATE_FAIL_PATTERN=api PATH="$WORK/bin:$PATH" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/dev/api" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -ne 0 ]
  run grep -q 'zellij attach --create-background api$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q 'web' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "repo-to creates only the requested project on demand" {
  mkdir -p "$WORK/dev/api" "$WORK/dev/web"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    "$ZELLIJ_NAV_TEST_BIN" repo-to api
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create api$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q 'web' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "repo picker creates only the selected project on demand" {
  mkdir -p "$WORK/dev/api" "$WORK/dev/web"
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
grep '/api$' | head -n 1
EOF
  chmod +x "$WORK/bin/fzf"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" PATH="$WORK/bin:$PATH" \
    "$ZELLIJ_NAV_TEST_BIN" repo
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create api$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q 'web' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "repo picker cancellation creates no sessions" {
  mkdir -p "$WORK/dev/api" "$WORK/dev/web"
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
exit 1
EOF
  chmod +x "$WORK/bin/fzf"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" PATH="$WORK/bin:$PATH" \
    "$ZELLIJ_NAV_TEST_BIN" repo
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "explicit project reload creates every missing project without attaching" {
  mkdir -p "$WORK/dev/api" "$WORK/dev/web"

  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    "$ZELLIJ_NAV_TEST_BIN" reload-projects
  [ "$status" -eq 0 ]
  run grep -E -c 'zellij attach --create-background (api|web)$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  [ "$output" -eq 2 ]
  run grep -Eq 'zellij attach --create($| )|project-sidecar' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]

  : >"$ZELLIJ_STUB_LOG"
  run env -u ZELLIJ HOME="$WORK" ZELLIJ_REPO_ROOTS="$WORK/dev" ZELLIJ_REAL_BINARY="$WORK/bin/zellij" \
    "$ZELLIJ_NAV_TEST_BIN" reload-projects
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create-background' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "auto project creates a missing session in background and launches its sidecar client" {
  mkdir -p "$WORK/dev/api" "$WORK/.config/zellij"
  printf '{"api":"backend"}\n' >"$WORK/.config/zellij/project-layouts.json"

  run env HOME="$WORK" ZELLIJ=0 ZELLIJ_SESSION_NAME=current ZELLIJ_REPO_ROOTS="$WORK/dev" \
    ZELLIJ_REAL_BINARY="$WORK/bin/zellij" ZELLIJ_NAV_SIDECAR_COMMAND="$WORK/bin/project-sidecar" PATH="$WORK/bin:$PATH" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/dev/api" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create-background api options --default-layout backend$' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q 'project-sidecar api session' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "auto project launches a sidecar for an existing project session without background creation" {
  mkdir -p "$WORK/dev/target"

  run env HOME="$WORK" ZELLIJ=0 ZELLIJ_SESSION_NAME=current ZELLIJ_REPO_ROOTS="$WORK/dev" \
    ZELLIJ_REAL_BINARY="$WORK/bin/zellij" ZELLIJ_NAV_SIDECAR_COMMAND="$WORK/bin/project-sidecar" PATH="$WORK/bin:$PATH" \
    bash -c 'cd "$1" && exec "$2" auto-project' _ "$WORK/dev/target" "$ZELLIJ_NAV_TEST_BIN"
  [ "$status" -eq 0 ]
  run grep -q 'zellij attach --create-background' "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q -- 'project-sidecar target session' "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "protected command context can opt in to sidecar fallback" {
  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=sidecar \
    ZELLIJ_NAV_SIDECAR_COMMAND="$SIDECAR" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "protected context detected route=sidecar"
  wait_for_log "sidecar navigation accepted session=target"
  wait_for_log "picker navigation completed"
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij attach target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q -- "--new-session-with-layout" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "zellij action switch-session target" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "protected sidecar falls back to new wezterm process when cli spawn fails" {
  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_STUB_WEZTERM_CLI_FAIL=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=sidecar \
    ZELLIJ_NAV_SIDECAR_COMMAND="$SIDECAR" \
    bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "protected context detected route=sidecar"
  wait_for_log "sidecar navigation accepted session=target"
  wait_for_log "picker navigation completed"
  run grep -q "wezterm cli spawn" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "wezterm start --always-new-process" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "route=start-process" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -eq 0 ]
}

@test "sidecar pane target prepares exact pane before direct attach" {
  run bash "$SIDECAR" target pane 0 7
  [ "$status" -eq 0 ]

  run grep -q "zellij --session target action go-to-tab-by-id 0" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij --session target action focus-pane-id terminal_7" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij attach target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q -- "--new-session-with-layout" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "sidecar tab target prepares stable tab before direct attach" {
  run bash "$SIDECAR" target tab 0 ""
  [ "$status" -eq 0 ]

  run grep -q "zellij --session target action go-to-tab-by-id 0" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij attach target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "helper exit closes only verified floating helper pane" {
  run env ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 ZELLIJ_STUB_HELPER_SELF=1 bash "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "closing helper pane session=current pane=terminal_42"
  wait_for_log "closed helper pane session=current pane=terminal_42"
  run grep -q "zellij --session current action close-pane --pane-id terminal_42" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "close-pane --pane-id terminal_7" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "picker preview subprocess never closes the helper pane" {
  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_STUB_HELPER_SELF=1 \
    bash "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"preview for target"* ]]

  grep -Fxq 'zellij --session target action dump-screen --pane-id 1 --ansi' "$ZELLIJ_STUB_LOG"
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "closing helper pane" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "picker preview reports a pane that exceeds the capture deadline" {
  run env ZELLIJ_STUB_PREVIEW_DELAY=1 bash "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"Unable to capture pane 1 from session target"* ]]
}

@test "picker preview rejects a stale session even if Zellij exits successfully" {
  run env ZELLIJ_STUB_PREVIEW_STALE=target bash "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"Unable to capture pane 1 from session target"* ]]
  [[ "$output" != *"unrelated session"* ]]
}

@test "dead-owner navigation lease lock is recovered before navigation" {
  mkdir "$ZELLIJ_NAV_STATE_DIR/.navigation.lock"
  date '+%s' >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/created_at"
  printf '999999\n' >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/owner_pid"

  run env ZELLIJ_PANE_ID=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "navigation lease lock reclaimed reason=dead-owner owner_pid=999999"
  wait_for_log "picker navigation completed"
}

@test "expired navigation lease lock is recovered before navigation" {
  mkdir "$ZELLIJ_NAV_STATE_DIR/.navigation.lock"
  printf '%s\n' "$(($(date '+%s') - 20))" >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/created_at"
  printf '%s\n' "$$" >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/owner_pid"

  run env ZELLIJ_PANE_ID=1 ZELLIJ_NAV_LOCK_LEASE_TTL_SECONDS=1 bash "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "navigation lease lock reclaimed reason=ttl-expired"
  wait_for_log "picker navigation completed"
}
