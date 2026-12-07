use super::agent_status::{AgentStatus, State};
use super::tab_preview::{self, TabSnapshot};
use crate::domain::{Target, TargetKind};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub trait PickerPort: Sync {
    fn current_session(&self) -> Option<String>;
    fn session_snapshot(
        &self,
        mode: &PickerMode,
        deadline: Instant,
    ) -> Result<SessionSnapshot, String>;
    fn query_picker_view(
        &self,
        session: &str,
        view: PickerView,
        deadline: Instant,
    ) -> Result<Vec<Value>, String>;
    fn env_var(&self, name: &str) -> Option<String>;
    fn record_current(&self, reason: &str) -> bool;
    fn run_zellij_action(&self, action: PickerAction) -> bool;
    fn launch_session_manager(&self) -> bool;
    fn dump_screen(&self, session: &str, pane_id: &str) -> Option<String>;
    fn tab_snapshot(&self, session: &str, tab_id: u64) -> Option<TabSnapshot>;
    fn select_candidate(
        &self,
        candidates: &str,
        preview_command: Option<&str>,
        header: &str,
    ) -> Result<Option<String>, String>;
    fn select_agent(
        &self,
        candidates: &str,
        preview_command: &str,
        header: &str,
        query: Option<&str>,
        preferred: Option<&str>,
    ) -> Result<Option<AgentChoice>, String>;
    fn picker_branch(&self, cwd: &str) -> Option<String>;
    fn show_picker_loading(&self, message: &str);
    fn show_picker_notice(&self, message: &str);
    fn navigate(&self, target_json: &str) -> u8;
    fn open_agent(&self, session: &str, tab_id: u32, pane_id: u32) -> Result<(), String>;
    fn current_pane_is_floating(&self) -> bool;
    fn close_helper(&self, session: &str, pane_id: &str) -> u8;
    fn log(&self, message: &str);
}

pub enum AgentChoice {
    Open(String),
    Refresh { query: String, row: Option<String> },
}

pub struct SessionSnapshot {
    pub active: Vec<String>,
    pub current: Option<String>,
    pub unavailable: usize,
    pub views: Option<HashMap<String, SessionViews>>,
}

