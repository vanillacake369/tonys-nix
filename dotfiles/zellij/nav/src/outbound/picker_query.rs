use crate::feature::picker::{PickerMode, PickerView, SessionSnapshot, SessionViews};
use crate::feature::tab_preview::{Pane, TabSnapshot};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::{net::UnixStream, process::CommandExt};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const TAB_CAPTURE_BYTES: usize = 8 * 1024 * 1024;

pub(super) fn branch(cwd: &str) -> Option<String> {
    if !Path::new(cwd).is_absolute() {
        return None;
    }
    let mut command = Command::new("git");
    command
        .args([
            "--no-optional-locks",
            "-C",
            cwd,
            "symbolic-ref",
            "--quiet",
            "--short",
            "HEAD",
        ])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR");
    let output = capture(
        command,
        Instant::now() + Duration::from_millis(50),
        false,
        4096,
    )
    .ok()?;
    let branch = std::str::from_utf8(&output.stdout)
        .ok()?
        .strip_suffix('\n')?;
    (output.status.success() && !branch.is_empty()).then(|| branch.to_owned())
}

pub(super) fn session_snapshot(
    mode: &PickerMode,
    deadline: Instant,
) -> Result<SessionSnapshot, String> {
    let mut command = Command::new("zellij");
    command
        .args(["list-sessions", "--no-formatting"])
        .env("ZELLIJ_NAV_PICKER_QUERY", mode.batch_name())
        // The current marker suppresses the exited marker when both would match.
        .env_remove("ZELLIJ_SESSION_NAME");
    let output = capture(command, deadline, true, usize::MAX).map_err(|error| error.to_string())?;
    if output.status.success() {
        let list = std::str::from_utf8(&output.stdout).map_err(|error| error.to_string())?;
        return parse_session_list(list).or_else(|_| parse_batch(list, mode));
    }
    if output.status.code() == Some(1)
        && output.stdout.is_empty()
        && String::from_utf8_lossy(&output.stderr).trim() == "No active zellij sessions found."
    {
        return Ok(SessionSnapshot {
            active: Vec::new(),
            current: None,
            unavailable: 0,
            views: None,
        });
    }
    Err("Zellij session list command failed".to_owned())
}

fn parse_batch(output: &str, mode: &PickerMode) -> Result<SessionSnapshot, String> {
    #[derive(Deserialize)]
    struct Batch {
        version: u8,
        sessions: Vec<BatchSession>,
        unavailable: usize,
    }
    #[derive(Deserialize)]
    struct BatchSession {
        name: String,
        #[serde(flatten)]
        views: SessionViews,
    }
    let malformed = || "Unrecognized Zellij picker batch response".to_owned();
    let batch: Batch = serde_json::from_str(output).map_err(|_| malformed())?;
    if batch.version != 1 {
        return Err(malformed());
    }
    let mut active = Vec::new();
    let mut views = HashMap::new();
    for session in batch.sessions {
        let has_tabs = session.views.tabs.is_some();
        let has_panes = session.views.panes.is_some();
        let valid_views = match mode {
            PickerMode::All => has_tabs || has_panes,
            PickerMode::Tabs => has_tabs && !has_panes,
            PickerMode::Panes | PickerMode::Agents => has_panes && !has_tabs,
            PickerMode::Commands | PickerMode::Sessions => !has_tabs && !has_panes,
        };
        if session.name.is_empty()
            || session.name == "-"
            || session.name.chars().any(char::is_control)
            || session.views.instance.as_deref().is_some_and(|instance| {
                instance.is_empty()
                    || !instance
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
            })
            || !valid_views
            || views.contains_key(&session.name)
        {
            return Err(malformed());
        }
        active.push(session.name.clone());
        views.insert(session.name, session.views);
    }
    Ok(SessionSnapshot {
        active,
        current: None,
        unavailable: batch.unavailable,
        views: Some(views),
    })
}

