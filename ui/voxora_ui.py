#!/usr/bin/env python3
"""Voxora — Native GTK4 + Libadwaita UI (Floating Win+H Pill + Mission Center style Settings)."""

import json
import os
import socket
import sys
import threading

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk

from i18n import humanize_shortcut, resolve_lang, tr
from style import COLOR_PRESETS, build_css, resolve_palette
from widgets import AnimatedMicButton, BubbleTail


def socket_path() -> str:
    runtime = os.environ.get("XDG_RUNTIME_DIR", "")
    if runtime:
        return os.path.join(runtime, "voxora.sock")
    return "/tmp/voxora.sock"


def send_ipc(payload: dict) -> dict:
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(4.0)
            s.connect(socket_path())
            s.sendall((json.dumps(payload) + "\n").encode("utf-8"))
            data = b""
            while not data.endswith(b"\n"):
                chunk = s.recv(4096)
                if not chunk:
                    break
                data += chunk
            return json.loads(data.decode("utf-8").strip()) if data else {"ok": False}
    except Exception as exc:
        return {"ok": False, "error": str(exc)}


class FloatingPillWindow(Gtk.Window):
    """Compact Windows+H style floating voice typing widget with callout bubble above."""

    def __init__(self, app: "VoxoraApp"):
        super().__init__(application=app)
        self.voxora_app = app
        self.set_title("Voxora")
        self.set_icon_name("voxora")
        self.set_decorated(False)
        self.set_resizable(False)
        # Keep clicks on the pill from stealing keyboard focus away from the user's text field
        self.set_focusable(False)
        self.set_can_focus(False)
        self.add_css_class("voxora-pill-window")

        self._bubble_timeout = None
        self._current_error = None

        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        root.set_halign(Gtk.Align.CENTER)
        root.set_valign(Gtk.Align.CENTER)
        root.set_margin_top(6)
        root.set_margin_bottom(6)
        root.set_margin_start(6)
        root.set_margin_end(6)

        # Speech-bubble callout above the pill (Image 3)
        self.bubble_wrap = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        self.bubble_wrap.add_css_class("voxora-bubble-wrap")
        self.bubble_wrap.set_visible(False)

        self.bubble_card = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self.bubble_card.add_css_class("voxora-bubble-card")
        self.bubble_label = Gtk.Label(label="")
        self.bubble_label.set_wrap(True)
        self.bubble_label.set_max_width_chars(30)
        self.bubble_label.set_xalign(0.0)
        self.bubble_card.append(self.bubble_label)

        self.bubble_tail = BubbleTail()
        self.bubble_wrap.append(self.bubble_card)
        self.bubble_wrap.append(self.bubble_tail)
        root.append(self.bubble_wrap)

        # Floating card (Image 2 — compact Windows+H proportions)
        self.card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        self.card.add_css_class("voxora-pill-card")
        self.card.set_size_request(210, 110)

        # Top drag bar with centered pill handle + close button
        topbar = Gtk.CenterBox()
        topbar.add_css_class("voxora-pill-topbar")

        drag_area = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        drag_area.set_hexpand(True)
        drag_area.set_halign(Gtk.Align.FILL)
        drag_area.set_valign(Gtk.Align.CENTER)
        drag_area.set_size_request(110, 18)

        handle = Gtk.Box()
        handle.add_css_class("voxora-drag-handle")
        handle.set_halign(Gtk.Align.CENTER)
        handle.set_valign(Gtk.Align.CENTER)
        handle.set_hexpand(True)
        drag_area.append(handle)
        topbar.set_center_widget(drag_area)

        self.btn_close = Gtk.Button.new_from_icon_name("window-close-symbolic")
        self.btn_close.add_css_class("voxora-pill-close-btn")
        self.btn_close.set_can_focus(False)
        self.btn_close.set_focus_on_click(False)
        self.btn_close.connect("clicked", lambda *_: self._on_close())
        topbar.set_end_widget(self.btn_close)

        # Attach drag ONLY to the handle area so the close button always receives clicks
        drag = Gtk.GestureClick.new()
        drag.connect("pressed", self._on_drag_pressed)
        drag_area.add_controller(drag)

        self.card.append(topbar)

        # Center row: Settings gear | Big animated Mic | Help ?
        body = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        body.set_halign(Gtk.Align.CENTER)
        body.set_valign(Gtk.Align.CENTER)
        body.set_margin_top(6)
        body.set_margin_bottom(6)
        body.set_margin_start(10)
        body.set_margin_end(10)

        self.btn_settings = Gtk.Button.new_from_icon_name("emblem-system-symbolic")
        self.btn_settings.add_css_class("voxora-pill-icon-btn")
        self.btn_settings.set_can_focus(False)
        self.btn_settings.set_focus_on_click(False)
        self.btn_settings.set_valign(Gtk.Align.CENTER)
        self.btn_settings.connect("clicked", lambda *_: self.voxora_app.show_settings())

        self.mic_btn = AnimatedMicButton(size=72, on_click=self._on_mic_click)

        self.btn_help = Gtk.Button.new_from_icon_name("help-about-symbolic")
        self.btn_help.add_css_class("voxora-pill-icon-btn")
        self.btn_help.set_can_focus(False)
        self.btn_help.set_focus_on_click(False)
        self.btn_help.set_valign(Gtk.Align.CENTER)
        self.btn_help.connect("clicked", lambda *_: self.show_help_bubble())

        body.append(self.btn_settings)
        body.append(self.mic_btn)
        body.append(self.btn_help)
        self.card.append(body)

        # Optional live transcript line
        self.transcript_lbl = Gtk.Label(label="")
        self.transcript_lbl.add_css_class("voxora-pill-transcript")
        self.transcript_lbl.set_ellipsize(3)  # END
        self.transcript_lbl.set_max_width_chars(30)
        self.transcript_lbl.set_visible(False)
        self.card.append(self.transcript_lbl)

        root.append(self.card)
        self.set_child(root)

        self.connect("close-request", self._on_close_request)
        self.connect("realize", lambda *_: GLib.idle_add(self._apply_always_on_top))
        self.connect("show", lambda *_: GLib.idle_add(self._apply_always_on_top))
        self.apply_translations()

    def _apply_always_on_top(self):
        """Force real always-on-top via EWMH _NET_WM_STATE ClientMessage (libX11 ctypes)."""
        try:
            import ctypes
            surface = self.get_surface()
            if surface is None:
                return False
            gi.require_version("GdkX11", "4.0")
            from gi.repository import GdkX11
            if not isinstance(surface, GdkX11.X11Surface):
                return False
            xid = int(surface.get_xid())

            x11 = ctypes.cdll.LoadLibrary("libX11.so.6")
            x11.XOpenDisplay.restype = ctypes.c_void_p
            x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
            x11.XDefaultRootWindow.restype = ctypes.c_ulong
            x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
            x11.XInternAtom.restype = ctypes.c_ulong
            x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
            x11.XFlush.argtypes = [ctypes.c_void_p]
            x11.XCloseDisplay.argtypes = [ctypes.c_void_p]

            class XClientMessageEvent(ctypes.Structure):
                _fields_ = [
                    ("type", ctypes.c_int),
                    ("serial", ctypes.c_ulong),
                    ("send_event", ctypes.c_int),
                    ("display", ctypes.c_void_p),
                    ("window", ctypes.c_ulong),
                    ("message_type", ctypes.c_ulong),
                    ("format", ctypes.c_int),
                    ("data", ctypes.c_long * 5),
                ]

            x11.XSendEvent.argtypes = [
                ctypes.c_void_p,
                ctypes.c_ulong,
                ctypes.c_int,
                ctypes.c_long,
                ctypes.POINTER(XClientMessageEvent),
            ]

            dpy = x11.XOpenDisplay(None)
            if not dpy:
                return False
            try:
                root = x11.XDefaultRootWindow(dpy)
                wm_state = x11.XInternAtom(dpy, b"_NET_WM_STATE", 0)
                above = x11.XInternAtom(dpy, b"_NET_WM_STATE_ABOVE", 0)
                sticky = x11.XInternAtom(dpy, b"_NET_WM_STATE_STICKY", 0)

                ev = XClientMessageEvent()
                ev.type = 33  # ClientMessage
                ev.send_event = 1
                ev.display = dpy
                ev.window = xid
                ev.message_type = wm_state
                ev.format = 32
                ev.data[0] = 1  # _NET_WM_STATE_ADD
                ev.data[1] = above
                ev.data[2] = sticky
                ev.data[3] = 2  # source indication: pager/direct user
                ev.data[4] = 0

                # SubstructureRedirectMask | SubstructureNotifyMask = 0x180000
                x11.XSendEvent(dpy, root, 0, 0x180000, ctypes.byref(ev))
                x11.XFlush(dpy)
            finally:
                x11.XCloseDisplay(dpy)
        except Exception:
            pass
        return False

    def _on_drag_pressed(self, gesture, n_press, x, y):
        surface = self.get_surface()
        if isinstance(surface, Gdk.Toplevel):
            device = gesture.get_current_event_device()
            button = gesture.get_current_button()
            event = gesture.get_current_event()
            ts = event.get_time() if event else 0
            surface.begin_move(device, button, x, y, ts)

    def _on_close_request(self, *_):
        self.set_visible(False)
        return True

    def _on_close(self):
        self.hide_bubble()
        self.set_visible(False)
        threading.Thread(target=lambda: send_ipc({"cmd": "stop_dictation"}), daemon=True).start()

    def _on_mic_click(self):
        if self.voxora_app.engine_state == "listening":
            send_ipc({"cmd": "stop_dictation"})
        else:
            self.hide_bubble()
            send_ipc({"cmd": "start_dictation", "skip_focus_check": False})

    def apply_translations(self):
        lang = self.voxora_app.ui_lang
        self.btn_settings.set_tooltip_text(tr(lang, "tooltip_settings"))
        self.btn_help.set_tooltip_text(tr(lang, "tooltip_help"))
        self.btn_close.set_tooltip_text(tr(lang, "tooltip_close"))

    def apply_palette(self, palette: dict):
        self.mic_btn.set_colors(palette["mic"])
        border = "#e5484d" if self._current_error else palette["border"]
        self.bubble_tail.set_colors(palette["surface_bg"], border)

    def show_bubble(self, text: str, is_error: bool = False, auto_hide_ms: int = 0):
        self._current_error = is_error
        self.bubble_label.set_text(text)
        if is_error:
            self.bubble_card.add_css_class("voxora-bubble-error")
        else:
            self.bubble_card.remove_css_class("voxora-bubble-error")
        self.bubble_wrap.set_visible(True)
        self.apply_palette(self.voxora_app.current_palette)

        if self._bubble_timeout:
            GLib.source_remove(self._bubble_timeout)
            self._bubble_timeout = None
        if auto_hide_ms > 0:
            self._bubble_timeout = GLib.timeout_add(auto_hide_ms, self._auto_hide_cb)

    def _auto_hide_cb(self):
        self._bubble_timeout = None
        self.hide_bubble()
        return False

    def hide_bubble(self):
        self._current_error = False
        self.bubble_wrap.set_visible(False)

    def show_help_bubble(self):
        lang = self.voxora_app.ui_lang
        sc = humanize_shortcut(self.voxora_app.config.get("shortcut", "<Super><Alt>h"))
        self.show_bubble(tr(lang, "help_shortcut", shortcut=sc), is_error=False, auto_hide_ms=6500)

    def update_state(self, state: str, error_code: str | None = None, detail: str | None = None):
        self.mic_btn.set_state(state)
        lang = self.voxora_app.ui_lang
        if state == "error" and error_code:
            msg = tr(lang, f"err_{error_code}")
            if detail and error_code in ("stt_error", "mic_busy"):
                msg = f"{msg}\n{detail}"
            self.show_bubble(msg, is_error=True, auto_hide_ms=0)
            self.transcript_lbl.set_visible(False)
        elif state == "loading":
            self.hide_bubble()
            self.transcript_lbl.set_text(tr(lang, "state_loading"))
            self.transcript_lbl.set_visible(True)
        elif state == "listening":
            self.hide_bubble()
            self.transcript_lbl.set_text(tr(lang, "state_listening"))
            self.transcript_lbl.set_visible(self.voxora_app.config.get("show_live_transcript", True))
        else:
            self.transcript_lbl.set_visible(False)

    def set_partial(self, text: str):
        if self.voxora_app.config.get("show_live_transcript", True):
            self.transcript_lbl.set_text(text)
            self.transcript_lbl.set_visible(True)

    def set_final(self, text: str, injected: bool, error: str | None = None):
        if injected and self.voxora_app.config.get("show_live_transcript", True):
            self.transcript_lbl.set_text(text)
            self.transcript_lbl.set_visible(True)
        elif not injected:
            # Never claim text was copied: clipboard fallback has deliberately been removed.
            detail = error or tr(self.voxora_app.ui_lang, "err_inject")
            self.show_bubble(detail, is_error=True, auto_hide_ms=6500)