#[derive(serde::Deserialize)]
pub struct SessionViews {
    pub instance: Option<String>,
    pub tabs: Option<Vec<Value>>,
    pub panes: Option<Vec<Value>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerView {
    Tabs,
    Panes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerMode {
    Commands,
    Sessions,
    Tabs,
    Panes,
    Agents,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    display: String,
    kind: String,
    session: String,
    tab_id: String,
    pane_id: String,
    command_id: String,
    group: String,
    title: String,
    command: String,
    cwd: String,
    agent: Option<AgentStatus>,
}

struct CandidateList {
    rows: Vec<Candidate>,
    origin: Option<String>,
    unavailable: usize,
    instances: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerAction {
    NewPane,
    NewPaneRight,
    NewPaneDown,
    ToggleFullscreen,
    ToggleFloatingPanes,
    PreviousSwapLayout,
    NextSwapLayout,
    Lock,
    Detach,
}

pub fn candidates(port: &impl PickerPort, mode: &str) -> Result<String, String> {
    Ok(collect_candidates(port, &PickerMode::from_arg(mode))?.to_tsv())
}

fn collect_candidates(port: &impl PickerPort, mode: &PickerMode) -> Result<CandidateList, String> {
    let mut list = CandidateList {
        rows: if mode.includes_commands() {
            command_candidates()
        } else {
            Vec::new()
        },
        origin: None,
        unavailable: 0,
        instances: HashMap::new(),
    };
    if *mode == PickerMode::Commands {
        return Ok(list);
    }

    let started = Instant::now();
    let deadline = started + Duration::from_millis(500);
    let mut sessions = port
        .session_snapshot(
            mode,
            if *mode == PickerMode::All {
                started + Duration::from_millis(600)
            } else {
                deadline
            },
        )
        .map_err(|error| format!("Could not list sessions. {error}"))?;
    let from_env = port.env_var("ZELLIJ_SESSION_NAME");
    if matches!((&sessions.current, &from_env), (Some(current), Some(env)) if current != env) {
        return Err("Could not identify this Zellij session.".to_string());
    }
    list.origin = sessions.current.or(from_env);
    if let Some(index) = sessions
        .active
        .iter()
        .position(|session| Some(session) == list.origin.as_ref())
    {
        sessions.active[..=index].rotate_right(1);
    }

    if mode.includes_sessions() {
        list.rows
            .extend(session_candidates(&sessions.active, list.origin.as_deref()));
    }

    let own_pane = port.env_var("ZELLIJ_PANE_ID").map(normalize_pane_id);
    let mut unavailable = vec![false; sessions.active.len()];
    let mut tabs = Vec::new();
    let mut panes = Vec::new();
    // Space requests two views per session. Give large lists room for both within the open budget.
    let deadline = if *mode == PickerMode::All && sessions.active.len() > 8 {
        started + Duration::from_millis(600)
    } else {
        deadline
    };
    let results = if let Some(mut cached) = sessions.views.take() {
        let mut results = Vec::new();
        for (index, name) in sessions.active.iter().enumerate() {
            let Some(views) = cached.remove(name) else {
                continue;
            };
            if let Some(instance) = views.instance {
                list.instances.insert(name.clone(), instance);
            }
            if let Some(tabs) = views.tabs {
                results.push((index, PickerView::Tabs, Ok(tabs)));
            }
            if let Some(panes) = views.panes {
                results.push((index, PickerView::Panes, Ok(panes)));
            }
        }
        results
    } else {
        collect_views(port, &sessions.active, mode.views(), deadline)
    };
    for (index, view, result) in results {
        let session = &sessions.active[index];
        match result {
            Ok(entries) if view == PickerView::Tabs => {
                tabs.extend(tab_candidates(session, entries))
            }
            Ok(entries) => panes.extend(pane_candidates(
                session,
                entries,
                own_pane
                    .as_deref()
                    .filter(|_| Some(session) == list.origin.as_ref()),
                *mode == PickerMode::Agents,
            )),
            Err(error) => {
                unavailable[index] = true;
                port.log(&format!(
                    "picker query failed session={:?} error={error}",
                    session
                ));
            }
        }
    }
    list.unavailable =
        sessions.unavailable + unavailable.into_iter().filter(|failed| *failed).count();
    list.rows.extend(tabs);
    list.rows.extend(panes);
    if *mode == PickerMode::Agents {
        list.rows
            .sort_by_key(|row| row.agent.as_ref().map(|agent| agent.state));
    }
    disambiguate_labels(&mut list.rows);
    Ok(list)
}

fn collect_views(
    port: &impl PickerPort,
    sessions: &[String],
    views: &[PickerView],
    deadline: Instant,
) -> Vec<(usize, PickerView, Result<Vec<Value>, String>)> {
    let jobs = sessions
        .iter()
        .enumerate()
        .flat_map(|(index, session)| views.iter().map(move |view| (index, session, *view)))
        .collect::<Vec<_>>();
    let next_job = AtomicUsize::new(0);
    let mut results = thread::scope(|scope| {
        let workers = (0..jobs.len().min(4))
            .map(|_| {
                scope.spawn(|| {
                    let mut results = Vec::new();
                    while let Some(&(index, session, view)) =
                        jobs.get(next_job.fetch_add(1, Ordering::Relaxed))
                    {
                        let now = Instant::now();
                        let result = if now < deadline {
                            // Release a worker before one unresponsive query consumes the pool's budget.
                            port.query_picker_view(
                                session,
                                view,
                                deadline.min(now + Duration::from_millis(200)),
                            )
                        } else {
                            Err("candidate collection timed out".to_string())
                        };
                        results.push((index, view, result));
                    }
                    results
                })
            })
            .collect::<Vec<_>>();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("picker worker panicked"))
            .collect::<Vec<_>>()
    });
    results.sort_by_key(|(index, _, _)| *index);
    results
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

pub fn target_from_selection(selection: &str) -> Result<String, String> {
    let fields = selection.split('\t').collect::<Vec<_>>();
    if fields.len() < 5 {
        return Err("invalid picker selection".to_string());
    }

    let kind = match fields[1] {
        "session" => TargetKind::Session,
        "tab" => TargetKind::Tab,
        "pane" => TargetKind::Pane,
        other => return Err(format!("unsupported picker target kind: {other}")),
    };
    let target = Target {
        kind,
        session: value_field(fields[2]),
        tab_id: id_field(fields[3])?,
        pane_id: id_field(fields[4])?,
        label: value_field(fields[0]),
    };

    if !target.valid() {
        return Err(format!(
            "invalid picker target: {}",
            target.validation_reason()
        ));
    }
    serde_json::to_string(&target).map_err(|err| err.to_string())
}

pub fn command(port: &impl PickerPort, command_id: &str) -> Result<u8, String> {
    let ok = match command_id {
        "new-pane" => port.run_zellij_action(PickerAction::NewPane),
        "new-pane-right" => port.run_zellij_action(PickerAction::NewPaneRight),
        "new-pane-down" => port.run_zellij_action(PickerAction::NewPaneDown),
        "toggle-fullscreen" => port.run_zellij_action(PickerAction::ToggleFullscreen),
        "toggle-floating-panes" => port.run_zellij_action(PickerAction::ToggleFloatingPanes),
        "previous-swap-layout" => port.run_zellij_action(PickerAction::PreviousSwapLayout),
        "next-swap-layout" => port.run_zellij_action(PickerAction::NextSwapLayout),
        "lock" => port.run_zellij_action(PickerAction::Lock),
        "detach" => port.run_zellij_action(PickerAction::Detach),
        "session-manager" => {
            let _ = port.record_current("session-manager");
            port.launch_session_manager()
        }
        _ => {
            port.log(&format!("unknown command command_id={command_id}"));
            return Ok(1);
        }
    };

    if ok {
        port.log(&format!("command executed command_id={command_id}"));
        return Ok(0);
    }

    port.log(&format!("command failed command_id={command_id}"));
    Ok(1)
}

pub fn run_command(port: &impl PickerPort, command_id: &str) -> Result<u8, String> {
    let helper_session = helper_session(port);
    let status = command(port, command_id);
    close_helper(port, helper_session);
    status
}

pub fn preview(
    port: &impl PickerPort,
    kind: &str,
    session: &str,
    tab_id: &str,
    pane_id: &str,
    command_id: &str,
    label: &str,
) -> String {
    match kind {
        "command" => command_preview(command_id, label),
        "pane" | "tab" | "agent-tab" | "session" if session.is_empty() || session == "-" => {
            preview_error("No session is associated with this candidate.")
        }
        "session" => format!("Session\n{}\n", session.escape_debug()),
        "tab" => tab_picker_preview(port, session, tab_id, label, None),
        "agent-tab" => {
            tab_picker_preview(port, session, tab_id, label, Some((pane_id, command_id)))
        }
        "pane" => pane_preview(port, session, tab_id, pane_id),
        "" => preview_error("Unsupported candidate type: unknown"),
        other => preview_error(&format!("Unsupported candidate type: {other}")),
    }
}

pub fn run(port: &impl PickerPort, mode: &str, preview_program: &str) -> Result<u8, String> {
    if mode == "--agents" {
        // The launching plugin manages the life of this helper.
        return run_inner(port, mode, preview_program);
    }
    let helper_session = helper_session(port);
    let status = run_inner(port, mode, preview_program);
    // NOTE: fzf preview child도 helper env를 상속한다. picker 본체가 끝난 뒤에만
    // close를 시도해야 preview 이동 중 floating helper를 닫는 race를 피한다.
    close_helper(port, helper_session);
    status
}

fn run_inner(port: &impl PickerPort, mode: &str, preview_program: &str) -> Result<u8, String> {
    let picker_mode = PickerMode::from_arg(mode);
    match picker_mode {
        PickerMode::Tabs => port.show_picker_loading("Loading tabs…"),
        PickerMode::Panes => port.show_picker_loading("Loading panes…"),
        PickerMode::Agents => port.show_picker_loading("Loading agent status…"),
        PickerMode::All => port.show_picker_loading("Loading sessions, tabs and panes…"),
        PickerMode::Commands | PickerMode::Sessions => {}
    }
    let list = match collect_candidates(port, &picker_mode) {
        Ok(list) => list,
        Err(error) => {
            port.log(&format!("picker could not load candidates: {error}"));
            port.show_picker_notice(&error);
            return Ok(1);
        }
    };
    if picker_mode == PickerMode::Agents {
        return run_agent_dashboard(port, list, preview_program);
    }
    if list.rows.is_empty() && list.unavailable == 0 {
        let message = match picker_mode {
            PickerMode::Tabs => "No tabs available.",
            PickerMode::Panes => "No terminal panes available.",
            _ => "No active sessions.",
        };
        port.show_picker_notice(message);
        return Ok(0);
    }
    let input = list
        .rows
        .iter()
        .map(|row| format!("{}\t{}\n", row.to_tsv(), list.instance(row)))
        .collect::<String>();
    let preview_command = format!(
        "ZELLIJ_NAV_PREVIEW_INSTANCE={{11}} {} --render-preview {{2}} {{s3}} {{4}} {{5}} {{6}} {{s8}}",
        shell_quote(preview_program)
    );
    let Some(selection) = port.select_candidate(&input, Some(&preview_command), &list.header())?
    else {
        port.log(&format!("picker cancelled mode={mode}"));
        return Ok(0);
    };
    if !input.lines().any(|row| row == selection) {
        port.log("picker selection did not match a displayed candidate");
        port.show_picker_notice("Could not verify the selection. Reopen the picker to refresh.");
        return Ok(1);
    }

    let fields = selection.split('\t').collect::<Vec<_>>();
    let kind = fields[1];
    if kind == "command" {
        return command(port, fields[5]);
    }
    if matches!(kind, "tab" | "pane") && Some(fields[2]) != list.origin.as_deref() {
        port.log("picker rejected cross-session tab or pane movement");
        port.show_picker_notice(
            "Could not switch this client to the selected tab or pane.\nUse Session Manager to open the session.",
        );
        return Ok(1);
    }

    let target_json = target_from_selection(&selection)?;
    let status = port.navigate(&target_json);
    log_navigation(port, status, &target_json);
    Ok(0)
}

fn run_agent_dashboard(
    port: &impl PickerPort,
    mut list: CandidateList,
    preview_program: &str,
) -> Result<u8, String> {
    let preview_command = format!(
        "ZELLIJ_NAV_PREVIEW_INSTANCE={{14}} {} --render-preview agent-tab {{s6}} {{7}} {{8}} {{s13}} {{s3}}",
        shell_quote(preview_program)
    );
    let mut query = None;
    let mut preferred: Option<(String, String, String)> = None;
    loop {
        let rows = agent_rows(&list);
        let mut input = agent_columns(["STATE", "AI", "SESSION", "TASK", "AGE"]);
        input.push('\n');
        for (row, _) in &rows {
            input.push_str(row);
            input.push('\n');
        }
        let preferred_row = preferred.as_ref().and_then(|(session, pane, instance)| {
            rows.iter().find_map(|(line, row)| {
                (row.session == *session && row.pane_id == *pane && list.instance(row) == instance)
                    .then_some(line.as_str())
            })
        });
        let selection = port.select_agent(
            &input,
            &preview_command,
            &list.agent_header(),
            query.as_deref(),
            preferred_row,
        )?;
        match selection {
            None => return Ok(0),
            Some(AgentChoice::Refresh {
                query: updated,
                row,
            }) => {
                preferred = row
                    .and_then(|row| rows.iter().find(|(line, _)| *line == row))
                    .map(|(_, row)| {
                        (
                            row.session.clone(),
                            row.pane_id.clone(),
                            list.instance(row).to_owned(),
                        )
                    });
                query = Some(updated);
                match collect_candidates(port, &PickerMode::Agents) {
                    Ok(updated) => list = updated,
                    Err(error) => port.show_picker_notice(&error),
                }
            }
            Some(AgentChoice::Open(selection)) => {
                return open_agent_selection(port, &rows, &selection);
            }
        }
    }
}

fn agent_rows(list: &CandidateList) -> Vec<(String, &Candidate)> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64);
    let agents: Vec<_> = list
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
                    list.instance(row),
                ),
                *row,
            )
        })
        .collect()
}

