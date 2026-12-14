import csv
from io import StringIO
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class MeasurementReport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)
        self.stream = self.path / "stream.log"
        self.frames = self.path / "frames.log"
        self.stream.write_text(
            "Create DLSS 1920x1080 -> 2560x1440 (Success) handle=non-null\n"
            "[nvof-quality] requested=1 active\nvideoHwnd=0x123\nnext-boost @source 123 1150 680 wgc window\n"
            "next-boost @mfg 2\nnvOFInit status=0\n[frame-flow] state=closed\n"
            + "".join(f"[player-timing] processed={i} gpuReadyP95Ms=7.5 gpuSrP95Ms=2.5\n"
                      for i in range(240, 781, 60)), encoding="utf-8")
        self.frames.write_text("taking window 123 at 0\nMSM FG 2x enabled\n" + "".join(
            f"{5 + i / 120:.6f} 8.33 ms {'made' if i % 2 else 'REAL'} {i} 3.0 ms\n"
            for i in range(1441)), encoding="utf-8")

    def measure(self, *options):
        script = Path(__file__).resolve().parents[1] / "medir-dlss-next-boost.py"
        return subprocess.run([sys.executable, script, *options, self.path], capture_output=True, text=True)

    def test_presentmon_keeps_synchronized_frames_without_a_chain_id(self):
        with self.stream.open("a") as log:
            print("next-boost generator=Next Boost FG pid=42", file=log)
        with (self.path / "present.csv").open("w") as trace:
            print("Application,ProcessID,SwapChainAddress,SyncInterval,TimeInMs,MsUntilDisplayed", file=trace)
            for i in range(241):
                chain = "0x0" if i % 4 == 1 else "0x123"
                print(f"nvngx.dll,42,{chain},1,{i * 1000 / 120},2", file=trace)
            print("nvngx.dll,42,0x0,-1,12,1", file=trace)
            print("nvngx.dll,43,0x321,1,14,2", file=trace)
            print("nvngx.dll,42,0x123,1,18,NA", file=trace)
            print("nvngx.dll,42,0x123,1,1844674407370952.8,1", file=trace)
        result = self.measure("--presentmon")
        self.assertEqual(result.returncode, 0, result.stderr)
        row, = csv.DictReader(StringIO(result.stdout))
        self.assertEqual(float(row["display_fps"]), 120)
        self.assertAlmostEqual(float(row["p99_ms"]), 8.333, places=3)
        self.assertEqual(int(row["long_intervals"]), 0)
        with (self.path / "present.csv").open("a") as trace:
            print("nvngx.dll,42,0x123,1,2025,2", file=trace)
        delayed, = csv.DictReader(StringIO(self.measure("--presentmon").stdout))
        self.assertEqual(int(delayed["long_intervals"]), 1)
        self.assertEqual(float(delayed["max_ms"]), 25)
        with self.stream.open("a") as log:
            print("next-boost generator=Next Boost FG pid=43", file=log)
        self.assertNotEqual(self.measure("--presentmon").returncode, 0)

    def test_known_1440p_trace(self):
        run = self.measure()
        self.assertEqual(run.returncode, 0, run.stderr)
        row, = csv.DictReader(StringIO(run.stdout))
        self.assertEqual(row["alvo_dlss"], "2560x1440")
        self.assertEqual([float(row[k]) for k in ("fps_reais", "fps_next_boost", "gpu_ready_p95_ms")], [60, 120, 7.5])

    def test_mixed_sessions_are_rejected(self):
        self.frames.write_text(self.frames.read_text().replace("window 123", "window 456"))
        self.assertNotEqual(self.measure().returncode, 0)

    def test_hidden_output_is_rejected(self):
        with self.frames.open("a") as out:
            print("8.5 # capture: output hidden", file=out)
        self.assertNotEqual(self.measure().returncode, 0)


if __name__ == "__main__":
    unittest.main()
