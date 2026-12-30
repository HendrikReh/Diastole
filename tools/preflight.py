"""Check the local Mac release candidate without building, signing or contacting any service."""

from datetime import date
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"


def numbers(version):
    return tuple(map(int, version.split(".")))


def check(root):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

    if git("status", "--porcelain", "--untracked-files=all"):
        raise ValueError("Commit or set aside local changes before releasing.")
    package = tomllib.loads((root / "Cargo.toml").read_text())["package"]
    version = package["version"]
    if package["name"] != "diastole" or not isinstance(version, str) or not re.fullmatch(VERSION, version):
        raise ValueError("Expected diastole and a three-part release version in Cargo.toml.")
    packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
    if [p["version"] for p in packages if p["name"] == "diastole"] != [version]:
        raise ValueError("Cargo.lock does not match the release version.")

    for tag in git("tag", "--list").splitlines():
        previous = tag.removeprefix("v")
        if re.fullmatch(VERSION, previous) and numbers(previous) >= numbers(version):
            raise ValueError(f"Version {version} must be newer than the existing tag {tag}.")

    headings = [line for line in (root / "CHANGELOG.md").read_text().splitlines()
                if line.startswith("## ") and line != "## [Unreleased]"]
    release = re.compile(r"## \[(" + VERSION + r")\] - ([0-9]{4}-[0-9]{2}-[0-9]{2})")
    entries = [release.fullmatch(line) for line in headings]
    if not entries or not all(entries) or entries[0][1] != version:
        raise ValueError(f"Expected a dated section for {version} first in CHANGELOG.md.")
    date.fromisoformat(entries[0][2])
    if any(numbers(entry[1]) >= numbers(version) for entry in entries[1:]):
        raise ValueError(f"Expected {version} to be the newest release in CHANGELOG.md, listed once.")

    archive = root / "dist" / f"Diastole-{version}-macOS-arm64.zip"
    if os.path.lexists(archive):
        raise ValueError(f"Refusing to overwrite {archive.name}.")
    return version


if __name__ == "__main__":
    try:
        print(check(ROOT))
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        sys.exit(f"Release check failed. {error}")
