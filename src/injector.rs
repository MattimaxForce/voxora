use anyhow::{anyhow, Result};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectorBackend {
    Ydotool,
    Xdotool,
    None,
}

impl InjectorBackend {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ydotool => "ydotool",
            Self::Xdotool => "xdotool",
            Self::None => "none",
        }
    }
}

fn cmd_exists(bin: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {} >/dev/null 2>&1", bin)])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn detect_backend_uncached() -> InjectorBackend {
    let is_wayland = std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
        || std::env::var("WAYLAND_DISPLAY").is_ok();

    if is_wayland {
        if cmd_exists("ydotool") {
            InjectorBackend::Ydotool
        } else {
            InjectorBackend::None
        }
    } else if cmd_exists("xdotool") {
        InjectorBackend::Xdotool
    } else if cmd_exists("ydotool") {
        InjectorBackend::Ydotool
    } else {
        InjectorBackend::None
    }
}

/// The backend is stable for the lifetime of the daemon. Avoid spawning a shell
/// for every recognized sentence (which used to add latency and CPU overhead).
pub fn detect_backend() -> InjectorBackend {
    static BACKEND: OnceLock<InjectorBackend> = OnceLock::new();
    *BACKEND.get_or_init(detect_backend_uncached)
}

/// Type text into the currently focused application. Clipboard-only fallback is
/// intentionally not supported: copying without pasting is not dictation and
/// wl-copy can trigger desktop notifications that look like application errors.
pub fn inject_text(text: &str, append_space: bool) -> Result<(String, bool)> {
    let mut payload = text.trim().to_string();
    if append_space && !payload.is_empty() && !payload.ends_with(' ') {
        payload.push(' ');
    }
    if payload.is_empty() {
        return Ok(("none".to_string(), false));
    }

    let backend = detect_backend();
    let status = match backend {
        InjectorBackend::Ydotool => Command::new("ydotool")
            .args(["type", "--key-delay", "1", "--", &payload])
            .status(),
        InjectorBackend::Xdotool => Command::new("xdotool")
            .args(["type", "--clearmodifiers", "--delay", "1", "--", &payload])
            .status(),
        InjectorBackend::None => {
            let is_wayland = std::env::var("WAYLAND_DISPLAY").is_ok()
                || std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false);
            return Err(anyhow!(if is_wayland {
                "Digitazione diretta non disponibile: installa e avvia ydotoold (non verrà usata la clipboard)."
            } else {
                "Digitazione diretta non disponibile: installa xdotool."
            }));
        }
    };

    match status {
        Ok(s) if s.success() => Ok((backend.as_str().to_string(), true)),
        Ok(s) => Err(anyhow!(
            "{} ha restituito codice {}",
            backend.as_str(),
            s.code().unwrap_or(-1)
        )),
        Err(e) => Err(anyhow!("Impossibile eseguire {}: {}", backend.as_str(), e)),
    }
}

/// Report human-readable status for Diagnostics tab.
pub fn diagnostics() -> serde_json::Value {
    let backend = detect_backend();
    let has_ydotool = cmd_exists("ydotool");
    let has_xdotool = cmd_exists("xdotool");
    let uinput_writable = std::fs::OpenOptions::new().write(true).open("/dev/uinput").is_ok();
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string());
    serde_json::json!({
        "session_type": session,
        "active_backend": backend.as_str(),
        "ydotool_installed": has_ydotool,
        "xdotool_installed": has_xdotool,
        "uinput_writable": uinput_writable,
        "can_type_directly": !matches!(backend, InjectorBackend::None),
        "clipboard_fallback": false,
    })
}
