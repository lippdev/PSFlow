"""Publish the checked Windows artifact for the version promoted to main."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
from urllib.request import Request, urlopen
from zipfile import ZipFile


def release_by_tag(repo, tag):
    # Listing with the release job token includes unpublished drafts on retries.
    page = 1
    while True:
        request = Request(f"https://api.github.com/repos/{repo}/releases?per_page=100&page={page}", headers={
            "Accept": "application/vnd.github+json", "Authorization": f"Bearer {os.environ['GH_TOKEN']}"})
        with urlopen(request, timeout=30) as response:
            batch = json.load(response)
        for release in batch:
            if release["tag_name"] == tag:
                return release
        if len(batch) < 100:
            return None
        page += 1


def verify_checksum(asset):
    sums = asset.with_name("SHA256SUMS.txt")
    with asset.open("rb") as data:
        digest = hashlib.file_digest(data, "sha256").hexdigest()
    if sums.read_text(encoding="ascii").splitlines() != [f"{digest}  {asset.name}"]:
        raise ValueError("SHA256SUMS does not match the release artifact")
    return sums


def verify_assets(folder, version):
    archive = folder / f"PSFlow-{version}-windows-x64.zip"
    sums = verify_checksum(archive)
    with ZipFile(archive) as bundle:
        required = {"psflow.exe", "portal_media.dll", "shaders/PresentBlit_vs.dxil", "shaders/PresentBlit_ps.dxil"}
        if bundle.testzip() or not required <= set(bundle.namelist()):
            raise ValueError("Incomplete Windows package")
    return archive, sums


def verify_installer(folder):
    setup = folder / "PSFlow-Setup.exe"
    sums = verify_checksum(setup)
    with setup.open("rb") as binary:
        header = binary.read(64)
        if len(header) != 64 or not header.startswith(b"MZ"):
            raise ValueError("Invalid Windows installer")
        binary.seek(int.from_bytes(header[60:64], "little"))
        if binary.read(4) != b"PE\0\0":
            raise ValueError("Invalid Windows installer")
    return setup, sums


def publication_flags(version):
    regular = Path(__file__).resolve().parents[2] / "docs/releases/regular-versions.txt"
    if version in regular.read_text(encoding="utf-8").splitlines():
        return ["--prerelease=false", "--latest"]
    if "-" in version.partition("+")[0]:
        return ["--prerelease"]
    return ["--prerelease=false"]


def publish(folder):
    with open("Cargo.toml", "rb") as manifest:
        version = tomllib.load(manifest)["package"]["version"]
    tag = "v" + version
    repo, sha = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_SHA"]
    if os.environ["GITHUB_REF"] != "refs/heads/main":
        raise ValueError("Release publication requires main")
    archive, sums = verify_installer(folder)
    notes = Path("docs/releases") / f"{version}.md"
    release = release_by_tag(repo, tag)
    target = subprocess.run(["git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"],
                            capture_output=True, text=True).stdout.strip()
    if release and not release["draft"]:
        assets = {asset["name"] for asset in release["assets"] if asset["state"] == "uploaded"}
        if not target or not {archive.name, sums.name} <= assets:
            raise ValueError(f"Existing release {tag} is incomplete")
        subprocess.run(["git", "merge-base", "--is-ancestor", target, sha], check=True)
        print(f"Already published: {release['html_url']}")
        return
    if (target and target != sha) or (release and release["target_commitish"] != sha):
        raise ValueError(f"{tag} belongs to another revision")
    gh = ["gh", "release"]
    if not release:
        subprocess.run([*gh, "create", tag, "--repo", repo, "--draft", "--target", sha, "--notes-file", notes,
                        "--title", f"PSFlow {version}"], check=True)
    subprocess.run([*gh, "upload", tag, archive, sums, "--clobber", "--repo", repo], check=True)
    draft = release_by_tag(repo, tag)
    uploaded = {a["name"]: a for a in draft["assets"]} if draft else {}
    for file in (archive, sums):
        asset = uploaded.get(file.name, {})
        if asset.get("state") != "uploaded" or asset.get("size") != file.stat().st_size:
            raise ValueError(f"Incomplete upload: {file.name}")
    subprocess.run([*gh, "edit", tag, "--draft=false", *publication_flags(version), "--repo", repo], check=True)
    print(f"https://github.com/{repo}/releases/tag/{tag}")


if __name__ == "__main__":
    publish(Path(sys.argv[1]))
