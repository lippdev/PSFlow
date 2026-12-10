"""Turn the verified Windows package into a per-user installer."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
from urllib.request import urlopen
from zipfile import ZipFile

from publish import verify_assets

ROOT = Path(__file__).resolve().parents[2]
NEXT_BOOST_URL = (
    "https://github.com/lippdev/nextboost-updates/releases/download/psflow-runtime-1.1.1/"
    "Next-Boost-1.1.1-PSFlow-win64.zip"
)
NEXT_BOOST_SHA256 = "f8aa92f298e8f739566269b96ae9129a5b440f9c2673faee42ba96558d945996"
NEXT_BOOST_PATH = Path("framegen/engine")
NEXT_BOOST_REQUIRED = {
    "nvngx.dll", "nvngx_dlssg.dll", "xess/libxess_fg.dll",
    "ai/smhud.onnx", "ai/DirectML.dll", "ai/onnxruntime.dll",
}


def compiler():
    if exe := shutil.which("ISCC.exe"):
        return exe
    for variable, suffix in (("ProgramFiles(x86)", "Inno Setup 6"), ("LOCALAPPDATA", "Programs/Inno Setup 6")):
        root = os.environ.get(variable)
        if root and (candidate := Path(root) / suffix / "ISCC.exe").is_file():
            return str(candidate)
    raise SystemExit("Install Inno Setup 6 or supply --iscc.")


def build(package, output, version, iscc, next_boost):
    archive, _ = verify_assets(package, version)
    with next_boost.open("rb") as data:
        if hashlib.file_digest(data, "sha256").hexdigest() != NEXT_BOOST_SHA256:
            raise ValueError("Next Boost SHA-256 mismatch")
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp)
        with ZipFile(archive) as bundle:
            bundle.extractall(source)
        with ZipFile(next_boost) as runtime:
            files = {entry.filename for entry in runtime.infolist() if not entry.is_dir() and entry.file_size}
            if not NEXT_BOOST_REQUIRED <= files or runtime.testzip():
                raise ValueError("Incomplete Next Boost runtime")
            runtime.extractall(source / NEXT_BOOST_PATH)
        numbers = version.split("-", 1)[0].split("+", 1)[0]
        subprocess.run([iscc, "/Q", f"/DAppVersion={version}", f"/DFileVersion={numbers}.0",
                        f"/DSourceDir={source}", f"/DOutputDir={output.resolve()}",
                        str(ROOT / "installer/psflow.iss")], check=True)
    installer = output / "PSFlow-Setup.exe"
    with installer.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    (output / "SHA256SUMS.txt").write_text(f"{digest}  {installer.name}\n", encoding="ascii")
    return installer


def verify_installed_next_boost(app, next_boost):
    with ZipFile(next_boost) as runtime:
        for entry in runtime.infolist():
            if entry.is_dir():
                continue
            file = app / NEXT_BOOST_PATH / entry.filename
            with runtime.open(entry) as expected, file.open("rb") as installed:
                if hashlib.file_digest(expected, "sha256").digest() != hashlib.file_digest(installed, "sha256").digest():
                    raise ValueError(f"Installed Next Boost file differs from the package: {entry.filename}")


def smoke(installer, version, next_boost):
    import winreg
    from importlib import import_module

    key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6D078C5F-B7B7-4AB6-839F-446491A27B5B}_is1"
    try:
        existing = winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY)
    except FileNotFoundError:
        pass
    else:
        existing.Close()
        raise RuntimeError("Run the installer smoke test in a clean Windows account with no PSFlow installation.")
    with tempfile.TemporaryDirectory() as tmp:
        app = Path(tmp) / "PSFlow"
        quiet = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
        install = [str(installer.resolve()), *quiet, "/NOICONS", f"/DIR={app}"]
        try:
            subprocess.run(install, check=True, timeout=180)
            import_module("package-windows").smoke(app, version)
            verify_installed_next_boost(app, next_boost)
            extra = app / "runtime_local" / "user-pack.txt"
            extra.parent.mkdir(exist_ok=True)
            extra.write_text("optional runtime", encoding="utf-8")
            subprocess.run(install, check=True, timeout=180)
            verify_installed_next_boost(app, next_boost)
            assert extra.read_text("utf-8") == "optional runtime"
        finally:
            uninstaller = next(app.glob("unins*.exe"), None)
            if uninstaller:
                subprocess.run([str(uninstaller), *quiet], check=True, timeout=180)
        assert not (app / "psflow.exe").exists()
        assert not (app / NEXT_BOOST_PATH / "nvngx.dll").exists()
        assert extra.is_file(), "uninstall removed user-owned files"


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("package", type=Path)
    args.add_argument("output", type=Path)
    args.add_argument("--iscc")
    args.add_argument("--next-boost-archive", type=Path, help="Use a local copy of the pinned runtime archive.")
    args.add_argument("--smoke", action="store_true")
    opts = args.parse_args()
    with (ROOT / "Cargo.toml").open("rb") as f:
        version = tomllib.load(f)["package"]["version"]
    with tempfile.TemporaryDirectory() as tmp:
        next_boost = opts.next_boost_archive
        if next_boost is None:
            next_boost = Path(tmp) / "next-boost.zip"
            with urlopen(NEXT_BOOST_URL, timeout=60) as response, next_boost.open("wb") as dest:
                shutil.copyfileobj(response, dest)
        installer = build(opts.package, opts.output, version, opts.iscc or compiler(), next_boost)
        if opts.smoke:
            smoke(installer, version, next_boost)
    print(installer.resolve(), flush=True)