class SettingsWindow(Adw.ApplicationWindow):
    """Full Settings application inspired by Mission Center (Image 1)."""

    def __init__(self, app: "VoxoraApp"):
        super().__init__(application=app)
        self.voxora_app = app
        self.set_title("Voxora")
        self.set_icon_name("voxora")
        self.set_default_size(780, 580)
        self.set_size_request(560, 440)
        self.add_css_class("voxora-settings-window")
        self.connect("close-request", self._on_close_request)

        self.root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)

        # Headerbar
        self.header = Adw.HeaderBar()
        # Hide the small duplicate window-decoration icon on the left
        self.header.set_decoration_layout(":minimize,maximize,close")
        self.title_widget = Adw.WindowTitle(title="Voxora", subtitle="")
        self.header.set_title_widget(self.title_widget)

        logo_path = os.path.expanduser("~/.local/share/icons/hicolor/scalable/apps/voxora.svg")
        if not os.path.isfile(logo_path):
            logo_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data", "icons", "voxora.svg")
        if os.path.isfile(logo_path):
            self.logo_img = Gtk.Image.new_from_file(logo_path)
        else:
            self.logo_img = Gtk.Image.new_from_icon_name("voxora")
        self.logo_img.set_pixel_size(24)
        self.logo_img.set_margin_start(4)
        self.logo_img.set_margin_end(4)
        self.header.pack_start(self.logo_img)

        self.btn_open_pill = Gtk.Button(label="Apri dettatura")
        self.btn_open_pill.add_css_class("voxora-accent-btn")
        self.btn_open_pill.connect("clicked", lambda *_: self.voxora_app.show_pill())
        self.header.pack_start(self.btn_open_pill)

        self.root.append(self.header)

        # Main stacked pages (instant switch, zero animation overhead)
        self.stack = Gtk.Stack()
        self.stack.set_transition_type(Gtk.StackTransitionType.NONE)
        self.stack.set_transition_duration(0)
        self.stack.set_vexpand(True)
        self.root.append(self.stack)

        # Bottom pill switcher (Mission Center style!)
        self.switcher_bar = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        self.switcher_bar.set_halign(Gtk.Align.CENTER)
        bottom_wrap = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        bottom_wrap.add_css_class("voxora-bottom-switcher")
        bottom_wrap.append(self.switcher_bar)
        self.root.append(bottom_wrap)

        self.tab_buttons = {}
        self.dl_status_label = None
        self.dl_progress_bar = None
        self.models_group = None
        self.diag_group = None
        self.preview_mic = None

        self.set_content(self.root)
        self.rebuild()

    def _on_close_request(self, *_):
        self.set_visible(False)
        return True

    def _switch_tab(self, name: str):
        self.stack.set_visible_child_name(name)
        for key, btn in self.tab_buttons.items():
            if key == name:
                btn.add_css_class("active")
            else:
                btn.remove_css_class("active")
        if name == "models":
            self._refresh_models()
        elif name == "diagnostics":
            self._refresh_diagnostics()

    def rebuild(self):
        current = self.stack.get_visible_child_name() or "general"
        lang = self.voxora_app.ui_lang

        self.title_widget.set_title(tr(lang, "app_name"))
        self.title_widget.set_subtitle(tr(lang, "app_subtitle"))
        self.btn_open_pill.set_label(tr(lang, "btn_open_pill_header"))

        # Clear stack & tabs
        child = self.stack.get_first_child()
        while child:
            nxt = child.get_next_sibling()
            self.stack.remove(child)
            child = nxt
        btn = self.switcher_bar.get_first_child()
        while btn:
            nxt = btn.get_next_sibling()
            self.switcher_bar.remove(btn)
            btn = nxt
        self.tab_buttons.clear()

        # Build pages
        self.stack.add_named(self._build_general_page(lang), "general")
        self.stack.add_named(self._build_models_page(lang), "models")
        self.stack.add_named(self._build_appearance_page(lang), "appearance")
        self.stack.add_named(self._build_diagnostics_page(lang), "diagnostics")

        tabs = [
            ("general", "preferences-system-symbolic", tr(lang, "tab_general")),
            ("models", "folder-download-symbolic", tr(lang, "tab_models")),
            ("appearance", "preferences-desktop-appearance-symbolic", tr(lang, "tab_appearance")),
            ("diagnostics", "utilities-system-monitor-symbolic", tr(lang, "tab_diagnostics")),
        ]
        for key, icon, label in tabs:
            b = Gtk.Button()
            b.add_css_class("voxora-tab-btn")
            box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
            box.append(Gtk.Image.new_from_icon_name(icon))
            box.append(Gtk.Label(label=label))
            b.set_child(box)
            b.connect("clicked", lambda *_, k=key: self._switch_tab(k))
            self.tab_buttons[key] = b
            self.switcher_bar.append(b)

        self._switch_tab(current)

    def _build_general_page(self, lang: str) -> Gtk.Widget:
        cfg = self.voxora_app.config
        page = Adw.PreferencesPage()

        # Language group
        grp_lang = Adw.PreferencesGroup(title=tr(lang, "grp_language"))
        ui_row = Adw.ComboRow(title=tr(lang, "ui_language"))
        ui_codes = ["auto", "it", "en"]
        ui_labels = [tr(lang, "lang_auto"), tr(lang, "lang_it"), tr(lang, "lang_en")]
        ui_row.set_model(Gtk.StringList.new(ui_labels))
        ui_row.set_selected(ui_codes.index(cfg.get("ui_language", "auto")) if cfg.get("ui_language", "auto") in ui_codes else 0)
        ui_row.connect("notify::selected", lambda r, *_: self.voxora_app.update_config({"ui_language": ui_codes[r.get_selected()]}, rebuild_ui=True))
        grp_lang.add(ui_row)

        stt_row = Adw.ComboRow(title=tr(lang, "stt_language"))
        stt_codes = ["it", "en", "es", "fr", "de", "pt"]
        stt_labels = ["Italiano", "English (US)", "Español", "Français", "Deutsch", "Português"]
        stt_row.set_model(Gtk.StringList.new(stt_labels))
        stt_row.set_selected(stt_codes.index(cfg.get("stt_language", "it")) if cfg.get("stt_language", "it") in stt_codes else 0)
        stt_row.connect("notify::selected", lambda r, *_: self.voxora_app.update_config({"stt_language": stt_codes[r.get_selected()]}))
        grp_lang.add(stt_row)
        page.add(grp_lang)

        # Audio group
        grp_audio = Adw.PreferencesGroup(title=tr(lang, "grp_audio"))
        dev_resp = send_ipc({"cmd": "list_audio_devices"})
        devices = dev_resp.get("devices", []) if dev_resp.get("ok") else []
        dev_names = [""] + [d["name"] for d in devices]
        dev_labels = [tr(lang, "device_default")] + [
            f"{d['name']} ★" if d.get("is_default") else d["name"] for d in devices
        ]
        dev_row = Adw.ComboRow(title=tr(lang, "input_device"))
        dev_row.set_model(Gtk.StringList.new(dev_labels))
        cur_dev = cfg.get("input_device", "")
        dev_row.set_selected(dev_names.index(cur_dev) if cur_dev in dev_names else 0)
        dev_row.connect("notify::selected", lambda r, *_: self.voxora_app.update_config({"input_device": dev_names[r.get_selected()]}))
        grp_audio.add(dev_row)
        page.add(grp_audio)

        # Shortcut group (Interactive press-to-record + conflict detection + reset!)
        grp_sc = Adw.PreferencesGroup(title=tr(lang, "grp_shortcut"), description=tr(lang, "shortcut_hint"))
        sc_row = Adw.ActionRow(title=tr(lang, "shortcut_label"))

        cur_accel = cfg.get("shortcut", "<Super><Alt>h") or "<Super><Alt>h"
        if "<" not in cur_accel or ">" not in cur_accel:
            cur_accel = "<Super><Alt>h"
        state_holder = {"accel": cur_accel, "recording": False}

        sc_rec_btn = Gtk.Button(label=humanize_shortcut(cur_accel))
        sc_rec_btn.set_valign(Gtk.Align.CENTER)
        sc_rec_btn.set_size_request(175, -1)

        sc_reset_btn = Gtk.Button(label=tr(lang, "shortcut_reset"))
        sc_reset_btn.set_valign(Gtk.Align.CENTER)

        def register_shortcut(accel: str, is_reset: bool = False):
            res = send_ipc({"cmd": "apply_hotkey", "shortcut": accel})
            if res.get("ok"):
                saved = res.get("shortcut", accel)
                state_holder["accel"] = saved
                sc_rec_btn.set_label(humanize_shortcut(saved))
                self.voxora_app.config["shortcut"] = saved
                sc_row.set_subtitle(tr(lang, "shortcut_reset_done" if is_reset else "shortcut_applied"))
            elif res.get("error") == "conflict":
                sc_rec_btn.set_label(humanize_shortcut(state_holder["accel"]))
                sc_row.set_subtitle(tr(lang, "shortcut_conflict", name=res.get("conflict", "Ubuntu")))
            elif res.get("error") == "invalid_shortcut":
                sc_rec_btn.set_label(humanize_shortcut(state_holder["accel"]))
                sc_row.set_subtitle(tr(lang, "shortcut_need_mod"))
            else:
                sc_rec_btn.set_label(humanize_shortcut(state_holder["accel"]))
                sc_row.set_subtitle(tr(lang, "shortcut_failed"))

        def start_recording(*_):
            state_holder["recording"] = True
            sc_rec_btn.set_label(tr(lang, "shortcut_press_hint"))
            sc_rec_btn.add_css_class("voxora-accent-btn")
            sc_rec_btn.grab_focus()

        def stop_recording():
            state_holder["recording"] = False
            sc_rec_btn.remove_css_class("voxora-accent-btn")

        def on_key_pressed(controller, keyval, keycode, state):
            if not state_holder["recording"]:
                return False
            # Cancel with Escape
            if keyval == Gdk.KEY_Escape:
                stop_recording()
                sc_rec_btn.set_label(humanize_shortcut(state_holder["accel"]))
                return True
            # Ignore standalone modifier key presses
            mod_keys = {
                Gdk.KEY_Shift_L, Gdk.KEY_Shift_R,
                Gdk.KEY_Control_L, Gdk.KEY_Control_R,
                Gdk.KEY_Alt_L, Gdk.KEY_Alt_R,
                Gdk.KEY_Super_L, Gdk.KEY_Super_R,
                Gdk.KEY_Meta_L, Gdk.KEY_Meta_R,
            }
            if keyval in mod_keys:
                return True

            mods = state & (
                Gdk.ModifierType.SUPER_MASK
                | Gdk.ModifierType.CONTROL_MASK
                | Gdk.ModifierType.ALT_MASK
                | Gdk.ModifierType.SHIFT_MASK
            )
            has_primary_mod = bool(
                mods & (
                    Gdk.ModifierType.SUPER_MASK
                    | Gdk.ModifierType.CONTROL_MASK
                    | Gdk.ModifierType.ALT_MASK
                )
            )
            if not has_primary_mod:
                stop_recording()
                sc_rec_btn.set_label(humanize_shortcut(state_holder["accel"]))
                sc_row.set_subtitle(tr(lang, "shortcut_need_mod"))
                return True

            accel = ""
            if mods & Gdk.ModifierType.SUPER_MASK:
                accel += "<Super>"
            if mods & Gdk.ModifierType.CONTROL_MASK:
                accel += "<Control>"
            if mods & Gdk.ModifierType.ALT_MASK:
                accel += "<Alt>"
            if mods & Gdk.ModifierType.SHIFT_MASK:
                accel += "<Shift>"
            key_name = Gdk.keyval_name(keyval) or ""
            if not key_name:
                return True
            if len(key_name) == 1:
                key_name = key_name.lower()
            accel += key_name

            stop_recording()
            register_shortcut(accel)
            return True

        key_ctrl = Gtk.EventControllerKey.new()
        key_ctrl.connect("key-pressed", on_key_pressed)
        sc_rec_btn.add_controller(key_ctrl)
        sc_rec_btn.connect("clicked", start_recording)
        sc_reset_btn.connect("clicked", lambda *_: (stop_recording(), register_shortcut("<Super><Alt>h", is_reset=True)))

        sc_row.add_suffix(sc_rec_btn)
        sc_row.add_suffix(sc_reset_btn)
        grp_sc.add(sc_row)
        page.add(grp_sc)

        # Behavior group
        grp_beh = Adw.PreferencesGroup(title=tr(lang, "grp_behavior"))
        for key, title_key, desc_key in [
            ("allow_terminals", "allow_terminals", "allow_terminals_desc"),
            ("append_space", "append_space", None),
            ("show_live_transcript", "show_live_transcript", None),
            ("auto_listen_on_hotkey", "auto_listen", None),
            ("play_sound", "play_sound", "play_sound_desc"),
            ("autostart_enabled", "autostart_enabled", "autostart_enabled_desc"),
            ("preload_model", "preload_model", "preload_model_desc"),
            ("animations_enabled", "animations_enabled", None),
        ]:
            row = Adw.SwitchRow(title=tr(lang, title_key))
            if desc_key:
                row.set_subtitle(tr(lang, desc_key))
            row.set_active(bool(cfg.get(key, True)))
            row.connect("notify::active", lambda r, *_, k=key: self.voxora_app.update_config({k: r.get_active()}))
            grp_beh.add(row)
        page.add(grp_beh)

        return page

    def _build_models_page(self, lang: str) -> Gtk.Widget:
        page = Adw.PreferencesPage()
        self.engine_group = Adw.PreferencesGroup(title=tr(lang, "grp_engine"))
        page.add(self.engine_group)

        self.dl_status_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        self.dl_status_box.set_margin_start(16)
        self.dl_status_box.set_margin_end(16)
        self.dl_status_box.set_visible(False)
        self.dl_status_label = Gtk.Label(label="")
        self.dl_status_label.set_xalign(0.0)
        self.dl_progress_bar = Gtk.ProgressBar()
        self.dl_status_box.append(self.dl_status_label)
        self.dl_status_box.append(self.dl_progress_bar)

        self.models_group = Adw.PreferencesGroup(title=tr(lang, "grp_models"))
        self.models_group.set_header_suffix(self.dl_status_box)
        page.add(self.models_group)
        return page

    def _clear_group(self, grp):
        if grp is None:
            return
        # Remove previously tracked rows
        for row in getattr(grp, "_voxora_rows", []):
            grp.remove(row)
        grp._voxora_rows = []

    def _add_group_row(self, grp, row):
        if not hasattr(grp, "_voxora_rows"):
            grp._voxora_rows = []
        grp.add(row)
        grp._voxora_rows.append(row)

    def _refresh_models(self):
        if self.models_group is None:
            return
        lang = self.voxora_app.ui_lang
        res = send_ipc({"cmd": "list_models"})
        if not res.get("ok"):
            return

        self._clear_group(self.engine_group)
        lib_ok = res.get("libvosk_installed", False)
        eng_row = Adw.ActionRow(
            title=tr(lang, "engine_installed" if lib_ok else "engine_missing"),
            subtitle="vosk-linux-x86_64 v0.3.45",
        )
        badge = Gtk.Label(label=tr(lang, "diag_ok" if lib_ok else "diag_missing"))
        badge.add_css_class("voxora-badge-ok" if lib_ok else "voxora-badge-warn")
        badge.set_valign(Gtk.Align.CENTER)
        eng_row.add_suffix(badge)
        if not lib_ok:
            b = Gtk.Button(label=tr(lang, "btn_install_engine"))
            b.add_css_class("voxora-accent-btn")
            b.set_valign(Gtk.Align.CENTER)
            b.connect("clicked", lambda *_: send_ipc({"cmd": "install_libvosk"}))
            eng_row.add_suffix(b)
        self._add_group_row(self.engine_group, eng_row)

        self._clear_group(self.models_group)
        active_id = self.voxora_app.config.get("active_model_id", "")
        for m in res.get("models", []):
            tier_txt = tr(lang, "tier_small" if m["tier"] == "small" else "tier_large")
            row = Adw.ActionRow(
                title=f"{m['language_name']} — {m['id']}",
                subtitle=f"{tier_txt} · {m['size_mb']} MB",
            )
            if m["installed"]:
                is_active = active_id == m["id"]
                use_btn = Gtk.Button(label=tr(lang, "btn_active" if is_active else "btn_use"))
                use_btn.set_valign(Gtk.Align.CENTER)
                if is_active:
                    use_btn.add_css_class("voxora-badge-ok")
                else:
                    use_btn.add_css_class("voxora-accent-btn")
                use_btn.connect(
                    "clicked",
                    lambda *_, mid=m["id"], ml=m["language"]: (
                        self.voxora_app.update_config({"active_model_id": mid, "stt_language": ml}),
                        self._refresh_models(),
                    ),
                )
                del_btn = Gtk.Button.new_from_icon_name("user-trash-symbolic")
                del_btn.set_valign(Gtk.Align.CENTER)
                del_btn.set_tooltip_text(tr(lang, "btn_delete"))
                del_btn.connect(
                    "clicked",
                    lambda *_, mid=m["id"]: (
                        send_ipc({"cmd": "delete_model", "model_id": mid}),
                        self._refresh_models(),
                    ),
                )
                row.add_suffix(use_btn)
                row.add_suffix(del_btn)
            else:
                dl_btn = Gtk.Button(label=tr(lang, "btn_download"))
                dl_btn.set_valign(Gtk.Align.CENTER)
                dl_btn.connect("clicked", lambda *_, mid=m["id"]: send_ipc({"cmd": "download_model", "model_id": mid}))
                row.add_suffix(dl_btn)
            self._add_group_row(self.models_group, row)

    def update_download_progress(self, target: str, percent: int, status: str, message: str = ""):
        if self.dl_status_box is None:
            return
        lang = self.voxora_app.ui_lang
        self.dl_status_box.set_visible(True)
        self.dl_progress_bar.set_fraction(max(0.0, min(1.0, percent / 100.0)))
        if status == "downloading":
            self.dl_status_label.set_text(f"{tr(lang, 'downloading')} {target} ({percent}%)")
        elif status == "extracting":
            self.dl_status_label.set_text(f"{tr(lang, 'extracting')} {target}")
        elif status == "done":
            self.dl_status_label.set_text(tr(lang, "download_done"))
            self._refresh_models()
        elif status == "error":
            self.dl_status_label.set_text(f"{tr(lang, 'download_error')}: {message}")

    def _build_appearance_page(self, lang: str) -> Gtk.Widget:
        cfg = self.voxora_app.config
        page = Adw.PreferencesPage()

        grp_theme = Adw.PreferencesGroup(title=tr(lang, "grp_theme"))
        modes = ["system", "light", "dark", "custom"]
        mode_labels = [
            tr(lang, "theme_system"),
            tr(lang, "theme_light"),
            tr(lang, "theme_dark"),
            tr(lang, "theme_custom"),
        ]
        mode_row = Adw.ComboRow(title=tr(lang, "theme_mode"))
        mode_row.set_model(Gtk.StringList.new(mode_labels))
        cur_m = cfg.get("theme_mode", "system")
        mode_row.set_selected(modes.index(cur_m) if cur_m in modes else 0)
        mode_row.connect(
            "notify::selected",
            lambda r, *_: self.voxora_app.update_config({"theme_mode": modes[r.get_selected()]}),
        )
        grp_theme.add(mode_row)
        page.add(grp_theme)

        # Custom colors
        grp_colors = Adw.PreferencesGroup(title=tr(lang, "grp_custom_colors"))
        for key, label_key in [
            ("custom_window_color", "custom_window_color"),
            ("custom_mic_color", "custom_mic_color"),
            ("custom_text_color", "custom_text_color"),
        ]:
            row = Adw.ActionRow(title=tr(lang, label_key))
            dialog = Gtk.ColorDialog()
            btn = Gtk.ColorDialogButton(dialog=dialog)
            rgba = Gdk.RGBA()
            rgba.parse(cfg.get(key, "#1e78e8"))
            btn.set_rgba(rgba)
            btn.set_valign(Gtk.Align.CENTER)

            def on_color(b, _p, k=key):
                c = b.get_rgba()
                hex_c = f"#{int(c.red * 255):02x}{int(c.green * 255):02x}{int(c.blue * 255):02x}"
                self.voxora_app.update_config({"theme_mode": "custom", k: hex_c})

            btn.connect("notify::rgba", on_color)
            row.add_suffix(btn)
            grp_colors.add(row)
        page.add(grp_colors)

        # Presets
        grp_presets = Adw.PreferencesGroup(title=tr(lang, "grp_presets"))
        preset_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        preset_row.set_margin_top(6)
        preset_row.set_margin_bottom(6)
        for name, w_c, m_c, t_c in COLOR_PRESETS:
            b = Gtk.Button()
            b.add_css_class("voxora-preset-dot")
            b.set_tooltip_text(name)
            css = Gtk.CssProvider()
            css.load_from_data(f"button {{ background-color: {m_c}; }}".encode())
            b.get_style_context().add_provider(css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
            b.connect(
                "clicked",
                lambda *_, wc=w_c, mc=m_c, tc=t_c: self.voxora_app.update_config(
                    {
                        "theme_mode": "custom",
                        "custom_window_color": wc,
                        "custom_mic_color": mc,
                        "custom_text_color": tc,
                    },
                    rebuild_ui=True,
                ),
            )
            preset_row.append(b)
        grp_presets.add(preset_row)
        page.add(grp_presets)

        # Live preview card
        grp_prev = Adw.PreferencesGroup(title=tr(lang, "grp_preview"))
        prev_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=14)
        prev_box.set_halign(Gtk.Align.CENTER)
        prev_box.set_margin_top(10)
        prev_box.set_margin_bottom(10)

        self.preview_mic = AnimatedMicButton(size=76, on_click=lambda: self.voxora_app.show_pill())
        self.preview_mic.set_colors(self.voxora_app.current_palette["mic"])
        self.preview_mic.set_state("listening")
        self.preview_mic.set_level(0.35)
        prev_box.append(self.preview_mic)

        btns_col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        btns_col.set_valign(Gtk.Align.CENTER)
        open_btn = Gtk.Button(label=tr(lang, "btn_open_pill"))
        open_btn.add_css_class("voxora-accent-btn")
        open_btn.connect("clicked", lambda *_: self.voxora_app.show_pill())
        err_btn = Gtk.Button(label=tr(lang, "btn_test_no_focus"))
        err_btn.connect(
            "clicked",
            lambda *_: (
                self.voxora_app.show_pill(),
                self.voxora_app.pill.show_bubble(tr(self.voxora_app.ui_lang, "err_no_focus"), is_error=True),
            ),
        )
        btns_col.append(open_btn)
        btns_col.append(err_btn)
        prev_box.append(btns_col)

        grp_prev.add(prev_box)
        page.add(grp_prev)
        return page

    def _build_diagnostics_page(self, lang: str) -> Gtk.Widget:
        page = Adw.PreferencesPage()
        self.diag_group = Adw.PreferencesGroup(title=tr(lang, "grp_diag"))
        refresh_btn = Gtk.Button(label=tr(lang, "btn_refresh"))
        refresh_btn.connect("clicked", lambda *_: self._refresh_diagnostics())
        self.diag_group.set_header_suffix(refresh_btn)
        page.add(self.diag_group)

        tip_grp = Adw.PreferencesGroup(description=tr(lang, "diag_wayland_tip"))
        page.add(tip_grp)
        return page

    def _refresh_diagnostics(self):
        if self.diag_group is None:
            return
        lang = self.voxora_app.ui_lang
        res = send_ipc({"cmd": "doctor"})
        if not res.get("ok"):
            return
        d = res.get("doctor", {})
        inj = d.get("injector", {})

        self._clear_group(self.diag_group)
        rows = [
            (tr(lang, "diag_session"), inj.get("session_type", "unknown"), True),
            (tr(lang, "diag_injector"), inj.get("active_backend", "none"), inj.get("active_backend") != "none"),
            (tr(lang, "diag_a11y"), tr(lang, "diag_ok" if d.get("a11y_available") else "diag_missing"), bool(d.get("a11y_available"))),
            (tr(lang, "diag_mic"), str(d.get("microphone_count", 0)), bool(d.get("has_microphone"))),
            (tr(lang, "diag_vosk"), tr(lang, "diag_ok" if d.get("libvosk_installed") else "diag_missing"), bool(d.get("libvosk_installed"))),
            (tr(lang, "diag_model"), d.get("active_model_id") or tr(lang, "diag_missing"), bool(d.get("active_model_id"))),
            (tr(lang, "diag_shortcut"), d.get("gnome_shortcut_registered") or d.get("shortcut_human", ""), bool(d.get("gnome_shortcut_registered"))),
        ]
        for title, val, ok in rows:
            row = Adw.ActionRow(title=title)
            lbl = Gtk.Label(label=str(val))
            lbl.add_css_class("voxora-badge-ok" if ok else "voxora-badge-warn")
            lbl.set_valign(Gtk.Align.CENTER)
            row.add_suffix(lbl)
            self._add_group_row(self.diag_group, row)


