use super::process::run_status;
use super::{current_pane_is_floating, picker_query, selectable_terminal, Runtime};
use crate::feature::picker::{
    AgentChoice, PickerAction, PickerMode, PickerPort, PickerView, SessionSnapshot,
};
use crate::feature::tab_preview::TabSnapshot;
use serde_json::Value;
use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

impl PickerPort for Runtime {
    fn current_session(&self) -> Option<String> {
        self.current_session()
    }

    fn session_snapshot(
        &self,
        mode: &PickerMode,
        deadline: Instant,
    ) -> Result<SessionSnapshot, String> {
        picker_query::session_snapshot(mode, deadline)
    }

    fn query_picker_view(
        &self,
        session: &str,
        view: PickerView,
        deadline: Instant,
    ) -> Result<Vec<Value>, String> {
        picker_query::query_view(session, view, deadline)
    }

    fn show_picker_loading(&self, message: &str) {
        if io::stderr().is_terminal() {
            eprintln!("{message}");
        }
    }

    fn show_picker_notice(&self, message: &str) {
        if io::stderr().is_terminal() {
            let header = format!("{message}\n\nEnter / Esc  Close");
            let dismissed = Command::new("fzf")
                .env_remove("FZF_DEFAULT_OPTS")
                .env_remove("FZF_DEFAULT_OPTS_FILE")
                .args([
                    "--no-input",
                    "--info=hidden",
                    "--bind=enter:abort,esc:abort",
                    "--header",
                    &header,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|status| status.code() == Some(130));
            if dismissed {
                return;
            }
        }
        eprintln!("{message}");
    }

    fn env_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn record_current(&self, reason: &str) -> bool {
        crate::feature::record_current::run(self, reason).is_ok()
    }

    fn run_zellij_action(&self, action: PickerAction) -> bool {
        match action {
            PickerAction::NewPane => {
                run_status(Command::new("zellij").args(["action", "new-pane"]))
            }
            PickerAction::NewPaneRight => run_status(Command::new("zellij").args([
                "action",
                "new-pane",
                "--direction",
                "right",
            ])),
            PickerAction::NewPaneDown => run_status(Command::new("zellij").args([
                "action",
                "new-pane",
                "--direction",
                "down",
            ])),
            PickerAction::ToggleFullscreen => {
                run_status(Command::new("zellij").args(["action", "toggle-fullscreen"]))
            }
            PickerAction::ToggleFloatingPanes => {
                run_status(Command::new("zellij").args(["action", "toggle-floating-panes"]))
            }
            PickerAction::PreviousSwapLayout => {
                run_status(Command::new("zellij").args(["action", "previous-swap-layout"]))
            }
            PickerAction::NextSwapLayout => {
                run_status(Command::new("zellij").args(["action", "next-swap-layout"]))
            }
            PickerAction::Lock => {
                run_status(Command::new("zellij").args(["action", "switch-mode", "locked"]))
            }
            PickerAction::Detach => run_status(Command::new("zellij").args(["action", "detach"])),
        }
    }

    fn launch_session_manager(&self) -> bool {
        run_status(Command::new("zellij").args([
            "action",
            "launch-or-focus-plugin",
            "--floating",
            "--move-to-focused-tab",
            "session-manager",
        ]))
    }

    fn dump_screen(&self, session: &str, pane_id: &str) -> Option<String> {
        picker_query::dump_pane_screen(session, pane_id)
    }

    fn tab_snapshot(&self, session: &str, tab_id: u64) -> Option<TabSnapshot> {
        picker_query::tab_snapshot(session, tab_id)
    }

    fn picker_branch(&self, cwd: &str) -> Option<String> {
        picker_query::branch(cwd)
    }

    fn select_candidate(
        &self,
        candidates: &str,
        preview_command: Option<&str>,
        header: &str,
    ) -> Result<Option<String>, String> {
        let mut fzf = Command::new("fzf");
        fzf.arg(format!("--delimiter={}", '\t'))
            .args(["--with-nth=1", "--header", header]);
        if let Some(preview_command) = preview_command {
            fzf.args(["--prompt=zellij> "])
                .arg(format!("--preview={preview_command}"))
                .arg(concat!(
                    "--preview-window=right,50%,border-left,noinfo,wrap,",
                    "<50(down,50%,border-top,noinfo,wrap)"
                ))
                .args(["--bind=ctrl-/:toggle-preview"]);
        } else {
            fzf.env_remove("FZF_DEFAULT_OPTS")
                .env_remove("FZF_DEFAULT_OPTS_FILE")
                .args(["--prompt=Agent status > ", "--layout=reverse"]);
        }
        select_fzf(&mut fzf, candidates, false)
    }

    fn select_agent(
        &self,
        candidates: &str,
        preview_command: &str,
        header: &str,
        query: Option<&str>,
        preferred: Option<&str>,
    ) -> Result<Option<AgentChoice>, String> {
        let mut fzf = agent_search_command();
        fzf.args([
            "--sync",
            "--layout=reverse",
            "--header-first",
            "--no-hscroll",
            "--ellipsis=",
            "--prompt=",
            "--ghost=Search agents…",
            "--info=inline-right",
            "--no-separator",
            "--pointer=›",
            "--marker= ",
            "--list-border=bottom",
            "--list-label-pos=0:bottom",
            "--footer-border=none",
            "--preview-label= Tab Preview ",
            "--preview-window=right,42%,border-rounded,noinfo,<48(down,43%,border-top,noinfo)",
            "--bind=enter:accept-non-empty,esc:abort",
            "--bind=tab:toggle-preview,ctrl-/:toggle-preview",
            "--print-query",
            "--expect=ctrl-r",
            "--header",
            header,
            "--preview",
            preview_command,
        ]);
        if query.is_some_and(|query| !query.is_empty()) {
            fzf.args([
                "--prompt=/ ",
                "--footer=↵ Open   ↑/↓ Move   Tab Preview   Ctrl-R Refresh   Esc Close",
            ]);
        } else {
            fzf.args([
                "--bind=j:down,k:up",
                "--bind=/:unbind(j,k,/)+change-prompt(/ )+change-footer(↵ Open   ↑/↓ Move   Tab Preview   Ctrl-R Refresh   Esc Close)",
                "--footer=↵ Open   j/k Move   / Find   Tab Preview   Ctrl-R Refresh   Esc Close",
            ]);
        }
        if candidates.lines().nth(1).is_some() {
            fzf.arg("--bind=change:change-list-label(),zero:change-list-label( No matches )");
        } else {
            fzf.arg("--bind=enter:ignore");
        }
        if let Some(query) = query {
            fzf.arg(format!("--query={query}"));
            if let Some(preferred) = preferred {
                let mut filter = agent_search_command();
                filter.arg(format!("--filter={query}"));
                if let Some(position) = select_fzf(&mut filter, candidates, false)?
                    .and_then(|lines| lines.lines().position(|line| line == preferred))
                {
                    fzf.arg(format!("--bind=start:pos({})", position + 1));
                }
            }
        }
        Ok(select_fzf(&mut fzf, candidates, true)?.and_then(|result| {
            let mut lines = result.splitn(3, '\n');
            let first = lines.next()?;
            match (lines.next(), lines.next()) {
                (Some("ctrl-r"), row) => Some(AgentChoice::Refresh {
                    query: first.to_owned(),
                    row: row.map(str::to_owned),
                }),
                (Some(""), Some(row)) => Some(AgentChoice::Open(row.to_owned())),
                _ => None,
            }
        }))
    }

    fn navigate(&self, target_json: &str) -> u8 {
        crate::feature::navigate::run(self, target_json).unwrap_or(1)
    }

    fn open_agent(&self, session: &str, tab_id: u32, pane_id: u32) -> Result<(), String> {
        let reopen = || "Could not open the agent pane. Reopen AGENTS with Alt+a → s.".to_owned();
        let instance = std::env::var("ZELLIJ_NAV_AGENT_PICKER_ID").map_err(|_| reopen())?;
        let origin = std::env::var("ZELLIJ_SESSION_NAME").map_err(|_| reopen())?;
        if session != origin {
            return Err("Use Session Manager to open that session, then reopen AGENTS.".to_owned());
        }
        let helper = std::env::var("ZELLIJ_PANE_ID")
            .ok()
            .and_then(|value| {
                value
                    .strip_prefix("terminal_")
                    .unwrap_or(&value)
                    .parse::<u32>()
                    .ok()
            })
            .ok_or_else(reopen)?;

        let deadline = Instant::now() + Duration::from_millis(300);
        let panes = picker_query::query_view(session, PickerView::Panes, deadline);
        if !panes.is_ok_and(|panes| {
            panes.iter().any(|pane| {
                selectable_terminal(pane)
                    && pane["id"].as_u64() == Some(u64::from(pane_id))
                    && pane["tab_id"].as_u64() == Some(u64::from(tab_id))
            })
        }) {
            return Err("Agent pane changed or closed. Reopen AGENTS to refresh.".to_owned());
        }

        let mut command = picker_query::session_action(&origin);
        command.args([
            "pipe",
            "--name",
            "zellij-nav-agent-open",
            "--plugin",
            "nav-agents",
            "--plugin-configuration",
            &format!("_zellij_id={instance}"),
            "--",
            &format!("{helper}\t{pane_id}\t{origin}\t{session}"),
        ]);
        let output =
            picker_query::capture(command, Instant::now() + Duration::from_secs(1), true, 4096)
                .map_err(|_| reopen())?;
        match output.stdout.trim_ascii() {
            b"ok:queued" if output.status.success() => Ok(()),
            _ => Err(reopen()),
        }
    }

    fn current_pane_is_floating(&self) -> bool {
        current_pane_is_floating(self)
    }

    fn close_helper(&self, session: &str, pane_id: &str) -> u8 {
        crate::feature::helper::close(self, session, pane_id).unwrap_or(1)
    }

    fn log(&self, message: &str) {
        Runtime::log(self, message);
    }
}

fn select_fzf(
    command: &mut Command,
    candidates: &str,
    keep_no_match_output: bool,
) -> Result<Option<String>, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    let write_result = child
        .stdin
        .as_mut()
        .map(|stdin| stdin.write_all(candidates.as_bytes()));
    let output = child.wait_with_output().map_err(|err| err.to_string())?;
    let no_match = output.status.code() == Some(1);
    if output.status.code() == Some(130) || (no_match && !keep_no_match_output) {
        return Ok(None);
    }
    if !(output.status.success() || no_match) {
        return Err(format!("Zellij picker exited with {}", output.status));
    }
    if let Some(Err(error)) = write_result {
        if error.kind() != io::ErrorKind::BrokenPipe {
            return Err(error.to_string());
        }
    }
    let selection = String::from_utf8(output.stdout).map_err(|err| err.to_string())?;
    let selection = selection.trim_end_matches(['\r', '\n']).to_owned();
    Ok((!selection.is_empty()).then_some(selection))
}

fn agent_search_command() -> Command {
    let mut fzf = Command::new("fzf");
    fzf.env_remove("FZF_DEFAULT_OPTS")
        .env_remove("FZF_DEFAULT_OPTS_FILE")
        .arg(format!("--delimiter={}", '\t'))
        .args(["--header-lines=1", "--with-nth=1,2"]);
    fzf
}
