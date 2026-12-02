use crate::feature::picker::{PickerView, SessionSnapshot};
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::{net::UnixStream, process::CommandExt};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

pub(super) fn session_snapshot(deadline: Instant) -> Result<SessionSnapshot, String> {
    let mut command = Command::new("zellij");
    command
        .args(["list-sessions", "--no-formatting"])
        // The current marker suppresses the exited marker when both would match.
        .env_remove("ZELLIJ_SESSION_NAME");
    let output = capture(command, deadline, true).map_err(|error| error.to_string())?;
    if output.status.success() {
        let list = std::str::from_utf8(&output.stdout).map_err(|error| error.to_string())?;
        return parse_session_list(list);
    }
    if output.status.code() == Some(1)
        && output.stdout.is_empty()
        && String::from_utf8_lossy(&output.stderr).trim() == "No active zellij sessions found."
    {
        return Ok(SessionSnapshot {
            active: Vec::new(),
            current: None,
            unavailable: 0,
        });
    }
    Err("Zellij session list command failed".to_owned())
}

pub(super) fn parse_session_list(output: &str) -> Result<SessionSnapshot, String> {
    let mut snapshot = SessionSnapshot {
        active: Vec::new(),
        current: None,
        unavailable: 0,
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
    let mut command = session_action(session);
    match view {
        PickerView::Tabs => command.args(["list-tabs", "--json"]),
        PickerView::Panes => command.args(["list-panes", "--all", "--json"]),
    };
    let output = capture(command, deadline, true).map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("Zellij metadata query failed".to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

pub(super) fn session_action(session: &str) -> Command {
    let mut command = Command::new("zellij");
    if session.starts_with('-') {
        command.arg(format!("--session={session}"));
    } else {
        command.args(["--session", session]);
    }
    command.arg("action");
    command
}

pub(super) fn dump_pane_screen(session: &str, pane_id: &str) -> Option<String> {
    let mut command = session_action(session);
    command.args(["dump-screen", "--pane-id", pane_id, "--ansi"]);
    let deadline = Instant::now() + Duration::from_millis(300);
    // Keep the CLI in fzf's preview process group so changing selection can cancel it.
    let output = capture(command, deadline, false).ok()?;
    // Older CLI discovery can report a missing session on stderr and still exit successfully.
    (output.status.success() && output.stderr.is_empty())
        .then(|| String::from_utf8_lossy(&output.stdout).to_string())
}

fn capture(mut command: Command, deadline: Instant, own_process_group: bool) -> io::Result<Output> {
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
        loop {
            read_available(&mut stdout, &mut output, deadline)?;
            read_available(&mut stderr, &mut errors, deadline)?;
            if let Some(status) = child.try_wait()? {
                // Read any final writes made between the first reads and exit.
                read_available(&mut stdout, &mut output, deadline)?;
                read_available(&mut stderr, &mut errors, deadline)?;
                return Ok(Output {
                    status,
                    stdout: output,
                    stderr: errors,
                });
            }
            std::thread::sleep(
                deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(2)),
            );
        }
    })();
    if result.is_err() && !matches!(child.try_wait(), Ok(Some(_))) {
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
) -> io::Result<()> {
    let mut buffer = [0; 8192];
    loop {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match stream.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => output.extend_from_slice(&buffer[..count]),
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
        let error = capture(command, start + Duration::from_millis(30), true).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
