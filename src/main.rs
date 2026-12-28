mod audio;
mod config;
mod focus;
mod hotkey;
mod injector;
mod ipc;
mod models;
mod stt;

use anyhow::Result;
use config::{load_config, resolved_ui_lang, save_config, socket_path, AppConfig};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
struct EngineState {
    mode: String, // idle | loading | listening | error
    error_code: Option<String>,
    error_detail: Option<String>,
    active_model: Option<String>,
    injector_backend: String,
    last_focus: Option<focus::FocusInfo>,
    config: AppConfig,
}

struct Shared {
    state: Mutex<EngineState>,
    subscribers: Mutex<Vec<UnixStream>>,
    listening_flag: Arc<AtomicBool>,
    downloading_flag: Arc<AtomicBool>,
    cached_model: Mutex<Option<(String, Arc<stt::CachedVoskModel>)>>,
}

impl Shared {
    fn new(config: AppConfig) -> Self {
        let backend = injector::detect_backend().as_str().to_string();
        Self {
            state: Mutex::new(EngineState {
                mode: "idle".to_string(),
                error_code: None,
                error_detail: None,
                active_model: None,
                injector_backend: backend,
                last_focus: None,
                config,
            }),
            subscribers: Mutex::new(Vec::new()),
            listening_flag: Arc::new(AtomicBool::new(false)),
            downloading_flag: Arc::new(AtomicBool::new(false)),
            cached_model: Mutex::new(None),
        }
    }

    fn get_or_load_model(
        &self,
        model_id: &str,
        lib_path: &std::path::Path,
        model_path: &std::path::Path,
    ) -> Result<Arc<stt::CachedVoskModel>> {
        if let Some((cached_id, cached)) = self.cached_model.lock().unwrap().as_ref() {
            if cached_id == model_id {
                return Ok(cached.clone());
            }
        }
        let runtime = stt::VoskRuntime::load(lib_path)?;
        let model = runtime.load_cached_model(model_path)?;
        *self.cached_model.lock().unwrap() = Some((model_id.to_string(), model.clone()));
        {
            let mut s = self.state.lock().unwrap();
            s.active_model = Some(model_id.to_string());
        }
        Ok(model)
    }

    fn broadcast(&self, event: Value) {
        let Ok(mut line) = serde_json::to_string(&event) else {
            return;
        };
        line.push('\n');
        let bytes = line.as_bytes();
        let mut subs = self.subscribers.lock().unwrap();
        subs.retain_mut(|stream| stream.write_all(bytes).and_then(|_| stream.flush()).is_ok());
    }

    fn state_event(&self) -> Value {
        let s = self.state.lock().unwrap();
        json!({
            "event": "state",
            "state": s.mode,
            "error_code": s.error_code,
            "error_detail": s.error_detail,
            "active_model": s.active_model,
            "injector_backend": s.injector_backend,
            "focus": s.last_focus,
        })
    }

    fn set_error(&self, code: &str, detail: Option<String>) {
        self.listening_flag.store(false, Ordering::SeqCst);
        {
            let mut s = self.state.lock().unwrap();
            s.mode = "error".to_string();
            s.error_code = Some(code.to_string());
            s.error_detail = detail;
        }
        self.broadcast(self.state_event());
    }

    fn set_idle(&self) {
        self.listening_flag.store(false, Ordering::SeqCst);
        {
            let mut s = self.state.lock().unwrap();
            s.mode = "idle".to_string();
            s.error_code = None;
            s.error_detail = None;
        }
        self.broadcast(self.state_event());
    }
}

fn autostart_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()))
                .join(".config")
        });
    base.join("autostart").join("voxora.desktop")
}

fn apply_autostart(enabled: bool) {
    let path = autostart_path();
    if enabled {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "voxora-engine".to_string());
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Voxora\nComment=Local voice typing daemon\nExec={} daemon\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe
        );
        let _ = std::fs::write(&path, content);
    } else {
        let _ = std::fs::remove_file(&path);
    }
}

fn preload_active_model_async(shared: Arc<Shared>) {
    thread::spawn(move || {
        let cfg = shared.state.lock().unwrap().config.clone();
        if !cfg.preload_model {
            return;
        }
        let Some(lib_path) = models::find_libvosk() else {
            return;
        };
        let Some((model_id, model_path)) =
            models::resolve_model_path(&cfg.active_model_id, &cfg.stt_language)
        else {
            return;
        };
        let _ = shared.get_or_load_model(&model_id, &lib_path, &model_path);
    });
}

