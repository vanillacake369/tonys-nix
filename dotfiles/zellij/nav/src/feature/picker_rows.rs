use super::agent_status::{AgentStatus, State};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    display: String,
    kind: String,
    pub(super) session: String,
    pub(super) tab_id: String,
    pub(super) pane_id: String,
    command_id: String,
    group: String,
    title: String,
    command: String,
    cwd: String,
    agent: Option<AgentStatus>,
}

pub(super) struct CandidateList {
    pub(super) rows: Vec<Candidate>,
    pub(super) origin: Option<String>,
    pub(super) unavailable: usize,
    pub(super) instances: HashMap<String, String>,
}

impl CandidateList {
    pub(super) fn label_rows(&mut self, agent_order: bool) {
        if agent_order {
            self.rows
                .sort_by_key(|row| row.agent.as_ref().map(|agent| agent.state));
        }
        disambiguate_labels(&mut self.rows);
    }

    pub(super) fn tsv_with_instances(&self) -> String {
        self.rows
            .iter()
            .map(|row| format!("{}\t{}\n", row.to_tsv(), self.instance(row)))
            .collect()
    }

    pub(super) fn instance(&self, row: &Candidate) -> &str {
        self.instances.get(&row.session).map_or("-", String::as_str)
    }

    pub(super) fn to_tsv(&self) -> String {
        self.rows.iter().map(|row| row.to_tsv() + "\n").collect()
    }

    pub(super) fn header(&self) -> String {
        let mut header = "Enter  Open   Ctrl+/  Preview   Esc  Close".to_string();
        if self.rows.iter().any(|row| row.agent.is_some()) {
            header.push_str("\nAgent status: last reported");
        }
        if self.rows.iter().any(|row| {
            matches!(row.kind.as_str(), "tab" | "pane")
                && Some(row.session.as_str()) != self.origin.as_deref()
        }) {
            header.push_str("\nTabs and panes in other sessions: preview only");
        }
        self.append_unavailable(&mut header);
        header
    }

    pub(super) fn agent_header(&self) -> String {
        let mut counts = [0; 6];
        for agent in self.rows.iter().filter_map(|row| row.agent.as_ref()) {
            let index = match agent.state {
                State::Approval | State::Question | State::Login | State::Blocked => 0,
                State::Done => 1,
                State::Working => 2,
                State::Idle => 3,
                State::Error => 4,
                State::Unknown => 5,
            };
            counts[index] += 1;
        }
        let [wait, done, run, idle, error, unknown] = counts;
        let mut header = format!(
            "AGENTS   {} total   ALL SESSIONS\n! {wait} Wait   ✓ {done} Done   ● {run} Run   ○ {idle} Idle",
            self.rows.len()
        );
        if error > 0 {
            header.push_str(&format!("   × {error} Err"));
        }
        if unknown > 0 {
            header.push_str(&format!("   ? {unknown} Unknown"));
        }
        if self.rows.is_empty() {
            header.push_str(if self.unavailable == 0 {
                "\nNo agents found."
            } else {
                "\nNo agents found in available sessions."
            });
        }
        self.append_unavailable(&mut header);
        header
    }

    pub(super) fn agent_rows(&self) -> Vec<(String, &Candidate)> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis() as u64);
        let agents: Vec<_> = self
            .rows
            .iter()
            .filter_map(|row| {
                let agent = row.agent.as_ref()?;
                let task = text_field(agent.task(&row.title, &row.command).to_owned());
                let key = agent_columns([
                    agent.state.table_label(),
                    agent.dashboard_name(),
                    &row.session,
                    &task,
                    "",
                ]);
                Some((row, agent, task, key))
            })
            .collect();
        let mut counts = HashMap::new();
        for (_, _, _, key) in &agents {
            *counts.entry(key).or_insert(0) += 1;
        }
        agents
            .iter()
            .map(|(row, agent, task, key)| {
                (
                    format!(
                        "{}\t{}",
                        row.dashboard_row(agent, task, now_ms, counts[key] > 1),
                        self.instance(row),
                    ),
                    *row,
                )
            })
            .collect()
    }

    fn append_unavailable(&self, header: &mut String) {
        if self.unavailable > 0 {
            let unit = if self.unavailable == 1 {
                "session"
            } else {
                "sessions"
            };
            header.push_str(&format!("\n{} {unit} unavailable", self.unavailable));
        }
    }
}

