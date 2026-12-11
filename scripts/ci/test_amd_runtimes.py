from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from amd_runtimes import REQUIRED, stage_amd_runtimes


class AmdRuntimeTests(unittest.TestCase):
    def test_model_bundles_preserve_nested_assets(self):
        with TemporaryDirectory() as tmp:
            source, dest = Path(tmp) / "source", Path(tmp) / "dest"
            for name in ("amd-nr", "amd-nr-rdna3"):
                for file in REQUIRED[name]:
                    path = source / name / file
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b"fixture")
            model = Path("amd-nr/assets/small/network.bin")
            (source / model).parent.mkdir(parents=True)
            (source / model).write_bytes(b"model fixture")
            stage_amd_runtimes(source, dest)
            self.assertEqual((dest / model).read_bytes(), b"model fixture")
            self.assertTrue((dest / "amd-nr-rdna3/cache/ComputeCache/zluda2.db").is_file())

    def test_partial_bundle_blocks_staging_before_any_copy(self):
        with TemporaryDirectory() as tmp:
            source, dest = Path(tmp) / "source", Path(tmp) / "dest"
            for name in ("amd/fidelityfx", "amd-nr"):
                root = source / name
                root.mkdir(parents=True)
                for file in REQUIRED[name]:
                    (root / file).write_bytes(b"fixture")
            with self.assertRaisesRegex(ValueError, "model data"):
                stage_amd_runtimes(source, dest)
            self.assertFalse(dest.exists())

    def test_standalone_upscaler_keeps_sidecars_in_runtime_directory(self):
        with TemporaryDirectory() as tmp:
            source, dest = Path(tmp) / "source", Path(tmp) / "dest"
            root = source / "amd/fidelityfx"
            root.mkdir(parents=True)
            for file in (*REQUIRED["amd/fidelityfx"], "NOTICE.txt"):
                (root / file).write_bytes(b"fixture")
            stage_amd_runtimes(source, dest)
            self.assertEqual(sorted(p.name for p in root.iterdir()),
                             sorted(p.name for p in (dest / "amd/fidelityfx").iterdir()))
            self.assertFalse((dest / "amd-nr").exists())
