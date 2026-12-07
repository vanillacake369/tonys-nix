use crate::target::{Target, TargetKind};
use serde_json::Value;

const MOVED: u8 = 0;
const FAILED: u8 = 1;
const NOOP: u8 = 3;
const COMMIT_FAILED: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyResult {
    Moved,
    SessionMissing,
    Noop,
    Failed,
}

pub trait NavigationPort {
    type Lock;

    fn acquire_lock(&self) -> Result<Self::Lock, String>;
    fn previous(&self) -> Result<Option<Target>, String>;
    fn current_target(&self) -> Option<Target>;
    fn target_is_current(&self, target: &Target) -> bool;
    fn apply(&self, target: &Target) -> ApplyResult;
    fn save_previous(&self, target: &Target) -> Result<(), String>;
    fn clear_previous(&self, reason: &str);
    fn log(&self, message: &str);
}

pub fn toggle(port: &impl NavigationPort) -> Result<u8, String> {
    let Ok(_lock) = port.acquire_lock() else {
        return Ok(MOVED);
    };

    let Some(target) = port.previous()? else {
        port.log("toggle no-op reason=no-previous-target");
        return Ok(MOVED);
    };

    let Some(current) = port.current_target() else {
        port.log("toggle no-op reason=current-target-unavailable");
        return Ok(MOVED);
    };

    if port.target_is_current(&target) {
        port.clear_previous("target-equals-current");
        port.log("toggle no-op reason=target-equals-current");
        return Ok(MOVED);
    }

    let status = port.apply(&target);

    if status == ApplyResult::Moved {
        return commit_swap(port, &current);
    }

    if status == ApplyResult::SessionMissing {
        port.clear_previous("session-missing");
        port.log(&format!(
            "toggle no-op reason=session-missing target={}",
            target.summary()
        ));
        return Ok(MOVED);
    }

    let reason = if status == ApplyResult::Noop {
        "no-movement"
    } else {
        "focus-failed"
    };
    port.log(&format!(
        "toggle no-op reason={reason} target={}",
        target.summary()
    ));
    Ok(FAILED)
}

fn commit_swap(port: &impl NavigationPort, current: &Target) -> Result<u8, String> {
    if port.save_previous(current).is_ok() {
        port.log("toggle swapped previous-target");
        return Ok(MOVED);
    }

    port.log(&format!(
        "toggle partial reason=commit-failed movement=completed return_target_not_committed={} previous_history_preserved=true",
        current.summary()
    ));
    Ok(COMMIT_FAILED)
}

pub fn navigate(port: &impl NavigationPort, target_json: &str) -> u8 {
    let Ok(_lock) = port.acquire_lock() else {
        return FAILED;
    };

    let Some(current) = port.current_target() else {
        port.log("navigation transaction aborted reason=current-target-unavailable");
        return FAILED;
    };

    let target = match parse_target(target_json) {
        Ok(target) => target,
        Err(reason) => {
            port.log(&format!(
                "navigation transaction aborted reason=invalid-target target_reason={reason}"
            ));
            return FAILED;
        }
    };

    if port.target_is_current(&target) {
        port.log(&format!(
            "navigation transaction aborted reason=target-equals-current target={}",
            target.summary()
        ));
        return NOOP;
    }

    match port.apply(&target) {
        ApplyResult::Moved => commit_previous(port, &current, &target),
        ApplyResult::Noop => {
            port.log(&format!(
                "navigation transaction aborted reason=no-op target={}",
                target.summary()
            ));
            NOOP
        }
        ApplyResult::SessionMissing | ApplyResult::Failed => {
            port.log(&format!(
                "navigation transaction aborted reason=focus-failed target={}",
                target.summary()
            ));
            FAILED
        }
    }
}

fn commit_previous(port: &impl NavigationPort, current: &Target, target: &Target) -> u8 {
    if port.save_previous(current).is_ok() {
        port.log(&format!(
            "navigation transaction committed previous={} target={}",
            current.summary(),
            target.summary()
        ));
        return MOVED;
    }

    port.log(&format!(
        "navigation transaction partial reason=commit-failed movement=completed target={} return_target_not_committed={} previous_history_preserved=true",
        target.summary(),
        current.summary()
    ));
    COMMIT_FAILED
}

