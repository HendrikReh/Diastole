"""Offline fixtures for the release gate and both layouts of a staged bundle."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

TOOLS = Path(__file__).resolve().parent


class Fixture(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="Diastole test ")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.bin = self.root / "tools"
        self.bin.mkdir()
        self.env = dict(os.environ, HOME=str(self.root), PATH=f"{self.bin}:{os.environ['PATH']}", SIGN_AS="", SIGN="")
        for name in ("package.sh", "build.py", "bundle.sh", "licences.py", "release.sh", "preflight.py", "ios.sh"):
            shutil.copy2(TOOLS / name, self.bin / name)
        for tool in ("git", "cargo", "codesign", "xcrun", "ditto", "spctl", "xcodebuild"):
            self.stub(tool, 'echo "$0" >> unexpected; exit 64')

    def stub(self, name, body):
        path = self.bin / name
        path.write_text("#!/bin/sh\n" + body + "\n")
        path.chmod(0o755)

    def shell(self, *args):
        return subprocess.run(["/bin/zsh", "-f", *args], cwd=self.root, env=self.env, capture_output=True, text=True)


class Release(Fixture):
    def setUp(self):
        super().setUp()
        self.stub("git", '''case "$1" in
            status) echo "$DIRTY" ;;
            tag) echo "$TAGS" ;;
            *) exit 2 ;;
        esac''')
        self.env.update(TAGS="v0.3.0", DIRTY="")
        self.manifest = self.root / "Cargo.toml"
        self.changelog = self.root / "CHANGELOG.md"
        self.manifest.write_text('[package]\nname = "diastole"\nversion = "0.3.1"\n')
        (self.root / "Cargo.lock").write_text('[[package]]\nname = "diastole"\nversion = "0.3.1"\n')
        self.changelog.write_text("## [Unreleased]\n\n## [0.3.1] - 2026-12-30\n\n## [0.3.0] - 2026-12-28\n")

    def reject(self, reason):
        result = self.shell("tools/release.sh")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(reason, result.stderr)
        self.assertFalse((self.root / "unexpected").exists())

    def test_check_is_local_and_unknown_flags_stop(self):
        result = self.shell("tools/release.sh", "--check")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("0.3.1", result.stdout)
        for args in [("--chek",), ("--check", "extra")]:
            self.assertEqual(self.shell("tools/release.sh", *args).returncode, 2)
        self.assertFalse((self.root / "unexpected").exists())
        self.assertFalse((self.root / "dist").exists())

    def test_direct_distribution_packaging_also_checks_the_version(self):
        self.env.update(SIGN_AS="fixture", TAGS="v0.3.1")
        result = self.shell("tools/package.sh")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("existing tag", result.stderr)
        self.assertFalse((self.root / "unexpected").exists())

    def test_dirty_and_reused_versions(self):
        self.env.update(DIRTY="?? new file")
        self.reject("local changes")
        for tag in ("v0.3.1", "0.3.1", "v0.10.0"):
            self.env.update(DIRTY="", TAGS=tag)
            self.reject("existing tag")

    def test_version_must_match_lock_and_newest_dated_entry(self):
        for heading in ("## [0.3.0] - 2026-12-30", "## [0x3x1] - 2026-12-30", "## [0.3.1] - 2026-02-31",
                        "## [0.4.0] - 2026-12-31\n## [0.3.1] - 2026-12-30"):
            self.changelog.write_text(heading)
            self.reject("Release check failed")
        self.manifest.write_text('[package]\nname = "diastole"\nversion = "0.3.2"')
        self.reject("Cargo.lock")
        for bad in ('[package', '[package]\nname = "diastole"\nversion = "0.3.x"'):
            self.manifest.write_text(bad)
            self.reject("Release check failed")

    def test_existing_archive_is_preserved(self):
        archive = self.root / "dist/Diastole-0.3.1-macOS-arm64.zip"
        archive.parent.mkdir()
        archive.write_text("original")
        self.reject("overwrite")
        self.assertEqual(archive.read_text(), "original")
        self.env.update(SIGN="store")
        ipa = self.root / "dist/ios/store/Diastole.ipa"
        ipa.parent.mkdir(parents=True)
        ipa.write_text("original")
        result = self.shell("tools/ios.sh", "store")
        self.assertIn("existing", result.stderr)
        self.assertEqual(ipa.read_text(), "original")
        self.assertFalse((self.root / "unexpected").exists())


class Bundle(Fixture):
    def setUp(self):
        super().setUp()
        self.stub("cargo", '''case "$1" in
            build) cat artifacts ;;
            metadata) cat metadata ;;
            *) exit 2 ;;
        esac''')
        self.out = self.root / "output folder"
        self.app = self.out / "Diastole.app"
        self.app.mkdir(parents=True)
        (self.app / "obsolete").write_text("old")
        (self.root / "LICENSE.md").write_text("game licence")
        (self.root / "Cargo.toml").write_text("fixture")
        for folder in ("audio", "models", "pictures", "textures", "levels"):
            path = self.root / "assets" / folder
            path.mkdir(parents=True)
            (path / "file").write_text(folder)
            (path / ".DS_Store").touch()
        dep = self.root / "dependency"
        dep.mkdir()
        (dep / "LICENSE").write_text("library licence")
        metadata = {"packages": [{"id": "lib", "name": "library", "version": "1", "repository": None,
                                  "license": "MIT", "manifest_path": str(dep / "Cargo.toml")}],
                    "resolve": {"root": "game", "nodes": [{"id": "game", "deps": [{"pkg": "lib", "dep_kinds": [{"kind": None}]}]},
                                                          {"id": "lib", "deps": []}]}}
        (self.root / "metadata").write_text(json.dumps(metadata))

    def stage(self, target=""):
        return self.shell("-ec", '''source tools/bundle.sh
trap cleanup_bundle EXIT ZERR
stage_app "$@"
install_bundle "$app"''', "test", str(self.out), *([target] if target else []))

    def test_both_layouts_use_only_the_selected_executable_and_resources(self):
        for target in ("", "aarch64-apple-ios-sim"):
            selected = self.root / "custom build" / target / "release/diastole"
            old = self.root / "target" / target / "release/diastole"
            for binary in (selected, old):
                binary.parent.mkdir(parents=True, exist_ok=True)
                binary.write_text(str(binary))
            message = {"reason": "compiler-artifact", "manifest_path": str(self.root / "Cargo.toml"),
                       "target": {"kind": ["bin"], "name": "diastole"}, "executable": str(selected)}
            (self.root / "artifacts").write_text(json.dumps(message))
            result = self.stage(target)
            self.assertEqual(result.returncode, 0, result.stderr)
            exe = self.app / ("Diastole" if target else "Contents/MacOS/Diastole")
            resources = self.app if target else self.app / "Contents/Resources"
            self.assertEqual(exe.read_text(), str(selected))
            expected = {resources / "assets" / name / "file" for name in ("audio", "models", "textures", "pictures")}
            notices = resources / "Third-party licences.txt"
            self.assertEqual({p for p in self.app.rglob("*") if p.is_file()}, expected | {exe, notices, resources / "LICENSE.md"})
            self.assertIn("library licence", notices.read_text())
            self.assertEqual((resources / "LICENSE.md").read_text(), "game licence")
            self.assertEqual(list(self.out.iterdir()), [self.app])

    def test_failed_licence_generation_discards_partial_staging(self):
        message = {"reason": "compiler-artifact", "manifest_path": str(self.root / "Cargo.toml"),
                   "target": {"kind": ["bin"], "name": "diastole"}, "executable": str(self.bin / "cargo")}
        (self.root / "artifacts").write_text(json.dumps(message))
        (self.root / "metadata").write_text("broken metadata")
        self.assertNotEqual(self.stage().returncode, 0)
        self.assertEqual((self.app / "obsolete").read_text(), "old")
        self.assertEqual(list(self.out.iterdir()), [self.app])

    def test_failure_leaves_previous_bundle_intact(self):
        (self.root / "artifacts").write_text('{"reason":"build-finished","success":true}')
        self.assertNotEqual(self.stage().returncode, 0)
        self.assertTrue((self.app / "obsolete").is_file())
        self.assertEqual(list(self.out.iterdir()), [self.app])


if __name__ == "__main__":
    unittest.main()
