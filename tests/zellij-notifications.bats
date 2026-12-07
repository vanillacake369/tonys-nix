#!/usr/bin/env bats

load fixtures/zellij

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
if [ "$1" = list-sessions ]; then
  [ "$ZELLIJ_NAV_SESSION_INSTANCE" = "$TEST_SESSION" ] || exit 6
  printf '"1-2-3-4"\n'
  exit 0
fi
[ -z "$ZELLIJ_SESSION_NAME" ] || exit 4
[ "$1" = action ] && [ "$2" = switch-wezterm-client ] || exit 5
if [ "${STALE_ALERT:-}" = 1 ]; then
  printf '%s\n' "The notification's Zellij session is no longer running." >&2
  exit 1
fi
printf '%s\n' "$@" >"$SWITCH_LOG"
EOF
  chmod +x "$ZELLIJ_NAV_NOTIFIER" "$ZELLIJ_NAV_WEZTERM" "$ZELLIJ_REAL_BINARY"
  run env -u ZELLIJ_NAV_EMITTER_INSTANCE ZELLIJ_SESSION_NAME="$TEST_SESSION" \
    "$ZELLIJ_NAV_TEST_BIN" agent-notify native $'Claude Code\tdone\t7'
  [ "$status" -eq 0 ]
  grep -Fxq 'Claude Code · Turn complete' "$NOTIFICATION_LOG"
  run grep -Fxq -- '-execute' "$NOTIFICATION_LOG"
  [ "$status" -eq 1 ]

  run env ZELLIJ_NAV_EMITTER_INSTANCE='1-2-3-4' ZELLIJ_SESSION_NAME="$TEST_SESSION" \
    "$ZELLIJ_NAV_TEST_BIN" agent-notify native \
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
  [ "$(cat "$SWITCH_LOG")" = $'action\nswitch-wezterm-client\n--tty\n/dev/ttys042\n'"--session=$TEST_SESSION"$'\n--instance=1-2-3-4' ]
  [ "$(cat "$WEZTERM_LOG")" = $'cli --no-auto-start list-clients --format json\ncli --no-auto-start list --format json' ]
  [ ! -e "$SWITCH_LOG.unexpected" ]
  rm "$SWITCH_LOG"

  local legacy_target
  legacy_target=$(jq -nc --arg session "$TEST_SESSION" --arg zellij "$ZELLIJ_REAL_BINARY" \
    --arg wezterm "$ZELLIJ_NAV_WEZTERM" '{session:$session,zellij:$zellij,wezterm:$wezterm,session_env:{}}')
  run "$ZELLIJ_NAV_TEST_BIN" agent-notify open "$legacy_target"
  [ "$status" -eq 1 ]
  [[ "$output" == *"Invalid Zellij notification target"* ]]
  [ ! -e "$SWITCH_LOG" ]

  run env STALE_ALERT=1 /bin/sh -c "$callback"
  [ "$status" -eq 1 ]
  [[ "$output" == *"Zellij session is no longer running"* ]]
  [ ! -e "$SWITCH_LOG" ]

  run env PLAIN_PANE=1 /bin/sh -c "$callback"
  [ "$status" -eq 1 ]
  [[ "$output" == *"has no local terminal"* ]]
  [ ! -e "$SWITCH_LOG" ]
}
