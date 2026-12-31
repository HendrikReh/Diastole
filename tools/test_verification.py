"""Offline failures for the local documentation, package and release checks."""

from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_docs
import provenance
import verify


class LocalChecks(unittest.TestCase):
    def test_broken_page_links_point_to_the_target(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            (root / "README.md").write_text("[Install](#install)\n\n## Install\n")
            check_docs.links(root)
            for url in ("#moved", "gone.html"):
                (root / "README.md").write_text(f"[Install]({url})")
                with self.assertRaisesRegex(ValueError, url):
                    check_docs.links(root)

    def test_missing_and_stale_assets_name_the_path(self):
        inputs = {"assets/audio/hit.flac": "current", "LICENSE.md": "text", "assets/levels/land": "compiled"}
        packaged = {"assets/audio/hit.flac": "current", "LICENSE.md": "text", "Credits.html": "credit",
                    "Diastole.icns": "icon", "Third-party licences.txt": "notices"}
        provenance.resources(inputs, packaged)
        with self.assertRaisesRegex(ValueError, "hit.flac"):
            provenance.resources(inputs, packaged | {"assets/audio/hit.flac": "old"})
        with self.assertRaisesRegex(ValueError, "extra.glb"):
            provenance.resources(inputs, packaged | {"assets/models/extra.glb": "leftover"})
        del packaged["assets/audio/hit.flac"]
        with self.assertRaisesRegex(ValueError, "hit.flac"):
            provenance.resources(inputs, packaged)

    def test_manifest_detects_a_changed_input_and_artifact(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            generator = root / "generator.py"
            generator.write_text("first")
            source = {"dirty": False, "version": "0.3.1", "revision": "fixture"}
            manifest = {"source": source, "inputs": provenance.files(root), "artifact": {"files": {"app": "original"}}}
            with (patch.object(provenance, "source", return_value=source),
                  patch.object(provenance, "inputs", side_effect=provenance.files),
                  patch.object(provenance, "examine", return_value=manifest["artifact"]) as examine):
                provenance.verify(root, manifest)
                examine.return_value = {"files": {"app": "modified"}}
                with self.assertRaisesRegex(ValueError, "Packaged file changed at app"):
                    provenance.verify(root, manifest)
                generator.write_text("changed")
                with self.assertRaisesRegex(ValueError, "Input changed at generator.py"):
                    provenance.verify(root, manifest)

    def test_release_failure_precedes_packaging(self):
        with (patch.object(verify.preflight, "check", side_effect=ValueError("existing tag")),
              patch.object(verify, "audit") as audit, patch.object(provenance, "rehearse") as package):
            with self.assertRaisesRegex(ValueError, "existing tag"):
                verify.task("release-check", None)
            audit.assert_not_called()
            package.assert_not_called()
