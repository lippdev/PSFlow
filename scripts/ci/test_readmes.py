"""Check navigation between the published READMEs and guides."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
README_LANGUAGES = sorted(path.name for path in ROOT.glob("README*.md"))


class ReadmeLinks(unittest.TestCase):
    def test_readmes_link_to_each_other_and_existing_guides(self):
        for name in README_LANGUAGES:
            with self.subTest(name=name):
                text = (ROOT / name).read_text("utf-8")
                for other in README_LANGUAGES:
                    if other != name:
                        self.assertIn(f"]({other})", text.split("\n\n", 2)[1])
                for link in re.findall(r"\]\(([^)\s]+)\)", text):
                    if not link.startswith(("https://", "http://", "#")):
                        self.assertTrue((ROOT / link.split("#")[0]).is_file(), (name, link))
