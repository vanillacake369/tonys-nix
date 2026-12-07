use crate::agent_status::{displayed_task, notification_provider};
use crate::{
    process::{capture, with_wezterm_socket},
    runtime::Runtime,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const MAX_HOOK_BYTES: usize = 1024 * 1024;
const RECENT_TURNS: usize = 128;
const TURN_BYTES: usize = 18;
// GUI callbacks do not inherit the Zellij server's environment. Restore only
// the settings used to find the same session namespace and client config.
const SESSION_ENV: &[&str] = &[
    "TMPDIR",
    "XDG_RUNTIME_DIR",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "ZELLIJ_SOCKET_DIR",
    "ZELLIJ_CONFIG_DIR",
    "ZELLIJ_CONFIG_FILE",
];

#[derive(Deserialize)]
struct CodexHook<'a> {
    #[serde(rename = "type")]
    event: &'a str,
    #[serde(rename = "thread-id")]
    thread: &'a str,
    #[serde(rename = "turn-id")]
    turn: &'a str,
}

#[derive(Deserialize)]
struct CodexPrompt<'a> {
    hook_event_name: &'a str,
    session_id: &'a str,
    turn_id: &'a str,
}

#[derive(Serialize, Deserialize)]
struct NoticeTarget {
    session: String,
    instance: String,
    zellij: PathBuf,
    wezterm: PathBuf,
    wezterm_socket: Option<String>,
    session_env: BTreeMap<String, String>,
}

enum NoticeOrigin {
    Native,
    Command,
}

impl Runtime {
    pub fn agent_notify(&self, action: &str, payload: Option<&str>) -> Result<u8, String> {
        if action == "open" {
            let target: NoticeTarget = payload
                .and_then(|value| serde_json::from_str(value).ok())
                .ok_or("Invalid Zellij notification target.")?;
            return target.open();
        }
        let Some(session) = std::env::var("ZELLIJ_SESSION_NAME")
            .ok()
            .filter(|session| !session.is_empty())
        else {
            return if action == "test" {
                Err("Run this test inside the Zellij session you already use.".to_owned())
            } else {
                Ok(0)
            };
        };
        match action {
            "codex-prompt" => {
                let mut input = String::new();
                if io::stdin()
                    .take(MAX_HOOK_BYTES as u64 + 1)
                    .read_to_string(&mut input)
                    .is_ok()
                {
                    if let Some(turn) = codex_prompt(&input) {
                        let _ = self.remember_turn(turn, None);
                    }
                }
            }
            "codex" => {
                if let Some(turn) = payload.and_then(codex_turn) {
                    let _ = self.remember_turn(turn, Some(&session));
                }
            }
            "native" => {
                if let Some((provider, state, pane, task)) = payload.and_then(native_notice) {
                    if provider == "Codex"
                        && state == "Turn complete"
                        && std::env::var("ZELLIJ_NAV_CODEX_NOTIFY").as_deref() == Ok("hook")
                    {
                        return Ok(0);
                    }
                    send(
                        &format!("{provider} · {state}"),
                        Some(&task),
                        &session,
                        Some(pane),
                        NoticeOrigin::Native,
                    )
                    .map_err(|_| "Could not deliver a local desktop notification.".to_owned())?;
                }
            }
            "test" => send(
                "Zellij agent notification test",
                None,
                &session,
                None,
                NoticeOrigin::Command,
            )
            .map_err(|_| "Could not deliver a local desktop notification.".to_owned())?,
            _ => return Err("Usage: zellij-nav agent-notify <codex-prompt|codex|test>".to_string()),
        }
        Ok(0)
    }

