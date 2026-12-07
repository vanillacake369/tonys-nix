use crate::navigation;
use crate::picker_query;
use crate::process::run_status;
use crate::runtime::{selectable_terminal, Runtime};
use serde_json::Value;
use std::process::Command;

pub trait ContextTogglePort {
    fn env_var(&self, name: &str) -> Option<String>;
    fn current_session(&self) -> Option<String>;
    fn current_pane_is_floating(&self) -> bool;
    fn focus_underlying(&self) -> u8;
    fn toggle(&self) -> u8;
    fn close_helper(&self, session: &str, pane_id: &str) -> u8;
    fn log(&self, message: &str);
}

pub fn toggle_context(port: &impl ContextTogglePort) -> u8 {
    let mut is_helper = port.env_var("ZELLIJ_NAV_HELPER").as_deref() == Some("1");
    let focus_underlying = port.env_var("ZELLIJ_NAV_FOCUS_UNDERLYING").as_deref() == Some("1");

    if !is_helper && focus_underlying {
        is_helper = true;
        port.log("toggle helper inferred reason=legacy-focus-underlying-marker");
    }
    if !is_helper && port.current_pane_is_floating() {
        is_helper = true;
        port.log("toggle helper inferred reason=legacy-floating-pane");
    }

    let helper_session = is_helper.then(|| port.current_session()).flatten();
    if focus_underlying && port.focus_underlying() != 0 {
        port.log("toggle continuing with degraded current-context capture");
    }

    let status = port.toggle();
    if let Some(session) = helper_session {
        let pane_id = port.env_var("ZELLIJ_PANE_ID").unwrap_or_default();
        let _ = port.close_helper(&session, &pane_id);
    }

    status
}

pub trait HelperPort {
    fn current_session(&self) -> Option<String>;
    fn panes(&self, session: &str) -> Vec<Value>;
    fn focus_previous_pane(&self) -> bool;
    fn close_pane(&self, session: &str, pane_id: &str) -> bool;
    fn sleep_millis(&self, millis: u64);
    fn log(&self, message: &str);
}

pub fn focus_underlying(port: &impl HelperPort) -> Result<u8, String> {
    let Some(self_pane) = std::env::var("ZELLIJ_PANE_ID")
        .ok()
        .filter(|id| !id.is_empty())
    else {
        return Ok(0);
    };
    let Some(session) = port.current_session() else {
        return Err("missing current session".to_string());
    };
    let panes = port.panes(&session);

    if has_focused_terminal(&panes, &self_pane) {
        return Ok(0);
    }
    if !has_focused_self(&panes, &self_pane) {
        port.log(&format!(
            "underlying capture unavailable reason=helper-not-focused self_pane={self_pane}"
        ));
        return Ok(1);
    }
    if !port.focus_previous_pane() {
        port.log(&format!(
            "underlying capture failed action=focus-previous-pane self_pane={self_pane}"
        ));
        return Ok(1);
    }

    for _ in 0..5 {
        if has_focused_terminal(&port.panes(&session), &self_pane) {
            port.log(&format!(
                "underlying pane focused for capture self_pane={self_pane}"
            ));
            return Ok(0);
        }
        port.sleep_millis(50);
    }

    port.log(&format!(
        "underlying capture failed reason=no-focused-terminal self_pane={self_pane}"
    ));
    Ok(1)
}

pub fn close(port: &impl HelperPort, session: &str, pane_id: &str) -> Result<u8, String> {
    if session.is_empty() {
        port.log(&format!(
            "helper pane close skipped reason=missing-session pane={}",
            empty_as_unknown(pane_id)
        ));
        return Ok(0);
    }

    let Some(pane_number) = terminal_pane_number(pane_id) else {
        port.log(&format!(
            "helper pane close skipped reason=missing-pane-id session={session}"
        ));
        return Ok(0);
    };

    if !is_verified_helper(&port.panes(session), &pane_number) {
        port.log(&format!(
            "helper pane close skipped reason=not-helper-pane session={session} pane={pane_number}"
        ));
        return Ok(0);
    }

    let pane = format!("terminal_{pane_number}");
    port.log(&format!(
        "closing helper pane session={session} pane={pane}"
    ));
    if port.close_pane(session, &pane) {
        port.log(&format!("closed helper pane session={session} pane={pane}"));
        return Ok(0);
    }

    port.log(&format!(
        "helper pane close failed session={session} pane={pane}"
    ));
    Ok(1)
}

