"""Package the release binary, its linked media libraries and shaders from this build."""

import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED
from amd_runtimes import stage_amd_runtimes

ROOT = Path(__file__).resolve().parents[2]


def copy_media_libraries(stage, folders):
    # Only follow actual PE imports into the open-source build prefixes. System
    # libraries come with Windows or the Visual C++ Redistributable.
    libraries = {dll.name.lower(): dll for folder in folders for dll in folder.glob("*.dll")}
    pending = [stage / "psflow.exe", stage / "portal_media.dll"]
    while pending:
        binary = pending.pop()
        imports = subprocess.check_output(["dumpbin", "/nologo", "/dependents", binary],
                                          text=True, errors="replace")
        for name in re.findall(r"^\s*([\w.+-]+\.dll)\s*$", imports, re.I | re.M):
            source = libraries.get(name.lower())
            if source and not (stage / name).exists():
                pending.append(Path(shutil.copy2(source, stage / name)))


def notices(stage, args):
    licenses = stage / "licenses"
    licenses.mkdir()
    shutil.copy2(ROOT / "native/amd-antilag2/ffx_antilag2_dx12.h", licenses / "AMD-Anti-Lag-2.txt")
    shutil.copy2(ROOT / "LICENSE", stage)
    shutil.copy2(args.engine / "THIRD_PARTY_NOTICES.md", stage)
    shutil.copytree(args.engine / "licenses", licenses / "veyra")
    for sdk in args.sdk:
        for notice in sdk.iterdir():
            if notice.is_file() and notice.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
                dest = licenses / "sdk" / sdk.name
                dest.mkdir(parents=True, exist_ok=True)
                shutil.copy2(notice, dest)
    for manifest in [*ROOT.glob("assets/OFL-*.txt"), ROOT / "assets/LICENSE-Lucide.txt"]:
        shutil.copy2(manifest, licenses)
    shutil.copy2(args.dovi_source / "LICENSE", licenses / "libdovi.txt")
    for prefix in args.prefix:
        for notice in (prefix / "share").glob("*/copyright"):
            shutil.copy2(notice, licenses / f"vcpkg-{notice.parent.name}.txt")
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version=1", "--filter-platform=x86_64-pc-windows-msvc"],
        cwd=ROOT))
    crates = []
    for crate in metadata["packages"]:
        if not crate["source"]:
            continue
        name = f"{crate['name']}-{crate['version']}"
        crates.append({"name": name, "license": crate["license"], "repository": crate["repository"],
                       "source": f"https://crates.io/api/v1/crates/{crate['name']}/{crate['version']}/download"})
        path = Path(crate["manifest_path"]).parent
        files = {p for p in path.iterdir() if p.is_file()
                 and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"))}
        if crate["license_file"] and (path / crate["license_file"]).is_file():
            files.add(path / crate["license_file"])
        for file in files:
            dest = licenses / "rust" / name
            dest.mkdir(parents=True, exist_ok=True)
            shutil.copy2(file, dest / file.name)
    (licenses / "rust.json").write_text(json.dumps(crates, indent=2), encoding="utf-8")


def smoke(stage, version):
    identity = json.loads((stage / "runtime_local/config/ngx-local.json").read_text("utf-8"))
    if not identity.get("ngxProjectId") or not identity.get("engineVersion"):
        raise ValueError("Missing NGX engine identity")
    env = {**os.environ, "PATH": str(Path(os.environ["SystemRoot"]) / "System32")}
    actual = subprocess.check_output([stage / "psflow.exe", "--version"], cwd=stage, env=env, text=True).strip()
    if actual != f"PSFlow {version}":
        raise ValueError(f"Unexpected packaged version: {actual!r}")
    with os.add_dll_directory(str(stage)):
        codec = ctypes.CDLL(str(next(stage.glob("avcodec-*.dll"))))
        try:
            codec.avcodec_find_decoder_by_name.argtypes = [ctypes.c_char_p]
            codec.avcodec_find_decoder_by_name.restype = ctypes.c_void_p
            for name in (b"hevc", b"h264"):
                if not codec.avcodec_find_decoder_by_name(name):
                    raise ValueError(f"Missing packaged video decoder: {name.decode()}")
        finally:
            import _ctypes
            _ctypes.FreeLibrary(codec._handle)
        bridge = ctypes.WinDLL(str(stage / "portal_media.dll"))
        for name in ("portal_open", "portal_open_video", "portal_tick", "portal_reception_stats_v1", "portal_quality"):
            getattr(bridge, name)
        # Unload before TemporaryDirectory removes the staged files on Windows.
        _ctypes.FreeLibrary(bridge._handle)


def archive_stage(stage, archive):
    # Cargo normalizes some license timestamps to the Unix epoch.
    with ZipFile(archive, "w", ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as bundle:
        for path in sorted(stage.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(stage))


def package(args):
    with (ROOT / "Cargo.toml").open("rb") as manifest:
        version = tomllib.load(manifest)["package"]["version"]
    args.output.mkdir(parents=True, exist_ok=True)
    out = args.output.resolve()
    with tempfile.TemporaryDirectory(dir=out) as directory:
        stage = Path(directory)
        shutil.copy2(args.exe, stage / "psflow.exe")
        shutil.copy2(args.native / "portal_media.dll", stage)
        config = stage / "runtime_local/config"
        config.mkdir(parents=True)
        shutil.copy2(ROOT / "assets/ngx-local.json", config)
        if args.amd_runtimes:
            stage_amd_runtimes(args.amd_runtimes, stage / "runtime_local")
        copy_media_libraries(stage, [*(p / "bin" for p in args.prefix), args.dovi / "bin"])
        shaders = args.native / "veyra/shaders"
        for shader in shaders.rglob("*.dxil"):
            dest = stage / "shaders" / shader.relative_to(shaders)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(shader, dest)
        for name in ("PresentBlit_vs.dxil", "PresentBlit_ps.dxil", "ScaleBlit.dxil", "YuvToLinearRgb.dxil"):
            if not (stage / "shaders" / name).is_file():
                raise FileNotFoundError(f"Missing compiled shader {name}")
        notices(stage, args)
        commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        (stage / "README.txt").write_text(
            f"PSFlow {version} | Windows x64\n\nOpen PSFlow from the Windows Start menu or run psflow.exe in this folder.\n"
            "Press F10 for quick settings while streaming. To change the interface language, open Settings > Language.\n"
            "Windows protects the console profile. Optional GPU features require the vendor runtimes.\n\n"
            f"Instructions and source for this build: https://github.com/lippdev/PSFlow/tree/{commit}\n"
            f"Component source and licenses: https://github.com/lippdev/PSFlow/blob/{commit}/docs/provenance.md\n",
            encoding="utf-8")
        smoke(stage, version)
        archive = out / f"PSFlow-{version}-windows-x64.zip"
        archive_stage(stage, archive)
    with archive.open("rb") as data:
        digest = hashlib.file_digest(data, "sha256").hexdigest()
    (out / "SHA256SUMS.txt").write_text(f"{digest}  {archive.name}\n", encoding="ascii")
    print(f"{archive.name}  {archive.stat().st_size:,} bytes  SHA-256 {digest}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("exe", "native", "engine", "dovi", "dovi-source", "output"):
        parser.add_argument("--" + arg, required=True, type=Path)
    parser.add_argument("--prefix", required=True, action="append", type=Path)
    parser.add_argument("--sdk", action="append", default=[], type=Path)
    parser.add_argument("--amd-runtimes", type=Path, help="Directory containing optional AMD provider bundles")
    package(parser.parse_args())