    fn remember_turn(&self, turn: u64, session: Option<&str>) -> io::Result<()> {
        fs::create_dir_all(&self.state_dir)?;
        let guard = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.state_dir.join(".completion.lock"))?;
        guard.lock()?;
        let path = self.state_dir.join("completion-turns");
        let mut recent = Vec::new();
        match File::open(&path) {
            Ok(file) => file
                .take((RECENT_TURNS * TURN_BYTES) as u64)
                .read_to_end(&mut recent)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => 0,
            Err(err) => return Err(err),
        };
        let key = format!("{turn:016x}");
        let known = recent
            .split(|&b| b == b'\n')
            .find(|line| line.get(1..) == Some(key.as_bytes()));
        let status = match (session, known.and_then(|line| line.first())) {
            (None, None) => 'p',
            (Some(session), Some(b'p')) => {
                let pane = std::env::var("ZELLIJ_PANE_ID")
                    .ok()
                    .and_then(|id| id.parse().ok());
                send(
                    "Codex · Turn complete",
                    Some("—"),
                    session,
                    pane,
                    NoticeOrigin::Command,
                )?;
                'd'
            }
            _ => return Ok(()),
        };
        let tmp = self.state_dir.join(".completion-turns.tmp");
        let mut file = File::create(&tmp)?;
        let lines = recent
            .split(|&b| b == b'\n')
            .rev()
            .filter(|line| line.len() + 1 == TURN_BYTES && line.get(1..) != Some(key.as_bytes()))
            .take(RECENT_TURNS - 1)
            .collect::<Vec<_>>();
        for line in lines.into_iter().rev() {
            file.write_all(line)?;
            file.write_all(b"\n")?;
        }
        writeln!(file, "{status}{key}")?;
        fs::rename(tmp, path)
    }
}

impl NoticeTarget {
    fn capture(session: &str, origin: NoticeOrigin) -> Option<Self> {
        if !attachable_name(session) {
            return None;
        }
        let zellij =
            managed_script("zellij").or_else(|| executable("ZELLIJ_REAL_BINARY", "zellij"))?;
        let instance = match origin {
            NoticeOrigin::Native => std::env::var("ZELLIJ_NAV_EMITTER_INSTANCE").ok()?,
            NoticeOrigin::Command => session_instance(&zellij, session)?,
        };
        if !valid_instance(&instance) {
            return None;
        }
        Some(Self {
            session: session.to_owned(),
            instance,
            zellij,
            wezterm: executable("ZELLIJ_NAV_WEZTERM", "wezterm").or_else(|| {
                let app = Path::new("/Applications/WezTerm.app/Contents/MacOS/wezterm");
                app.is_file().then(|| app.to_owned())
            })?,
            wezterm_socket: std::env::var("WEZTERM_UNIX_SOCKET").ok(),
            session_env: SESSION_ENV
                .iter()
                .filter_map(|&key| std::env::var(key).ok().map(|value| (key.to_owned(), value)))
                .collect(),
        })
    }

    fn zellij_command(&self) -> Command {
        let mut command = Command::new(&self.zellij);
        for key in SESSION_ENV {
            match self.session_env.get(*key) {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            };
        }
        command
            .env_remove("ZELLIJ")
            .env_remove("ZELLIJ_SESSION_NAME")
            .env_remove("ZELLIJ_PANE_ID");
        command
    }

    fn open(&self) -> Result<u8, String> {
        if !attachable_name(&self.session)
            || !valid_instance(&self.instance)
            || !self.zellij.is_absolute()
            || !self.wezterm.is_absolute()
        {
            return Err("Invalid Zellij notification target.".to_owned());
        }
        let mut clients: Vec<WezTermClient> = self.wezterm_list("list-clients")?;
        clients.sort_by_key(|client| client.idle_time);
        let client = clients
            .into_iter()
            .find(|client| client.focused_pane_id.is_some())
            .ok_or("No existing WezTerm terminal has focus.")?;
        let panes: Vec<WezTermPane> = self.wezterm_list("list")?;
        let tty = panes
            .into_iter()
            .find(|pane| Some(pane.pane_id) == client.focused_pane_id)
            .and_then(|pane| pane.tty_name)
            .ok_or("The focused WezTerm pane has no local terminal.")?;

        let mut command = self.zellij_command();
        command
            .args(["action", "switch-wezterm-client", "--tty"])
            .arg(tty)
            .arg(format!("--session={}", self.session))
            .arg(format!("--instance={}", self.instance));
        let output = capture(command, Instant::now() + Duration::from_secs(3), true, 4096)
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            let error = error.trim();
            return Err(if error.is_empty() {
                "Could not switch the existing Zellij client.".to_owned()
            } else {
                error.to_owned()
            });
        }
        if cfg!(target_os = "macos") {
            activate_wezterm(client.pid);
        }
        Ok(0)
    }

    fn wezterm_list<T: serde::de::DeserializeOwned>(&self, subcommand: &str) -> Result<T, String> {
        let mut command = Command::new(&self.wezterm);
        if let Some(socket) = self
            .wezterm_socket
            .as_deref()
            .filter(|socket| crate::process::is_socket(socket))
        {
            command.env("WEZTERM_UNIX_SOCKET", socket);
        } else {
            with_wezterm_socket(&mut command);
        }
        command.args(["cli", "--no-auto-start", subcommand, "--format", "json"]);
        let output = capture(
            command,
            Instant::now() + Duration::from_secs(2),
            true,
            1024 * 1024,
        )
        .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err("Could not query the running WezTerm instance.".to_owned());
        }
        serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
    }
}

