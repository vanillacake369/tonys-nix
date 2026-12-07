use serde_json::Value;
use std::path::Path;

pub(crate) fn notification_provider(app: &str) -> Option<&'static str> {
    match Agent::from_name(app)? {
        Agent::Codex => Some("Codex"),
        agent => Some(agent.label()),
    }
}

pub(crate) fn displayed_task<'a>(title: &'a str, pane_title: &'a str, command: &str) -> &'a str {
    if !title.trim().is_empty() {
        title
    } else if pane_title.trim().is_empty()
        || pane_title == "-"
        || pane_title == command
        || Agent::from_name(pane_title).is_some()
    {
        "—"
    } else {
        pane_title
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Agent {
    Claude,
    Codex,
    Kiro,
}

impl Agent {
    fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "claude" | "claude-code" | "claude code" => Some(Self::Claude),
            "codex" | "codex-cli" | "codex cli" => Some(Self::Codex),
            "kiro" | "kiro-cli" | "kiro cli" | "kiro-cli-chat" => Some(Self::Kiro),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex CLI",
            Self::Kiro => "Kiro CLI",
        }
    }

    fn from_executable(command: &str) -> Option<Self> {
        let name = Path::new(command.split_ascii_whitespace().next()?)
            .file_name()?
            .to_str()?;
        match name {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "kiro-cli" | "kiro-cli-chat" => Some(Self::Kiro),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum State {
    Approval,
    Question,
    Login,
    Blocked,
    Error,
    Working,
    Done,
    Idle,
    Unknown,
}

impl State {
    fn from_report(report: &Value) -> Self {
        match read(report, "state") {
            Some("Blocked") => match read(report, "kind") {
                Some("Permission") => Self::Approval,
                Some("Question") => Self::Question,
                Some("Auth") => Self::Login,
                _ => Self::Blocked,
            },
            Some("Error") => Self::Error,
            Some("Working") => Self::Working,
            Some("Done") => Self::Done,
            Some("Idle") => Self::Idle,
            _ => Self::Unknown,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Approval => "Needs input (approval)",
            Self::Question => "Needs input (question)",
            Self::Login => "Needs input (login)",
            Self::Blocked => "Needs input",
            Self::Error => "Error",
            Self::Working => "Working",
            Self::Done => "Done",
            Self::Idle => "Idle",
            Self::Unknown => "Status unknown",
        }
    }

    pub(super) fn table_label(self) -> &'static str {
        match self {
            Self::Approval => "! Approve",
            Self::Question => "! Ask",
            Self::Login => "! Login",
            Self::Blocked => "! Wait",
            Self::Error => "× Error",
            Self::Working => "● Run",
            Self::Done => "✓ Done",
            Self::Idle => "○ Idle",
            Self::Unknown => "? Unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AgentStatus {
    agent: Agent,
    pub(super) state: State,
    title: Option<String>,
    updated_ms: Option<u64>,
}

impl AgentStatus {
    pub(super) fn from_pane(pane: &Value) -> Option<Self> {
        let records = pane["program_status"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let root = records
            .iter()
            .find(|record| record.is_object() && record.get("id").is_none_or(Value::is_null));
        let running = read(pane, "pane_command").and_then(Agent::from_executable);
        let executable =
            running.or_else(|| read(pane, "terminal_command").and_then(Agent::from_executable));

        if let Some(root) = root {
            let app = read(root, "app").filter(|app| !app.is_empty());
            let agent = match app {
                Some(app) => Agent::from_name(app),
                None => executable,
            };
            if let Some(agent) =
                agent.filter(|agent| running.is_none_or(|current| current == *agent))
            {
                return Some(Self {
                    agent,
                    state: State::from_report(root),
                    title: read(root, "title")
                        .filter(|title| !title.trim().is_empty())
                        .map(str::to_owned),
                    updated_ms: root["updated_ms"].as_u64().filter(|&ms| ms != 0),
                });
            }
        }

        // Task reports can identify the app, but their state belongs to that task.
        let mut task_apps = records
            .iter()
            .filter(|record| read(record, "id").is_some())
            .filter_map(|record| Agent::from_name(read(record, "app")?));
        let agent = executable.or_else(|| {
            let first = task_apps.next()?;
            task_apps.all(|app| app == first).then_some(first)
        })?;
        Some(Self {
            agent,
            state: State::Unknown,
            title: None,
            updated_ms: None,
        })
    }

    pub(super) fn label(&self) -> String {
        format!("{} · {}", self.state.label(), self.agent.label())
    }

    pub(super) fn dashboard_name(&self) -> &'static str {
        match self.agent {
            Agent::Codex => "Codex",
            agent => agent.label(),
        }
    }

    pub(super) fn task<'a>(&'a self, pane_title: &'a str, command: &str) -> &'a str {
        displayed_task(
            self.title.as_deref().unwrap_or_default(),
            pane_title,
            command,
        )
    }

    pub(super) fn age_at(&self, now_ms: u64) -> String {
        let Some(seconds) = self.updated_ms.and_then(|ms| now_ms.checked_sub(ms)) else {
            return "—".to_string();
        };
        let seconds = seconds / 1000;
        match seconds {
            0..=59 => format!("{seconds}s"),
            60..=3599 => format!("{}m", seconds / 60),
            3600..=86399 => format!("{}h", seconds / 3600),
            _ => format!("{}d", (seconds / 86400).min(999)),
        }
    }
}

fn read<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field)?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uses_pane_reports_and_never_uses_attention_or_task_state() {
        let mut pane = json!({
            "pane_command": "/nix/store/example/bin/codex --no-alt-screen",
            "attention": {"status": "NeedsYou", "source": "Bell"},
            "program_status": [
                {"app": "codex", "id": "child", "state": "Done"},
                {"app": "codex", "id": null, "state": "Blocked", "kind": "Permission",
                 "msg": "prompt text"}
            ]
        });
        assert_eq!(
            AgentStatus::from_pane(&pane).unwrap().label(),
            "Needs input (approval) · Codex CLI"
        );
        pane["program_status"].as_array_mut().unwrap().pop();
        assert_eq!(
            AgentStatus::from_pane(&pane).unwrap().label(),
            "Status unknown · Codex CLI"
        );
        pane["pane_command"] = json!("bash");
        assert_eq!(
            AgentStatus::from_pane(&pane).unwrap().label(),
            "Status unknown · Codex CLI"
        );
        pane["program_status"] = json!([]);
        assert!(AgentStatus::from_pane(&pane).is_none());
    }

    #[test]
    fn does_not_attribute_an_unknown_root_app_to_the_executable() {
        let pane = json!({
            "terminal_command": "kiro-cli chat",
            "program_status": [{"app": "unknown", "state": "Done"}]
        });
        assert_eq!(
            AgentStatus::from_pane(&pane).unwrap().label(),
            "Status unknown · Kiro CLI"
        );
    }

    #[test]
    fn treats_an_old_provider_report_as_unknown_when_the_running_agent_changed() {
        let pane = json!({
            "pane_command": "codex",
            "program_status": [{"app": "claude", "state": "Working"}]
        });
        assert_eq!(
            AgentStatus::from_pane(&pane).unwrap().label(),
            "Status unknown · Codex CLI"
        );
    }

    #[test]
    fn uses_root_title_and_wall_clock_age_without_using_the_message() {
        let pane = json!({
            "program_status": [
                {"app": "codex", "id": "task", "title": "child title", "updated_ms": 90_000},
                {"app": "codex", "id": null, "state": "Done", "title": "리뷰 수정",
                 "updated_ms": 1_000, "msg": "private"}
            ]
        });
        let agent = AgentStatus::from_pane(&pane).unwrap();
        assert_eq!(agent.task("pane title", "codex"), "리뷰 수정");
        assert_eq!(agent.age_at(123_000), "2m");
        assert_eq!(agent.age_at(999), "—");
    }
}
