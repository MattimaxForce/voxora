use std::process::Command;

const CUSTOM_BASE: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/voxora/";
const MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const CUSTOM_KEY_SCHEMA: &str =
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";

/// Format a GNOME accelerator like "<Super><Alt>h" into a human-friendly label.
pub fn humanize_shortcut(accel: &str) -> String {
    accel
        .replace("<Super>", "Super + ")
        .replace("<Primary>", "Ctrl + ")
        .replace("<Control>", "Ctrl + ")
        .replace("<Ctrl>", "Ctrl + ")
        .replace("<Alt>", "Alt + ")
        .replace("<Shift>", "Shift + ")
        .trim_end_matches(" + ")
        .to_string()
}

/// Validate that an accelerator is in valid GNOME syntax (<Mod>key) and has at least one modifier.
pub fn is_valid_shortcut(accel: &str) -> bool {
    let s = accel.trim();
    if s.is_empty() {
        return false;
    }
    let has_mod = s.contains("<Super>")
        || s.contains("<Primary>")
        || s.contains("<Control>")
        || s.contains("<Ctrl>")
        || s.contains("<Alt>");
    if !has_mod {
        return false;
    }
    // Must end with a non-empty key name after the last '>'
    match s.rfind('>') {
        Some(idx) => {
            let key = s[idx + 1..].trim();
            !key.is_empty() && !key.contains(' ') && !key.contains('+')
        }
        None => false,
    }
}

/// Normalize free-form shortcuts like "Super+z" into "<Super>z" where possible.
pub fn normalize_shortcut(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return crate::config::DEFAULT_SHORTCUT.to_string();
    }
    if s.contains('<') && s.contains('>') {
        return s.to_string();
    }
    let parts: Vec<&str> = s.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 {
        return s.to_string();
    }
    let mut mods = String::new();
    let key = parts.last().unwrap().to_ascii_lowercase();
    for p in &parts[..parts.len() - 1] {
        match p.to_ascii_lowercase().as_str() {
            "super" | "win" | "meta" => mods.push_str("<Super>"),
            "ctrl" | "control" | "primary" => mods.push_str("<Control>"),
            "alt" => mods.push_str("<Alt>"),
            "shift" => mods.push_str("<Shift>"),
            _ => return s.to_string(),
        }
    }
    format!("{}{}", mods, key)
}

fn canonical_shortcut(accel: &str) -> String {
    accel
        .to_ascii_lowercase()
        .replace("<primary>", "<control>")
        .replace("<ctrl>", "<control>")
        .trim()
        .to_string()
}

/// Check if an accelerator conflicts with any existing GNOME / Ubuntu keybinding.
/// Returns Some("schema key") if a conflict exists, or None if it is free.
pub fn find_gnome_conflict(accel: &str) -> Option<String> {
    let target = canonical_shortcut(accel);
    if target.is_empty() {
        return None;
    }

    let schemas = [
        "org.gnome.desktop.wm.keybindings",
        "org.gnome.settings-daemon.plugins.media-keys",
        "org.gnome.shell.keybindings",
        "org.gnome.mutter.keybindings",
    ];

    for schema in schemas {
        let Ok(out) = Command::new("gsettings")
            .args(["list-recursively", schema])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let mut parts = line.splitn(3, ' ');
            let Some(sc) = parts.next() else { continue };
            let Some(key) = parts.next() else { continue };
            let Some(val) = parts.next() else { continue };

            // Parse array or single string bindings like ['<Super>h']
            let lower = val.to_ascii_lowercase();
            if !lower.contains('<') {
                continue;
            }
            for token in val.split('\'') {
                let t = token.trim();
                if t.starts_with('<') && canonical_shortcut(t) == target {
                    return Some(format!("{} ({})", key, sc));
                }
            }
        }
    }

    // Also check other custom keybindings (skipping Voxora's own)
    if let Ok(out) = Command::new("gsettings")
        .args(["get", MEDIA_KEYS_SCHEMA, "custom-keybindings"])
        .output()
    {
        let current = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if current != "@as []" && current != "[]" {
            for part in current.trim_matches(['[', ']']).split(',') {
                let p = part.trim().trim_matches('\'');
                if p.is_empty() || p == CUSTOM_BASE {
                    continue;
                }
                let sp = format!("{}:{}", CUSTOM_KEY_SCHEMA, p);
                if let Ok(b_out) = Command::new("gsettings")
                    .args(["get", &sp, "binding"])
                    .output()
                {
                    let b = String::from_utf8_lossy(&b_out.stdout)
                        .trim()
                        .trim_matches('\'')
                        .to_string();
                    if !b.is_empty() && canonical_shortcut(&b) == target {
                        let name = Command::new("gsettings")
                            .args(["get", &sp, "name"])
                            .output()
                            .ok()
                            .map(|o| {
                                String::from_utf8_lossy(&o.stdout)
                                    .trim()
                                    .trim_matches('\'')
                                    .to_string()
                            })
                            .unwrap_or_else(|| "Custom shortcut".to_string());
                        return Some(name);
                    }
                }
            }
        }
    }

    None
}

