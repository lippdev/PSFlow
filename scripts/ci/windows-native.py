"""Build the PSFlow bridge on a clean x64 MSVC developer shell."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from urllib.request import urlopen
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
VCPKG = "30ef65cad98f08e7197c9a1656fbd871bcb72f2d"
SDK = {
    "dlss": ("NVIDIA/DLSS", "a291cc7d2cc642a51566f3dfd5376f635cd1b284", ["include", "lib"]),
    "nvof": ("mbucchia/Optical-Flow-SDK", "b9f71e4ca268e99f97e33c605b4a6d6a2256a83b", ["NvOFInterface", "Common/NvOFBase"]),
    "nvenc": ("FFmpeg/nv-codec-headers", "88fee5c37318c991a8762d423530f91681e32e3a", ["include"]),
    "xess": ("intel/xess", "8fe81bdbbaf00b3c1b733fd0d830c333dc84e6f0", ["inc"]),
    "ffx": ("GPUOpen-LibrariesAndSDKs/FidelityFX-SDK", "7539ae8b6568ad29ed78a753404351daf3b5cca7", [
        "Kits/FidelityFX/api/include", "Kits/FidelityFX/framegeneration/include", "Kits/FidelityFX/upscalers/include"]),
    "amf": ("GPUOpen-LibrariesAndSDKs/AMF", "57ee0cfb0e1a08d9041f77435653794c1b012be0", ["amf/public/include"]),
}
CUDA = "cuda_cudart-windows-x86_64-12.9.79-archive"


def run(*args, cwd=ROOT):
    print("+", subprocess.list2cmdline(list(map(str, args))), flush=True)
    subprocess.run(args, cwd=cwd, check=True)


def checkout(folder, repo, commit, paths=()):
    run("git", "init", "-q", folder)
    run("git", "remote", "add", "origin", f"https://github.com/{repo}.git", cwd=folder)
    run("git", "config", "core.autocrlf", "false", cwd=folder)
    run("git", "fetch", "--depth=1", "--filter=blob:none", "origin", commit, cwd=folder)
    if paths:
        run("git", "sparse-checkout", "set", *paths, cwd=folder)
    run("git", "checkout", "-q", "--detach", "FETCH_HEAD", cwd=folder)
    if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=folder, text=True).strip() != commit:
        raise ValueError(f"Unexpected revision in {folder}")


def extract(url, sha256, destination):
    destination.mkdir(parents=True)
    archive = destination / "download.zip"
    with urlopen(url, timeout=120) as response, archive.open("wb") as out:
        shutil.copyfileobj(response, out)
    with archive.open("rb") as data:
        if hashlib.file_digest(data, "sha256").hexdigest() != sha256:
            raise ValueError(f"Checksum mismatch for {url}")
    with ZipFile(archive) as bundle:
        bundle.extractall(destination)
    archive.unlink()


def stage_chiaki(clean, stage, commit):
    # Let Git recreate Switch resource links and keep a separate index for the patched tree.
    run("git", "worktree", "add", "--detach", stage, commit, cwd=clean)
    for tree in (clean, stage):
        run("git", "-c", "core.autocrlf=false", "submodule", "update", "--init", "--recursive",
            "--depth=1", "--jobs=4", cwd=tree)


def build(work):
    # Keep sources outside the project checkout: git apply operates on the engine root.
    work.mkdir(parents=True, exist_ok=True)
    if work.is_relative_to(ROOT):
        raise ValueError("Choose a short work path outside the PSFlow checkout")
    source = work / "sources"
    run("pwsh", "-NoProfile", "-File", ROOT / "native/prepare-engine.ps1", "-Destination", source)
    engine = source / "Veyra-2.2.2-source"
    lock = json.loads((engine / "scripts/remoteplay/dependency-lock.json").read_text())
    clean, stage = work / "chiaki-clean", work / "chiaki"
    checkout(clean, "streetpea/chiaki-ng", lock["chiaki_commit"])
    stage_chiaki(clean, stage, lock["chiaki_commit"])
    for patch in sorted((engine / "scripts/remoteplay/patches").glob("*.patch")):
        run("git", "apply", patch, cwd=stage)

    checkout(work / "v", "microsoft/vcpkg", VCPKG)
    vcpkg = work / "v"
    os.environ["VCPKG_ROOT"] = str(vcpkg)
    run("cmd", "/c", vcpkg / "bootstrap-vcpkg.bat", "-disableMetrics")
    overlay = work / "ports"
    run(sys.executable, engine / "scripts/ci/make-ffmpeg-overlay.py", vcpkg, engine, overlay)
    cache = work / "vcache"
    cache.mkdir(exist_ok=True)
    os.environ["VCPKG_BINARY_SOURCES"] = f"clear;files,{cache},readwrite"
    os.environ["VCPKG_DISABLE_METRICS"] = "1"
    run(vcpkg / "vcpkg.exe", "install", "--classic", "--clean-after-build", f"--overlay-ports={overlay}",
        "ffmpeg[core,avcodec,avformat,avfilter,swresample,swscale,dav1d,zlib]:x64-windows",
        "pkgconf:x64-windows", *[f"{name}:x64-windows-static" for name in
        ("sdl3", "openssl", "opus", "libevent", "json-c", "miniupnpc")], cwd=work)
    for name, (repo, commit, paths) in SDK.items():
        checkout(work / name, repo, commit, paths)
    extract(f"https://developer.download.nvidia.com/compute/cuda/redist/cuda_cudart/windows-x86_64/{CUDA}.zip",
            "179e9c43b0735ffe67207b3da556eb5a0c50f3047961882b7657d3b822d34ef8", work / "cuda")
    checkout(work / "dovi-src", "quietvoid/dovi_tool", "d1abe0e27ff2c7ab3339614d06db9f8a058af6b2")
    extract("https://github.com/lu-zero/cargo-c/releases/download/v0.10.26/cargo-c-windows-msvc.zip",
            "f6d39f23adc68d669833e2473979a3b923c32cdc35e94d5145593fa1a6e7c812", work / "cargo-c")
    extract("https://github.com/protocolbuffers/protobuf/releases/download/v33.2/protoc-33.2-win64.zip",
            "376770cd4073beb63db56fdd339260edb9957b3c4472e05a75f5f9ec8f98d8f5", work / "protoc")
    run(sys.executable, "-m", "pip", "install", "protobuf==6.33.2")
    shared = vcpkg / "installed/x64-windows"
    static = vcpkg / "installed/x64-windows-static"
    os.environ["PATH"] = os.pathsep.join(map(str, [
        next((work / "cargo-c").rglob("cargo-cinstall.exe")).parent, work / "protoc/bin",
        shared / "bin", os.environ["PATH"]]))
    os.environ["PKG_CONFIG_PATH"] = os.pathsep.join(map(str, [static / "lib/pkgconfig", shared / "lib/pkgconfig"]))
    run("cargo", "cinstall", "--release", "--locked", "--features", "capi", "--library-type", "cdylib",
        "--prefix", work / "dovi", cwd=work / "dovi-src/dolby_vision")
    libs = work / "dovi/lib"
    if not (libs / "dovi.lib").exists() and (libs / "dovi.dll.lib").exists():
        shutil.copy2(libs / "dovi.dll.lib", libs / "dovi.lib")

    build_dir = work / "native"
    run("cmake", "-S", ROOT / "native", "-B", build_dir, "-G", "Ninja", "-DCMAKE_BUILD_TYPE=Release",
        "-DCMAKE_POLICY_VERSION_MINIMUM=3.5", f"-DPython3_EXECUTABLE={sys.executable}",
        f"-DVEYRA_SOURCE_DIR={engine}", f"-DVEYRA_FFMPEG_ROOT={shared}", f"-DVEYRA_LIBDOVI_ROOT={work/'dovi'}",
        f"-DVEYRA_RP_CHIAKI_SOURCE_DIR={stage}", f"-DVEYRA_RP_CHIAKI_VERIFY_DIR={clean}",
        f"-DCMAKE_PREFIX_PATH={static.as_posix()};{shared.as_posix()}", f"-DOPENSSL_ROOT_DIR={static}",
        f"-DPKG_CONFIG_EXECUTABLE={shared/'tools/pkgconf/pkgconf.exe'}", f"-DPROTOC={work/'protoc/bin/protoc.exe'}",
        f"-DVEYRA_CUDA_DRIVER_INCLUDE_DIR={work/'cuda'/CUDA/'include'}", f"-DVEYRA_NVENC_HEADERS_ROOT={work/'nvenc'}",
        f"-DVEYRA_DLSS_SDK_ROOT={work/'dlss'}", f"-DVEYRA_NVOF_SDK_ROOT={work/'nvof'}",
        f"-DVEYRA_XESS_ROOT={work/'xess'}", f"-DVEYRA_FIDELITYFX2_ROOT={work/'ffx/Kits/FidelityFX'}",
        f"-DVEYRA_AMF_SDK_ROOT={work/'amf/amf/public'}", "-DVEYRA_ENABLE_D3D12_DEBUG=OFF",
        "-DVEYRA_ENABLE_EXPERIMENTAL_DLSSNR=ON", "-DCURL_USE_PKGCONFIG=OFF")
    run("cmake", "--build", build_dir, "--parallel", "4", "--target", "portal_media", "remote_connection_test",
        "remote_vfg_policy_test", "amd_anti_lag_test", "veyra_remoteplay_feedback_wire_tests", "veyra_remoteplay_udp_buffer_tests",
        "veyra_capture_audio_tests", "veyra_avermedia_carrier_tests", "veyra_hdmi_bitstream_tests")


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve())
