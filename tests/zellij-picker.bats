#!/usr/bin/env bats

load fixtures/zellij

@test "picker alias executes a selected command row" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
awk -F '\t' '$2 == "command" && $6 == "new-pane" { print; found = 1; exit } END { exit found ? 0 : 1 }'
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_PANE_ID=1 "$PICKER" --commands
  [ "$status" -eq 0 ]
  grep -q "zellij action new-pane" "$ZELLIJ_STUB_LOG"
}

@test "picker opens with preview visible and a key to toggle it" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$ZELLIJ_NAV_STATE_DIR/fzf-args"
cat >/dev/null
exit 130
EOF
  chmod +x "$WORK/bin/fzf"

  run "$PICKER" --sessions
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

  run env ZELLIJ_STUB_AGENTS=1 ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 "$PICKER" --agents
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
    ZELLIJ_NAV_HELPER=1 "$PICKER" --agents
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
    ZELLIJ_NAV_HELPER=1 "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fxq -- '--query=unmatched' "$ZELLIJ_NAV_STATE_DIR/fzf-after-refresh"
}

@test "AGENTS keeps the current client when a pane belongs to another session" {
  cat >"$WORK/bin/fzf" <<'EOF'
#!/usr/bin/env bash
printf '\n\n'
awk -F '\t' '$6 == "target" && $8 == 2 { print }'
EOF
  chmod +x "$WORK/bin/fzf"

  run env ZELLIJ_SESSION_NAME=current ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 "$PICKER" --agents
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
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 "$PICKER" --agents
  [ "$status" -eq 0 ]
  grep -Fq $'action pipe --name zellij-nav-agent-open --plugin nav-agents --plugin-configuration _zellij_id=fixture -- 42\t2\tcurrent\tcurrent' "$ZELLIJ_STUB_LOG"
  [ ! -e "$ZELLIJ_NAV_STATE_DIR/previous-target.json" ]

  run env ZELLIJ_SESSION_NAME=current ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_NAV_AGENT_PICKER_ID=fixture ZELLIJ_STUB_AGENTS=1 CLOSE_SELECTED_AGENT=1 "$PICKER" --agents
  [ "$status" -eq 1 ]
  [[ "$output" == *"Agent pane changed or closed"* ]]
  [ "$(grep -c 'action pipe --name zellij-nav-agent-open' "$ZELLIJ_STUB_LOG")" -eq 1 ]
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

@test "legacy floating picker is treated as helper" {
  run env ZELLIJ_PANE_ID=1 ZELLIJ_STUB_FLOATING_SELF=1 "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker helper inferred reason=legacy-floating-pane"
  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "picker preview subprocess never closes the helper pane" {
  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_STUB_HELPER_SELF=1 \
    "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"preview for target"* ]]

  grep -Fxq 'zellij --session target action dump-screen --pane-id 1 --ansi' "$ZELLIJ_STUB_LOG"
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
  run grep -q "closing helper pane" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "picker preview reports a pane that exceeds the capture deadline" {
  run env ZELLIJ_STUB_PREVIEW_DELAY=1 "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"Unable to capture pane 1 from session target"* ]]
}

@test "picker preview rejects a stale session even if Zellij exits successfully" {
  run env ZELLIJ_STUB_PREVIEW_STALE=target "$PICKER" --render-preview pane target 0 1 - target
  [ "$status" -eq 0 ]
  [[ "$output" == *"Unable to capture pane 1 from session target"* ]]
  [[ "$output" != *"unrelated session"* ]]
}