fn find_ui_script() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("voxora_ui.py"));
            candidates.push(dir.join("../ui/voxora_ui.py"));
            candidates.push(dir.join("../../ui/voxora_ui.py"));
            candidates.push(dir.join("../share/voxora/ui/voxora_ui.py"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join(".local/share/voxora/ui/voxora_ui.py"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn spawn_ui(mode: &str) {
    if let Some(script) = find_ui_script() {
        let mut cmd = Command::new("python3");
        cmd.arg(script).arg(format!("--mode={}", mode));
        // Use XWayland when available so GNOME Wayland honors _NET_WM_STATE_ABOVE
        // (keeps the floating dictation pill genuinely always-on-top!)
        if std::env::var("DISPLAY").is_ok() {
            cmd.env("GDK_BACKEND", "x11");
        }
        let _ = cmd.spawn();
    }
}

fn start_dictation_worker(shared: Arc<Shared>, skip_focus_check: bool) {
    if shared.listening_flag.load(Ordering::SeqCst) {
        return;
    }

    let cfg = shared.state.lock().unwrap().config.clone();

    // 1. Check focus (AT-SPI2) so we only type into text fields / terminals!
    let focus_info = focus::check_focused_element(cfg.allow_terminals);
    {
        let mut s = shared.state.lock().unwrap();
        s.last_focus = Some(focus_info.clone());
    }
    if !skip_focus_check && focus_info.a11y_available && !focus_info.is_text_field {
        shared.set_error(
            "no_focus",
            Some(if focus_info.app_name.is_empty() {
                focus_info.role.clone()
            } else {
                format!("{} ({})", focus_info.app_name, focus_info.role)
            }),
        );
        return;
    }

    // 2. Check microphone availability
    if !audio::has_input_device() {
        shared.set_error("no_mic", None);
        return;
    }

    // 3. Check libvosk.so
    let Some(lib_path) = models::find_libvosk() else {
        shared.set_error("no_libvosk", None);
        return;
    };

    // 4. Check installed model for language
    let Some((model_id, model_path)) =
        models::resolve_model_path(&cfg.active_model_id, &cfg.stt_language)
    else {
        shared.set_error("no_model", Some(cfg.stt_language.clone()));
        return;
    };

    shared.listening_flag.store(true, Ordering::SeqCst);
    {
        let mut s = shared.state.lock().unwrap();
        s.mode = "loading".to_string();
        s.error_code = None;
        s.error_detail = None;
        s.active_model = Some(model_id.clone());
    }
    shared.broadcast(shared.state_event());

    thread::spawn(move || {
        let cached_model = match shared.get_or_load_model(&model_id, &lib_path, &model_path) {
            Ok(m) => m,
            Err(e) => {
                shared.set_error("stt_error", Some(e.to_string()));
                return;
            }
        };

        let mut recognizer =
            match stt::VoskRecognizer::with_model(cached_model, audio::TARGET_SAMPLE_RATE as f32) {
                Ok(r) => r,
                Err(e) => {
                    shared.set_error("stt_error", Some(e.to_string()));
                    return;
                }
            };

        let (tx, rx) = mpsc::channel::<audio::AudioChunk>();
        let _capture = match audio::start_capture(&cfg.input_device, tx) {
            Ok(c) => c,
            Err(e) => {
                let msg = e.to_string();
                if msg.starts_with("no_mic") {
                    shared.set_error("no_mic", None);
                } else {
                    shared.set_error("mic_busy", Some(msg));
                }
                return;
            }
        };

        {
            let mut s = shared.state.lock().unwrap();
            s.mode = "listening".to_string();
            s.error_code = None;
            s.error_detail = None;
        }
        shared.broadcast(shared.state_event());

        // Play the brief confirmation chime ONLY now that mic + recognizer are genuinely live!
        if cfg.play_sound {
            audio::play_listening_chime();
        }

        let mut last_level_emit = Instant::now();
        while shared.listening_flag.load(Ordering::SeqCst) {
            match rx.recv_timeout(Duration::from_millis(80)) {
                Ok(audio::AudioChunk::Pcm16 { samples, rms }) => {
                    if last_level_emit.elapsed() >= Duration::from_millis(33) {
                        shared.broadcast(json!({"event": "level", "rms": rms}));
                        last_level_emit = Instant::now();
                    }
                    match recognizer.accept_pcm16(&samples) {
                        Ok(stt::SttOutput::Partial(text)) => {
                            shared.broadcast(json!({"event": "partial", "text": text}));
                        }
                        Ok(stt::SttOutput::Final(text)) => {
                            // Inject only this finalized segment. Accumulating a clipboard
                            // buffer duplicated previously recognized words on every final chunk.
                            let to_inject = text.clone();
                            let inject_res = injector::inject_text(&to_inject, cfg.append_space);
                            match inject_res {
                                Ok((backend, typed)) => {
                                    shared.broadcast(json!({
                                        "event": "final",
                                        "text": to_inject,
                                        "backend": backend,
                                        "injected": typed,
                                    }));
                                }
                                Err(e) => {
                                    shared.broadcast(json!({
                                        "event": "final",
                                        "text": to_inject,
                                        "backend": "none",
                                        "injected": false,
                                        "error": e.to_string(),
                                    }));
                                }
                            }
                        }
                        Ok(stt::SttOutput::None) => {}
                        Err(e) => {
                            shared.set_error("stt_error", Some(e.to_string()));
                            return;
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }

        // Flush final buffered speech
        if let Ok(Some(text)) = recognizer.finalize() {
            if let Ok((backend, typed)) = injector::inject_text(&text, cfg.append_space) {
                shared.broadcast(json!({
                    "event": "final",
                    "text": text,
                    "backend": backend,
                    "injected": typed,
                }));
            }
        }

        shared.broadcast(json!({"event": "level", "rms": 0.0}));
        if shared.state.lock().unwrap().mode != "error" {
            shared.set_idle();
        }
    });
}

fn handle_command(req: Value, shared: &Arc<Shared>, stream: &mut UnixStream) -> bool {
    let cmd = req.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
    match cmd {
        "ping" => {
            let _ = writeln!(stream, "{}", json!({"ok": true, "version": env!("CARGO_PKG_VERSION")}));
        }
        "subscribe" => {
            let _ = writeln!(stream, "{}", json!({"ok": true, "subscribed": true}));
            let _ = writeln!(stream, "{}", shared.state_event());
            if let Ok(cloned) = stream.try_clone() {
                shared.subscribers.lock().unwrap().push(cloned);
            }
            return true;
        }
        "get_state" => {
            let ev = shared.state_event();
            let _ = writeln!(stream, "{}", json!({"ok": true, "state": ev}));
        }
        "get_config" => {
            let cfg = shared.state.lock().unwrap().config.clone();
            let ui_lang = resolved_ui_lang(&cfg);
            let _ = writeln!(
                stream,
                "{}",
                json!({"ok": true, "config": cfg, "resolved_ui_lang": ui_lang})
            );
        }
        "set_config" => {
            if let Some(new_val) = req.get("config") {
                if let Ok(new_cfg) = serde_json::from_value::<AppConfig>(new_val.clone()) {
                    let (old_shortcut, old_autostart, old_model, old_lang, old_preload) = {
                        let c = &shared.state.lock().unwrap().config;
                        (
                            c.shortcut.clone(),
                            c.autostart_enabled,
                            c.active_model_id.clone(),
                            c.stt_language.clone(),
                            c.preload_model,
                        )
                    };
                    let _ = save_config(&new_cfg);
                    if old_shortcut != new_cfg.shortcut {
                        let exe = std::env::current_exe()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|_| "voxora-engine".to_string());
                        let _ = hotkey::install_gnome_shortcut(
                            &new_cfg.shortcut,
                            &format!("{} toggle", exe),
                        );
                    }
                    if old_autostart != new_cfg.autostart_enabled {
                        apply_autostart(new_cfg.autostart_enabled);
                    }
                    {
                        let mut s = shared.state.lock().unwrap();
                        s.config = new_cfg.clone();
                    }
                    if !new_cfg.preload_model {
                        if !shared.listening_flag.load(Ordering::SeqCst) {
                            *shared.cached_model.lock().unwrap() = None;
                        }
                    } else if old_model != new_cfg.active_model_id
                        || old_lang != new_cfg.stt_language
                        || !old_preload
                    {
                        preload_active_model_async(shared.clone());
                    }
                    shared.broadcast(json!({
                        "event": "config_updated",
                        "config": new_cfg,
                        "resolved_ui_lang": resolved_ui_lang(&new_cfg),
                    }));
                    let _ = writeln!(stream, "{}", json!({"ok": true}));
                } else {
                    let _ = writeln!(stream, "{}", json!({"ok": false, "error": "invalid_config"}));
                }
            }
        }
        "check_focus" => {
            let allow_t = shared.state.lock().unwrap().config.allow_terminals;
            let info = focus::check_focused_element(allow_t);
            let _ = writeln!(stream, "{}", json!({"ok": true, "focus": info}));
        }
        "start_dictation" => {
            let skip = req
                .get("skip_focus_check")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            start_dictation_worker(shared.clone(), skip);
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "stop_dictation" => {
            shared.listening_flag.store(false, Ordering::SeqCst);
            shared.set_idle();
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "toggle_dictation" => {
            let is_listening = shared.listening_flag.load(Ordering::SeqCst);
            if is_listening {
                shared.listening_flag.store(false, Ordering::SeqCst);
                shared.set_idle();
                shared.broadcast(json!({"event": "ui_command", "mode": "pill"}));
            } else {
                let subs_count = shared.subscribers.lock().unwrap().len();
                let auto_listen = shared.state.lock().unwrap().config.auto_listen_on_hotkey;
                // Check the foreground text control before creating/presenting the pill.
                if auto_listen {
                    start_dictation_worker(shared.clone(), false);
                } else {
                    let allow_t = shared.state.lock().unwrap().config.allow_terminals;
                    let info = focus::check_focused_element(allow_t);
                    if info.a11y_available && !info.is_text_field {
                        shared.set_error("no_focus", Some(info.app_name));
                    } else {
                        shared.set_idle();
                    }
                }
                shared.broadcast(json!({"event": "ui_command", "mode": "pill"}));
                if subs_count == 0 {
                    spawn_ui("pill");
                }
            }
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "open_ui" => {
            let mode = req.get("mode").and_then(|v| v.as_str()).unwrap_or("pill");
            let subs_count = shared.subscribers.lock().unwrap().len();
            if subs_count == 0 {
                spawn_ui(mode);
            } else {
                shared.broadcast(json!({"event": "ui_command", "mode": mode}));
            }
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "list_audio_devices" => {
            let devices = audio::list_input_devices();
            let _ = writeln!(stream, "{}", json!({"ok": true, "devices": devices}));
        }
        "list_models" => {
            let cat = models::catalog();
            let lib_installed = models::find_libvosk().is_some();
            let _ = writeln!(
                stream,
                "{}",
                json!({"ok": true, "models": cat, "libvosk_installed": lib_installed})
            );
        }
        "download_model" => {
            let model_id = req
                .get("model_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if shared.downloading_flag.swap(true, Ordering::SeqCst) {
                let _ = writeln!(stream, "{}", json!({"ok": false, "error": "busy"}));
                return false;
            }
            let shared_dl = shared.clone();
            thread::spawn(move || {
                let res = models::download_and_extract_model(&model_id, |pct, st, target| {
                    shared_dl.broadcast(json!({
                        "event": "download_progress",
                        "target": target,
                        "percent": pct,
                        "status": st,
                    }));
                });
                if let Err(e) = res {
                    shared_dl.broadcast(json!({
                        "event": "download_progress",
                        "target": model_id,
                        "percent": 0,
                        "status": "error",
                        "message": e.to_string(),
                    }));
                }
                shared_dl.downloading_flag.store(false, Ordering::SeqCst);
            });
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "delete_model" => {
            let model_id = req.get("model_id").and_then(|v| v.as_str()).unwrap_or("");
            match models::delete_model(model_id) {
                Ok(_) => {
                    let _ = writeln!(stream, "{}", json!({"ok": true}));
                }
                Err(e) => {
                    let _ = writeln!(stream, "{}", json!({"ok": false, "error": e.to_string()}));
                }
            }
        }
        "install_libvosk" => {
            if shared.downloading_flag.swap(true, Ordering::SeqCst) {
                let _ = writeln!(stream, "{}", json!({"ok": false, "error": "busy"}));
                return false;
            }
            let shared_dl = shared.clone();
            thread::spawn(move || {
                let res = models::install_libvosk(|pct, st, target| {
                    shared_dl.broadcast(json!({
                        "event": "download_progress",
                        "target": target,
                        "percent": pct,
                        "status": st,
                    }));
                });
                if let Err(e) = res {
                    shared_dl.broadcast(json!({
                        "event": "download_progress",
                        "target": "libvosk",
                        "percent": 0,
                        "status": "error",
                        "message": e.to_string(),
                    }));
                }
                shared_dl.downloading_flag.store(false, Ordering::SeqCst);
            });
            let _ = writeln!(stream, "{}", json!({"ok": true}));
        }
        "apply_hotkey" => {
            let requested = req
                .get("shortcut")
                .and_then(|v| v.as_str())
                .map(|s| hotkey::normalize_shortcut(s))
                .unwrap_or_else(|| {
                    hotkey::normalize_shortcut(&shared.state.lock().unwrap().config.shortcut)
                });
            if !hotkey::is_valid_shortcut(&requested) {
                let _ = writeln!(stream, "{}", json!({"ok": false, "error": "invalid_shortcut"}));
                return false;
            }
            if let Some(conflict) = hotkey::find_gnome_conflict(&requested) {
                let _ = writeln!(
                    stream,
                    "{}",
                    json!({"ok": false, "error": "conflict", "conflict": conflict})
                );
                return false;
            }
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| "voxora-engine".to_string());
            match hotkey::install_gnome_shortcut(&requested, &format!("{} toggle", exe)) {
                Ok(_) => {
                    let cfg_clone;
                    {
                        let mut s = shared.state.lock().unwrap();
                        s.config.shortcut = requested.clone();
                        cfg_clone = s.config.clone();
                    }
                    let _ = save_config(&cfg_clone);
                    shared.broadcast(json!({
                        "event": "config_updated",
                        "config": cfg_clone,
                        "resolved_ui_lang": resolved_ui_lang(&cfg_clone),
                    }));
                    let _ = writeln!(stream, "{}", json!({"ok": true, "shortcut": requested}));
                }
                Err(e) => {
                    let _ = writeln!(stream, "{}", json!({"ok": false, "error": e.to_string()}));
                }
            }
        }
        "check_shortcut_conflict" => {
            let raw = req.get("shortcut").and_then(|v| v.as_str()).unwrap_or("");
            let normalized = hotkey::normalize_shortcut(raw);
            if !hotkey::is_valid_shortcut(&normalized) {
                let _ = writeln!(stream, "{}", json!({"ok": true, "valid": false, "conflict": null}));
            } else {
                let conflict = hotkey::find_gnome_conflict(&normalized);
                let _ = writeln!(
                    stream,
                    "{}",
                    json!({"ok": true, "valid": true, "shortcut": normalized, "conflict": conflict})
                );
            }
        }
        "doctor" => {
            let cfg = shared.state.lock().unwrap().config.clone();
            let diag = run_doctor(&cfg);
            let _ = writeln!(stream, "{}", json!({"ok": true, "doctor": diag}));
        }
        "shutdown" => {
            let _ = writeln!(stream, "{}", json!({"ok": true}));
            std::process::exit(0);
        }
        _ => {
            let _ = writeln!(stream, "{}", json!({"ok": false, "error": "unknown_command"}));
        }
    }
    false
}

fn run_doctor(cfg: &AppConfig) -> Value {
    let devices = audio::list_input_devices();
    let lib_path = models::find_libvosk();
    let active_model = models::resolve_model_path(&cfg.active_model_id, &cfg.stt_language);
    let focus_info = focus::check_focused_element(cfg.allow_terminals);
    let inj = injector::diagnostics();
    let gnome_binding = hotkey::current_gnome_shortcut();

    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "system_language": config::detect_system_lang_code(),
        "ui_language": resolved_ui_lang(cfg),
        "stt_language": cfg.stt_language,
        "has_microphone": !devices.is_empty(),
        "microphone_count": devices.len(),
        "libvosk_installed": lib_path.is_some(),
        "libvosk_path": lib_path.map(|p| p.to_string_lossy().to_string()),
        "active_model_id": active_model.as_ref().map(|(id, _)| id.clone()),
        "a11y_available": focus_info.a11y_available,
        "injector": inj,
        "shortcut_configured": cfg.shortcut,
        "shortcut_human": hotkey::humanize_shortcut(&cfg.shortcut),
        "gnome_shortcut_registered": gnome_binding,
        "config_path": config::config_path().to_string_lossy().to_string(),
        "models_dir": config::models_dir().to_string_lossy().to_string(),
    })
}

fn run_daemon() -> Result<()> {
    let sock = socket_path();
    if ipc::is_daemon_running() {
        return Ok(());
    }
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock)?;
    let cfg = load_config();
    let shared = Arc::new(Shared::new(cfg));

    // Preload active Vosk model in background so first hotkey press is instant
    preload_active_model_async(shared.clone());

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let shared = shared.clone();
        thread::spawn(move || {
            let Ok(reader_stream) = stream.try_clone() else {
                return;
            };
            let mut reader = BufReader::new(reader_stream);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line) {
                if n == 0 {
                    break;
                }
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    if let Ok(req) = serde_json::from_str::<Value>(trimmed) {
                        let is_sub = handle_command(req, &shared, &mut stream);
                        if is_sub {
                            // Keep thread alive only as long as UI socket is open
                            let mut sink = String::new();
                            while reader.read_line(&mut sink).unwrap_or(0) > 0 {
                                sink.clear();
                            }
                            break;
                        }
                    } else {
                        let _ = writeln!(stream, "{}", json!({"ok": false, "error": "bad_json"}));
                    }
                }
                line.clear();
            }
        });
    }
    Ok(())
}

fn ensure_daemon_running() {
    if ipc::is_daemon_running() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("daemon").spawn();
        for _ in 0..30 {
            if ipc::is_daemon_running() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("settings");

    match cmd {
        "daemon" => run_daemon()?,
        "toggle" => {
            ensure_daemon_running();
            let resp = ipc::send_command(&json!({"cmd": "toggle_dictation"}))?;
            println!("{}", resp);
        }
        "show" => {
            ensure_daemon_running();
            let resp = ipc::send_command(&json!({"cmd": "open_ui", "mode": "pill"}))?;
            println!("{}", resp);
        }
        "settings" => {
            ensure_daemon_running();
            let resp = ipc::send_command(&json!({"cmd": "open_ui", "mode": "settings"}))?;
            println!("{}", resp);
        }
        "status" => {
            if ipc::is_daemon_running() {
                println!("{}", ipc::send_command(&json!({"cmd": "get_state"}))?);
            } else {
                println!("{}", json!({"ok": true, "running": false}));
            }
        }
        "doctor" => {
            let cfg = load_config();
            println!("{}", serde_json::to_string_pretty(&run_doctor(&cfg))?);
        }
        "check-focus" => {
            let cfg = load_config();
            let info = focus::check_focused_element(cfg.allow_terminals);
            println!("{}", serde_json::to_string_pretty(&info)?);
        }
        "devices" => {
            let devs = audio::list_input_devices();
            println!("{}", serde_json::to_string_pretty(&devs)?);
        }
        "models" => {
            let cat = models::catalog();
            println!("{}", serde_json::to_string_pretty(&cat)?);
        }
        "apply-hotkey" => {
            let cfg = load_config();
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| "voxora-engine".to_string());
            hotkey::install_gnome_shortcut(&cfg.shortcut, &format!("{} toggle", exe))?;
            println!("Shortcut registered: {}", hotkey::humanize_shortcut(&cfg.shortcut));
        }
        "remove-hotkey" => {
            hotkey::remove_gnome_shortcut()?;
            println!("Shortcut removed.");
        }
        "stop" => {
            if ipc::is_daemon_running() {
                let _ = ipc::send_command(&json!({"cmd": "shutdown"}));
            }
        }
        _ => {
            eprintln!("Usage: voxora-engine <daemon|toggle|show|settings|status|doctor|check-focus|devices|models|apply-hotkey|remove-hotkey|stop>");
        }
    }
    Ok(())
}