/// Register or update the global shortcut in GNOME via `gsettings`.
/// Works natively on BOTH Wayland and X11 without root privileges!
pub fn install_gnome_shortcut(accel: &str, command: &str) -> anyhow::Result<()> {
    let normalized = normalize_shortcut(accel);
    if !is_valid_shortcut(&normalized) {
        anyhow::bail!("invalid_shortcut");
    }
    if let Some(conflict) = find_gnome_conflict(&normalized) {
        anyhow::bail!("conflict:{}", conflict);
    }
    // 1. Read existing custom-keybindings array
    let out = Command::new("gsettings")
        .args(["get", MEDIA_KEYS_SCHEMA, "custom-keybindings"])
        .output()?;
    if !out.status.success() {
        anyhow::bail!("gsettings non disponibile su questo desktop");
    }
    let current = String::from_utf8_lossy(&out.stdout).trim().to_string();

    // Parse existing paths cleanly
    let mut paths: Vec<String> = Vec::new();
    if current != "@as []" && current != "[]" {
        for part in current.trim_matches(['[', ']']).split(',') {
            let p = part.trim().trim_matches('\'').to_string();
            if !p.is_empty() && !paths.contains(&p) {
                paths.push(p);
            }
        }
    }

    if !paths.iter().any(|p| p == CUSTOM_BASE) {
        paths.push(CUSTOM_BASE.to_string());
        let formatted = format!(
            "[{}]",
            paths
                .iter()
                .map(|p| format!("'{}'", p))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let status = Command::new("gsettings")
            .args(["set", MEDIA_KEYS_SCHEMA, "custom-keybindings", &formatted])
            .status()?;
        if !status.success() {
            anyhow::bail!("Impossibile aggiornare custom-keybindings");
        }
    }

    let schema_path = format!("{}:{}", CUSTOM_KEY_SCHEMA, CUSTOM_BASE);
    for (key, value) in [
        ("name", "Voxora — Digitazione vocale"),
        ("command", command),
        ("binding", accel),
    ] {
        let status = Command::new("gsettings")
            .args(["set", &schema_path, key, value])
            .status()?;
        if !status.success() {
            anyhow::bail!("Impossibile impostare {} per la scorciatoia GNOME", key);
        }
    }

    Ok(())
}

/// Remove the Voxora GNOME custom keybinding cleanly.
pub fn remove_gnome_shortcut() -> anyhow::Result<()> {
    let out = Command::new("gsettings")
        .args(["get", MEDIA_KEYS_SCHEMA, "custom-keybindings"])
        .output()?;
    if !out.status.success() {
        return Ok(());
    }
    let current = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let paths: Vec<String> = current
        .trim_matches(['[', ']'])
        .split(',')
        .map(|s| s.trim().trim_matches('\'').to_string())
        .filter(|s| !s.is_empty() && s != CUSTOM_BASE)
        .collect();

    let formatted = if paths.is_empty() {
        "[]".to_string()
    } else {
        format!(
            "[{}]",
            paths
                .iter()
                .map(|p| format!("'{}'", p))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let _ = Command::new("gsettings")
        .args(["set", MEDIA_KEYS_SCHEMA, "custom-keybindings", &formatted])
        .status();
    Ok(())
}

/// Check if GNOME shortcut is currently registered and return its binding.
pub fn current_gnome_shortcut() -> Option<String> {
    let schema_path = format!("{}:{}", CUSTOM_KEY_SCHEMA, CUSTOM_BASE);
    let out = Command::new("gsettings")
        .args(["get", &schema_path, "binding"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout)
        .trim()
        .trim_matches('\'')
        .to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanize_formats_correctly() {
        assert_eq!(humanize_shortcut("<Super><Alt>h"), "Super + Alt + h");
        assert_eq!(humanize_shortcut("<Control><Shift>v"), "Ctrl + Shift + v");
    }

    #[test]
    fn normalize_and_validate_shortcuts() {
        assert_eq!(normalize_shortcut("Super+z"), "<Super>z");
        assert_eq!(normalize_shortcut("Ctrl+Alt+v"), "<Control><Alt>v");
        assert_eq!(normalize_shortcut(""), "<Super><Alt>h");
        assert!(is_valid_shortcut("<Super><Alt>h"));
        assert!(is_valid_shortcut("<Super>z"));
        assert!(!is_valid_shortcut("Super+z"));
        assert!(!is_valid_shortcut("z"));
        assert!(!is_valid_shortcut(""));
    }
}
