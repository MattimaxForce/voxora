"""Dynamic CSS theme generator supporting System, Light, Dark, and Custom themes."""


def hex_to_rgb(hex_color: str) -> tuple[int, int, int]:
    c = (hex_color or "").strip().lstrip("#")
    if len(c) != 6:
        return (32, 33, 36)
    try:
        return (int(c[0:2], 16), int(c[2:4], 16), int(c[4:6], 16))
    except ValueError:
        return (32, 33, 36)


def adjust_hex(hex_color: str, delta: int) -> str:
    r, g, b = hex_to_rgb(hex_color)
    r = max(0, min(255, r + delta))
    g = max(0, min(255, g + delta))
    b = max(0, min(255, b + delta))
    return f"#{r:02x}{g:02x}{b:02x}"


def is_dark_color(hex_color: str) -> bool:
    r, g, b = hex_to_rgb(hex_color)
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
    return lum < 0.55


def resolve_palette(config: dict, system_is_dark: bool = True) -> dict:
    mode = config.get("theme_mode", "system")
    if mode == "light":
        return {
            "window_bg": "#f6f6f7",
            "surface_bg": "#ffffff",
            "topbar_bg": "#efefef",
            "border": "#d6d6da",
            "text": "#1e1e20",
            "text_muted": "#5c5c66",
            "mic": "#0b6bcb",
            "mic_ring": "#8cbcf0",
            "is_dark": False,
        }
    if mode == "dark":
        return {
            "window_bg": "#242426",
            "surface_bg": "#2f2f33",
            "topbar_bg": "#1e1e20",
            "border": "#424248",
            "text": "#f4f4f6",
            "text_muted": "#a8a8b3",
            "mic": "#1e78e8",
            "mic_ring": "#69aef8",
            "is_dark": True,
        }
    if mode == "custom":
        win = config.get("custom_window_color", "#202124")
        mic = config.get("custom_mic_color", "#1a73e8")
        txt = config.get("custom_text_color", "#f1f3f4")
        dark = is_dark_color(win)
        return {
            "window_bg": win,
            "surface_bg": adjust_hex(win, 12 if dark else -8),
            "topbar_bg": adjust_hex(win, -10 if dark else -12),
            "border": adjust_hex(win, 30 if dark else -28),
            "text": txt,
            "text_muted": adjust_hex(txt, -65 if dark else 65),
            "mic": mic,
            "mic_ring": adjust_hex(mic, 55),
            "is_dark": dark,
        }
    # System fallback
    return resolve_palette(
        {**config, "theme_mode": "dark" if system_is_dark else "light"},
        system_is_dark=system_is_dark,
    )


