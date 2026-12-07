use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use zellij_tile::prelude::*;

#[derive(Default)]
struct Notifier {
    command: String,
    backend: String,
    zellij: String,
    previous: HashMap<u32, Report>,
}

struct Report {
    app: String,
    state: String,
    title: String,
}

register_shared_plugin!(Notifier);

impl ZellijSharedPlugin for Notifier {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        let (Some(command), Some(backend)) =
            (configuration.get("command"), configuration.get("backend"))
        else {
            return;
        };
        self.command.clone_from(command);
        self.backend.clone_from(backend);
        self.zellij = configuration.get("zellij").cloned().unwrap_or_default();
        subscribe(&[EventType::CustomMessage, EventType::PaneClosed]);
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::RunCommands,
        ]);
    }

    fn update(&mut self, event: Event, _: EventContext) -> RenderResponse {
        match event {
            Event::CustomMessage(name, report) if name == "zellij-nav-root-report-v1" => {
                self.observe(&report)
            }
            Event::PaneClosed(PaneId::Terminal(id)) => {
                self.previous.remove(&id);
            }
            _ => {}
        }
        RenderResponse::Nothing
    }
}

impl Notifier {
    fn observe(&mut self, report: &str) {
        type RootReport = (
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            bool,
            bool,
        );
        let Ok((pane, app, state, title, muted, seen)) = serde_json::from_str::<RootReport>(report)
        else {
            return;
        };
        let Some(id) = pane
            .strip_prefix("terminal_")
            .and_then(|id| id.parse().ok())
        else {
            return;
        };
        let state = state.as_deref();
        if matches!(state, None | Some("idle")) {
            self.previous.remove(&id);
            return;
        }
        let (Some(app), Some(state @ ("working" | "done" | "blocked" | "error"))) =
            (app.as_deref(), state)
        else {
            return;
        };
        let title = field(title.as_deref().unwrap_or_default());
        let previous = self.previous.get(&id).filter(|entry| entry.app == app);
        let repeated = previous.is_some_and(|entry| entry.state == state);
        let title = if title.is_empty() {
            previous
                .filter(|entry| {
                    state != "working" || matches!(entry.state.as_str(), "working" | "blocked")
                })
                .map_or_else(String::new, |entry| entry.title.clone())
        } else {
            title
        };
        let payload = if state != "working" && !repeated && !muted && !seen {
            let pane_title = if title.is_empty() {
                get_pane_info(PaneId::Terminal(id))
                    .filter(|pane| pane.terminal_command.as_deref() != Some(pane.title.as_str()))
                    .map_or_else(String::new, |pane| field(&pane.title))
            } else {
                String::new()
            };
            Some(format!("{app}\t{state}\t{id}\t{title}\t{pane_title}"))
        } else {
            None
        };
        // Track muted states so unmuting cannot replay a previous completion.
        self.previous.insert(
            id,
            Report {
                app: app.to_owned(),
                state: state.to_owned(),
                title,
            },
        );
        let Some(payload) = payload else {
            return;
        };
        let mut env = BTreeMap::from([("ZELLIJ_NAV_NOTIFIER".to_owned(), self.backend.clone())]);
        if !self.zellij.is_empty() {
            env.insert("ZELLIJ_REAL_BINARY".to_owned(), self.zellij.clone());
        }
        run_command_with_env_variables_and_cwd(
            &[&self.command, "agent-notify", "native", &payload],
            env,
            PathBuf::from("."),
            BTreeMap::new(),
        );
    }
}

fn field(value: &str) -> String {
    value
        .chars()
        .take(256)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .trim()
        .to_owned()
}
