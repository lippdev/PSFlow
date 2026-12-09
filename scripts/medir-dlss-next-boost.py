"""Resume uma sessão por diretório, com stream.log e frames.log do mesmo teste."""

import argparse
import csv
import re
import statistics
import sys
from pathlib import Path


def measure(directory):
    log = (directory / "stream.log").read_text(encoding="utf-8", errors="replace")
    frames = (directory / "frames.log").read_text(encoding="utf-8", errors="replace")

    def single(pattern, text):
        values = set(re.findall(pattern, text, re.MULTILINE))
        if len(values) != 1:
            raise ValueError(f"registro ausente ou ambíguo para {pattern}")
        return values.pop()

    target = single(r"Create DLSS \d+x\d+ -> (\d+x\d+) .*Success\) handle=non-null", log)
    flow = single(r"\[nvof-quality\] requested=(\d+) ", log)
    video = single(r"videoHwnd=0x([\da-fA-F]+)", log)
    capture = single(r"next-boost @source ([\da-fA-F]+) \d+ \d+ wgc window", log)
    generator = single(r"taking window ([\da-fA-F]+) at", frames)
    if len({int(handle, 16) for handle in (video, capture, generator)}) != 1:
        raise ValueError("os registros pertencem a janelas diferentes")
    if ("nvOFInit status=0" not in log or log.count("[frame-flow] state=closed") != 1
            or single(r"next-boost @mfg (\d+)\s*$", log) != "2"
            or "MSM FG 2x enabled" not in frames or "next-boost @error" in log):
        raise ValueError("a sessão de DLSS com fluxo óptico e Next Boost 2× não foi confirmada")
    if any(5 <= float(t) <= 17 for t in re.findall(
            r"^\s*([\d.]+)\s+# .*output hidden", frames, re.MULTILINE)):
        raise ValueError("a saída do gerador ficou oculta durante a medição")

    timings = []
    for line in log.splitlines():
        if "[player-timing]" in line:
            row = dict(re.findall(r"(\w+)=([\d.]+)", line))
            if 240 <= int(row["processed"]) <= 1100:
                timings.append(row)
    if len(timings) < 7 or any(float(row["gpuSrP95Ms"]) <= 0 for row in timings):
        raise ValueError("amostras insuficientes com SR ativa")

    presents = [(float(t), kind, float(lag)) for t, kind, lag in re.findall(
        r"^\s*([\d.]+)\s+[\d.]+ ms\s+(REAL|made)\s+\d+\s+([-\d.]+) ms", frames, re.MULTILINE
    ) if 5 <= float(t) <= 17]
    if (not presents or presents[-1][0] - presents[0][0] < 11.5
            or {kind for _, kind, _ in presents} != {"REAL", "made"}):
        raise ValueError("trecho incompleto de apresentações reais e geradas")

    elapsed = presents[-1][0] - presents[0][0]
    ready = statistics.median(float(row["gpuReadyP95Ms"]) for row in timings)
    real = sum(kind == "REAL" for _, kind, _ in presents[1:])
    phase = statistics.median(lag for _, _, lag in presents)
    return (directory.name, target, flow, round(ready, 3), round(real / elapsed, 2),
            round((len(presents) - 1) / elapsed, 2), round(phase, 2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("diretorios", nargs="+", type=Path)
    directories = parser.parse_args().diretorios
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("sessao", "alvo_dlss", "perfil_nvof", "gpu_ready_p95_ms",
                     "fps_reais", "fps_next_boost", "atraso_fase_mediano_ms"))
    for directory in directories:
        try:
            writer.writerow(measure(directory))
        except (OSError, ValueError, KeyError) as error:
            parser.exit(1, f"{directory}: {error}\n")
