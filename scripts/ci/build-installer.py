"""Turn the verified Windows package into a per-user installer."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
from zipfile import ZipFile

from publish import verify_assets

ROOT = Path(__file__).resolve().parents[2]


def compiler():
    if exe := shutil.which("ISCC.exe"):
        return exe
    for variable, suffix in (("ProgramFiles(x86)", "Inno Setup 6"), ("LOCALAPPDATA", "Programs/Inno Setup 6")):
        root = os.environ.get(variable)
        if root and (candidate := Path(root) / suffix / "ISCC.exe").is_file():
            return str(candidate)
    raise SystemExit("Install Inno Setup 6 or supply --iscc.")


def build(package, output, version, iscc):
    archive, _ = verify_assets(package, version)
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp)
        with ZipFile(archive) as bundle:
            bundle.extractall(source)
        numbers = version.split("-", 1)[0].split("+", 1)[0]
        subprocess.run([iscc, "/Q", f"/DAppVersion={version}", f"/DFileVersion={numbers}.0",
                        f"/DSourceDir={source}", f"/DOutputDir={output.resolve()}",
                        str(ROOT / "installer/psflow.iss")], check=True)
    installer = output / "PSFlow-Setup.exe"
    with installer.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    (output / "SHA256SUMS.txt").write_text(f"{digest}  {installer.name}\n", encoding="ascii")
    return installer


def smoke(installer, version):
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
            extra = app / "runtime_local" / "user-pack.txt"
            extra.parent.mkdir(exist_ok=True)
            extra.write_text("optional runtime", encoding="utf-8")
            subprocess.run(install, check=True, timeout=180)
            assert extra.read_text("utf-8") == "optional runtime"
        finally:
            uninstaller = next(app.glob("unins*.exe"), None)
            if uninstaller:
                subprocess.run([str(uninstaller), *quiet], check=True, timeout=180)
        assert not (app / "psflow.exe").exists()
        assert extra.is_file(), "uninstall removed user-owned files"


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("package", type=Path)
    args.add_argument("output", type=Path)
    args.add_argument("--iscc")
    args.add_argument("--smoke", action="store_true")
    opts = args.parse_args()
    with (ROOT / "Cargo.toml").open("rb") as f:
        version = tomllib.load(f)["package"]["version"]
    installer = build(opts.package, opts.output, version, opts.iscc or compiler())
    if opts.smoke:
        smoke(installer, version)
    print(installer.resolve(), flush=True)