class VoxoraApp(Adw.Application):
    def __init__(self, initial_mode: str = "settings"):
        super().__init__(
            application_id="io.github.voxora.Voxora",
            flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE,
        )
        self.initial_mode = initial_mode
        self.config = {}
        self.ui_lang = "it"
        self.engine_state = "idle"
        self.current_palette = {}
        self.css_provider = Gtk.CssProvider()
        self.pill = None
        self.settings_win = None
        self._ipc_thread_started = False

    def do_startup(self):
        Adw.Application.do_startup(self)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(),
            self.css_provider,
            Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
        )
        cfg_res = send_ipc({"cmd": "get_config"})
        if cfg_res.get("ok"):
            self.config = cfg_res.get("config", {})
        self.ui_lang = resolve_lang(self.config.get("ui_language", "auto"))
        self.apply_theme()

    def do_command_line(self, command_line):
        args = command_line.get_arguments()[1:]
        mode = self.initial_mode
        for arg in args:
            if arg.startswith("--mode="):
                mode = arg.split("=", 1)[1]
        self._ensure_initialized()
        if mode == "pill":
            self.show_pill()
        elif mode == "help":
            self.show_pill()
            self.pill.show_help_bubble()
        else:
            self.show_settings()
        return 0

    def _ensure_initialized(self):
        if self.pill is None:
            self.pill = FloatingPillWindow(self)
        self.apply_theme()
        if not self._ipc_thread_started:
            self._ipc_thread_started = True
            t = threading.Thread(target=self._subscribe_loop, daemon=True)
            t.start()

    def do_activate(self):
        self._ensure_initialized()
        if self.initial_mode == "pill":
            self.show_pill()
        elif self.initial_mode == "help":
            self.show_pill()
            self.pill.show_help_bubble()
        else:
            self.show_settings()

    def show_pill(self):
        if self.pill is None:
            self.pill = FloatingPillWindow(self)
        self.pill.apply_translations()
        self.pill.apply_palette(self.current_palette)
        # Do not call present() again when the floating pill is already visible:
        # repeated activation can raise/reactivate the window and steal the target
        # application's keyboard focus on some GNOME/XWayland combinations.
        if not self.pill.get_visible():
            self.pill.present()
            GLib.timeout_add(120, self.pill._apply_always_on_top)

    def show_settings(self):
        if self.settings_win is None:
            self.settings_win = SettingsWindow(self)
        self.settings_win.present()

    def apply_theme(self):
        style_mgr = Adw.StyleManager.get_default()
        sys_dark = style_mgr.get_dark()
        mode = self.config.get("theme_mode", "system")
        if mode == "light":
            style_mgr.set_color_scheme(Adw.ColorScheme.FORCE_LIGHT)
        elif mode == "dark":
            style_mgr.set_color_scheme(Adw.ColorScheme.FORCE_DARK)
        elif mode == "custom":
            self.current_palette = resolve_palette(self.config, system_is_dark=sys_dark)
            style_mgr.set_color_scheme(
                Adw.ColorScheme.FORCE_DARK if self.current_palette["is_dark"] else Adw.ColorScheme.FORCE_LIGHT
            )
        else:
            style_mgr.set_color_scheme(Adw.ColorScheme.DEFAULT)

        self.current_palette = resolve_palette(self.config, system_is_dark=sys_dark)
        self.css_provider.load_from_data(build_css(self.current_palette).encode("utf-8"))
        if self.pill:
            self.pill.apply_palette(self.current_palette)
            self.pill.mic_btn.set_animations(self.config.get("animations_enabled", True))
        if self.settings_win and self.settings_win.preview_mic:
            self.settings_win.preview_mic.set_colors(self.current_palette["mic"])

    def update_config(self, patch: dict, rebuild_ui: bool = False):
        self.config.update(patch)
        self.ui_lang = resolve_lang(self.config.get("ui_language", "auto"))
        send_ipc({"cmd": "set_config", "config": self.config})
        self.apply_theme()
        if self.pill:
            self.pill.apply_translations()
        if rebuild_ui and self.settings_win:
            self.settings_win.rebuild()

    def _subscribe_loop(self):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.connect(socket_path())
                s.sendall((json.dumps({"cmd": "subscribe"}) + "\n").encode("utf-8"))
                buf = b""
                while True:
                    chunk = s.recv(4096)
                    if not chunk:
                        break
                    buf += chunk
                    while b"\n" in buf:
                        line, buf = buf.split(b"\n", 1)
                        try:
                            ev = json.loads(line.decode("utf-8").strip())
                            GLib.idle_add(self._handle_event, ev)
                        except Exception:
                            pass
        except Exception:
            pass

    def _handle_event(self, ev: dict) -> bool:
        kind = ev.get("event")
        if kind == "state":
            self.engine_state = ev.get("state", "idle")
            if self.pill:
                self.pill.update_state(
                    self.engine_state,
                    ev.get("error_code"),
                    ev.get("error_detail"),
                )
        elif kind == "level":
            if self.pill:
                self.pill.mic_btn.set_level(ev.get("rms", 0.0))
        elif kind == "partial":
            if self.pill:
                self.pill.set_partial(ev.get("text", ""))
        elif kind == "final":
            if self.pill:
                self.pill.set_final(
                    ev.get("text", ""),
                    bool(ev.get("injected", True)),
                    ev.get("error"),
                )
        elif kind == "download_progress":
            if self.settings_win:
                self.settings_win.update_download_progress(
                    ev.get("target", ""),
                    int(ev.get("percent", 0)),
                    ev.get("status", ""),
                    ev.get("message", ""),
                )
        elif kind == "ui_command":
            mode = ev.get("mode", "pill")
            if mode == "settings":
                self.show_settings()
            elif mode == "help":
                self.show_pill()
                self.pill.show_help_bubble()
            else:
                self.show_pill()
        elif kind == "config_updated":
            self.config = ev.get("config", self.config)
            self.ui_lang = resolve_lang(self.config.get("ui_language", "auto"))
            self.apply_theme()
        return False


def main():
    # Match StartupWMClass in voxora.desktop so Ubuntu dock displays the Voxora logo under XWayland
    GLib.set_prgname("io.github.voxora.Voxora")
    GLib.set_application_name("Voxora")
    mode = "settings"
    for arg in sys.argv[1:]:
        if arg.startswith("--mode="):
            mode = arg.split("=", 1)[1]
    app = VoxoraApp(initial_mode=mode)
    raise SystemExit(app.run(sys.argv))


if __name__ == "__main__":
    main()
