use std::fs;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
use std::os::unix::{net::UnixStream, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandOutput {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

pub(super) fn run_output(command: &mut Command) -> String {
    command
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .unwrap_or_default()
}

pub(super) fn run_status(command: &mut Command) -> bool {
    command
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(super) fn run_capture(command: &mut Command) -> Result<String, String> {
    run_launch(command).map_err(|failure| failure.output)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchFailure {
    pub status: u8,
    pub output: String,
}

pub(super) fn run_launch(command: &mut Command) -> Result<String, LaunchFailure> {
    let output = command.output().map_err(|err| LaunchFailure {
        status: 1,
        output: err.to_string(),
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    if output.status.success() {
        return Ok(combined);
    }

    Err(LaunchFailure {
        status: output.status.code().unwrap_or(1) as u8,
        output: combined,
    })
}

pub(super) fn with_wezterm_socket(command: &mut Command) {
    let current_socket = std::env::var("WEZTERM_UNIX_SOCKET").ok();
    if current_socket.as_deref().map(is_socket) == Some(true) {
        return;
    }

    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let default_socket = std::env::var("ZELLIJ_NAV_WEZTERM_DEFAULT_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from(home).join(".local/share"))
                .join("wezterm/default-org.wezfurlong.wezterm")
        });

    if is_socket(&default_socket) {
        command.env("WEZTERM_UNIX_SOCKET", default_socket);
    }
}

#[cfg(unix)]
pub(super) fn is_socket(path: impl AsRef<Path>) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.file_type().is_socket())
        .unwrap_or(false)
}

#[cfg(not(unix))]
pub(super) fn is_socket(_path: impl AsRef<Path>) -> bool {
    false
}

pub(super) fn command_available(command: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg("command -v \"$ZELLIJ_NAV_COMMAND_CHECK\" >/dev/null 2>&1")
        .env("ZELLIJ_NAV_COMMAND_CHECK", command)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(super) fn process_exists(pid: u32) -> bool {
    Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(super) enum Capture {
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

pub(super) fn capture_until(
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

pub(super) fn compact_output(output: &str) -> String {
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn non_empty_or_placeholder(value: &str) -> &str {
    if value.is_empty() {
        return "<empty>";
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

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