fn open_agent_selection(
    port: &impl PickerPort,
    rows: &[(String, &Candidate)],
    selection: &str,
) -> Result<u8, String> {
    let Some((_, row)) = rows.iter().find(|(line, _)| line == selection) else {
        port.show_picker_notice("Could not verify the selection. Reopen AGENTS to refresh.");
        return Ok(1);
    };
    let (Ok(tab_id), Ok(pane_id)) = (row.tab_id.parse(), row.pane_id.parse()) else {
        port.show_picker_notice("Could not verify the agent pane. Reopen AGENTS to refresh.");
        return Ok(1);
    };
    if let Err(error) = port.open_agent(&row.session, tab_id, pane_id) {
        port.show_picker_notice(&error);
        return Ok(1);
    }
    Ok(0)
}

fn helper_session(port: &impl PickerPort) -> Option<String> {
    if port.env_var("ZELLIJ_NAV_HELPER").as_deref() == Some("1") {
        return port
            .env_var("ZELLIJ_SESSION_NAME")
            .or_else(|| port.current_session());
    }
    if port.current_pane_is_floating() {
        port.log("picker helper inferred reason=legacy-floating-pane");
        return port.current_session();
    }
    None
}

fn close_helper(port: &impl PickerPort, session: Option<String>) {
    let Some(session) = session else {
        return;
    };
    let pane_id = port.env_var("ZELLIJ_PANE_ID").unwrap_or_default();
    let _ = port.close_helper(&session, &pane_id);
}