impl Candidate {
    fn to_tsv(&self) -> String {
        [
            self.display.as_str(),
            self.kind.as_str(),
            self.session.as_str(),
            self.tab_id.as_str(),
            self.pane_id.as_str(),
            self.command_id.as_str(),
            self.group.as_str(),
            self.title.as_str(),
            self.command.as_str(),
            self.cwd.as_str(),
        ]
        .join("\t")
    }

    fn dashboard_row(
        &self,
        agent: &AgentStatus,
        task: &str,
        now_ms: u64,
        duplicate: bool,
    ) -> String {
        let duplicate_task = duplicate.then(|| {
            let suffix = format!(" #{}", self.pane_id);
            format!(
                "{}{}",
                fit_column(task, 19 - suffix.len()).trim_end(),
                suffix
            )
        });
        let table = agent_columns([
            agent.state.table_label(),
            agent.dashboard_name(),
            &self.session,
            duplicate_task.as_deref().unwrap_or(task),
            &agent.age_at(now_ms),
        ]);
        let search = format!(
            "{} {} {} {} {} #{}",
            agent.label(),
            self.session,
            self.group,
            self.title,
            task,
            self.pane_id
        );
        // fzf searches the two visible fields. Keep the full text past its display
        // width, with horizontal scrolling disabled, so only the aligned row is drawn.
        format!("{table:<1024}\t{search}\t{}\t{}", self.group, self.to_tsv())
    }
}

fn agent_columns(columns: [&str; 5]) -> String {
    columns
        .into_iter()
        .zip([9, 11, 17, 19, 4])
        .map(|(text, width)| fit_column(text, width))
        .collect::<Vec<_>>()
        .join(" ")
}

fn fit_column(text: &str, width: usize) -> String {
    let truncated = text.width() > width;
    let limit = width - usize::from(truncated);
    let mut result = String::new();
    let mut cells = 0;
    for grapheme in text.graphemes(true) {
        let next = cells + grapheme.width();
        if next > limit {
            break;
        }
        result.push_str(grapheme);
        cells = next;
    }
    if truncated {
        result.push('…');
        cells += 1;
    }
    result.push_str(&" ".repeat(width - cells));
    result
}

pub(super) fn command_candidates() -> Vec<Candidate> {
    [
        ("New pane", "new-pane", "Pane"),
        ("New pane right", "new-pane-right", "Pane"),
        ("New pane down", "new-pane-down", "Pane"),
        ("Toggle fullscreen", "toggle-fullscreen", "Pane"),
        ("Toggle floating panes", "toggle-floating-panes", "Pane"),
        ("Previous swap layout", "previous-swap-layout", "Layout"),
        ("Next swap layout", "next-swap-layout", "Layout"),
        ("Session manager", "session-manager", "Session"),
        ("Lock", "lock", "System"),
        ("Detach", "detach", "System"),
    ]
    .into_iter()
    .map(|(label, id, group)| Candidate {
        display: format!("[CMD] {label}"),
        kind: "command".to_string(),
        session: "-".to_string(),
        tab_id: "-".to_string(),
        pane_id: "-".to_string(),
        command_id: id.to_string(),
        group: group.to_string(),
        title: label.to_string(),
        command: "-".to_string(),
        cwd: "-".to_string(),
        agent: None,
    })
    .collect()
}

pub(super) fn agent_input(rows: &[(String, &Candidate)]) -> String {
    let mut input = agent_columns(["STATE", "AI", "SESSION", "TASK", "AGE"]);
    input.push('\n');
    for (row, _) in rows {
        input.push_str(row);
        input.push('\n');
    }
    input
}

fn disambiguate_labels(rows: &mut [Candidate]) {
    let mut counts = HashMap::new();
    for row in rows.iter() {
        *counts.entry(row.display.clone()).or_insert(0) += 1;
    }
    for row in rows {
        if counts[&row.display] > 1 {
            let id = if row.kind == "tab" {
                &row.tab_id
            } else {
                &row.pane_id
            };
            row.display.push_str(&format!(" #{id}"));
        }
    }
}

