import hashlib
from contextlib import chdir
from importlib import import_module
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from publish import publication_flags, publish, verify_assets, verify_installer


class ReleaseAssets(unittest.TestCase):
    def test_beta3_is_published_as_latest_and_other_betas_remain_prereleases(self):
        self.assertEqual(publication_flags("0.1.0-beta.3"), ["--prerelease=false", "--latest"])
        self.assertEqual(publication_flags("0.1.0-beta.4"), ["--prerelease"])
        self.assertEqual(publication_flags("0.1.0+build-12"), ["--prerelease=false"])

    def test_resuming_a_beta3_draft_sets_visibility_when_the_assets_are_published(self):
        (self.directory / "Cargo.toml").write_text('[package]\nversion = "0.1.0-beta.3"\n', encoding="utf-8")
        files = [self.directory / name for name in ("PSFlow-Setup.exe", "SHA256SUMS.txt")]
        for file in files:
            file.write_bytes(b"fixture")
        draft = {"draft": True, "prerelease": True, "target_commitish": "abc123"}
        uploaded = [{"name": file.name, "state": "uploaded", "size": file.stat().st_size} for file in files]
        env = {"GITHUB_REF": "refs/heads/main", "GITHUB_SHA": "abc123", "GITHUB_REPOSITORY": "example/PSFlow"}
        with (chdir(self.directory), patch.dict(os.environ, env),
              patch("publish.verify_installer", return_value=files),
              patch("publish.release_by_tag", side_effect=[draft, {**draft, "assets": uploaded}]),
              patch("publish.subprocess.run") as run):
            run.return_value.stdout = ""
            publish(self.directory)
        commands = [call.args[0] for call in run.call_args_list if call.args[0][0] == "gh"]
        self.assertEqual([cmd[2] for cmd in commands], ["upload", "edit"])
        self.assertEqual(commands[-1], ["gh", "release", "edit", "v0.1.0-beta.3", "--draft=false",
                                        "--prerelease=false", "--latest", "--repo", "example/PSFlow"])

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.version = "0.1.0-beta.1"
        self.archive = self.directory / f"PSFlow-{self.version}-windows-x64.zip"

    def make_package(self, names):
        with ZipFile(self.archive, "w") as bundle:
            for name in names:
                bundle.writestr(name, b"test fixture")
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        (self.directory / "SHA256SUMS.txt").write_text(f"{digest}  {self.archive.name}\n")

    def test_verified_package(self):
        self.make_package(["psflow.exe", "portal_media.dll", "shaders/PresentBlit_vs.dxil", "shaders/PresentBlit_ps.dxil"])
        self.assertEqual(verify_assets(self.directory, self.version)[0], self.archive)

    def test_missing_bridge_blocks_publication(self):
        self.make_package(["psflow.exe", "shaders/PresentBlit_vs.dxil", "shaders/PresentBlit_ps.dxil"])
        with self.assertRaisesRegex(ValueError, "Incomplete"):
            verify_assets(self.directory, self.version)

    def test_corrupt_archive_blocks_publication(self):
        self.make_package(["psflow.exe", "portal_media.dll", "shaders/PresentBlit_vs.dxil", "shaders/PresentBlit_ps.dxil"])
        with self.archive.open("ab") as data:
            data.write(b"changed after checksum")
        with self.assertRaisesRegex(ValueError, "SHA256"):
            verify_assets(self.directory, self.version)

    def test_installer_must_be_a_checksummed_windows_executable(self):
        setup = self.directory / "PSFlow-Setup.exe"
        header = b"MZ" + bytes(58) + (64).to_bytes(4, "little")
        setup.write_bytes(header + b"PE\0\0")
        sums = self.directory / "SHA256SUMS.txt"
        def update_sum():
            sums.write_text(f"{hashlib.sha256(setup.read_bytes()).hexdigest()}  {setup.name}\n", encoding="ascii")
        update_sum()
        self.assertEqual(verify_installer(self.directory), (setup, sums))
        setup.write_bytes(header + b"bad!")
        with self.assertRaisesRegex(ValueError, "SHA256"):
            verify_installer(self.directory)
        update_sum()
        with self.assertRaisesRegex(ValueError, "Invalid Windows installer"):
            verify_installer(self.directory)

    def test_registry_license_with_epoch_timestamp_survives_packaging(self):
        stage = self.directory / "contents"
        stage.mkdir()
        license_file = stage / "LICENSE"
        license_file.write_bytes(b"package notice")
        os.utime(license_file, (0, 0))
        import_module("package-windows").archive_stage(stage, self.archive)
        with ZipFile(self.archive) as result:
            self.assertEqual(result.read("LICENSE"), license_file.read_bytes())