fn has_focused_terminal(panes: &[Value], self_pane: &str) -> bool {
    panes.iter().any(|pane| {
        pane.get("is_focused").and_then(Value::as_bool) == Some(true)
            && pane
                .get("id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string())
                .as_deref()
                != Some(self_pane)
            && selectable_terminal(pane)
    })
}

fn has_focused_self(panes: &[Value], self_pane: &str) -> bool {
    panes.iter().any(|pane| {
        pane.get("is_focused").and_then(Value::as_bool) == Some(true)
            && pane
                .get("id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string())
                == Some(self_pane.to_string())
    })
}

fn is_verified_helper(panes: &[Value], pane_number: &str) -> bool {
    panes.iter().any(|pane| {
        pane.get("id")
            .and_then(Value::as_u64)
            .map(|id| id.to_string())
            == Some(pane_number.to_string())
            && is_navigation_helper(pane, &["pane_command", "terminal_command", "title"])
    })
}

pub(crate) fn is_navigation_helper(pane: &Value, fields: &[&str]) -> bool {
    pane.get("is_floating").and_then(Value::as_bool) == Some(true)
        && pane.get("is_plugin").and_then(Value::as_bool) == Some(false)
        && fields
            .iter()
            .filter_map(|key| pane.get(*key).and_then(Value::as_str))
            .any(|text| {
                text.contains("zellij-pane-picker")
                    || text.contains("zellij-picker")
                    || text.contains("zellij-context")
            })
}

fn terminal_pane_number(pane_id: &str) -> Option<String> {
    let pane_id = pane_id.strip_prefix("terminal_").unwrap_or(pane_id);
    (!pane_id.is_empty() && pane_id.chars().all(|ch| ch.is_ascii_digit()))
        .then(|| pane_id.to_string())
}

fn empty_as_unknown(value: &str) -> &str {
    if value.is_empty() {
        return "unknown";
    }
    value
}

impl Runtime {
    pub(crate) fn current_pane_is_floating(&self) -> bool {
        let Some(self_pane) = std::env::var("ZELLIJ_PANE_ID").ok() else {
            return false;
        };
        self.visible_pane_state().iter().any(|pane| {
            pane.get("id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string())
                == Some(self_pane.clone())
                && pane.get("is_floating").and_then(Value::as_bool) == Some(true)
        })
    }
}

impl HelperPort for Runtime {
    fn current_session(&self) -> Option<String> {
        self.current_session()
    }

    fn panes(&self, session: &str) -> Vec<Value> {
        self.panes(session)
    }

    fn focus_previous_pane(&self) -> bool {
        run_status(Command::new("zellij").args(["action", "focus-previous-pane"]))
    }

    fn close_pane(&self, session: &str, pane_id: &str) -> bool {
        run_status(picker_query::session_action(session).args(["close-pane", "--pane-id", pane_id]))
    }

    fn sleep_millis(&self, millis: u64) {
        std::thread::sleep(std::time::Duration::from_millis(millis));
    }

    fn log(&self, message: &str) {
        Runtime::log(self, message);
    }
}

impl ContextTogglePort for Runtime {
    fn env_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn current_session(&self) -> Option<String> {
        self.current_session()
    }

    fn current_pane_is_floating(&self) -> bool {
        self.current_pane_is_floating()
    }

    fn focus_underlying(&self) -> u8 {
        focus_underlying(self).unwrap_or(1)
    }

    fn toggle(&self) -> u8 {
        navigation::toggle(self).unwrap_or(1)
    }

    fn close_helper(&self, session: &str, pane_id: &str) -> u8 {
        close(self, session, pane_id).unwrap_or(1)
    }

    fn log(&self, message: &str) {
        Runtime::log(self, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakePort {
        logs: RefCell<Vec<String>>,
    }

    impl HelperPort for FakePort {
        fn current_session(&self) -> Option<String> {
            Some("current".to_string())
        }

        fn panes(&self, _session: &str) -> Vec<Value> {
            serde_json::json!([
                {
                    "id": 42,
                    "is_focused": true,
                    "is_floating": true,
                    "is_plugin": false,
                    "is_selectable": true,
                    "exited": false,
                    "pane_command": "zellij-context-toggle"
                }
            ])
            .as_array()
            .unwrap()
            .clone()
        }

        fn focus_previous_pane(&self) -> bool {
            true
        }

        fn close_pane(&self, _session: &str, _pane_id: &str) -> bool {
            true
        }

        fn sleep_millis(&self, _millis: u64) {}

        fn log(&self, message: &str) {
            self.logs.borrow_mut().push(message.to_string());
        }
    }

    #[test]
    fn closes_only_verified_helper_pane() {
        let port = FakePort {
            logs: RefCell::new(Vec::new()),
        };

        close(&port, "current", "42").unwrap();

        assert!(port
            .logs
            .borrow()
            .contains(&"closed helper pane session=current pane=terminal_42".to_string()));
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    use std::cell::RefCell;

    struct FakePort {
        logs: RefCell<Vec<String>>,
        focus: u8,
    }

    impl ContextTogglePort for FakePort {
        fn env_var(&self, name: &str) -> Option<String> {
            match name {
                "ZELLIJ_NAV_FOCUS_UNDERLYING" => Some("1".to_string()),
                "ZELLIJ_PANE_ID" => Some("42".to_string()),
                _ => None,
            }
        }

        fn current_session(&self) -> Option<String> {
            Some("current".to_string())
        }

        fn current_pane_is_floating(&self) -> bool {
            false
        }

        fn focus_underlying(&self) -> u8 {
            self.focus
        }

        fn toggle(&self) -> u8 {
            0
        }

        fn close_helper(&self, session: &str, pane_id: &str) -> u8 {
            self.logs
                .borrow_mut()
                .push(format!("close:{session}:{pane_id}"));
            0
        }

        fn log(&self, message: &str) {
            self.logs.borrow_mut().push(message.to_string());
        }
    }

    #[test]
    fn focus_underlying_marker_sets_helper_and_closes_after_toggle() {
        let port = FakePort {
            logs: RefCell::new(Vec::new()),
            focus: 0,
        };

        assert_eq!(toggle_context(&port), 0);

        assert!(port
            .logs
            .borrow()
            .contains(&"toggle helper inferred reason=legacy-focus-underlying-marker".to_string()));
        assert!(port.logs.borrow().contains(&"close:current:42".to_string()));
    }
}
