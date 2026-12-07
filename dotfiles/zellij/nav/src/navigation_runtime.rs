use crate::navigation::{ApplyResult, NavigationPort};
use crate::picker_query;
use crate::process::{
    compact_output, non_empty_or_placeholder, process_exists, run_capture, run_output, run_status,
};
use crate::runtime::{now_seconds, selectable_terminal, Runtime};
use crate::target::{Target, TargetKind};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

enum Route {
    Block,
    Cli,
    Plugin,
    PluginThenSidecar,
    Sidecar,
}

impl NavigationPort for Runtime {
    type Lock = LeaseLock;

    fn acquire_lock(&self) -> Result<LeaseLock, String> {
        fs::create_dir_all(&self.state_dir).map_err(|err| err.to_string())?;
        LeaseLock::acquire(self)
    }

    fn previous(&self) -> Result<Option<Target>, String> {
        let content = match fs::read_to_string(&self.previous_file) {
            Ok(content) => content,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.to_string()),
        };
        let target: Target = match serde_json::from_str(&content) {
            Ok(target) => target,
            Err(err) => {
                self.clear_previous(&format!("invalid-json error={err}"));
                return Ok(None);
            }
        };
        if let Some(reason) = target.validation_error() {
            self.clear_previous(reason);
            return Ok(None);
        }
        Ok(Some(target))
    }

    fn current_target(&self) -> Option<Target> {
        self.target_from_location()
    }

    fn target_is_current(&self, target: &Target) -> bool {
        self.focused_location()
            .is_some_and(|location| target.matches_location(&location))
    }

    fn apply(&self, target: &Target) -> ApplyResult {
        let route = self.navigation_route();
        if !self.session_exists(&target.session) {
            return ApplyResult::SessionMissing;
        }

        match route {
            Route::Block => {
                self.log(&format!(
                    "protected context blocked reason=no-client-scoped-zellij-mutation strategy=block target={}",
                    target.summary()
                ));
                ApplyResult::Failed
            }
            Route::Cli => self.focus_target(target),
            Route::Plugin => self.focus_with_plugin(target),
            Route::PluginThenSidecar => self.focus_with_plugin_then_sidecar(target),
            Route::Sidecar => self.focus_with_sidecar(target),
        }
    }

    fn save_previous(&self, target: &Target) -> Result<(), String> {
        let json = serde_json::to_string(target).map_err(|err| err.to_string())?;
        fs::create_dir_all(&self.state_dir).map_err(|err| err.to_string())?;
        let tmp = self.state_dir.join(format!(
            ".previous-target.{}.{}",
            std::process::id(),
            now_seconds()
        ));
        /*
        이동·토글·기록은 같은 잠금을 잡고 이력을 쓴다.
        같은 디렉터리에서 rename이 끝날 때 한 번에 새 이력을 공개한다.
        */
        fs::write(&tmp, format!("{json}\n")).map_err(|err| err.to_string())?;
        fs::rename(&tmp, &self.previous_file).map_err(|err| {
            let _ = fs::remove_file(&tmp);
            err.to_string()
        })
    }

    fn clear_previous(&self, reason: &str) {
        let _ = fs::remove_file(&self.previous_file);
        self.log(&format!("cleared previous-target reason={reason}"));
    }

    fn log(&self, message: &str) {
        Runtime::log(self, message);
    }
}

impl Runtime {
    fn navigation_route(&self) -> Route {
        if !self.current_context_is_protected() {
            return Route::Cli;
        }

        match self.protected_strategy.as_str() {
            "plugin" => Route::Plugin,
            "plugin-sidecar" | "plugin_then_sidecar" | "plugin-then-sidecar" => {
                Route::PluginThenSidecar
            }
            "sidecar" => Route::Sidecar,
            _ => Route::Block,
        }
    }

    fn current_context_is_protected(&self) -> bool {
        if self.current_client_is_protected() {
            return true;
        }

        let Some(session) = self.current_session() else {
            return false;
        };

        let self_pane = std::env::var("ZELLIJ_PANE_ID").ok();
        let helper = std::env::var("ZELLIJ_NAV_HELPER").ok().as_deref() == Some("1");

        self.panes(&session).iter().any(|pane| {
            if !selectable_terminal(pane) {
                return false;
            }

            let id = pane
                .get("id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string());
            let focused = pane.get("is_focused").and_then(Value::as_bool) == Some(true);
            let current_context = if helper {
                focused && id != self_pane
            } else {
                id == self_pane || (self_pane.is_none() && focused)
            };

            current_context && pane_is_protected(pane, &self.protected_pattern)
        })
    }

    fn current_client_is_protected(&self) -> bool {
        let Some(self_pane) = std::env::var("ZELLIJ_PANE_ID").ok() else {
            return false;
        };
        let pane = format!("terminal_{self_pane}");
        let clients = run_output(Command::new("zellij").args(["action", "list-clients"]));

        clients.lines().skip(1).any(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.get(1).copied() != Some(pane.as_str()) {
                return false;
            }
            let command = fields
                .get(2..)
                .map(|parts| parts.join(" "))
                .unwrap_or_default();
            protected_match(&command, &self.protected_pattern)
        })
    }

