from importlib import import_module
from pathlib import Path
import subprocess
import tempfile
import unittest


class ChiakiWorktree(unittest.TestCase):
    def test_pinned_stage_preserves_links_and_excludes_local_files(self):
        with tempfile.TemporaryDirectory() as directory:
            clean, stage = (Path(directory) / name for name in ("clean", "stage"))
            subprocess.run(["git", "init", "-q", clean], check=True)

            def git(tree, *args, **kwargs):
                return subprocess.check_output(["git", "-C", tree, *args], text=True, **kwargs).strip()

            # Git can check out a tracked symbolic link even when its target is absent.
            blob = git(clean, "hash-object", "-w", "--stdin", input="missing-resource")
            git(clean, "update-index", "--add", "--cacheinfo", f"120000,{blob},resource")
            git(clean, "-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgSign=false",
                "commit", "-q", "-m", "fixture")
            git(clean, "checkout-index", "-a")
            (clean / "local-only").write_text("outside the pinned tree", encoding="utf-8")

            commit = git(clean, "rev-parse", "HEAD")
            import_module("windows-native").stage_chiaki(clean, stage, commit)
            self.assertEqual(git(stage, "rev-parse", "HEAD"), commit)
            self.assertEqual(git(stage, "ls-files", "-s", "resource"), git(clean, "ls-files", "-s", "resource"))
            self.assertEqual(git(stage, "status", "--porcelain"), "")
            self.assertTrue((clean / "local-only").exists())