impl PickerMode {
    pub fn batch_name(&self) -> &'static str {
        match self {
            Self::Commands | Self::Sessions => "sessions",
            Self::Tabs => "tabs",
            Self::Panes => "panes",
            Self::Agents => "agents",
            Self::All => "all",
        }
    }

    fn from_arg(mode: &str) -> Self {
        match mode {
            "--commands" => Self::Commands,
            "--sessions" => Self::Sessions,
            "--tabs" => Self::Tabs,
            "--panes" => Self::Panes,
            "--agents" => Self::Agents,
            _ => Self::All,
        }
    }

    fn includes_commands(&self) -> bool {
        matches!(self, Self::Commands | Self::All)
    }

    fn includes_sessions(&self) -> bool {
        matches!(self, Self::Sessions | Self::All)
    }

    fn views(&self) -> &[PickerView] {
        match self {
            Self::Tabs => &[PickerView::Tabs],
            Self::Panes | Self::Agents => &[PickerView::Panes],
            Self::All => &[PickerView::Tabs, PickerView::Panes],
            _ => &[],
        }
    }
}

impl CandidateList {
    fn instance(&self, row: &Candidate) -> &str {
        self.instances.get(&row.session).map_or("-", String::as_str)
    }
    fn to_tsv(&self) -> String {
        self.rows.iter().map(|row| row.to_tsv() + "\n").collect()
    }