    fn focus_target(&self, target: &Target) -> ApplyResult {
        if !self.session_exists(&target.session) {
            return ApplyResult::SessionMissing;
        }

        match target.kind {
            TargetKind::Session => self.focus_session(&target.session),
            TargetKind::Tab => self.focus_tab(target),
            TargetKind::Pane => self.focus_pane(target),
        }
    }

    fn focus_session(&self, session: &str) -> ApplyResult {
        if self.current_session().as_deref() == Some(session) {
            return ApplyResult::Noop;
        }

        if run_status(Command::new("zellij").args(["action", "switch-session", session])) {
            return ApplyResult::Moved;
        }
        ApplyResult::Failed
    }

    fn focus_tab(&self, target: &Target) -> ApplyResult {
        let Some(tab_id) = target.tab_id else {
            return self.focus_session(&target.session);
        };
        let current_session = self.current_session();
        let tab = tab_id.to_string();

        let ok = run_status(
            picker_query::session_action(&target.session).args(["go-to-tab-by-id", &tab]),
        ) && (current_session.as_deref() == Some(&target.session)
            || run_status(Command::new("zellij").args([
                "action",
                "switch-session",
                &target.session,
            ])));

        if ok {
            return self.confirm_or_accept(target);
        }
        self.focus_session(&target.session)
    }

    fn focus_pane(&self, target: &Target) -> ApplyResult {
        let Some(pane_id) = target.pane_id else {
            return self.focus_tab(target);
        };
        let current_session = self.current_session();
        let pane = format!("terminal_{pane_id}");

        let ok = if current_session.as_deref() == Some(&target.session) {
            let Some(tab_id) = target.tab_id else {
                return ApplyResult::Failed;
            };
            let tab = tab_id.to_string();
            run_status(
                picker_query::session_action(&target.session).args(["go-to-tab-by-id", &tab]),
            ) && run_status(
                picker_query::session_action(&target.session).args(["focus-pane-id", &pane]),
            )
        } else {
            run_status(Command::new("zellij").args([
                "action",
                "switch-session",
                &target.session,
                "--pane-id",
                &pane,
            ]))
        };

        if ok {
            return self.confirm_or_accept(target);
        }
        self.focus_tab(target)
    }

