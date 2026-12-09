import hashlib
from importlib import import_module
import os
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

from publish import verify_assets, verify_installer


class ReleaseAssets(unittest.TestCase):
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