    fn header(&self) -> String {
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

    fn agent_header(&self) -> String {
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

fn command_candidates() -> Vec<Candidate> {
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

fn tab_picker_preview(
    port: &impl PickerPort,
    session: &str,
    tab_id: &str,
    title: &str,
    agent: Option<(&str, &str)>,
) -> String {
    let title = if title.is_empty() || title == "-" {
        tab_id
    } else {
        title
    };
    let mut label = format!("{} / {}", session.escape_debug(), title.escape_debug());
    let Some(snapshot) = tab_id
        .parse()
        .ok()
        .and_then(|id| port.tab_snapshot(session, id))
    else {
        return preview_error(&format!("Unable to capture tab {label}."));
    };
    let dimension = |name, default, max| {
        port.env_var(name)
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(default)
            .clamp(1, max)
    };
    let columns = dimension("FZF_PREVIEW_COLUMNS", 80, 512);
    let lines = dimension("FZF_PREVIEW_LINES", 24, 256);
    let selected = agent.and_then(|(pane_id, _)| pane_id.parse().ok());
    if let Some(id) = selected {
        label.push_str(&format!(" · #{id}"));
    }
    if let Some(branch) = agent.and_then(|(_, cwd)| port.picker_branch(cwd)) {
        label.push_str(&format!(" · branch: {}", branch.escape_debug()));
    }
    tab_preview::render(snapshot, &label, columns, lines, selected)
}

fn pane_preview(port: &impl PickerPort, session: &str, tab_id: &str, pane_id: &str) -> String {
    if pane_id.is_empty() || pane_id == "-" {
        return preview_error("No selectable terminal pane was found.");
    }
    let Some(frame) = port.dump_screen(session, pane_id) else {
        return preview_error(&format!(
            "Unable to capture pane {pane_id} from session {session}."
        ));
    };

    format!(
        "\u{1b}[H\u{1b}[2J{}{}",
        preview_header(port, session, tab_id, pane_id),
        frame
    )
}

fn command_preview(command_id: &str, label: &str) -> String {
    let command_id = if command_id.is_empty() {
        "-"
    } else {
        command_id
    };
    let label = if label.is_empty() { "Command" } else { label };

    format!(
        "\u{1b}[H\u{1b}[2J\u{1b}[1m{label}\u{1b}[0m\n\nAction ID: {command_id}\n\nPress Enter to execute this Zellij action.\n"
    )
}

fn preview_error(message: &str) -> String {
    format!("\u{1b}[H\u{1b}[2J\u{1b}[1mPreview unavailable\u{1b}[0m\n\n{message}\n")
}

fn preview_header(port: &impl PickerPort, session: &str, tab_id: &str, pane_id: &str) -> String {
    let columns = port
        .env_var("FZF_PREVIEW_COLUMNS")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(80);

    format!(
        "\u{1b}[2mtype=pane  session={session}  tab={tab_id}  pane={pane_id}\n\u{1b}[0m{}\n",
        "-".repeat(columns)
    )
}

fn session_candidates(sessions: &[String], current: Option<&str>) -> Vec<Candidate> {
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

fn tab_candidates(session: &str, tabs: Vec<Value>) -> Vec<Candidate> {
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

fn pane_candidates(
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

fn value_field(value: &str) -> String {
    if value == "-" {
        return String::new();
    }
    value.to_string()
}

fn id_field(value: &str) -> Result<Option<u32>, String> {
    if value == "-" || value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<u32>()
        .map(Some)
        .map_err(|err| err.to_string())
}

fn normalize_pane_id(value: String) -> String {
    value
        .strip_prefix("terminal_")
        .unwrap_or(&value)
        .to_string()
}

fn log_navigation(port: &impl PickerPort, status: u8, target_json: &str) {
    let target = serde_json::from_str::<Target>(target_json)
        .map(|target| target.summary())
        .unwrap_or_else(|_| r#"{"kind":"invalid"}"#.to_string());
    match status {
        0 => port.log(&format!("picker navigation completed target={target}")),
        3 => port.log(&format!("picker navigation no-op target={target}")),
        4 => port.log(&format!(
            "picker navigation partial status=history-commit-failed moved_to={target} previous_history_preserved=true"
        )),
        _ => port.log(&format!(
            "picker navigation failed status={status} target={target}"
        )),
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakePort;

    impl PickerPort for FakePort {
        fn current_session(&self) -> Option<String> {
            Some("current".to_string())
        }

        fn session_snapshot(
            &self,
            _mode: &PickerMode,
            _deadline: Instant,
        ) -> Result<SessionSnapshot, String> {
            Ok(SessionSnapshot {
                active: vec!["target".to_string(), "current".to_string()],
                current: Some("current".to_string()),
                unavailable: 0,
                views: None,
            })
        }

        fn query_picker_view(
            &self,
            _session: &str,
            view: PickerView,
            _deadline: Instant,
        ) -> Result<Vec<Value>, String> {
            let entries = match view {
                PickerView::Tabs => serde_json::json!([
                {"name": "work", "tab_id": 0},
                {"name": "ops", "tab_id": 1}
                ]),
                PickerView::Panes => serde_json::json!([
                {
                    "id": 1,
                    "tab_id": 0,
                    "tab_name": "work",
                    "title": "editor",
                    "pane_command": "nvim",
                    "pane_cwd": "/repo",
                    "is_selectable": true,
                    "is_plugin": false,
                    "exited": false
                },
                {
                    "id": 2,
                    "tab_id": 0,
                    "tab_name": "work",
                    "title": "plugin",
                    "is_selectable": true,
                    "is_plugin": true,
                    "exited": false
                },
                {
                    "id": 3,
                    "tab_id": 0,
                    "tab_name": "work",
                        "title": "helper",
                        "pane_command": "sh -lc exec zellij-pane-picker",
                        "is_floating": true,
                        "is_selectable": true,
                        "is_plugin": false,
                        "exited": false
                    },
                    {
                        "id": 4,
                        "tab_id": 0,
                        "tab_name": "work",
                        "title": "zellij-context notes",
                        "pane_command": "bash",
                    "is_floating": true,
                    "is_selectable": true,
                    "is_plugin": false,
                    "exited": false
                }
                ]),
            };
            Ok(entries.as_array().unwrap().clone())
        }

        fn env_var(&self, name: &str) -> Option<String> {
            (name == "ZELLIJ_PANE_ID").then(|| "1".to_string())
        }

        fn record_current(&self, _reason: &str) -> bool {
            true
        }

        fn run_zellij_action(&self, _action: PickerAction) -> bool {
            true
        }

        fn launch_session_manager(&self) -> bool {
            true
        }

        fn dump_screen(&self, session: &str, pane_id: &str) -> Option<String> {
            Some(format!("preview for {session}/{pane_id}\n"))
        }

        fn tab_snapshot(&self, _session: &str, _tab_id: u64) -> Option<TabSnapshot> {
            None
        }

        fn picker_branch(&self, _cwd: &str) -> Option<String> {
            None
        }

        fn select_candidate(
            &self,
            candidates: &str,
            _preview_command: Option<&str>,
            _header: &str,
        ) -> Result<Option<String>, String> {
            Ok(candidates
                .lines()
                .find(|row| row.starts_with("[SESSION] target\tsession\ttarget\t"))
                .map(str::to_owned))
        }

        fn select_agent(
            &self,
            _candidates: &str,
            _preview_command: &str,
            _header: &str,
            _query: Option<&str>,
            _preferred: Option<&str>,
        ) -> Result<Option<AgentChoice>, String> {
            unreachable!()
        }

        fn show_picker_loading(&self, _message: &str) {}

        fn show_picker_notice(&self, _message: &str) {}

        fn navigate(&self, _target_json: &str) -> u8 {
            0
        }

        fn open_agent(&self, _session: &str, _tab_id: u32, _pane_id: u32) -> Result<(), String> {
            unreachable!()
        }

        fn current_pane_is_floating(&self) -> bool {
            false
        }

        fn close_helper(&self, session: &str, pane_id: &str) -> u8 {
            self.log(&format!("close:{session}:{pane_id}"));
            0
        }

        fn log(&self, _message: &str) {}
    }

    #[test]
    fn session_candidates_mark_current_session() {
        let output = candidates(&FakePort, "--sessions").unwrap();

        assert!(output.contains("[SESSION] current *\tsession\tcurrent"));
        assert!(output.contains("[SESSION] target\tsession\ttarget"));
    }

    #[test]
    fn pane_candidates_skip_current_and_plugins() {
        let output = candidates(&FakePort, "--panes").unwrap();

        assert!(!output.contains("[PANE] current / work / editor"));
        assert!(output.contains("[PANE] target / work / editor\tpane\ttarget\t0\t1"));
        assert!(!output.contains("plugin"));
        assert!(!output.contains("/ helper"));
        assert!(output.contains("/ zellij-context notes"));
    }

    #[test]
    fn tab_candidates_show_sessions_even_when_tab_ids_and_names_repeat() {
        let output = candidates(&FakePort, "--tabs").unwrap();
        let local = output
            .find("[TAB] current / work\ttab\tcurrent\t0")
            .unwrap();
        let remote = output.find("[TAB] target / work\ttab\ttarget\t0").unwrap();
        assert!(local < remote);
    }

    #[test]
    fn selection_to_target_matches_navigation_contract() {
        let selection = "[SESSION] target\tsession\ttarget\t-\t-\t-\ttarget\ttarget\t-\t-";
        let target = target_from_selection(selection).unwrap();

        assert_eq!(
            target,
            r#"{"kind":"session","session":"target","tab_id":null,"pane_id":null,"label":"[SESSION] target"}"#
        );
    }

    #[test]
    fn command_executes_known_action_and_logs() {
        assert_eq!(command(&FakePort, "new-pane").unwrap(), 0);
        assert_eq!(command(&FakePort, "missing").unwrap(), 1);
    }

    #[test]
    fn preview_keeps_session_metadata_and_reports_a_missing_tab_snapshot() {
        let session = preview(&FakePort, "session", "current", "-", "-", "-", "current");
        let tab = preview(&FakePort, "tab", "current", "0", "-", "-", "work");

        assert_eq!(session, "Session\ncurrent\n");
        assert!(tab.contains("Preview unavailable"));
        assert!(tab.contains("current / work"));
    }

    #[test]
    fn preview_reads_the_selected_pane() {
        let output = preview(&FakePort, "pane", "current", "0", "1", "-", "editor");

        assert!(output.contains("type=pane  session=current  tab=0  pane=1"));
        assert!(output.contains("preview for current/1"));
    }

    #[test]
    fn run_selects_candidate_and_navigates() {
        assert_eq!(
            run(&FakePort, "--sessions", "zellij-pane-picker").unwrap(),
            0
        );
    }
}
