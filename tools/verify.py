"""Run local checks with a disposable player profile. Never use signing identities or launch devices."""

import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import build
import preflight

ROOT = build.ROOT
FAST = ("check", "test", "lint")
FULL = (*FAST, "assets", "audit", "smoke")


def run(*args, capture=False, **kwargs):
    result = subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE if capture else None, **kwargs)
    if capture:
        return result.stdout.strip()


def audit_revision():
    db = Path(os.environ["CARGO_HOME"]) / "advisory-db"
    if not (db / ".git").exists():
        raise ValueError(f"No cached advisory database in {db}")
    return run("git", "-C", db, "log", "-1", "--format=%H %cI", capture=True)


def audit():
    print("Offline RustSec snapshot", audit_revision(), flush=True)
    db = Path(os.environ["CARGO_HOME"]) / "advisory-db"
    report = json.loads(run("cargo", "audit", "--no-fetch", "--db", db, "--json", capture=True))
    for target in ("aarch64-apple-darwin", "aarch64-apple-ios"):
        tree = run("cargo", "tree", "--locked", "--target", target, "--prefix", "none", capture=True)
        packages = {line.split()[0] for line in tree.splitlines() if line}
        for warnings in report["warnings"].values():
            for warning in warnings:
                package = warning["package"]["name"]
                included = package in packages
                print(target, warning["advisory"]["id"], package, "included" if included else "absent")
                if included:
                    raise ValueError(f"Review advisory for {package} on {target}")


def task(name, home):
    cargo = ("cargo", name, "--locked")
    if name == "check":
        run(*cargo, "--tests")
    elif name == "test":
        run(*cargo, "--quiet")
        run(sys.executable, "-m", "unittest", "discover", "-s", "tools", "-p", "test_*.py")
    elif name == "lint":
        run("cargo", "clippy", "--locked", "--all-targets", "--", "-D", "warnings")
        env = os.environ.copy()
        env["PATH"] = str(Path(run("rustup", "which", "cargo", capture=True)).parent) + os.pathsep + env["PATH"]
        env["CARGO_TARGET_DIR"] = str(Path(env["CARGO_TARGET_DIR"]) / "ios-lint")
        run("cargo", "clippy", "--locked", "--target", "aarch64-apple-ios", "--", "-D", "warnings", env=env)
    elif name == "assets":
        run("cargo", "test", "--locked", "--quiet", "--", "catalogue::", "art::", "audio::", "voice::", "documentation::")
        run(sys.executable, "tools/check_docs.py")
    elif name == "audit":
        audit()
    elif name == "smoke":
        run("cargo", "test", "--locked", "both_campaigns_reach_victory_without_presentation", "--", "--ignored")
        game = build.release_binary()
        for world in ("living", "bionic"):
            path = home / f"{world}.flight"
            run(game, "--record", path, "--world", world, "--seed", "44", "--god", "--warp", "3", "--press", "1:pause,2:pause", timeout=240)
            run(game, "--replay", path, timeout=240)
    elif name == "benchmark":
        report = ROOT / "shots" / datetime.now(timezone.utc).strftime("timing-%Y%m%dT%H%M%SZ.json")
        report.parent.mkdir(exist_ok=True)
        run(sys.executable, "tools/measure.py", "--game", build.release_binary(), "--level", "5", "--kit", "2",
            "--seed", "44", "--rounds", "3", "--report", report)
        print(report)
    elif name in ("release-check", "rehearse"):
        candidate = name == "release-check"
        if candidate:
            preflight.check(ROOT)
        import provenance
        audit()
        provenance.rehearse(ROOT, candidate, audit_revision())
    else:
        raise ValueError(f"Unknown check {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", choices=(*FULL, "verify", "benchmark", "release-check", "rehearse"))
    parser.add_argument("--local", action="store_true")
    args = parser.parse_args()
    os.chdir(ROOT)
    os.environ.setdefault("CARGO_HOME", str(Path.home() / ".cargo"))
    os.environ.setdefault("RUSTUP_HOME", str(Path.home() / ".rustup"))
    if args.local or not os.environ.get("CARGO_TARGET_DIR"):
        os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target")
    os.environ.update(CARGO_NET_OFFLINE="true", SIGN="", SIGN_AS="")
    print("Target", os.environ["CARGO_TARGET_DIR"], flush=True)
    print("UNVERIFIED by these checks: physical devices, thermal behaviour, visual quality and minimum hardware", flush=True)
    with tempfile.TemporaryDirectory(prefix="diastole-check-") as directory:
        os.environ["HOME"] = directory
        for name in FULL if args.task == "verify" else [args.task]:
            print("Running", name, flush=True)
            try:
                task(name, Path(directory))
            except (OSError, ValueError, subprocess.SubprocessError) as error:
                sys.exit(f"FAIL {name}  {error}")
            print("PASS", name, flush=True)


if __name__ == "__main__":
    main()
