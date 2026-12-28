use crate::config::{lib_dir, models_dir};
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_arch = "x86_64")]
pub const LIBVOSK_URL: &str =
    "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-linux-x86_64-0.3.45.zip";
#[cfg(target_arch = "aarch64")]
pub const LIBVOSK_URL: &str =
    "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-linux-aarch64-0.3.45.zip";

#[cfg(target_arch = "x86_64")]
const VOSK_ARCHIVE_DIR: &str = "vosk-linux-x86_64-0.3.45";
#[cfg(target_arch = "aarch64")]
const VOSK_ARCHIVE_DIR: &str = "vosk-linux-aarch64-0.3.45";

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("Voxora supporta attualmente Linux x86_64 e aarch64: manca un binario Vosk per questa architettura.");

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub language: String,
    pub language_name: String,
    pub tier: String,
    pub size_mb: u32,
    pub url: String,
    pub installed: bool,
    pub path: Option<String>,
}

pub fn catalog() -> Vec<ModelInfo> {
    let entries: &[(&str, &str, &str, &str, u32, &str)] = &[
        (
            "vosk-model-small-it-0.22",
            "it",
            "Italiano",
            "small",
            48,
            "https://alphacephei.com/vosk/models/vosk-model-small-it-0.22.zip",
        ),
        (
            "vosk-model-it-0.22",
            "it",
            "Italiano",
            "large",
            1200,
            "https://alphacephei.com/vosk/models/vosk-model-it-0.22.zip",
        ),
        (
            "vosk-model-small-en-us-0.15",
            "en",
            "English (US)",
            "small",
            40,
            "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip",
        ),
        (
            "vosk-model-en-us-0.22",
            "en",
            "English (US)",
            "large",
            1800,
            "https://alphacephei.com/vosk/models/vosk-model-en-us-0.22.zip",
        ),
        (
            "vosk-model-small-es-0.42",
            "es",
            "Español",
            "small",
            39,
            "https://alphacephei.com/vosk/models/vosk-model-small-es-0.42.zip",
        ),
        (
            "vosk-model-small-fr-0.22",
            "fr",
            "Français",
            "small",
            41,
            "https://alphacephei.com/vosk/models/vosk-model-small-fr-0.22.zip",
        ),
        (
            "vosk-model-small-de-0.15",
            "de",
            "Deutsch",
            "small",
            45,
            "https://alphacephei.com/vosk/models/vosk-model-small-de-0.15.zip",
        ),
        (
            "vosk-model-small-pt-0.3",
            "pt",
            "Português",
            "small",
            31,
            "https://alphacephei.com/vosk/models/vosk-model-small-pt-0.3.zip",
        ),
    ];

    let base = models_dir();
    entries
        .iter()
        .map(|(id, lang, lang_name, tier, size_mb, url)| {
            let dir = base.join(id);
            let installed = dir.is_dir() && dir.join("conf").is_dir();
            ModelInfo {
                id: (*id).to_string(),
                language: (*lang).to_string(),
                language_name: (*lang_name).to_string(),
                tier: (*tier).to_string(),
                size_mb: *size_mb,
                url: (*url).to_string(),
                installed,
                path: installed.then(|| dir.to_string_lossy().to_string()),
            }
        })
        .collect()
}

pub fn resolve_model_path(active_model_id: &str, stt_language: &str) -> Option<(String, PathBuf)> {
    let models = catalog();
    if !active_model_id.is_empty() {
        if let Some(m) = models.iter().find(|m| m.id == active_model_id && m.installed) {
            if let Some(p) = &m.path {
                return Some((m.id.clone(), PathBuf::from(p)));
            }
        }
    }
    // Auto-pick installed model matching preferred language (small first for low RAM)
    if let Some(m) = models
        .iter()
        .find(|m| m.language == stt_language && m.installed && m.tier == "small")
    {
        if let Some(p) = &m.path {
            return Some((m.id.clone(), PathBuf::from(p)));
        }
    }
    if let Some(m) = models.iter().find(|m| m.language == stt_language && m.installed) {
        if let Some(p) = &m.path {
            return Some((m.id.clone(), PathBuf::from(p)));
        }
    }
    None
}

