use serde::Serialize;
use std::collections::VecDeque;
use zbus::blocking::{Connection, Proxy};
use zvariant::OwnedObjectPath;

#[derive(Debug, Clone, Serialize)]
pub struct FocusInfo {
    pub is_text_field: bool,
    pub is_terminal: bool,
    pub role: String,
    pub app_name: String,
    pub a11y_available: bool,
}

impl FocusInfo {
    pub fn unavailable() -> Self {
        Self {
            is_text_field: false,
            is_terminal: false,
            role: "unknown".to_string(),
            app_name: String::new(),
            a11y_available: false,
        }
    }
}

/// AT-SPI2 state bit indices (from atspi-constants.h):
/// STATE_EDITABLE = 8, STATE_FOCUSED = 12
const STATE_EDITABLE: u32 = 8;
const STATE_FOCUSED: u32 = 12;

fn is_text_role(role: &str) -> bool {
    matches!(
        role,
        "text"
            | "entry"
            | "password text"
            | "document text"
            | "document web"
            | "document email"
            | "document presentation"
            | "document spreadsheet"
            | "paragraph"
            | "combo box"
            | "autocomplete"
            | "spin button"
    )
}

fn is_terminal_role(role: &str) -> bool {
    role == "terminal"
}

fn is_terminal_app(app_name: &str) -> bool {
    let lower = app_name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "ptyxis"
            | "gnome-terminal"
            | "gnome-terminal-server"
            | "konsole"
            | "alacritty"
            | "kitty"
            | "wezterm"
            | "wezterm-gui"
            | "xfce4-terminal"
            | "tilix"
            | "foot"
            | "terminator"
            | "warp"
            | "ghostty"
            | "xterm"
    )
}

fn has_state(states: &[u32], bit: u32) -> bool {
    let idx = (bit / 32) as usize;
    let mask = 1u32 << (bit % 32);
    states.get(idx).map(|w| (w & mask) != 0).unwrap_or(false)
}

/// Get the AT-SPI2 bus address from the session DBus.
fn get_a11y_address() -> Option<String> {
    let conn = Connection::session().ok()?;
    let proxy = Proxy::new(
        &conn,
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.a11y.Bus",
    )
    .ok()?;
    proxy.call::<_, _, String>("GetAddress", &()).ok()
}

/// Query AT-SPI2 for the currently focused accessible object.
/// Walks the active window's children (bounded BFS) so it works on GNOME Wayland
/// across GTK4, GTK3, Electron, Chrome, Firefox, LibreOffice, VS Code, and terminals!
pub fn check_focused_element(allow_terminals: bool) -> FocusInfo {
    let Some(addr) = get_a11y_address() else {
        return FocusInfo::unavailable();
    };
    let Ok(conn) = zbus::blocking::connection::Builder::address(addr.as_str())
        .and_then(|b| b.build())
    else {
        return FocusInfo::unavailable();
    };

    let Ok(desktop) = Proxy::new(
        &conn,
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/accessible/root",
        "org.a11y.atspi.Accessible",
    ) else {
        return FocusInfo::unavailable();
    };

    let Ok(apps): Result<Vec<(String, OwnedObjectPath)>, _> = desktop.call("GetChildren", &()) else {
        return FocusInfo::unavailable();
    };

    // Find active application/window
    for (app_bus, app_path) in apps {
        let Ok(app_proxy) = Proxy::new(
            &conn,
            app_bus.as_str(),
            app_path.as_str(),
            "org.a11y.atspi.Accessible",
        ) else {
            continue;
        };
        let app_name: String = app_proxy.get_property("Name").unwrap_or_default();
        if app_name.eq_ignore_ascii_case("voxora")
            || app_name.eq_ignore_ascii_case("voxora_ui.py")
            || app_name.eq_ignore_ascii_case("voxora-engine")
            || app_name.eq_ignore_ascii_case("gnome-shell")
        {
            continue;
        }
        let Ok(windows): Result<Vec<(String, OwnedObjectPath)>, _> =
            app_proxy.call("GetChildren", &())
        else {
            continue;
        };

        for (win_bus, win_path) in windows {
            let Ok(win_proxy) = Proxy::new(
                &conn,
                win_bus.as_str(),
                win_path.as_str(),
                "org.a11y.atspi.Accessible",
            ) else {
                continue;
            };
            let win_states: Vec<u32> = win_proxy.call("GetState", &()).unwrap_or_default();
            // STATE_ACTIVE = 1
            if !has_state(&win_states, 1) {
                continue;
            }

            // Fast path: recognize known terminal apps directly (e.g. Ubuntu 26.04 Ptyxis!)
            if allow_terminals && is_terminal_app(&app_name) {
                return FocusInfo {
                    is_text_field: true,
                    is_terminal: true,
                    role: "terminal".to_string(),
                    app_name,
                    a11y_available: true,
                };
            }

            // Bounded BFS inside the active window to locate the FOCUSED node
            let mut queue: VecDeque<(String, String, u32)> = VecDeque::new();
            queue.push_back((win_bus.clone(), win_path.to_string(), 0));
            let mut visited = 0usize;
            const MAX_NODES: usize = 1200;

            while let Some((bus, path, depth)) = queue.pop_front() {
                if visited >= MAX_NODES || depth > 24 {
                    break;
                }
                visited += 1;

                let Ok(node) = Proxy::new(
                    &conn,
                    bus.as_str(),
                    path.as_str(),
                    "org.a11y.atspi.Accessible",
                ) else {
                    continue;
                };

                let states: Vec<u32> = node.call("GetState", &()).unwrap_or_default();
                let role: String = node
                    .call::<_, _, String>("GetLocalizedRoleName", &())
                    .or_else(|_| node.call::<_, _, String>("GetRoleName", &()))
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let role_en: String = node
                    .call::<_, _, String>("GetRoleName", &())
                    .unwrap_or_else(|_| role.clone())
                    .to_ascii_lowercase();

                if has_state(&states, STATE_FOCUSED) {
                    let terminal = is_terminal_role(&role_en);
                    let editable = has_state(&states, STATE_EDITABLE);
                    let text_field =
                        editable || is_text_role(&role_en) || (allow_terminals && terminal);
                    return FocusInfo {
                        is_text_field: text_field,
                        is_terminal: terminal,
                        role: role_en,
                        app_name,
                        a11y_available: true,
                    };
                }

                // Expand children
                if let Ok(children) = node.call::<_, _, Vec<(String, OwnedObjectPath)>>("GetChildren", &()) {
                    for (cb, cp) in children.into_iter().take(60) {
                        queue.push_back((cb, cp.to_string(), depth + 1));
                    }
                }
            }

            // Active window found, but no focused text node
            return FocusInfo {
                is_text_field: false,
                is_terminal: false,
                role: "none".to_string(),
                app_name,
                a11y_available: true,
            };
        }
    }

    FocusInfo {
        is_text_field: false,
        is_terminal: false,
        role: "none".to_string(),
        app_name: String::new(),
        a11y_available: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_bit_check() {
        let states = vec![(1u32 << STATE_EDITABLE) | (1u32 << STATE_FOCUSED), 0];
        assert!(has_state(&states, STATE_EDITABLE));
        assert!(has_state(&states, STATE_FOCUSED));
        assert!(!has_state(&states, 1));
    }

    #[test]
    fn role_classification() {
        assert!(is_text_role("entry"));
        assert!(is_text_role("text"));
        assert!(is_text_role("document web"));
        assert!(is_terminal_role("terminal"));
        assert!(!is_text_role("push button"));
    }
}
