use crate::picker_query;
use crate::process::run_output;
use crate::target::{Location, Target, TargetKind};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Runtime {
    pub(crate) state_dir: PathBuf,
    pub(crate) previous_file: PathBuf,
    log_file: PathBuf,
    pub(crate) lock_dir: PathBuf,
    pub(crate) protected_pattern: String,
    pub(crate) protected_strategy: String,
    pub(crate) sidecar_command: PathBuf,
    pub(crate) plugin_switch_command: PathBuf,
    pub(crate) plugin_url: String,
    pub(crate) plugin_grace_seconds: f32,
}

impl Runtime {
    pub fn from_env() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let config_dir = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(&home).join(".config"));
        let state_dir = std::env::var("ZELLIJ_NAV_STATE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let base = std::env::var("XDG_STATE_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from(home).join(".local/state"));
                base.join("zellij-workspace")
            });
        let log_file = std::env::var("ZELLIJ_NAV_LOG_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::var("ZELLIJ_NAV_LOG_DIR")
                    .map(PathBuf::from)
                    .or_else(|_| std::env::var("ZELLIJ_NAV_STATE_DIR").map(|_| state_dir.clone()))
                    .unwrap_or_else(|_| config_dir.join("zellij").join("log"))
                    .join("zellij-navigation.log")
            });
        let script_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));

        Self {
            previous_file: state_dir.join("previous-target.json"),
            log_file,
            lock_dir: state_dir.join(".navigation.lock"),
            state_dir,
            protected_pattern: std::env::var("ZELLIJ_NAV_PROTECTED_COMMAND_PATTERN")
                .unwrap_or_else(|_| "a^".to_string()),
            protected_strategy: std::env::var("ZELLIJ_NAV_PROTECTED_STRATEGY")
                .unwrap_or_else(|_| "block".to_string()),
            sidecar_command: std::env::var("ZELLIJ_NAV_SIDECAR_COMMAND")
                .map(PathBuf::from)
                .unwrap_or_else(|_| script_dir.join("zellij-nav-sidecar")),
            plugin_switch_command: std::env::var("ZELLIJ_NAV_PLUGIN_SWITCH_COMMAND")
                .map(PathBuf::from)
                .unwrap_or_else(|_| script_dir.join("zellij-nav-plugin-switch")),
            plugin_url: std::env::var("ZELLIJ_NAV_PLUGIN_URL").unwrap_or_else(|_| {
                format!(
                    "file:{}",
                    script_dir
                        .join("../plugins/zellij-nav-switcher.wasm")
                        .to_string_lossy()
                )
            }),
            plugin_grace_seconds: std::env::var("ZELLIJ_NAV_PLUGIN_GRACE_SECONDS")
                .ok()
                .and_then(|value| value.parse::<f32>().ok())
                .unwrap_or(0.25),
        }
    }

    pub(crate) fn log(&self, message: &str) {
        if let Some(parent) = self.log_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        rotate_log_if_needed(&self.log_file);
        let stamp = now_seconds();
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file)
            .and_then(|mut file| writeln!(file, "{stamp} {message}"));
    }

    pub(crate) fn current_session(&self) -> Option<String> {
        let output = run_output(Command::new("zellij").args(["list-sessions", "--no-formatting"]));
        output
            .lines()
            .filter_map(picker_query::parse_session_line)
            .find(|(_, status)| *status == picker_query::SessionStatus::Current)
            .map(|(name, _)| name.to_owned())
            .or_else(|| std::env::var("ZELLIJ_SESSION_NAME").ok())
    }

    pub(crate) fn session_exists(&self, session: &str) -> bool {
        let output = run_output(
            Command::new("zellij")
                .args(["list-sessions", "--no-formatting"])
                .env_remove("ZELLIJ_SESSION_NAME"),
        );
        output
            .lines()
            .filter_map(picker_query::parse_session_line)
            .any(|(name, status)| name == session && status != picker_query::SessionStatus::Exited)
    }

    pub(crate) fn panes(&self, session: &str) -> Vec<Value> {
        let output = run_output(picker_query::session_action(session).args([
            "list-panes",
            "--json",
            "--all",
            "--tab",
            "--state",
            "--command",
        ]));
        serde_json::from_str::<Vec<Value>>(&output).unwrap_or_default()
    }

    pub(crate) fn target_from_location(&self) -> Option<Target> {
        let session = self.current_session()?;
        let panes = self.panes(&session);
        let self_pane = std::env::var("ZELLIJ_PANE_ID").ok();

        let is_helper = std::env::var("ZELLIJ_NAV_HELPER").ok().as_deref() == Some("1");
        if !is_helper {
            let own_pane = pane_target(&session, &panes, self_pane.as_deref(), false);
            if own_pane.is_some() {
                return own_pane;
            }
        }

        pane_target(&session, &panes, self_pane.as_deref(), true).or_else(|| {
            Some(Target::from_location(Location {
                session: session.clone(),
                tab_id: None,
                pane_id: None,
                label: session,
            }))
        })
    }

    fn focused_target(&self) -> Option<Target> {
        let session = self.current_session()?;
        let panes = self.panes(&session);

        panes.iter().find_map(|pane| {
            if !selectable_terminal(pane) {
                return None;
            }
            if pane.get("is_focused").and_then(Value::as_bool) != Some(true) {
                return None;
            }

            let id = pane.get("id")?.as_u64()? as u32;
            Some(terminal_target(&session, pane, id))
        })
    }

    pub(crate) fn focused_location(&self) -> Option<Location> {
        self.focused_target().map(|target| Location {
            session: target.session,
            tab_id: target.tab_id,
            pane_id: target.pane_id,
            label: target.label,
        })
    }

    pub(crate) fn visible_pane_state(&self) -> Vec<Value> {
        let output = run_output(Command::new("zellij").args(["action", "list-panes"]).args([
            "--json",
            "--all",
            "--tab",
            "--state",
            "--command",
        ]));
        serde_json::from_str::<Vec<Value>>(&output).unwrap_or_default()
    }

    pub(crate) fn tabs(&self, session: &str) -> Vec<Value> {
        let output = run_output(picker_query::session_action(session).args([
            "list-tabs",
            "--json",
            "--state",
            "--panes",
        ]));
        serde_json::from_str::<Vec<Value>>(&output).unwrap_or_default()
    }
}

