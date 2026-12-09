"""Validate every embedded language catalog."""
import json
from pathlib import Path
import re
import string
import unittest

ROOT = Path(__file__).resolve().parents[2]


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate translation key: {key}")
        result[key] = value
    return result


def placeholders(message):
    return {field for _, field, _, _ in string.Formatter().parse(message) if field is not None}


class Translations(unittest.TestCase):
    def test_catalogs_cover_ui_schema_and_preserve_placeholders(self):
        sources = "\n".join(file.read_text("utf-8") for file in (ROOT / "src").glob("*.rs"))
        required = set(re.findall(r'\b(?:tr\(|msg!\()\s*"([^"\\]+)"', sources))
        required.update(re.findall(r'const (?:PIP_\w+|NEXT_BOOST_IN_PIP): &str =\s*"([^"]+)"', sources))
        for group, label in re.findall(r'FIELD\("([^"]+)", "([^"]+)"', (ROOT / "quality.def").read_text("utf-8")):
            required.update((group, label))
        catalogs = {}
        for file in sorted((ROOT / "locales").glob("*.json")):
            catalog = json.loads(file.read_text("utf-8"), object_pairs_hook=unique_keys)
            code = catalog["code"]
            self.assertEqual(code, file.stem)
            self.assertTrue(catalog["name"].strip())
            self.assertEqual(len(catalog["decimal"]), 1)
            self.assertEqual(len(catalog["group"]), 1)
            self.assertNotEqual(catalog["decimal"], catalog["group"])
            catalogs[code] = catalog["messages"]
        self.assertTrue({"en", "es", "pt-BR"}.issubset(catalogs))
        self.assertEqual(catalogs.pop("en"), {})  # English strings are the message IDs in Rust.
        reference = set(catalogs["pt-BR"])
        for code, messages in catalogs.items():
            with self.subTest(code=code):
                self.assertEqual(set(messages), reference)
                self.assertFalse(required - messages.keys(), sorted(required - messages.keys()))
                for source, translation in messages.items():
                    self.assertTrue(translation.strip(), (code, source))
                    self.assertEqual(placeholders(source), placeholders(translation), (code, source))