    fn confirm_or_accept(&self, target: &Target) -> ApplyResult {
        // DEBUG: floating helper 안에서는 Zellij CLI의 current/focus 관측이 helper
        // process 기준으로 흔들릴 수 있다. action 성공을 movement accepted로 처리하고,
        // non-helper 경로에서만 post-confirm을 수행한다.
        if std::env::var("ZELLIJ_NAV_HELPER").ok().as_deref() == Some("1") {
            return ApplyResult::Moved;
        }

        for _ in 0..5 {
            if self.target_is_current(target) {
                return ApplyResult::Moved;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        ApplyResult::Failed
    }

    fn focus_with_plugin(&self, target: &Target) -> ApplyResult {
        self.log(&format!(
            "protected context detected route=plugin target={}",
            target.summary()
        ));
        if !self.plugin_switch_command.exists() {
            self.log("plugin navigation failed reason=missing-command");
            return ApplyResult::Failed;
        }

        let kind = target.kind.as_str();
        let tab = opt_arg(target.tab_id);
        let pane = opt_arg(target.pane_id);
        if !run_status(
            Command::new(&self.plugin_switch_command)
                .arg(&target.session)
                .arg(kind)
                .arg(&tab)
                .arg(&pane),
        ) {
            self.log("plugin navigation failed reason=command-failed");
            return ApplyResult::Failed;
        }

        if self.confirm_or_accept(target) == ApplyResult::Moved {
            self.log(&format!(
                "plugin navigation confirmed session={} kind={} tab={} pane={}",
                target.session, kind, tab, pane
            ));
            return ApplyResult::Moved;
        }

        self.log(&format!(
            "plugin navigation failed reason=unconfirmed session={} kind={} tab={} pane={}",
            target.session, kind, tab, pane
        ));
        ApplyResult::Failed
    }

    fn focus_with_plugin_then_sidecar(&self, target: &Target) -> ApplyResult {
        self.log(&format!(
            "protected context detected route=plugin-sidecar target={}",
            target.summary()
        ));

        let plugin = self.focus_with_plugin(target);
        if plugin == ApplyResult::Moved {
            self.log("protected fallback skipped reason=plugin-moved");
            return ApplyResult::Moved;
        }

        self.log(&format!(
            "protected fallback starting from=plugin to=sidecar plugin_result={plugin:?} target={}",
            target.summary()
        ));
        let sidecar = self.focus_with_sidecar(target);
        if sidecar == ApplyResult::Moved {
            self.log("protected fallback completed route=sidecar");
            return ApplyResult::Moved;
        }

        self.log(&format!(
            "protected navigation failed route=plugin-sidecar plugin_result={plugin:?} sidecar_result={sidecar:?} target={}",
            target.summary()
        ));
        ApplyResult::Failed
    }

    fn focus_with_sidecar(&self, target: &Target) -> ApplyResult {
        self.log(&format!(
            "protected context detected route=sidecar target={}",
            target.summary()
        ));
        if !self.sidecar_command.exists() {
            self.log("sidecar navigation failed reason=missing-command");
            return ApplyResult::Failed;
        }

        let kind = target.kind.as_str();
        let tab = opt_arg(target.tab_id);
        let pane = opt_arg(target.pane_id);
        match run_capture(
            Command::new(&self.sidecar_command)
                .arg(&target.session)
                .arg(kind)
                .arg(&tab)
                .arg(&pane),
        ) {
            Ok(output) => {
                let output = compact_output(&output);
                if !output.is_empty() {
                    self.log(&format!("sidecar navigation output {output}"));
                }
                self.log(&format!(
                    "sidecar navigation accepted session={}",
                    target.session
                ));
                ApplyResult::Moved
            }
            Err(output) => {
                let output = compact_output(&output);
                self.log(&format!(
                    "sidecar navigation failed reason=command-failed output={}",
                    non_empty_or_placeholder(&output)
                ));
                ApplyResult::Failed
            }
        }
    }
}

fn pane_is_protected(pane: &Value, pattern: &str) -> bool {
    let text = ["pane_command", "terminal_command", "title"]
        .iter()
        .filter_map(|key| pane.get(*key).and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    protected_match(&text, pattern)
}

fn protected_match(text: &str, pattern: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg("printf '%s\n' \"$ZELLIJ_NAV_TEXT\" | grep -E \"$ZELLIJ_NAV_PATTERN\" >/dev/null 2>&1")
        .env("ZELLIJ_NAV_TEXT", text)
        .env("ZELLIJ_NAV_PATTERN", pattern)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn opt_arg(value: Option<u32>) -> String {
    value.map(|id| id.to_string()).unwrap_or_default()
}

pub struct LeaseLock {
    path: PathBuf,
}

impl LeaseLock {
    fn acquire(rt: &Runtime) -> Result<Self, String> {
        if fs::create_dir(&rt.lock_dir).is_ok() {
            write_lock_meta(rt);
            return Ok(Self {
                path: rt.lock_dir.clone(),
            });
        }

        if !rt.lock_dir.exists() {
            return Err("lock acquisition failure".to_string());
        }

        if stale_lock(rt) {
            let _ = fs::remove_dir_all(&rt.lock_dir);
            if fs::create_dir(&rt.lock_dir).is_ok() {
                write_lock_meta(rt);
                rt.log("navigation lease lock reclaimed reason=stale");
                return Ok(Self {
                    path: rt.lock_dir.clone(),
                });
            }
        }

        rt.log("lock acquisition failure");
        Err("lock acquisition failure".to_string())
    }
}

impl Drop for LeaseLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.path.join("created_at"));
        let _ = fs::remove_file(self.path.join("owner_pid"));
        let _ = fs::remove_dir(&self.path);
    }
}

fn write_lock_meta(rt: &Runtime) {
    let _ = fs::write(rt.lock_dir.join("created_at"), now_seconds().to_string());
    let _ = fs::write(
        rt.lock_dir.join("owner_pid"),
        std::process::id().to_string(),
    );
}

fn stale_lock(rt: &Runtime) -> bool {
    let owner = fs::read_to_string(rt.lock_dir.join("owner_pid"))
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok());
    if owner.is_some_and(|pid| !process_exists(pid)) {
        rt.log(&format!(
            "navigation lease lock reclaimed reason=dead-owner owner_pid={}",
            owner.unwrap_or_default()
        ));
        return true;
    }

    let ttl = std::env::var("ZELLIJ_NAV_LOCK_LEASE_TTL_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(15);
    let created = fs::read_to_string(rt.lock_dir.join("created_at"))
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok());
    let expired = created.is_some_and(|created| now_seconds().saturating_sub(created) > ttl);
    if expired {
        rt.log("navigation lease lock reclaimed reason=ttl-expired");
    }
    expired
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_match_respects_custom_regex() {
        assert!(protected_match("vim src/main.rs", "vim"));
        assert!(!protected_match("bash", "vim"));
    }
}