pub(super) fn parse_session_list(output: &str) -> Result<SessionSnapshot, String> {
    let mut snapshot = SessionSnapshot {
        active: Vec::new(),
        current: None,
        unavailable: 0,
        views: None,
    };
    let mut names = BTreeSet::new();
    let malformed = || "Unrecognized Zellij session list response".to_owned();
    for line in output.lines() {
        let (name, status) = parse_session_line(line).ok_or_else(malformed)?;
        if !names.insert(name) {
            return Err(malformed());
        }
        if status == SessionStatus::Exited {
            continue;
        }
        if name == "-" || name.chars().any(char::is_control) {
            // A raw control character or the empty-value sentinel cannot round-trip through TSV.
            snapshot.unavailable += 1;
            continue;
        }
        if status == SessionStatus::Current && snapshot.current.replace(name.to_owned()).is_some() {
            return Err(malformed());
        }
        snapshot.active.push(name.to_owned());
    }
    if names.is_empty() {
        return Err(malformed());
    }
    Ok(snapshot)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SessionStatus {
    Active,
    Current,
    Exited,
}

pub(super) fn parse_session_line(line: &str) -> Option<(&str, SessionStatus)> {
    // A session name can contain the timestamp delimiter.
    let (name, rest) = line.rsplit_once(" [Created ")?;
    let (age, status) = rest.split_once(" ago]")?;
    if name.is_empty()
        || age.is_empty()
        || !age.split_ascii_whitespace().all(|part| {
            part.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && part.as_bytes().last().is_some_and(u8::is_ascii_alphabetic)
        })
    {
        return None;
    }
    let status = match status {
        "" | " " => SessionStatus::Active,
        " (current)" => SessionStatus::Current,
        " (EXITED - attach to resurrect)" => SessionStatus::Exited,
        _ => return None,
    };
    Some((name, status))
}

pub(super) fn query_view(
    session: &str,
    view: PickerView,
    deadline: Instant,
) -> Result<Vec<Value>, String> {
    query_metadata(session, view, deadline, true)
}

fn query_metadata(
    session: &str,
    view: PickerView,
    deadline: Instant,
    own_process_group: bool,
) -> Result<Vec<Value>, String> {
    let mut command = session_action(session);
    match view {
        PickerView::Tabs => command.args(["list-tabs", "--json"]),
        PickerView::Panes => command.args(["list-panes", "--all", "--json"]),
    };
    let byte_limit = if own_process_group {
        usize::MAX
    } else {
        TAB_CAPTURE_BYTES
    };
    let output = capture(command, deadline, own_process_group, byte_limit)
        .map_err(|error| error.to_string())?;
    if !output.status.success() || (!own_process_group && !output.stderr.is_empty()) {
        return Err("Zellij metadata query failed".to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

pub(super) fn session_action(session: &str) -> Command {
    let mut command = session_command(session);
    command.arg("action");
    command
}

fn session_command(session: &str) -> Command {
    let mut command = Command::new("zellij");
    command.env("ZELLIJ_NAV_PICKER_EXACT", "1");
    if std::env::var("ZELLIJ_NAV_PREVIEW_INSTANCE").as_deref() == Ok("-") {
        command.env_remove("ZELLIJ_NAV_PREVIEW_INSTANCE");
    }
    if session.starts_with('-') {
        command.arg(format!("--session={session}"));
    } else {
        command.args(["--session", session]);
    }
    command
}

pub(super) fn dump_pane_screen(session: &str, pane_id: &str) -> Option<String> {
    let mut command = session_action(session);
    command.args(["dump-screen", "--pane-id", pane_id, "--ansi"]);
    let deadline = Instant::now() + Duration::from_millis(300);
    // Keep the CLI in fzf's preview process group so changing selection can cancel it.
    let output = capture(command, deadline, false, usize::MAX).ok()?;
    // Older CLI discovery can report a missing session on stderr and still exit successfully.
    (output.status.success() && output.stderr.is_empty())
        .then(|| String::from_utf8_lossy(&output.stdout).to_string())
}

pub(super) fn tab_snapshot(session: &str, tab_id: u64) -> Option<TabSnapshot> {
    let deadline = Instant::now() + Duration::from_millis(300);
    let helper = if std::env::var("ZELLIJ_NAV_HELPER").as_deref() == Ok("1")
        && std::env::var("ZELLIJ_SESSION_NAME").as_deref() == Ok(session)
    {
        std::env::var("ZELLIJ_PANE_ID").ok().and_then(|id| {
            id.strip_prefix("terminal_")
                .unwrap_or(&id)
                .parse::<u32>()
                .ok()
        })
    } else {
        None
    };
    // Stay in fzf's preview process group for both metadata and subscription.
    let entries = query_metadata(session, PickerView::Panes, deadline, false).ok()?;
    let mut panes: Vec<Pane> = entries
        .into_iter()
        .filter(|entry| entry.get("tab_id").and_then(Value::as_u64) == Some(tab_id))
        .filter(|entry| {
            !crate::feature::helper::is_navigation_helper(
                entry,
                &["pane_command", "terminal_command"],
            )
        })
        .filter_map(|entry| serde_json::from_value::<Pane>(entry).ok())
        .filter(|pane| {
            !pane.is_suppressed
                && !pane.is_collapsed
                && pane.has_area()
                && (pane.is_plugin || Some(pane.id) != helper)
        })
        .collect();
    if panes.iter().any(|pane| pane.is_floating) {
        let tabs = query_metadata(session, PickerView::Tabs, deadline, false).ok()?;
        let floating_visible = tabs
            .iter()
            .find(|tab| tab.get("tab_id").and_then(Value::as_u64) == Some(tab_id))?
            .get("are_floating_panes_visible")?
            .as_bool()?;
        if !floating_visible {
            panes.retain(|pane| !pane.is_floating);
        }
    }
    // A stacked pane may also carry the focused/fullscreen flag. The expanded pane has
    // the largest geometry; unselectable chrome stays outside the fullscreen area.
    if let Some(fullscreen) = panes
        .iter()
        .filter(|pane| pane.is_fullscreen)
        .max_by_key(|pane| (pane.is_floating, pane.area()))
        .map(|pane| (pane.is_floating, pane.key()))
    {
        let (floating, key) = fullscreen;
        panes.retain(|pane| {
            pane.key() == key
                || (!floating && pane.is_floating)
                || (!pane.is_floating && !pane.is_selectable)
        });
    }
    panes.sort_by_key(|pane| (pane.is_floating, pane.is_floating && pane.is_focused));
    let ids: BTreeSet<_> = panes
        .iter()
        .filter(|pane| pane.has_viewport())
        .map(Pane::key)
        .collect();
    if ids.is_empty() {
        return None;
    }

    #[derive(Deserialize)]
    struct PaneUpdate {
        event: String,
        pane_id: String,
        is_initial: bool,
        viewport: Vec<String>,
    }

    let mut viewports = HashMap::new();
    let mut command = session_command(session);
    command
        .args(["subscribe", "--format", "json", "--ansi", "--pane-id"])
        .args(&ids);
    let _ = capture_until(command, deadline, false, TAB_CAPTURE_BYTES, |output| {
        if let Some(last_line) = output.iter().rposition(|byte| *byte == b'\n') {
            for line in output
                .drain(..=last_line)
                .as_slice()
                .split(|byte| *byte == b'\n')
            {
                if let Ok(update) = serde_json::from_slice::<PaneUpdate>(line) {
                    if update.event == "pane_update"
                        && update.is_initial
                        && ids.contains(&update.pane_id)
                    {
                        viewports.entry(update.pane_id).or_insert(update.viewport);
                    }
                }
            }
        }
        viewports.len() == ids.len()
    });
    if viewports.is_empty() {
        return None;
    }
    // A plugin can reply with an empty viewport if the server has no rendered client grid.
    viewports.retain(|id, viewport| !viewport.is_empty() || !id.starts_with("plugin_"));
    Some(TabSnapshot { panes, viewports })
}

enum Capture {
    Exited(Output),
    Ready,
}

pub(super) fn capture(
    command: Command,
    deadline: Instant,
    own_process_group: bool,
    byte_limit: usize,
) -> io::Result<Output> {
    match capture_until(command, deadline, own_process_group, byte_limit, |_| false)? {
        Capture::Exited(output) => Ok(output),
        Capture::Ready => unreachable!("ordinary commands are read until exit"),
    }
}

fn capture_until(
    mut command: Command,
    deadline: Instant,
    own_process_group: bool,
    byte_limit: usize,
    mut ready: impl FnMut(&mut Vec<u8>) -> bool,
) -> io::Result<Capture> {
    let (mut stdout, child_stdout) = UnixStream::pair()?;
    let (mut stderr, child_stderr) = UnixStream::pair()?;
    stdout.set_nonblocking(true)?;
    stderr.set_nonblocking(true)?;
    if Instant::now() >= deadline {
        return Err(io::ErrorKind::TimedOut.into());
    }
    if own_process_group {
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(child_stdout)))
        .stderr(Stdio::from(OwnedFd::from(child_stderr)))
        .spawn()?;
    drop(command);

    let result = (|| {
        let mut output = Vec::new();
        let mut errors = Vec::new();
        let mut remaining = byte_limit;
        loop {
            let read_stdout = read_available(&mut stdout, &mut output, deadline, &mut remaining);
            if ready(&mut output) {
                return Ok(Capture::Ready);
            }
            read_stdout?;
            read_available(&mut stderr, &mut errors, deadline, &mut remaining)?;
            if let Some(status) = child.try_wait()? {
                // Read any final writes made between the first reads and exit.
                let read_stdout =
                    read_available(&mut stdout, &mut output, deadline, &mut remaining);
                if ready(&mut output) {
                    return Ok(Capture::Ready);
                }
                read_stdout?;
                read_available(&mut stderr, &mut errors, deadline, &mut remaining)?;
                return Ok(Capture::Exited(Output {
                    status,
                    stdout: output,
                    stderr: errors,
                }));
            }
            std::thread::sleep(
                deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(2)),
            );
        }
    })();
    if !matches!(result, Ok(Capture::Exited(_))) && !matches!(child.try_wait(), Ok(Some(_))) {
        if own_process_group {
            // Metadata queries own their groups, including command wrappers and their workers.
            let _ = Command::new("kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn read_available(
    stream: &mut UnixStream,
    output: &mut Vec<u8>,
    deadline: Instant,
    remaining: &mut usize,
) -> io::Result<()> {
    let mut buffer = [0; 8192];
    loop {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match stream.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => {
                *remaining = remaining
                    .checked_sub(count)
                    .ok_or(io::ErrorKind::InvalidData)?;
                output.extend_from_slice(&buffer[..count]);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_keeps_one_view_of_a_partial_session_and_checks_the_preview_instance() {
        let output = r#"{"version":1,"sessions":[{"name":"work","tabs":[],"panes":null,"instance":"1-2-3-4"}],"unavailable":1}"#;
        let snapshot = parse_batch(output, &PickerMode::All).unwrap();
        assert_eq!(snapshot.unavailable, 1);
        assert_eq!(snapshot.active, ["work"]);
        let views = snapshot.views.unwrap();
        assert_eq!(views["work"].instance.as_deref(), Some("1-2-3-4"));
        assert!(views["work"].tabs.is_some() && views["work"].panes.is_none());
        assert!(parse_batch(&output.replace("1-2-3-4", "malformed"), &PickerMode::All).is_err());
    }

    #[test]
    fn session_list_preserves_names_and_checks_status_after_the_timestamp() {
        let output = concat!(
            "  웹 작업 EXITED  [Created 1month 3s ago] \n",
            "ops [Created 2s ago] (current) [Created 1s ago] (current)\n",
            "old [Created 4s ago] (EXITED - attach to resurrect)\n",
        );
        let snapshot = parse_session_list(output).unwrap();
        assert_eq!(
            snapshot.active,
            ["  웹 작업 EXITED ", "ops [Created 2s ago] (current)"]
        );
        assert_eq!(
            snapshot.current.as_deref(),
            Some("ops [Created 2s ago] (current)")
        );
    }

    #[test]
    fn session_list_rejects_an_ambiguous_multiline_name() {
        assert!(parse_session_list("first\nsecond [Created 1s ago] \n").is_err());
    }

    #[test]
    fn a_name_that_cannot_be_encoded_does_not_hide_healthy_sessions() {
        let snapshot = parse_session_list(
            "- [Created 1s ago] \nother\tname [Created 2s ago] \nnormal [Created 3s ago] \n",
        )
        .unwrap();
        assert_eq!(snapshot.active, ["normal"]);
        assert_eq!(snapshot.unavailable, 2);
    }

    #[test]
    fn query_deadline_does_not_wait_for_wrapper_children() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 10 & wait"]);
        let start = Instant::now();
        let error =
            capture(command, start + Duration::from_millis(30), true, usize::MAX).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn stream_returns_after_first_frame_and_reaps_a_running_subscriber() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "echo \"$$\"; exec sleep 10"]);
        let mut pid = None;
        let deadline = Instant::now() + Duration::from_secs(1);
        let result = capture_until(command, deadline, false, 100, |output| {
            pid = std::str::from_utf8(output)
                .ok()
                .and_then(|output| output.strip_suffix('\n'))
                .and_then(|output| output.parse::<u32>().ok());
            pid.is_some()
        })
        .unwrap();
        assert!(matches!(result, Capture::Ready));
        let status = Command::new("kill")
            .args(["-0", &pid.unwrap().to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
    }
}
