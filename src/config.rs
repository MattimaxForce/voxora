use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_SHORTCUT: &str = "<Super><Alt>h";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
    Custom,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// UI language: "auto", "it", "en"
    #[serde(default = "default_ui_lang")]
    pub ui_language: String,

    /// Dictation language code (e.g. "it", "en", "es", "fr", "de")
    #[serde(default = "default_stt_lang")]
    pub stt_language: String,

    /// Selected Vosk model id (empty = auto-pick installed model for stt_language)
    #[serde(default)]
    pub active_model_id: String,

    /// Preferred audio input device name (empty = system default)
    #[serde(default)]
    pub input_device: String,

    /// Global hotkey in GNOME accelerator syntax (e.g. "<Super><Alt>h")
    #[serde(default = "default_shortcut")]
    pub shortcut: String,

    /// Theme mode: system, light, dark, custom
    #[serde(default)]
    pub theme_mode: ThemeMode,

    /// Custom theme window background color (#RRGGBB)
    #[serde(default = "default_window_color")]
    pub custom_window_color: String,

    /// Custom theme microphone button color (#RRGGBB)
    #[serde(default = "default_mic_color")]
    pub custom_mic_color: String,

    /// Custom theme text color (#RRGGBB)
    #[serde(default = "default_text_color")]
    pub custom_text_color: String,

    /// Allow dictation into terminal windows
    #[serde(default = "default_true")]
    pub allow_terminals: bool,

    /// Add trailing space after each finalized utterance
    #[serde(default = "default_true")]
    pub append_space: bool,

    /// Show live partial text inside the floating pill
    #[serde(default = "default_true")]
    pub show_live_transcript: bool,

    /// Automatically start listening when hotkey opens the pill
    #[serde(default = "default_true")]
    pub auto_listen_on_hotkey: bool,

    /// Enable smooth mic pulse animations
    #[serde(default = "default_true")]
    pub animations_enabled: bool,

    /// Start Voxora daemon automatically in background on login
    #[serde(default)]
    pub autostart_enabled: bool,

    /// Keep the active Vosk model preloaded in RAM for instant startup
    #[serde(default = "default_true")]
    pub preload_model: bool,

    /// Play a brief chime when the microphone is genuinely live and listening
    #[serde(default = "default_true")]
    pub play_sound: bool,

    /// Remember dragged pill offset (dx, dy) from center
    #[serde(default)]
    pub pill_offset_x: i32,
    #[serde(default)]
    pub pill_offset_y: i32,
}

fn default_ui_lang() -> String {
    "auto".to_string()
}

fn default_stt_lang() -> String {
    detect_system_lang_code()
}

fn default_shortcut() -> String {
    DEFAULT_SHORTCUT.to_string()
}

fn default_window_color() -> String {
    "#202124".to_string()
}

fn default_mic_color() -> String {
    "#1a73e8".to_string()
}

fn default_text_color() -> String {
    "#f1f3f4".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ui_language: default_ui_lang(),
            stt_language: default_stt_lang(),
            active_model_id: String::new(),
            input_device: String::new(),
            shortcut: default_shortcut(),
            theme_mode: ThemeMode::default(),
            custom_window_color: default_window_color(),
            custom_mic_color: default_mic_color(),
            custom_text_color: default_text_color(),
            allow_terminals: true,
            append_space: true,
            show_live_transcript: true,
            auto_listen_on_hotkey: true,
            animations_enabled: true,
            autostart_enabled: false,
            preload_model: true,
            play_sound: true,
            pill_offset_x: 0,
            pill_offset_y: 0,
        }
    }
}

/// Detect the primary ISO-639-1 language code from environment variables.
pub fn detect_system_lang_code() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                let code = trimmed
                    .split(['_', '-', '.'])
                    .next()
                    .unwrap_or("en")
                    .to_ascii_lowercase();
                if matches!(code.as_str(), "it" | "en" | "es" | "fr" | "de" | "pt") {
                    return code;
                }
            }
        }
    }
    "en".to_string()
}

pub fn resolved_ui_lang(config: &AppConfig) -> String {
    if config.ui_language == "auto" || config.ui_language.is_empty() {
        let sys = detect_system_lang_code();
        if sys == "it" {
            "it".to_string()
        } else {
            "en".to_string()
        }
    } else if config.ui_language == "it" {
        "it".to_string()
    } else {
        "en".to_string()
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("voxora");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config").join("voxora")
}

pub fn data_dir() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("voxora");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local").join("share").join("voxora")
}

pub fn models_dir() -> PathBuf {
    data_dir().join("models")
}

pub fn lib_dir() -> PathBuf {
    data_dir().join("lib")
}

pub fn socket_path() -> PathBuf {
    if let Ok(runtime) = env::var("XDG_RUNTIME_DIR") {
        if !runtime.is_empty() {
            return PathBuf::from(runtime).join("voxora.sock");
        }
    }
    PathBuf::from("/tmp").join("voxora.sock")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => AppConfig::default(),
    }
}

pub fn save_config(cfg: &AppConfig) -> anyhow::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let data = serde_json::to_string_pretty(cfg)?;
    fs::write(config_path(), data)?;
    Ok(())
}

/// Validate a #RRGGBB hex color string.
pub fn is_valid_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.shortcut, "<Super><Alt>h");
        assert!(is_valid_hex_color(&cfg.custom_window_color));
        assert!(is_valid_hex_color(&cfg.custom_mic_color));
        assert!(is_valid_hex_color(&cfg.custom_text_color));
        assert!(!cfg.stt_language.is_empty());
    }

    #[test]
    fn hex_color_validation() {
        assert!(is_valid_hex_color("#1a73e8"));
        assert!(is_valid_hex_color("#FFFFFF"));
        assert!(!is_valid_hex_color("1a73e8"));
        assert!(!is_valid_hex_color("#123"));
        assert!(!is_valid_hex_color("#gggggg"));
    }

    #[test]
    fn config_round_trip_json() {
        let mut cfg = AppConfig::default();
        cfg.theme_mode = ThemeMode::Custom;
        cfg.custom_mic_color = "#ff5722".to_string();
        cfg.ui_language = "it".to_string();
        let json = serde_json::to_string(&cfg).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.theme_mode, ThemeMode::Custom);
        assert_eq!(parsed.custom_mic_color, "#ff5722");
        assert_eq!(parsed.ui_language, "it");
    }
}
