"""Pure native GTK4 animated widgets (zero python3-gi-cairo dependency!).

Uses a razor-sharp symmetrical SVG microphone icon centered inside a clean
theme-colored circular button with reactive pulsing rings.
"""

import math
import os
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib


def _mic_icon_path() -> str | None:
    """Use a tiny pre-rasterized PNG; no SVG renderer or runtime conversion."""
    here = os.path.dirname(os.path.abspath(__file__))
    for candidate in (
        os.path.join(here, "..", "data", "icons", "voxora-mic.png"),
        os.path.expanduser("~/.local/share/voxora/ui/voxora-mic.png"),
    ):
        if os.path.isfile(candidate):
            return candidate
    return None


class AnimatedMicButton(Gtk.Overlay):
    """Perfectly centered circular microphone button themed strictly to user color."""

    def __init__(self, size: int = 72, on_click=None):
        super().__init__()
        # Force even size for pixel-exact centering
        self._size = size if size % 2 == 0 else size + 1
        self._btn_d = 54 if self._size <= 76 else 64
        self._on_click = on_click
        self._state = "idle"  # idle | loading | listening | error
        self._level = 0.0
        self._smooth_level = 0.0
        self._phase = 0.0
        self._mic_color = "#1e78e8"
        self._animations = True

        self.set_size_request(self._size, self._size)
        self.set_halign(Gtk.Align.CENTER)
        self.set_valign(Gtk.Align.CENTER)
        self.set_can_focus(False)

        # Outer halo / reactive pulse ring (strictly square & centered)
        self._ring_css = Gtk.CssProvider()
        self._ring = Gtk.Box()
        self._ring.set_halign(Gtk.Align.CENTER)
        self._ring.set_valign(Gtk.Align.CENTER)
        self._ring.set_can_target(False)
        self._ring.set_can_focus(False)
        self._ring.get_style_context().add_provider(
            self._ring_css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        self.set_child(self._ring)

        # Main circular button — never steals focus from user's text field!
        self._btn_css = Gtk.CssProvider()
        self._btn = Gtk.Button()
        self._btn.set_halign(Gtk.Align.CENTER)
        self._btn.set_valign(Gtk.Align.CENTER)
        self._btn.set_cursor_from_name("pointer")
        self._btn.set_can_focus(False)
        self._btn.set_focus_on_click(False)
        self._btn.set_focusable(False)
        self._btn.set_size_request(self._btn_d, self._btn_d)
        self._btn.get_style_context().add_provider(
            self._btn_css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )

        # Crisp symmetrical white microphone SVG centered inside the button
        raster_icon = _mic_icon_path()
        if raster_icon:
            self._icon = Gtk.Image.new_from_file(raster_icon)
        else:
            self._icon = Gtk.Image.new_from_icon_name("audio-input-microphone-symbolic")
        self._icon.set_pixel_size(28 if self._btn_d <= 56 else 32)
        self._icon.set_halign(Gtk.Align.CENTER)
        self._icon.set_valign(Gtk.Align.CENTER)
        self._icon.set_margin_start(0)
        self._icon.set_margin_end(0)
        self._icon.set_margin_top(0)
        self._icon.set_margin_bottom(0)
        self._btn.set_child(self._icon)

        self._btn.connect("clicked", lambda *_: self._on_click() if self._on_click else None)
        self.add_overlay(self._btn)

        self._apply_visuals()
        self._timer_id = GLib.timeout_add(45, self._tick)

    def _effective_color(self) -> str:
        # Always honor the user's chosen theme color — never force jarring red!
        return self._mic_color or "#1e78e8"

    def _apply_visuals(self):
        color = self._effective_color()
        btn_d = self._btn_d
        pulse = 0.0
        if self._state in ("listening", "loading") and self._animations:
            pulse = (0.5 + 0.5 * math.sin(self._phase)) * 6.0

        extra = int(pulse + self._smooth_level * 12.0) if self._state == "listening" else int(pulse)
        ring_d = min(self._size + 12, btn_d + 10 + extra)
        if ring_d % 2 != 0:
            ring_d += 1
        ring_alpha = 0.28 if self._state != "listening" else min(0.54, 0.28 + self._smooth_level * 0.28)

        self._ring.set_size_request(ring_d, ring_d)
        ring_css = f"""
        box {{
            background-color: alpha({color}, {ring_alpha:.2f});
            border-radius: 999px;
            min-width: {ring_d}px;
            min-height: {ring_d}px;
            margin: 0;
            padding: 0;
        }}
        """
        btn_css = f"""
        button {{
            background-color: {color};
            background-image: none;
            color: #ffffff;
            border: none;
            border-radius: 999px;
            min-width: {btn_d}px;
            min-height: {btn_d}px;
            margin: 0;
            padding: 0;
            box-shadow: 0 3px 10px alpha(black, 0.26);
        }}
        button:hover {{
            box-shadow: 0 4px 14px alpha({color}, 0.55);
        }}
        button:active {{
            transform: scale(0.94);
        }}
        button image {{
            color: #ffffff;
            margin: 0;
            padding: 0;
        }}
        """
        self._ring_css.load_from_data(ring_css.encode("utf-8"))
        self._btn_css.load_from_data(btn_css.encode("utf-8"))

    def set_state(self, state: str):
        self._state = state
        self._apply_visuals()

    def set_level(self, rms: float):
        self._level = max(0.0, min(1.0, float(rms)))

    def set_colors(self, mic_hex: str):
        self._mic_color = mic_hex
        self._apply_visuals()

    def set_animations(self, enabled: bool):
        self._animations = enabled
        self._apply_visuals()

    def _tick(self) -> bool:
        self._smooth_level += (self._level - self._smooth_level) * 0.35
        if self._state in ("listening", "loading") and self._animations:
            self._phase = (self._phase + 0.22) % (2.0 * math.pi)
            self._apply_visuals()
        elif abs(self._smooth_level) > 0.01:
            self._level *= 0.80
            self._apply_visuals()
        return True


class BubbleTail(Gtk.Box):
    """Small downward-pointing pointer connecting the callout bubble to the pill — pure GTK4."""

    def __init__(self):
        super().__init__()
        self.set_halign(Gtk.Align.CENTER)
        self.set_valign(Gtk.Align.START)
        self.set_size_request(14, 9)
        self._css = Gtk.CssProvider()
        self._diamond = Gtk.Label(label="▼")
        self._diamond.set_halign(Gtk.Align.CENTER)
        self._diamond.get_style_context().add_provider(
            self._css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        self.append(self._diamond)
        self.set_colors("#2f2f33", "#424248")

    def set_colors(self, fill_hex: str, border_hex: str):
        css = f"""
        label {{
            color: {fill_hex};
            font-size: 13px;
            margin-top: -5px;
            text-shadow: 0 1px 0 {border_hex};
        }}
        """
        self._css.load_from_data(css.encode("utf-8"))