pub(super) fn session_candidates(sessions: &[String], current: Option<&str>) -> Vec<Candidate> {
    sessions
        .iter()
        .map(|session| {
            let suffix = if Some(session.as_str()) == current {
                " *"
            } else {
                ""
            };
            Candidate {
                display: format!("[SESSION] {session}{suffix}"),
                kind: "session".to_string(),
                session: session.clone(),
                tab_id: "-".to_string(),
                pane_id: "-".to_string(),
                command_id: "-".to_string(),
                group: session.clone(),
                title: session.clone(),
                command: "-".to_string(),
                cwd: "-".to_string(),
                agent: None,
            }
        })
        .collect()
}

pub(super) fn tab_candidates(session: &str, tabs: Vec<Value>) -> Vec<Candidate> {
    tabs.into_iter()
        .filter_map(|tab| {
            let name = text_field(tab.get("name")?.as_str()?.to_string());
            let tab_id = tab.get("tab_id").and_then(Value::as_u64)?;
            Some(Candidate {
                display: format!("[TAB] {session} / {name}"),
                kind: "tab".to_string(),
                session: session.to_string(),
                tab_id: tab_id.to_string(),
                pane_id: "-".to_string(),
                command_id: "-".to_string(),
                group: name.clone(),
                title: name,
                command: "-".to_string(),
                cwd: "-".to_string(),
                agent: None,
            })
        })
        .collect()
}

pub(super) fn pane_candidates(
    session: &str,
    panes: Vec<Value>,
    current_pane: Option<&str>,
    agents_only: bool,
) -> Vec<Candidate> {
    panes
        .into_iter()
        .filter(selectable_terminal)
        .filter(|pane| {
            !super::helper::is_navigation_helper(pane, &["pane_command", "terminal_command"])
        })
        .filter_map(|pane| {
            let id = u32::try_from(pane.get("id")?.as_u64()?).ok()?.to_string();
            if Some(id.as_str()) == current_pane {
                return None;
            }
            let tab_id = pane.get("tab_id")?.as_u64()?.to_string();
            let tab = text_field(
                pane.get("tab_name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Tab {tab_id}")),
            );
            let title = text_field(first_text(
                &pane,
                &["title", "pane_command", "terminal_command", "pane_cwd"],
            ));
            let command = text_field(first_text(&pane, &["pane_command", "terminal_command"]));
            let cwd = text_field(first_text(&pane, &["pane_cwd"]));
            let status = AgentStatus::from_pane(&pane);
            if agents_only && status.is_none() {
                return None;
            }
            let mut display = match &status {
                Some(status) if agents_only => {
                    format!("{} · {session} / {tab} / {title}", status.label())
                }
                Some(status) => format!("[PANE] {session} / {tab} / {title} · {}", status.label()),
                None => format!("[PANE] {session} / {tab} / {title}"),
            };
            if agents_only {
                let project = std::path::Path::new(&cwd)
                    .file_name()
                    .and_then(|name| name.to_str());
                if let Some(project) =
                    project.filter(|name| !matches!(*name, "-") && *name != tab && *name != title)
                {
                    display.push_str(" · ");
                    display.push_str(project);
                }
            }

            Some(Candidate {
                display,
                kind: "pane".to_string(),
                session: session.to_string(),
                tab_id,
                pane_id: id,
                command_id: "-".to_string(),
                group: tab,
                title,
                command,
                cwd,
                agent: status,
            })
        })
        .collect()
}

fn selectable_terminal(pane: &Value) -> bool {
    pane.get("is_selectable").and_then(Value::as_bool) == Some(true)
        && pane.get("is_plugin").and_then(Value::as_bool) == Some(false)
        && pane.get("exited").and_then(Value::as_bool) == Some(false)
}

fn first_text(pane: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| pane.get(*key).and_then(Value::as_str))
        .unwrap_or_default()
        .to_string()
}

fn text_field(value: String) -> String {
    if value.is_empty() {
        return "-".to_string();
    }
    let mut safe = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_control() {
            safe.extend(ch.escape_default());
        } else {
            safe.push(ch);
        }
    }
    safe
}