#[derive(Deserialize)]
struct WezTermClient {
    pid: u32,
    idle_time: Duration,
    focused_pane_id: Option<u32>,
}

#[derive(Deserialize)]
struct WezTermPane {
    pane_id: u32,
    tty_name: Option<PathBuf>,
}

fn activate_wezterm(pid: u32) {
    // macOS can activate an existing PID without a launch or reopen event.
    let mut command = Command::new("/usr/bin/osascript");
    command.args([
        "-l",
        "JavaScript",
        "-e",
        &format!(
            r#"
        ObjC.import("AppKit");
        const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier({pid});
        if (!app.isNil() && ObjC.unwrap(app.bundleIdentifier) === "com.github.wez.wezterm") {{
            app.activateWithOptions($.NSApplicationActivateIgnoringOtherApps);
        }}
    "#
        ),
    ]);
    let _ = capture(command, Instant::now() + Duration::from_secs(2), true, 4096);
}

fn attachable_name(session: &str) -> bool {
    !session.is_empty() && !session.contains('/') && !session.chars().any(char::is_control)
}

fn session_instance(zellij: &Path, session: &str) -> Option<String> {
    let mut command = Command::new(zellij);
    command
        .args(["list-sessions", "--no-formatting"])
        .env("ZELLIJ_NAV_SESSION_INSTANCE", session);
    let output = capture(
        command,
        Instant::now() + Duration::from_millis(500),
        true,
        512,
    )
    .ok()?;
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

fn valid_instance(instance: &str) -> bool {
    instance.split('-').count() == 4
        && instance.split('-').all(|part| {
            !part.is_empty()
                && part.len() <= 16
                && part.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn managed_script(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("HOME")?)
        .join(".config/zellij/scripts")
        .join(name);
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn executable(variable: &str, name: &str) -> Option<PathBuf> {
    let program = std::env::var_os(variable).unwrap_or_else(|| name.into());
    let path = Path::new(&program);
    if path.components().count() > 1 {
        return path
            .is_file()
            .then(|| fs::canonicalize(path).ok())
            .flatten();
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(path))
        .find(|path| path.is_file())
        .and_then(|path| fs::canonicalize(path).ok())
}

fn codex_turn(payload: &str) -> Option<u64> {
    if payload.len() > MAX_HOOK_BYTES {
        return None;
    }
    let hook: CodexHook<'_> = serde_json::from_str(payload).ok()?;
    if hook.event != "agent-turn-complete" {
        return None;
    }
    turn_key(hook.thread, hook.turn)
}

fn codex_prompt(payload: &str) -> Option<u64> {
    if payload.len() > MAX_HOOK_BYTES {
        return None;
    }
    let hook: CodexPrompt<'_> = serde_json::from_str(payload).ok()?;
    if hook.hook_event_name != "UserPromptSubmit" {
        return None;
    }
    turn_key(hook.session_id, hook.turn_id)
}

fn turn_key(thread: &str, turn: &str) -> Option<u64> {
    if thread.is_empty() || turn.is_empty() {
        return None;
    }
    let mut key = DefaultHasher::new();
    (thread, turn).hash(&mut key);
    Some(key.finish())
}

fn native_notice(payload: &str) -> Option<(&'static str, &'static str, u32, String)> {
    let mut fields = payload.split('\t');
    let provider = notification_provider(fields.next()?)?;
    let state = match fields.next()? {
        "done" => "Turn complete",
        "blocked" => "Needs input",
        "error" => "Failed",
        _ => return None,
    };
    let pane = fields.next()?.parse().ok()?;
    let task = match fields.next() {
        Some(title) => displayed_task(title, fields.next()?, ""),
        None => "—", // Accept events from a notifier WASM already running in a session.
    };
    fields
        .next()
        .is_none()
        .then(|| (provider, state, pane, clean(task, 120)))
}

fn clean(text: &str, max_chars: usize) -> String {
    let plain: String = text
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let mut chars = plain
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect::<Vec<_>>();
    if chars.len() > max_chars {
        chars.truncate(max_chars - 1);
        chars.push('…');
    }
    chars.into_iter().collect()
}

fn shell_word(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn send(
    title: &str,
    task: Option<&str>,
    session: &str,
    pane: Option<u32>,
    origin: NoticeOrigin,
) -> io::Result<()> {
    let backend = std::env::var_os("ZELLIJ_NAV_NOTIFIER").unwrap_or_else(|| {
        if cfg!(target_os = "macos") {
            "terminal-notifier"
        } else {
            "notify-send"
        }
        .into()
    });
    let mut command = Command::new(backend);
    let mut message = format!("Zellij session · {}", clean(session, 100));
    if let Some(pane) = pane {
        message.push_str(&format!(" · pane {pane}"));
    }
    if cfg!(target_os = "macos") {
        command.args(["-title", title, "-message", &message]);
        if let Some(task) = task {
            command.args(["-subtitle", &format!("Task · {task}")]);
        }
        if let Some(pane) = pane {
            let mut key = DefaultHasher::new();
            (std::env::var_os("ZELLIJ_SOCKET_DIR"), session, pane).hash(&mut key);
            command.args(["-group", &format!("zellij-agent-{:016x}", key.finish())]);
        }
        if let Some((executable, target)) = std::env::current_exe().ok().and_then(|executable| {
            let target = serde_json::to_string(&NoticeTarget::capture(session, origin)?).ok()?;
            Some((executable, target))
        }) {
            if let Some(executable) = executable.to_str() {
                let callback = format!(
                    "{} agent-notify open {}",
                    shell_word(executable),
                    shell_word(&target)
                );
                command.args(["-execute", &callback]);
            }
        }
    } else {
        if let Some(task) = task {
            message = format!("Task · {task}\n{message}");
        }
        command.args(["--app-name=Zellij", "--", title, &message]);
    }
    let output = capture(command, Instant::now() + Duration::from_secs(2), true, 4096)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other("desktop notifier failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_notice_limits_delivery_to_known_providers_and_terminal_states() {
        assert_eq!(
            native_notice("Claude Code\tblocked\t4"),
            Some(("Claude Code", "Needs input", 4, "—".into()))
        );
        assert_eq!(
            native_notice("Codex\tdone\t7\t빌드\n 검증\tignored"),
            Some(("Codex", "Turn complete", 7, "빌드 검증".into()))
        );
        assert_eq!(
            native_notice("Codex\tdone\t7\t\tClaude Code"),
            Some(("Codex", "Turn complete", 7, "—".into()))
        );
        assert_eq!(native_notice("shell\tdone\t0"), None);
        assert_eq!(native_notice("Codex\tworking\t0"), None);
        assert_eq!(native_notice("Codex\tdone\t1\tprivate"), None);
    }

    #[test]
    fn accepts_codex_turns_by_id_and_ignores_other_events() {
        let payload = r#"{"type":"agent-turn-complete","thread-id":"one","turn-id":"turn","input-messages":["private"]}"#;
        let turn = codex_turn(payload).unwrap();
        assert_eq!(
            codex_prompt(
                r#"{"hook_event_name":"UserPromptSubmit","session_id":"one","turn_id":"turn","prompt":"private"}"#
            ),
            Some(turn)
        );
        assert_eq!(
            codex_turn(&payload.replace("private", "different")),
            Some(turn)
        );
        assert_ne!(
            codex_turn(&payload.replace("\"one\"", "\"two\"")),
            Some(turn)
        );
        assert_eq!(
            codex_turn(&payload.replace("agent-turn-complete", "error")),
            None
        );
    }
}
