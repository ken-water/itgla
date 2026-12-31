"""Focused contracts for generated localization (no network or user workspace)."""
import json
from pathlib import Path
import re
import unittest

from localization import GermanPage, ROOT, catalog, website_catalog


class LocalizationTests(unittest.TestCase):
    def test_every_bundled_ui_message_has_a_translation(self):
        values = catalog()
        for path in (ROOT / "ui").glob("*.slint"):
            for match in re.finditer(r'@tr\("((?:[^"\\]|\\.)*)"\)', path.read_text(encoding="utf-8")):
                source = match[1]
                self.assertTrue(source in values or source == "en", f"{path.name}: {source}")

    def test_german_and_french_pages_cover_source_and_keep_reciprocal_locale_links(self):
        pages = {p.name for p in (ROOT / "website").glob("*.html")}
        for language in ("de", "fr"):
            values = website_catalog(language)
            self.assertTrue(len(values) > 1500, language)
            for page in pages:
                parser = GermanPage(values, pages, language)
                parser.feed((ROOT / "website" / page).read_text(encoding="utf-8"))
                self.assertEqual(parser.missing, set(), f"{language}: {page}")
                localized = (ROOT / f"website/{language}" / page).read_text(encoding="utf-8")
                self.assertIn(f'<html lang="{language}">', localized, page)
                for alternate in ("en", "de", "fr"):
                    self.assertIn(f'hreflang="{alternate}"', localized, f"{language}: {page}")

    def test_french_pages_and_scripts_are_generated_for_all_english_pages(self):
        pages = {p.name for p in (ROOT / "website").glob("*.html")}
        self.assertEqual({p.name for p in (ROOT / "website/fr").glob("*.html")}, pages)
        runtime = (ROOT / "website/locale-fr.js").read_text(encoding="utf-8")
        self.assertIn("window.ITGLA_FR", runtime)

    def test_parser_preserves_code_data_and_download_destinations(self):
        parser = GermanPage({"Settings": "Einstellungen", "A & B": "A und B"}, {"plans.html"})
        parser.feed('<p>A &amp; B</p><code>Settings</code><a href="/plans.html#team">Settings</a><a href="/downloads/v1/app.exe">Settings</a><script>const x="Settings";</script>')
        html = ''.join(parser.parts)
        self.assertIn('<p>A und B</p>', html)
        self.assertIn('<code>Settings</code>', html)
        self.assertIn('href="/de/plans.html#team"', html)
        self.assertIn('href="/downloads/v1/app.exe"', html)
        self.assertIn('const x="Settings";', html)

    def test_generated_desktop_dictionaries_match_both_sources(self):
        for language in ("de", "fr"):
            expected = catalog(language)
            expected["en"] = language
            actual = json.loads((ROOT / f"locales/desktop-{language}.json").read_text(encoding="utf-8"))
            self.assertEqual(actual, expected)

    def test_every_french_desktop_placeholder_matches_its_source(self):
        english = catalog("de")
        french = catalog("fr")
        for key, value in english.items():
            if key in french:
                source_tokens = sorted(re.findall(r"\{[^{}]*\}", key))
                translated_tokens = sorted(re.findall(r"\{[^{}]*\}", french[key]))
                self.assertEqual(source_tokens, translated_tokens, key)


if __name__ == "__main__":
    unittest.main()
