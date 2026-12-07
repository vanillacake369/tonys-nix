use std::collections::BTreeMap;

use zellij_tile::prelude::*;

#[derive(Default)]
struct NavSwitcher {
    pending_target: Option<BTreeMap<String, String>>,
    agent_picker: Option<AgentPicker>,
}

struct AgentPicker {
    instance: String,
    command: String,
    requested: bool,
    helper: Option<u32>,
    selected: Option<u32>,
}

register_plugin!(NavSwitcher);

impl ZellijPlugin for NavSwitcher {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        if configuration.contains_key("session") {
            self.pending_target = Some(configuration);
        } else if let (Some(instance), Some(command)) = (
            configuration.get("_zellij_id"),
            configuration.get("picker_command"),
        ) {
            self.agent_picker = Some(AgentPicker {
                instance: instance.clone(),
                command: command.clone(),
                requested: false,
                helper: None,
                selected: None,
            });
            subscribe(&[
                EventType::PermissionRequestResult,
                EventType::CommandPaneExited,
                EventType::PaneClosed,
            ]);
        }
    }

    fn update(&mut self, event: Event) -> bool {
        let Some(picker) = &mut self.agent_picker else {
            return false;
        };
        match event {
            Event::PermissionRequestResult(status) if std::mem::take(&mut picker.requested) => {
                match status {
                    PermissionStatus::Granted => picker.open(),
                    PermissionStatus::Denied => close_self(),
                }
            }
            Event::CommandPaneExited(id, status, _) if picker.helper == Some(id) => {
                picker.helper = None;
                close_terminal_pane(id);
                if let (Some(0), Some(pane)) = (status, picker.selected.take()) {
                    focus_terminal_pane(pane, true, false);
                }
                close_self();
            }
            Event::PaneClosed(PaneId::Terminal(id)) if picker.helper == Some(id) => close_self(),
            _ => {}
        }
        false
    }

    fn pipe(&mut self, pipe_message: PipeMessage) -> bool {
        if let Some(picker) = &mut self.agent_picker {
            picker.handle_pipe(pipe_message);
            return false;
        }
        if pipe_message.name != "zellij-nav-switch" {
            return false;
        }

        let result = switch_from_args(&pipe_message.args);
        if let PipeSource::Cli(pipe_id) = pipe_message.source {
            cli_pipe_output(&pipe_id, result);
            unblock_cli_pipe_input(&pipe_id);
        }

        false
    }

    fn render(&mut self, _rows: usize, _cols: usize) {
        if let Some(target) = self.pending_target.take() {
            switch_from_args(&target);
        }
    }
}

impl AgentPicker {
    fn handle_pipe(&mut self, message: PipeMessage) {
        match (message.name.as_str(), message.source) {
            ("zellij-nav-agent-picker", PipeSource::Keybind) => {
                self.requested = true;
                request_permission(&[
                    PermissionType::ChangeApplicationState,
                    PermissionType::ReadApplicationState,
                    PermissionType::ReadCliPipes,
                    PermissionType::RunCommands,
                ]);
            }
            // Zellij delivers a plugin's CLI pipe to all client instances. Only
            // the instance that launched the picker owns its reply and movement.
            ("zellij-nav-agent-open", PipeSource::Cli(pipe_id))
                if self.helper.is_some() && message.payload.is_some() =>
            {
                let result = match message
                    .payload
                    .as_deref()
                    .and_then(|value| self.target(value))
                {
                    Some(target) if self.selected.is_none() => {
                        self.selected = Some(target);
                        "ok:queued"
                    }
                    _ => "error:invalid-agent-target",
                };
                cli_pipe_output(&pipe_id, result);
                unblock_cli_pipe_input(&pipe_id);
            }
            _ => {}
        }
    }

    fn open(&mut self) {
        if self.helper.is_some() {
            return;
        }
        // The keybind launches a fresh instance for the client that pressed it.
        let command = CommandToRun::new_with_args(
            "/bin/sh",
            vec![
                "-c".to_owned(),
                format!(
                    "export ZELLIJ_NAV_HELPER=1 ZELLIJ_NAV_AGENT_PICKER_ID=\"$1\"\n{}",
                    self.command
                ),
                "zellij-nav-agents".to_owned(),
                self.instance.clone(),
            ],
        );
        let coordinates = FloatingPaneCoordinates::new(
            Some("5%".to_owned()),
            Some("7%".to_owned()),
            Some("90%".to_owned()),
            Some("85%".to_owned()),
            None,
            None,
        );
        if let Some(PaneId::Terminal(id)) =
            open_command_pane_floating(command, coordinates, BTreeMap::new())
        {
            self.helper = Some(id);
            rename_terminal_pane(id, "Agents");
            hide_self();
        } else {
            close_self();
        }
    }

    fn target(&self, value: &str) -> Option<u32> {
        let mut parts = value.split('\t');
        let helper = parts.next()?.parse::<u32>().ok()?;
        let pane = parts.next()?.parse::<u32>().ok()?;
        let origin = parts.next()?;
        let session = parts.next()?;
        if self.helper != Some(helper)
            || helper == pane
            || origin.is_empty()
            || origin != session
            || parts.next().is_some()
        {
            return None;
        }
        Some(pane)
    }
}

fn switch_from_args(args: &BTreeMap<String, String>) -> &'static str {
    let Some(session) = args.get("session").filter(|value| !value.is_empty()) else {
        return "error:missing-session";
    };

    match args.get("kind").map(String::as_str).unwrap_or("session") {
        "session" => {
            switch_session(Some(session));
            "ok:session"
        }
        "tab" => {
            let tab_position = parse_optional_usize(args.get("tab_id"));
            if tab_position.is_none() {
                return "error:missing-tab";
            }
            switch_session_with_focus(session, tab_position, None);
            "ok:tab"
        }
        "pane" => {
            let tab_position = parse_optional_usize(args.get("tab_id"));
            let pane_id = parse_optional_u32(args.get("pane_id"));
            if pane_id.is_none() {
                return "error:missing-pane";
            }
            switch_session_with_focus(session, tab_position, pane_id.map(|id| (id, false)));
            "ok:pane"
        }
        _ => "error:unknown-kind",
    }
}

fn parse_optional_usize(value: Option<&String>) -> Option<usize> {
    value
        .filter(|raw| !raw.is_empty() && raw.as_str() != "-")
        .and_then(|raw| raw.parse::<usize>().ok())
}

fn parse_optional_u32(value: Option<&String>) -> Option<u32> {
    value
        .filter(|raw| !raw.is_empty() && raw.as_str() != "-")
        .and_then(|raw| raw.parse::<u32>().ok())
}
