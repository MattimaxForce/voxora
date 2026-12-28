import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "ui"))

import i18n
import style


class TestI18n(unittest.TestCase):
    def test_italian_and_english_keys_match(self):
        it_keys = set(i18n.TRANSLATIONS["it"].keys())
        en_keys = set(i18n.TRANSLATIONS["en"].keys())
        self.assertEqual(it_keys, en_keys)

    def test_shortcut_humanize(self):
        self.assertEqual(i18n.humanize_shortcut("<Super><Alt>h"), "Super + Alt + h")
        self.assertEqual(i18n.humanize_shortcut("<Control><Shift>v"), "Ctrl + Shift + v")

    def test_help_formatting(self):
        msg = i18n.tr("it", "help_shortcut", shortcut="Super + Alt + H")
        self.assertIn("Super + Alt + H", msg)


class TestStyle(unittest.TestCase):
    def test_custom_theme_palette(self):
        cfg = {
            "theme_mode": "custom",
            "custom_window_color": "#101218",
            "custom_mic_color": "#ff5500",
            "custom_text_color": "#ffffff",
        }
        pal = style.resolve_palette(cfg)
        self.assertEqual(pal["window_bg"], "#101218")
        self.assertEqual(pal["mic"], "#ff5500")
        self.assertTrue(pal["is_dark"])

    def test_light_and_dark_css_generation(self):
        for mode in ("light", "dark", "system", "custom"):
            pal = style.resolve_palette({"theme_mode": mode})
            css = style.build_css(pal)
            self.assertIn(".voxora-pill-card", css)
            self.assertIn(".voxora-bubble-card", css)
            self.assertIn(".voxora-bottom-switcher", css)


if __name__ == "__main__":
    unittest.main()
