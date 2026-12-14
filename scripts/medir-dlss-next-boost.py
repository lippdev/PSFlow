"""Summarize each session using stream.log and frames.log from the same run."""

import argparse
import csv
import math
import re
import statistics
import sys
from pathlib import Path


def measure_presentmon(directory):
    log = (directory / "stream.log").read_text(encoding="utf-8", errors="replace")
    pids = set(re.findall(r"next-boost generator=.*? pid=(\d+)", log))
    if len(pids) != 1:
        raise ValueError("expected one Next Boost process for this recording")
    pid = pids.pop()
    displayed = set()
    chains = set()
    with (directory / "present.csv").open(encoding="utf-8-sig", newline="") as trace:
        for row in csv.DictReader(trace):
            if row["ProcessID"] != pid or row["Application"].lower() != "nvngx.dll":
                continue
            # PresentMon can lose the swap chain ID on synchronized flips.
            # Exclude auxiliary events and count each display timestamp once.
            if row["SyncInterval"] != "1" or row["MsUntilDisplayed"] == "NA":
                continue
            chain = int(row["SwapChainAddress"], 16)
            if chain:
                chains.add(chain)
            start = float(row["TimeInMs"])
            # A flip already in flight at trace start can have a wrapped QPC offset.
            if start >= 2**63 / 10_000:
                continue
            stamp = start + float(row["MsUntilDisplayed"])
            if not math.isfinite(stamp):
                raise ValueError("invalid display timestamp")
            displayed.add(round(stamp, 4))
    times = sorted(displayed)
    if len(chains) != 1 or len(times) < 100 or times[-1] - times[0] < 1000:
        raise ValueError("insufficient or ambiguous synchronized Next Boost output")
    intervals = sorted(b - a for a, b in zip(times, times[1:]))
    fps = 1000 * len(intervals) / (times[-1] - times[0])
    p99 = intervals[math.ceil(len(intervals) * .99) - 1]
    threshold = 1.5 * statistics.median(intervals)
    return (directory.name, pid, round(fps, 2), round(p99, 3),
            round(intervals[-1], 3), sum(ms > threshold for ms in intervals))


def measure(directory):
    log = (directory / "stream.log").read_text(encoding="utf-8", errors="replace")
    frames = (directory / "frames.log").read_text(encoding="utf-8", errors="replace")

    def single(pattern, text):
        values = set(re.findall(pattern, text, re.MULTILINE))
        if len(values) != 1:
            raise ValueError(f"missing or ambiguous log entry for {pattern}")
        return values.pop()

    target = single(r"Create DLSS \d+x\d+ -> (\d+x\d+) .*Success\) handle=non-null", log)
    flow = single(r"\[nvof-quality\] requested=(\d+) ", log)
    video = single(r"videoHwnd=0x([\da-fA-F]+)", log)
    capture = single(r"next-boost @source ([\da-fA-F]+) \d+ \d+ wgc window", log)
    generator = single(r"taking window ([\da-fA-F]+) at", frames)
    if len({int(handle, 16) for handle in (video, capture, generator)}) != 1:
        raise ValueError("the logs describe different windows")
    if ("nvOFInit status=0" not in log or log.count("[frame-flow] state=closed") != 1
            or single(r"next-boost @mfg (\d+)\s*$", log) != "2"
            or "MSM FG 2x enabled" not in frames or "next-boost @error" in log):
        raise ValueError("could not confirm DLSS with optical flow and Next Boost 2×")
    if any(5 <= float(t) <= 17 for t in re.findall(
            r"^\s*([\d.]+)\s+# .*output hidden", frames, re.MULTILINE)):
        raise ValueError("the generator output was hidden during measurement")

    timings = []
    for line in log.splitlines():
        if "[player-timing]" in line:
            row = dict(re.findall(r"(\w+)=([\d.]+)", line))
            if 240 <= int(row["processed"]) <= 1100:
                timings.append(row)
    if len(timings) < 7 or any(float(row["gpuSrP95Ms"]) <= 0 for row in timings):
        raise ValueError("insufficient samples with super resolution active")

    presents = [(float(t), kind, float(lag)) for t, kind, lag in re.findall(
        r"^\s*([\d.]+)\s+[\d.]+ ms\s+(REAL|made)\s+\d+\s+([-\d.]+) ms", frames, re.MULTILINE
    ) if 5 <= float(t) <= 17]
    if (not presents or presents[-1][0] - presents[0][0] < 11.5
            or {kind for _, kind, _ in presents} != {"REAL", "made"}):
        raise ValueError("incomplete interval of real and generated presentations")

    elapsed = presents[-1][0] - presents[0][0]
    ready = statistics.median(float(row["gpuReadyP95Ms"]) for row in timings)
    real = sum(kind == "REAL" for _, kind, _ in presents[1:])
    phase = statistics.median(lag for _, _, lag in presents)
    return (directory.name, target, flow, round(ready, 3), round(real / elapsed, 2),
            round((len(presents) - 1) / elapsed, 2), round(phase, 2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directories", nargs="+", type=Path)
    parser.add_argument("--presentmon", action="store_true", help="Read present.csv and stream.log for synchronized Next Boost output")
    args = parser.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    if args.presentmon:
        writer.writerow(("session", "pid", "display_fps", "p99_ms", "max_ms", "long_intervals"))
    else:
        writer.writerow(("sessao", "alvo_dlss", "perfil_nvof", "gpu_ready_p95_ms",
                         "fps_reais", "fps_next_boost", "atraso_fase_mediano_ms"))
    for directory in args.directories:
        try:
            writer.writerow(measure_presentmon(directory) if args.presentmon else measure(directory))
        except (OSError, ValueError, KeyError) as error:
            parser.exit(1, f"{directory}: {error}\n")