fn parse_target(target_json: &str) -> Result<Target, String> {
    let value = serde_json::from_str::<Value>(target_json)
        .map_err(|err| format!("invalid-json error={err}"))?;

    if value
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|kind| TargetKind::parse(kind).is_none())
    {
        return Err("unsupported-kind".to_string());
    }

    let target: Target =
        serde_json::from_value(value).map_err(|err| format!("invalid-json error={err}"))?;
    if let Some(reason) = target.validation_error() {
        return Err(reason.to_string());
    }
    Ok(target)
}

pub fn record_current(port: &impl NavigationPort, reason: &str) {
    let Ok(_lock) = port.acquire_lock() else {
        return;
    };

    let Some(current) = port.current_target() else {
        port.log(&format!(
            "could not capture current target before external navigation reason={reason}"
        ));
        return;
    };

    if port.save_previous(&current).is_ok() {
        port.log(&format!(
            "session-manager best-effort state capture reason={reason} target={}",
            current.summary()
        ));
        return;
    }

    port.log(&format!(
        "session-manager best-effort state capture failed reason={reason} target={} previous_history_preserved=true",
        current.summary()
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakePort {
        previous: Option<Target>,
        current: Option<Target>,
        is_current: bool,
        apply: ApplyResult,
        lock_ok: bool,
        commit_ok: bool,
        saved: RefCell<Vec<Target>>,
        cleared: RefCell<Vec<String>>,
        logs: RefCell<Vec<String>>,
    }

    impl Default for FakePort {
        fn default() -> Self {
            Self {
                previous: None,
                current: Some(target("current")),
                is_current: false,
                apply: ApplyResult::Moved,
                lock_ok: true,
                commit_ok: true,
                saved: RefCell::default(),
                cleared: RefCell::default(),
                logs: RefCell::default(),
            }
        }
    }

    impl NavigationPort for FakePort {
        type Lock = ();

        fn acquire_lock(&self) -> Result<(), String> {
            if self.lock_ok {
                return Ok(());
            }
            Err("locked".to_string())
        }

        fn previous(&self) -> Result<Option<Target>, String> {
            Ok(self.previous.clone())
        }

        fn current_target(&self) -> Option<Target> {
            self.current.clone()
        }

        fn target_is_current(&self, _target: &Target) -> bool {
            self.is_current
        }

        fn apply(&self, _target: &Target) -> ApplyResult {
            self.apply
        }

        fn save_previous(&self, target: &Target) -> Result<(), String> {
            if !self.commit_ok {
                return Err("commit failed".to_string());
            }
            self.saved.borrow_mut().push(target.clone());
            Ok(())
        }

        fn clear_previous(&self, reason: &str) {
            self.cleared.borrow_mut().push(reason.to_string());
        }

        fn log(&self, message: &str) {
            self.logs.borrow_mut().push(message.to_string());
        }
    }

    fn target(session: &str) -> Target {
        Target {
            kind: TargetKind::Session,
            session: session.to_string(),
            tab_id: None,
            pane_id: None,
            label: session.to_string(),
        }
    }

    fn pane_target(session: &str) -> Target {
        Target {
            kind: TargetKind::Pane,
            session: session.to_string(),
            tab_id: Some(0),
            pane_id: Some(7),
            label: session.to_string(),
        }
    }

    #[test]
    fn moved_navigation_commits_origin_after_apply() {
        let port = FakePort::default();

        let json = serde_json::to_string(&target("target")).unwrap();
        assert_eq!(navigate(&port, &json), MOVED);
        assert_eq!(port.saved.borrow().as_slice(), &[target("current")]);
    }

    #[test]
    fn failed_navigation_preserves_history() {
        let port = FakePort {
            apply: ApplyResult::Failed,
            ..FakePort::default()
        };

        let json = serde_json::to_string(&target("target")).unwrap();
        assert_eq!(navigate(&port, &json), FAILED);
        assert!(port.saved.borrow().is_empty());
    }

    #[test]
    fn already_current_does_not_commit_origin() {
        let port = FakePort {
            is_current: true,
            ..FakePort::default()
        };

        let json = serde_json::to_string(&target("target")).unwrap();
        assert_eq!(navigate(&port, &json), NOOP);
        assert!(port.saved.borrow().is_empty());
    }

    #[test]
    fn commit_failure_reports_partial_without_overwriting_history() {
        let port = FakePort {
            commit_ok: false,
            ..FakePort::default()
        };

        let json = serde_json::to_string(&target("target")).unwrap();
        assert_eq!(navigate(&port, &json), COMMIT_FAILED);
        assert!(port.saved.borrow().is_empty());
    }

    #[test]
    fn invalid_target_is_checked_after_origin_capture() {
        let port = FakePort {
            current: None,
            ..FakePort::default()
        };

        assert_eq!(navigate(&port, "{}"), FAILED);
        assert_eq!(
            port.logs.borrow().as_slice(),
            &["navigation transaction aborted reason=current-target-unavailable"]
        );
    }

    #[test]
    fn unsupported_kind_has_bash_compatible_reason() {
        let port = FakePort::default();

        assert_eq!(
            navigate(&port, r#"{"kind":"workspace","session":"x"}"#),
            FAILED
        );
        assert_eq!(
            port.logs.borrow().as_slice(),
            &[
                "navigation transaction aborted reason=invalid-target target_reason=unsupported-kind"
            ]
        );
    }

    #[test]
    fn moved_swap_commits_current_after_apply() {
        let port = FakePort {
            previous: Some(target("target")),
            ..FakePort::default()
        };

        assert_eq!(toggle(&port).unwrap(), MOVED);
        assert_eq!(port.saved.borrow().as_slice(), &[target("current")]);
        assert!(port.cleared.borrow().is_empty());
    }

    #[test]
    fn failed_apply_preserves_previous_history() {
        let port = FakePort {
            previous: Some(target("target")),
            apply: ApplyResult::Failed,
            ..FakePort::default()
        };

        assert_eq!(toggle(&port).unwrap(), FAILED);
        assert!(port.saved.borrow().is_empty());
        assert!(port.cleared.borrow().is_empty());
    }

    #[test]
    fn session_missing_clears_previous() {
        let port = FakePort {
            previous: Some(target("target")),
            apply: ApplyResult::SessionMissing,
            ..FakePort::default()
        };

        assert_eq!(toggle(&port).unwrap(), MOVED);
        assert_eq!(port.cleared.borrow().as_slice(), &["session-missing"]);
    }

    #[test]
    fn records_current_target_for_external_navigation() {
        let port = FakePort {
            current: Some(pane_target("current")),
            ..FakePort::default()
        };

        record_current(&port, "session-manager");
        assert_eq!(port.saved.borrow().as_slice(), &[pane_target("current")]);
        assert!(port.logs.borrow()[0].contains("best-effort state capture"));
    }

    #[test]
    fn missing_current_is_best_effort_noop() {
        let port = FakePort {
            current: None,
            ..FakePort::default()
        };

        record_current(&port, "session-manager");
        assert!(port.saved.borrow().is_empty());
        assert!(port.logs.borrow()[0].contains("could not capture current target"));
    }

    #[test]
    fn save_failure_preserves_previous_history() {
        let port = FakePort {
            current: Some(pane_target("current")),
            commit_ok: false,
            ..FakePort::default()
        };

        record_current(&port, "session-manager");
        assert!(port.saved.borrow().is_empty());
        assert!(port.logs.borrow()[0].contains("previous_history_preserved=true"));
    }

    #[test]
    fn lock_failure_is_best_effort_noop() {
        let port = FakePort {
            current: Some(pane_target("current")),
            lock_ok: false,
            ..FakePort::default()
        };

        record_current(&port, "session-manager");
        assert!(port.saved.borrow().is_empty());
        assert!(port.logs.borrow().is_empty());
    }
}
