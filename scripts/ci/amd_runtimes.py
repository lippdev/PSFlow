"""Stage optional maintainer-supplied GPU bundles in the directories Veyra opens."""

from pathlib import Path
import shutil


REQUIRED = {
    "amd/fidelityfx": ("amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll"),
    "amd-nr": ("LmxxfNrRuntime.dll", "LmxxfNrRuntime-Original.dll"),
    "amd-nr-rdna3": (
        "veyra_amd_nr_worker.exe", "nvngx_dlssnr.dll", "zluda/nvcuda.dll",
        "zluda/nvngx.dll", "zluda/nvapi64.dll", "zluda/zluda_real.dll",
        "kernels/kernels.txt", "cache/ComputeCache/coverage.txt", "cache/ComputeCache/zluda2.db",
    ),
}


def stage_amd_runtimes(source: Path, destination: Path):
    bundles = [name for name in REQUIRED if (source / name).is_dir()]
    if not bundles:
        raise ValueError(f"No recognized AMD runtime bundle in {source}")
    for name in bundles:
        root = source / name
        for file in REQUIRED[name]:
            if not (root / file).is_file() or not (root / file).stat().st_size:
                raise ValueError(f"Incomplete AMD bundle: {name}/{file}")
        if name == "amd-nr" and not any(p.is_file() and p.stat().st_size for p in (root / "assets").rglob("*")):
            raise ValueError("Missing AMD NR model data in amd-nr/assets")
    for name in bundles:
        shutil.copytree(source / name, destination / name)
