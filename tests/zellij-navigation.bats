#!/usr/bin/env bats

load fixtures/zellij

@test "helper picker navigates synchronously even when ZELLIJ_PANE_ID is absent" {
  run env -u ZELLIJ_PANE_ID ZELLIJ_NAV_HELPER=1 "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "helper context toggle runs synchronously even when ZELLIJ_PANE_ID is absent" {
  write_previous_target

  run env -u ZELLIJ_PANE_ID ZELLIJ_NAV_HELPER=1 "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "toggle swapped previous-target"
  run grep -q "deferred toggle scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
  run grep -q "close-pane" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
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
    ZELLIJ_STUB_PICKER_FAILED_SESSION=target "$PICKER" --agents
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

@test "session manager helper command closes its floating launcher pane" {
  run env \
    ZELLIJ_PANE_ID=42 \
    ZELLIJ_NAV_HELPER=1 \
    ZELLIJ_STUB_HELPER_SELF=1 \
    "$PICKER" --session-manager
  [ "$status" -eq 0 ]

  wait_for_log "command executed command_id=session-manager"
  wait_for_log "closing helper pane session=current pane=terminal_42"
  wait_for_log "closed helper pane session=current pane=terminal_42"
  run grep -q "zellij action launch-or-focus-plugin --floating --move-to-focused-tab session-manager" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij --session current action close-pane --pane-id terminal_42" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "diagnose alias reports session, pane and current target" {
  run env ZELLIJ_PANE_ID=1 "$DIAGNOSE"
  [ "$status" -eq 0 ]
  [[ "$output" == *"current_session=current"* ]]
  [[ "$output" == *"ZELLIJ_PANE_ID=1"* ]]
  [[ "$output" == *"nav_current_target="* ]]
}

@test "sidecar alias rejects an invalid pane id before touching Zellij or WezTerm" {
  run "$SIDECAR" target pane 0 invalid
  [ "$status" -eq 64 ]
  [ "$output" = "invalid pane id: invalid" ]
  [ ! -e "$ZELLIJ_STUB_LOG" ]
}

@test "legacy focus-underlying context toggle is treated as helper" {
  write_previous_target

  run env ZELLIJ_PANE_ID=20 ZELLIJ_NAV_FOCUS_UNDERLYING=1 "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "toggle helper inferred reason=legacy-focus-underlying-marker"
  wait_for_log "toggle swapped previous-target"
  run grep -q "deferred toggle scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "helper context toggle focuses underlying pane before capture" {
  write_previous_target

  run env ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_FOCUS_UNDERLYING=1 ZELLIJ_STUB_HELPER_FOCUS=1 "$TOGGLE"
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
    "$TOGGLE"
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
    "$TOGGLE"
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
    "$PICKER" --sessions
  [ "$status" -eq 0 ]

  [ -f "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log.1" ]
  run grep -q "already too large" "$ZELLIJ_NAV_STATE_DIR"/zellij-navigation.log.*
  [ "$status" -eq 0 ]
  wait_for_log "picker navigation completed"
}

@test "non-helper picker keeps synchronous navigation path" {
  run env ZELLIJ_PANE_ID=1 "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run grep -q "deferred navigation scheduled" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "non-helper current target prefers its own pane id over other focused clients" {
  run env ZELLIJ_PANE_ID=9 ZELLIJ_STUB_MULTI_FOCUS=1 ZELLIJ_NAV_PROTECTED_COMMAND_PATTERN='a^' "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "picker navigation completed"
  run jq -e '.kind == "pane" and .session == "current" and .pane_id == 9' "$ZELLIJ_NAV_STATE_DIR/previous-target.json"
  [ "$status" -eq 0 ]
}

@test "protected command context blocks picker navigation by default" {
  run env ZELLIJ_PANE_ID=1 ZELLIJ_STUB_PROTECTED_SELF=1 "$PICKER" --sessions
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
  run env ZELLIJ_PANE_ID=2 ZELLIJ_STUB_PROTECTED_TERMINAL_COMMAND=1 "$PICKER" --sessions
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
    "$PICKER" --sessions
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
    "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "plugin navigation failed reason=missing-command"
  wait_for_log "navigation transaction aborted reason=focus-failed"
  run jq -e '.kind == "session" and .session == "target"' "$ZELLIJ_NAV_STATE_DIR/previous-target.json"
  [ "$status" -eq 0 ]
  run grep -q "picker navigation completed" "$ZELLIJ_NAV_STATE_DIR/zellij-navigation.log"
  [ "$status" -ne 0 ]
}

@test "plugin switch converts tab id to tab position before plugin configuration" {
  run "$PLUGIN_SWITCH" target tab 9 ""
  [ "$status" -eq 0 ]

  run grep -q -- "--configuration session=target,kind=tab,tab_id=1,pane_id=" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "protected command context can opt in to sidecar fallback" {
  run env \
    ZELLIJ_PANE_ID=1 \
    ZELLIJ_STUB_PROTECTED_SELF=1 \
    ZELLIJ_NAV_PROTECTED_STRATEGY=sidecar \
    ZELLIJ_NAV_SIDECAR_COMMAND="$SIDECAR" \
    "$PICKER" --sessions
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
    "$PICKER" --sessions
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
  run "$SIDECAR" target pane 0 7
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
  run "$SIDECAR" target tab 0 ""
  [ "$status" -eq 0 ]

  run grep -q "zellij --session target action go-to-tab-by-id 0" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "zellij attach target" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
}

@test "helper exit closes only verified floating helper pane" {
  run env ZELLIJ_PANE_ID=42 ZELLIJ_NAV_HELPER=1 ZELLIJ_STUB_HELPER_SELF=1 "$TOGGLE"
  [ "$status" -eq 0 ]

  wait_for_log "closing helper pane session=current pane=terminal_42"
  wait_for_log "closed helper pane session=current pane=terminal_42"
  run grep -q "zellij --session current action close-pane --pane-id terminal_42" "$ZELLIJ_STUB_LOG"
  [ "$status" -eq 0 ]
  run grep -q "close-pane --pane-id terminal_7" "$ZELLIJ_STUB_LOG"
  [ "$status" -ne 0 ]
}

@test "dead-owner navigation lease lock is recovered before navigation" {
  mkdir "$ZELLIJ_NAV_STATE_DIR/.navigation.lock"
  date '+%s' >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/created_at"
  printf '999999\n' >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/owner_pid"

  run env ZELLIJ_PANE_ID=1 "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "navigation lease lock reclaimed reason=dead-owner owner_pid=999999"
  wait_for_log "picker navigation completed"
}

@test "expired navigation lease lock is recovered before navigation" {
  mkdir "$ZELLIJ_NAV_STATE_DIR/.navigation.lock"
  printf '%s\n' "$(($(date '+%s') - 20))" >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/created_at"
  printf '%s\n' "$$" >"$ZELLIJ_NAV_STATE_DIR/.navigation.lock/owner_pid"

  run env ZELLIJ_PANE_ID=1 ZELLIJ_NAV_LOCK_LEASE_TTL_SECONDS=1 "$PICKER" --sessions
  [ "$status" -eq 0 ]

  wait_for_log "navigation lease lock reclaimed reason=ttl-expired"
  wait_for_log "picker navigation completed"
}
