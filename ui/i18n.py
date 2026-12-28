"""Internationalization (Italian & English) with automatic system locale detection."""

import os

TRANSLATIONS = {
    "it": {
        "app_name": "Voxora",
        "app_subtitle": "Digitazione vocale locale per Linux",
        # Floating pill & bubbles
        "tooltip_settings": "Impostazioni",
        "tooltip_help": "Aiuto e scorciatoie",
        "tooltip_close": "Chiudi",
        "tooltip_mic_start": "Avvia digitazione vocale",
        "tooltip_mic_stop": "Ferma digitazione vocale",
        "state_idle": "Pronto",
        "state_loading": "Caricamento modello…",
        "state_listening": "In ascolto…",
        "err_no_focus": "Nessun campo di testo selezionato. Clicca dentro un campo di testo o un terminale e riprova.",
        "err_no_mic": "Nessun microfono rilevato. Collega un microfono o controllalo nelle impostazioni audio.",
        "err_mic_busy": "Microfono occupato o permesso negato. Chiudi altre app che lo usano o scegli un altro ingresso.",
        "err_no_libvosk": "Motore locale Vosk non ancora installato. Apri Impostazioni → Modelli per scaricarlo in un clic.",
        "err_no_model": "Nessun modello vocale scaricato per la lingua selezionata. Apri Impostazioni → Modelli.",
        "err_stt_error": "Errore del motore vocale locale. Controlla la scheda Diagnostica nelle Impostazioni.",
        "err_inject_error": "Digitazione diretta non attiva su Wayland. Installa ydotool oppure incolla con Ctrl+V (copiato negli appunti).",
        "help_shortcut": "Per aprire o chiudere la digitazione vocale ovunque, premi {shortcut}. Puoi personalizzarla dalle Impostazioni.",
        "copied_notice": "",
        "err_inject": "Impossibile inserire il testo nell'applicazione attiva.",
        # Settings tabs (Mission Center style bottom pill bar)
        "tab_general": "Generale",
        "tab_models": "Modelli",
        "tab_appearance": "Aspetto",
        "tab_diagnostics": "Diagnostica",
        # General tab
        "grp_language": "Lingua",
        "ui_language": "Lingua dell'interfaccia",
        "lang_auto": "Automatica (sistema)",
        "lang_it": "Italiano",
        "lang_en": "English",
        "stt_language": "Lingua di dettatura",
        "grp_audio": "Audio",
        "input_device": "Microfono",
        "device_default": "Predefinito di sistema",
        "grp_shortcut": "Scorciatoia globale",
        "shortcut_label": "Combinazione tasti",
        "shortcut_hint": "Clicca il riquadro e premi i tasti che vuoi usare (es. Super + Alt + H). Controlla automaticamente i conflitti con Ubuntu.",
        "shortcut_press_hint": "Premi la combinazione… (Esc annulla)",
        "shortcut_need_mod": "Usa almeno un modificatore (Super, Ctrl o Alt) + un tasto.",
        "shortcut_conflict": "Conflitto con Ubuntu: già usata da «{name}».",
        "shortcut_reset": "Ripristina",
        "shortcut_reset_done": "Ripristinata a Super + Alt + H!",
        "btn_apply": "Applica",
        "shortcut_applied": "Scorciatoia registrata!",
        "shortcut_failed": "Impossibile registrare la scorciatoia",
        "grp_behavior": "Comportamento",
        "allow_terminals": "Consenti digitazione nei terminali",
        "allow_terminals_desc": "Riconosce i terminali come campi validi tramite AT-SPI2",
        "append_space": "Aggiungi spazio finale",
        "show_live_transcript": "Mostra trascrizione dal vivo nel riquadro",
        "auto_listen": "Avvia subito il microfono con la scorciatoia",
        "animations_enabled": "Animazioni fluide del microfono",
        "autostart_enabled": "Avvia in background all'accesso",
        "autostart_enabled_desc": "Apre istantaneamente la dettatura quando premi la scorciatoia",
        "preload_model": "Precarica il modello in memoria",
        "preload_model_desc": "Mantiene il modello Vosk pronto in RAM per avvio immediato",
        "play_sound": "Suono di conferma ascolto",
        "play_sound_desc": "Riproduce un breve suono solo quando il microfono è realmente attivo",
        # Models tab
        "grp_engine": "Motore STT locale (Vosk)",
        "engine_installed": "libvosk.so installata — 100% offline",
        "engine_missing": "libvosk.so non installata",
        "btn_install_engine": "Installa Vosk",
        "btn_download": "Scarica",
        "btn_delete": "Elimina",
        "btn_use": "Usa",
        "btn_active": "Attivo",
        "tier_small": "Leggero (veloce, ~40 MB)",
        "tier_large": "Preciso (avanzato)",
        "grp_models": "Modelli vocali locali",
        "downloading": "Download in corso…",
        "extracting": "Estrazione…",
        "download_done": "Installazione completata!",
        "download_error": "Errore download",
        # Appearance tab
        "grp_theme": "Tema",
        "theme_mode": "Modalità colore",
        "theme_system": "Sistema",
        "theme_light": "Chiaro",
        "theme_dark": "Scuro",
        "theme_custom": "Personalizzato",
        "grp_custom_colors": "Colori personalizzati",
        "custom_window_color": "Colore finestra",
        "custom_mic_color": "Colore pulsante microfono",
        "custom_text_color": "Colore testo",
        "grp_presets": "Preset rapidi",
        "grp_preview": "Anteprima",
        "btn_open_pill": "Apri riquadro vocale",
        # Diagnostics tab
        "grp_diag": "Stato del sistema",
        "btn_refresh": "Aggiorna",
        "diag_session": "Sessione grafica",
        "diag_injector": "Backend digitazione",
        "diag_a11y": "Rilevamento campo di testo (AT-SPI2)",
        "diag_mic": "Microfono",
        "diag_vosk": "Motore Vosk locale",
        "diag_model": "Modello attivo",
        "diag_shortcut": "Scorciatoia registrata",
        "diag_ok": "Attivo",
        "diag_missing": "Non disponibile",
        "diag_wayland_tip": "Su Wayland è necessario ydotool e il servizio ydotoold per digitare direttamente. Voxora non usa la clipboard come sostituto: se il backend manca, mostra un errore chiaro.",
        "btn_open_pill_header": "Apri dettatura",
        "btn_test_no_focus": "Anteprima popup errore",
    },
    "en": {
        "app_name": "Voxora",
        "app_subtitle": "Local voice typing for Linux",
        # Floating pill & bubbles
        "tooltip_settings": "Settings",
        "tooltip_help": "Help and shortcuts",
        "tooltip_close": "Close",
        "tooltip_mic_start": "Start voice typing",
        "tooltip_mic_stop": "Stop voice typing",
        "state_idle": "Ready",
        "state_loading": "Loading model…",
        "state_listening": "Listening…",
        "err_no_focus": "No text field selected. Click inside a text field or terminal and try again.",
        "err_no_mic": "No microphone detected. Connect a microphone or check your audio settings.",
        "err_mic_busy": "Microphone is busy or permission was denied. Close other apps using it or pick another input.",
        "err_no_libvosk": "Local Vosk engine is not installed yet. Open Settings → Models to download it in one click.",
        "err_no_model": "No voice model downloaded for the selected language. Open Settings → Models.",
        "err_stt_error": "Local speech engine error. Check the Diagnostics tab in Settings.",
        "err_inject_error": "Direct typing is unavailable on Wayland. Install ydotool or paste with Ctrl+V (copied to clipboard).",
        "help_shortcut": "To toggle voice typing anywhere, press {shortcut}. You can customize it in Settings.",
        "copied_notice": "",
        "err_inject": "Could not type into the active application.",
        # Settings tabs
        "tab_general": "General",
        "tab_models": "Models",
        "tab_appearance": "Appearance",
        "tab_diagnostics": "Diagnostics",
        # General tab
        "grp_language": "Language",
        "ui_language": "Interface language",
        "lang_auto": "Automatic (system)",
        "lang_it": "Italiano",
        "lang_en": "English",
        "stt_language": "Dictation language",
        "grp_audio": "Audio",
        "input_device": "Microphone",
        "device_default": "System default",
        "grp_shortcut": "Global shortcut",
        "shortcut_label": "Key combination",
        "shortcut_hint": "Click the button and press the keys you want (e.g. Super + Alt + H). Automatically checks Ubuntu conflicts.",
        "shortcut_press_hint": "Press key combination… (Esc cancels)",
        "shortcut_need_mod": "Use at least one modifier (Super, Ctrl, or Alt) + a key.",
        "shortcut_conflict": "Conflicts with Ubuntu: already used by \"{name}\".",
        "shortcut_reset": "Reset",
        "shortcut_reset_done": "Reset to Super + Alt + H!",
        "btn_apply": "Apply",
        "shortcut_applied": "Shortcut registered!",
        "shortcut_failed": "Could not register shortcut",
        "grp_behavior": "Behavior",
        "allow_terminals": "Allow dictation in terminals",
        "allow_terminals_desc": "Detects terminal widgets as valid inputs via AT-SPI2",
        "append_space": "Append trailing space",
        "show_live_transcript": "Show live transcript in popup",
        "auto_listen": "Start listening immediately on shortcut",
        "animations_enabled": "Smooth microphone animations",
        "autostart_enabled": "Start in background on login",
        "autostart_enabled_desc": "Opens dictation instantly when you press the shortcut",
        "preload_model": "Preload model in memory",
        "preload_model_desc": "Keeps the Vosk model warm in RAM for instant start",
        "play_sound": "Listening confirmation sound",
        "play_sound_desc": "Plays a brief chime only once the microphone is genuinely live",
        # Models tab
        "grp_engine": "Local STT Engine (Vosk)",
        "engine_installed": "libvosk.so installed — 100% offline",
        "engine_missing": "libvosk.so not installed",
        "btn_install_engine": "Install Vosk",
        "btn_download": "Download",
        "btn_delete": "Delete",
        "btn_use": "Use",
        "btn_active": "Active",
        "tier_small": "Small (fast, ~40 MB)",
        "tier_large": "Large (accurate)",
        "grp_models": "Local voice models",
        "downloading": "Downloading…",
        "extracting": "Extracting…",
        "download_done": "Installation complete!",
        "download_error": "Download error",
        # Appearance tab
        "grp_theme": "Theme",
        "theme_mode": "Color mode",
        "theme_system": "System",
        "theme_light": "Light",
        "theme_dark": "Dark",
        "theme_custom": "Custom",
        "grp_custom_colors": "Custom colors",
        "custom_window_color": "Window color",
        "custom_mic_color": "Microphone button color",
        "custom_text_color": "Text color",
        "grp_presets": "Quick presets",
        "grp_preview": "Preview",
        "btn_open_pill": "Open voice popup",
        # Diagnostics tab
        "grp_diag": "System status",
        "btn_refresh": "Refresh",
        "diag_session": "Display session",
        "diag_injector": "Typing backend",
        "diag_a11y": "Text field detection (AT-SPI2)",
        "diag_mic": "Microphone",
        "diag_vosk": "Local Vosk engine",
        "diag_model": "Active model",
        "diag_shortcut": "Registered shortcut",
        "diag_ok": "Active",
        "diag_missing": "Unavailable",
        "diag_wayland_tip": "Wayland requires ydotool and the ydotoold service for direct typing. Voxora does not use the clipboard as a fallback; it shows a clear error if the backend is unavailable.",
        "btn_open_pill_header": "Open dictation",
        "btn_test_no_focus": "Preview error bubble",
    },
}


def detect_system_lang() -> str:
    for var in ("LC_ALL", "LC_MESSAGES", "LANG"):
        val = os.environ.get(var, "").strip()
        if val and val not in ("C", "POSIX"):
            code = val.split("_")[0].split("-")[0].split(".")[0].lower()
            if code in TRANSLATIONS:
                return code
    return "en"


def resolve_lang(ui_language: str) -> str:
    if not ui_language or ui_language == "auto":
        return detect_system_lang()
    return ui_language if ui_language in TRANSLATIONS else "en"


def tr(lang: str, key: str, **kwargs) -> str:
    table = TRANSLATIONS.get(lang, TRANSLATIONS["en"])
    text = table.get(key, TRANSLATIONS["en"].get(key, key))
    if kwargs:
        try:
            return text.format(**kwargs)
        except Exception:
            return text
    return text


def humanize_shortcut(accel: str) -> str:
    return (
        accel.replace("<Super>", "Super + ")
        .replace("<Primary>", "Ctrl + ")
        .replace("<Control>", "Ctrl + ")
        .replace("<Ctrl>", "Ctrl + ")
        .replace("<Alt>", "Alt + ")
        .replace("<Shift>", "Shift + ")
        .rstrip(" + ")
    )