pub fn find_libvosk() -> Option<PathBuf> {
    let mut candidates = vec![
        lib_dir().join("libvosk.so"),
        lib_dir().join("vosk-linux-x86_64-0.3.45").join("libvosk.so"),
        PathBuf::from("/usr/lib/libvosk.so"),
        PathBuf::from("/usr/local/lib/libvosk.so"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("libvosk.so"));
            candidates.push(parent.join("../lib/libvosk.so"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn download_with_progress(
    url: &str,
    dest_zip: &Path,
    mut on_progress: impl FnMut(u8, &str),
) -> Result<()> {
    if let Some(parent) = dest_zip.parent() {
        fs::create_dir_all(parent)?;
    }
    on_progress(0, "downloading");

    let mut child = Command::new("curl")
        .args([
            "-L",
            "--fail",
            "--progress-bar",
            "-o",
            &dest_zip.to_string_lossy(),
            url,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow!("Impossibile avviare curl: {}", e))?;

    if let Some(stderr) = child.stderr.take() {
        let mut reader = BufReader::new(stderr);
        let mut buf = Vec::new();
        let mut last_pct = 0u8;
        while let Ok(n) = reader.read_until(b'\r', &mut buf) {
            if n == 0 {
                break;
            }
            let line = String::from_utf8_lossy(&buf);
            if let Some(pct) = parse_curl_percent(&line) {
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(pct, "downloading");
                }
            }
            buf.clear();
        }
    }

    let status = child.wait()?;
    if !status.success() {
        let _ = fs::remove_file(dest_zip);
        anyhow::bail!("Download fallito (codice {:?})", status.code());
    }
    Ok(())
}

fn parse_curl_percent(line: &str) -> Option<u8> {
    let pct_idx = line.find('%')?;
    let before = line[..pct_idx].trim();
    let token = before.split_whitespace().last()?;
    let val: f32 = token.replace(',', ".").parse().ok()?;
    Some(val.clamp(0.0, 100.0) as u8)
}

pub fn download_and_extract_model(
    model_id: &str,
    mut on_progress: impl FnMut(u8, &str, &str),
) -> Result<PathBuf> {
    let model = catalog()
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| anyhow!("Modello sconosciuto: {}", model_id))?;

    let base = models_dir();
    fs::create_dir_all(&base)?;
    let zip_path = base.join(format!("{}.zip", model.id));

    download_with_progress(&model.url, &zip_path, |pct, st| {
        on_progress(pct, st, &model.id);
    })?;

    on_progress(99, "extracting", &model.id);
    let status = Command::new("unzip")
        .args([
            "-q",
            "-o",
            &zip_path.to_string_lossy(),
            "-d",
            &base.to_string_lossy(),
        ])
        .status()
        .map_err(|e| anyhow!("Impossibile avviare unzip: {}", e))?;

    let _ = fs::remove_file(&zip_path);
    if !status.success() {
        anyhow::bail!("Estrazione modello fallita");
    }

    let extracted = base.join(&model.id);
    if !extracted.is_dir() {
        anyhow::bail!("Cartella modello estratta non trovata: {:?}", extracted);
    }
    on_progress(100, "done", &model.id);
    Ok(extracted)
}

pub fn delete_model(model_id: &str) -> Result<()> {
    let dir = models_dir().join(model_id);
    if dir.is_dir() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

pub fn install_libvosk(mut on_progress: impl FnMut(u8, &str, &str)) -> Result<PathBuf> {
    let base = lib_dir();
    fs::create_dir_all(&base)?;
    let zip_path = base.join("vosk-linux.zip");

    download_with_progress(LIBVOSK_URL, &zip_path, |pct, st| {
        on_progress(pct, st, "libvosk");
    })?;

    on_progress(99, "extracting", "libvosk");
    let status = Command::new("unzip")
        .args([
            "-q",
            "-o",
            &zip_path.to_string_lossy(),
            "-d",
            &base.to_string_lossy(),
        ])
        .status()
        .map_err(|e| anyhow!("Impossibile avviare unzip: {}", e))?;

    let _ = fs::remove_file(&zip_path);
    if !status.success() {
        anyhow::bail!("Estrazione libvosk fallita");
    }

    let src = base.join(VOSK_ARCHIVE_DIR).join("libvosk.so");
    let dst = base.join("libvosk.so");
    if src.is_file() {
        fs::copy(&src, &dst)?;
        let _ = fs::remove_dir_all(base.join(VOSK_ARCHIVE_DIR));
    }
    if !dst.is_file() {
        anyhow::bail!("libvosk.so non trovata dopo l'estrazione");
    }
    on_progress(100, "done", "libvosk");
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_italian_and_english() {
        let cat = catalog();
        assert!(cat.iter().any(|m| m.id == "vosk-model-small-it-0.22"));
        assert!(cat.iter().any(|m| m.id == "vosk-model-small-en-us-0.15"));
        assert!(cat.iter().any(|m| m.tier == "small"));
        assert!(cat.iter().any(|m| m.tier == "large"));
    }

    #[test]
    fn curl_percent_parser_works() {
        assert_eq!(parse_curl_percent("#### 42.5%"), Some(42));
        assert_eq!(parse_curl_percent("100.0%"), Some(100));
        assert_eq!(parse_curl_percent("no pct here"), None);
    }
}