def build_css(palette: dict) -> str:
    w_bg = palette["window_bg"]
    s_bg = palette["surface_bg"]
    t_bg = palette["topbar_bg"]
    border = palette["border"]
    text = palette["text"]
    muted = palette["text_muted"]
    mic = palette["mic"]

    return f"""
/* Transparent shell window for floating pill & speech bubble */
window.voxora-pill-window {{
    background: transparent;
}}

.voxora-pill-card {{
    background-color: {w_bg};
    color: {text};
    border-radius: 16px;
    border: 1px solid {border};
    box-shadow: 0 10px 28px alpha(black, 0.34), 0 2px 6px alpha(black, 0.18);
}}

.voxora-pill-topbar {{
    background-color: {t_bg};
    border-top-left-radius: 15px;
    border-top-right-radius: 15px;
    border-bottom: 1px solid {border};
    padding: 3px 6px;
}}

.voxora-drag-handle {{
    background-color: alpha({text}, 0.35);
    border-radius: 99px;
    min-width: 38px;
    min-height: 4px;
}}

.voxora-pill-icon-btn {{
    background: transparent;
    color: {text};
    border: none;
    border-radius: 99px;
    min-width: 34px;
    min-height: 34px;
    padding: 6px;
    transition: background-color 150ms ease, transform 120ms ease;
}}

.voxora-pill-icon-btn:hover {{
    background-color: alpha({text}, 0.10);
}}

.voxora-pill-icon-btn:active {{
    background-color: alpha({text}, 0.18);
    transform: scale(0.92);
}}

.voxora-pill-close-btn {{
    background: transparent;
    color: {muted};
    border: none;
    border-radius: 8px;
    min-width: 24px;
    min-height: 24px;
    padding: 2px;
    transition: background-color 140ms ease, color 140ms ease;
}}

.voxora-pill-close-btn:hover {{
    background-color: #e5484d;
    color: #ffffff;
}}

.voxora-pill-transcript {{
    color: {muted};
    font-size: 12px;
    padding: 2px 12px 10px 12px;
}}

/* Callout speech bubble (Windows+H style tooltip above widget) */
.voxora-bubble-wrap {{
    margin-bottom: 2px;
}}

.voxora-bubble-card {{
    background-color: {s_bg};
    color: {text};
    border: 1px solid {border};
    border-radius: 12px;
    padding: 10px 14px;
    font-size: 13px;
    box-shadow: 0 6px 20px alpha(black, 0.25);
}}

.voxora-bubble-error {{
    border-color: alpha(#e5484d, 0.72);
}}

/* Full Settings app (Mission Center inspired) */
window.voxora-settings-window {{
    background-color: {w_bg};
    color: {text};
}}

.voxora-bottom-switcher {{
    background-color: {t_bg};
    border-top: 1px solid {border};
    padding: 8px 14px;
}}

.voxora-tab-btn {{
    background: transparent;
    color: {muted};
    border: none;
    border-radius: 12px;
    padding: 7px 16px;
    font-weight: 600;
    font-size: 12.5px;
    transition: background-color 160ms ease, color 160ms ease, transform 120ms ease;
}}

.voxora-tab-btn:hover {{
    background-color: alpha({text}, 0.07);
    color: {text};
}}

.voxora-tab-btn.active {{
    background-color: alpha({mic}, 0.22);
    color: {text};
}}

.voxora-accent-btn {{
    background-color: {mic};
    color: #ffffff;
    border-radius: 10px;
    padding: 6px 14px;
    font-weight: 600;
}}

.voxora-accent-btn:hover {{
    background-color: {adjust_hex(mic, 18)};
}}

.voxora-badge-ok {{
    background-color: alpha(#2ea043, 0.22);
    color: #3fb950;
    border-radius: 99px;
    padding: 3px 10px;
    font-size: 11.5px;
    font-weight: 700;
}}

.voxora-badge-warn {{
    background-color: alpha(#d29922, 0.22);
    color: #e3b341;
    border-radius: 99px;
    padding: 3px 10px;
    font-size: 11.5px;
    font-weight: 700;
}}

.voxora-badge-err {{
    background-color: alpha(#e5484d, 0.22);
    color: #ff6b6f;
    border-radius: 99px;
    padding: 3px 10px;
    font-size: 11.5px;
    font-weight: 700;
}}

.voxora-preset-dot {{
    min-width: 28px;
    min-height: 28px;
    border-radius: 99px;
    border: 2px solid {border};
    padding: 0;
    transition: transform 120ms ease;
}}

.voxora-preset-dot:hover {{
    transform: scale(1.12);
}}
"""


COLOR_PRESETS = [
    ("Windows Blue", "#f6f6f7", "#0b6bcb", "#1e1e20"),
    ("Midnight Blue", "#202124", "#1e78e8", "#f1f3f4"),
    ("Mission Coral", "#1f1f22", "#e06c58", "#f5f5f7"),
    ("Emerald Slate", "#1a2220", "#10b981", "#ecfdf5"),
    ("Violet Dusk", "#211d2b", "#8b5cf6", "#f5f3ff"),
    ("Amber Graphite", "#22201d", "#f59e0b", "#fffbeb"),
]