fn pane_target(
    session: &str,
    panes: &[Value],
    self_pane: Option<&str>,
    focused: bool,
) -> Option<Target> {
    panes.iter().find_map(|pane| {
        if !selectable_terminal(pane) {
            return None;
        }

        let id = pane.get("id")?.as_u64()? as u32;
        let is_match = if focused {
            pane.get("is_focused").and_then(Value::as_bool) == Some(true)
                && Some(id.to_string()) != self_pane.map(str::to_string)
        } else {
            Some(id.to_string()) == self_pane.map(str::to_string)
        };

        if !is_match {
            return None;
        }

        Some(terminal_target(session, pane, id))
    })
}

fn terminal_target(session: &str, pane: &Value, id: u32) -> Target {
    Target {
        kind: TargetKind::Pane,
        session: session.to_string(),
        tab_id: pane
            .get("tab_id")
            .and_then(Value::as_u64)
            .map(|id| id as u32),
        pane_id: Some(id),
        label: pane_label(pane),
    }
}

pub(crate) fn selectable_terminal(pane: &Value) -> bool {
    pane.get("is_plugin").and_then(Value::as_bool) == Some(false)
        && pane.get("is_selectable").and_then(Value::as_bool) == Some(true)
        && pane.get("exited").and_then(Value::as_bool) == Some(false)
}

fn pane_label(pane: &Value) -> String {
    let tab = pane
        .get("tab_name")
        .and_then(Value::as_str)
        .unwrap_or("Tab");
    let title = ["title", "pane_command", "terminal_command", "pane_cwd"]
        .iter()
        .find_map(|key| pane.get(*key).and_then(Value::as_str))
        .unwrap_or("pane");
    format!("{tab} / {title}")
}

fn rotate_log_if_needed(log_file: &Path) {
    let max_bytes = std::env::var("ZELLIJ_NAV_LOG_ROTATE_BYTES")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(1024 * 1024);
    if max_bytes == 0 {
        return;
    }
    let rotate_files = std::env::var("ZELLIJ_NAV_LOG_ROTATE_FILES")
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(3);
    if rotate_files == 0 {
        return;
    }
    let Ok(metadata) = fs::metadata(log_file) else {
        return;
    };
    if metadata.len() < max_bytes {
        return;
    }

    for index in (1..=rotate_files).rev() {
        let source = rotated_log_path(log_file, index);
        if index == rotate_files {
            let _ = fs::remove_file(source);
            continue;
        }
        let target = rotated_log_path(log_file, index + 1);
        let _ = fs::rename(source, target);
    }
    let _ = fs::rename(log_file, rotated_log_path(log_file, 1));
}

fn rotated_log_path(log_file: &Path, index: u8) -> PathBuf {
    let mut path = log_file.as_os_str().to_os_string();
    path.push(format!(".{index}"));
    PathBuf::from(path)
}

pub(crate) fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
