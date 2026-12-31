"""Record and recheck a locally packaged Mac app. The manifest is evidence, not a signing identity."""

import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import tomllib

import build
import preflight

ASSETS = ("audio", "models", "pictures", "textures")
MANIFEST = "Diastole.local.json"


def output(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def digest(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Expected a regular file at {path}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def files(directory):
    result = {}
    for path in sorted(directory.rglob("*")):
        if path.is_symlink():
            raise ValueError(f"Unexpected link at {path}")
        if path.is_file() and path.name != ".DS_Store":
            result[path.relative_to(directory).as_posix()] = digest(path)
    return result


def compare(expected, found, label):
    for key in sorted(expected.keys() | found.keys()):
        if key not in expected or key not in found or expected[key] != found[key]:
            raise ValueError(f"{label} changed at {key}")


def inputs(root):
    paths = output("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
                   "src", "assets", "tools", "Cargo.toml", "Cargo.lock", "LICENSE.md", "CHANGELOG.md", "justfile", cwd=root)
    hashes = {name: digest(root / name) for name in paths.rstrip("\0").split("\0")}
    for folder in ASSETS:
        if not any(name.startswith(f"assets/{folder}/") for name in hashes):
            raise ValueError(f"No {folder} assets")
    return hashes


def version(root):
    package = tomllib.loads((root / "Cargo.toml").read_text())["package"]
    locked = tomllib.loads((root / "Cargo.lock").read_text())["package"]
    if [p["version"] for p in locked if p["name"] == "diastole"] != [package["version"]]:
        raise ValueError("Cargo.lock version mismatch")
    return package["version"]


def source(root):
    return {"revision": output("git", "rev-parse", "HEAD", cwd=root),
            "dirty": bool(output("git", "status", "--porcelain", "--untracked-files=all", cwd=root)),
            "version": version(root)}


def resources(inputs, packaged):
    expected = {key: value for key, value in inputs.items()
                if key == "LICENSE.md" or key.startswith(tuple(f"assets/{name}/" for name in ASSETS))}
    for name in ("Credits.html", "Diastole.icns", "Third-party licences.txt"):
        if name not in packaged:
            raise ValueError(f"Missing {name}")
    compare(expected, {k: v for k, v in packaged.items()
                       if k not in ("Credits.html", "Diastole.icns", "Third-party licences.txt")}, "Resources")


def examine(root, hashes):
    app = root / "dist/Diastole.app"
    contents = app / "Contents"
    binary = contents / "MacOS/Diastole"
    plist = plistlib.loads((contents / "Info.plist").read_bytes())
    for key in ("CFBundleVersion", "CFBundleShortVersionString"):
        if plist[key] != version(root):
            raise ValueError(f"Wrong {key}")
    if plist["CFBundleExecutable"] != "Diastole" or plist["LSMinimumSystemVersion"] != "13.0":
        raise ValueError("Review executable and deployment target")
    deployment = output("xcrun", "vtool", "-show-build", binary)
    minimum = re.search(r"\bminos ([0-9.]+)", deployment)
    if (output("lipo", "-archs", binary) != "arm64" or "platform MACOS" not in deployment
            or not minimum or preflight.numbers(minimum[1]) > preflight.numbers(plist["LSMinimumSystemVersion"])):
        raise ValueError("Unexpected Mac architecture or deployment target")
    payload = files(app)
    compare({name: True for name in ("Contents/Info.plist", "Contents/MacOS/Diastole", "Contents/_CodeSignature/CodeResources")},
            {k: True for k in payload if not k.startswith("Contents/Resources/")}, "Bundle")
    resources(hashes, {k.removeprefix("Contents/Resources/"): v for k, v in payload.items() if k.startswith("Contents/Resources/")})
    credits = (contents / "Resources/Credits.html").read_text()
    about = (root / "src/about.rs").read_text()
    for field in ("TAGLINE", "LICENCE", "PRIVACY", "ENGINE", "THANKS", "COPYRIGHT"):
        match = re.search(rf'^pub const {field}: &str = "(.+)";', about, re.M)
        if not match or match[1] not in (plist["NSHumanReadableCopyright"] if field == "COPYRIGHT" else credits):
            raise ValueError(f"Incorrect credit {field}")
    if not (contents / "Resources/Third-party licences.txt").stat().st_size:
        raise ValueError("Empty third-party notices")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    return {"bundle_sha256": hashlib.sha256(json.dumps(payload, sort_keys=True).encode()).hexdigest(),
            "files": payload, "build": plist["CFBundleVersion"], "minos": minimum[1],
            "minimum_system": plist["LSMinimumSystemVersion"], "target": "aarch64-apple-darwin",
            "uuid": output("xcrun", "dwarfdump", "--uuid", binary).split()[1]}


def verify(root, manifest):
    compare(manifest["source"], source(root), "Source")
    hashes = inputs(root)
    compare(manifest["inputs"], hashes, "Input")
    actual = examine(root, hashes)
    compare(manifest["artifact"]["files"], actual["files"], "Packaged file")
    compare(manifest["artifact"], actual, "Artifact")


def rehearse(root, candidate, revision):
    before = source(root)
    hashes = inputs(root)
    env = dict(os.environ, SIGN_AS="", SIGN="", CARGO_NET_OFFLINE="true")
    subprocess.run(["./tools/package.sh"], cwd=root, env=env, check=True)
    binary = build.release_binary()
    artifact = examine(root, hashes)
    if artifact["uuid"] != output("xcrun", "dwarfdump", "--uuid", binary).split()[1]:
        raise ValueError("Packaged executable differs from Cargo output")
    blender = Path("/Applications/Blender.app/Contents/Info.plist")
    manifest = {
        "format": 1, "kind": "local candidate" if candidate else "development rehearsal", "signature": "ad hoc",
        "source": before, "inputs": hashes, "artifact": artifact, "cargo_executable_sha256": digest(binary),
        "rustc": output("rustc", "-Vv"), "cargo": output("cargo", "-V"), "sdk": output("xcrun", "--sdk", "macosx", "--show-sdk-version"),
        "macos": output("sw_vers", "-productVersion"), "python": sys.version.split()[0], "rustsec": revision,
        "installed_blender": plistlib.loads(blender.read_bytes())["CFBundleShortVersionString"] if blender.exists() else None,
        "asset_origin": "Existing exports. Original producer versions unverified. Generator sources hashed under tools/.",
    }
    if candidate:
        preflight.check(root)
    verify(root, manifest)
    path = root / "dist" / MANIFEST
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(manifest["kind"], before, path, artifact["bundle_sha256"])


if __name__ == "__main__":
    try:
        verify(build.ROOT, json.loads((build.ROOT / "dist" / MANIFEST).read_text()))
        print("PASS local manifest")
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"FAIL manifest  {error}")
