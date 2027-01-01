"""Check how tools/scenes.py chooses scenes and judges pictures, without launching the game."""

import contextlib
import io
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import scenes


def note(**changes):
    return {"screen": "Playing", "size": [64, 64], "scale": 1.0, "graphics": "High", "hot": False, "faults": [], "ship": None, "shots": []} | changes


def record(**changes):
    return {"format": scenes.FORMAT, "taken": "2027-01-01T10:00:00+00:00", "build": {"commit": "a" * 40, "changed_files": 0, "sha256": "b" * 64, "assets": "c" * 64},
            "machine": {"model": "Mac16,11", "chip": "Apple M4 Pro", "memory_gb": 64, "macos": "27.3", "macos_build": "26C1"}, "renderer": "Apple M4 Pro, Metal",
            "seed": 44, "scenes": {"high/title": "--mute"}, "failed": {}, "pictures": {"high/title 2s": note(file="title.png", scene="high/title")}} | changes


class Scenes(unittest.TestCase):
    def test_everything_the_player_meets_is_pictured_in_both_modes(self):
        every = scenes.scenes()
        levels = scenes.ROOT / "assets" / "levels"
        self.assertEqual([n for *_, n in scenes.WORLDS], [len(list(folder.glob("*.txt"))) for folder in (levels, levels / "bionic")], "a region has no scene")
        for mode in ("high", "fast"):
            for _, short, regions in scenes.WORLDS:
                for kind in ("region", "guardian", "boss"):
                    for n in range(1, regions + 1):
                        self.assertIn(f"{mode}/{short}{kind}-{n}", every)
        seeds = re.findall(r'Seed::\w+ => "(\w+)",', (scenes.ROOT / "src" / "seed.rs").read_text().split("pub fn name")[0])
        self.assertEqual(len(seeds), 4)
        for seed in seeds:
            self.assertIn(f"high/ship-{seed}", every)
            self.assertIn(f"fast/bionic-ship-{seed}", every)
        phone = {name: options for name, (options, _) in every.items() if name.startswith("touch/")}
        self.assertTrue(any("--hot" in options for options in phone.values()))
        self.assertTrue(all("--graphics fast" in options for options in phone.values()), "an iPhone starts in fast graphics")

    def test_seconds_rise_and_files_have_names_of_their_own(self):
        files = []
        for name, (options, at) in scenes.scenes().items():
            self.assertEqual(sorted(set(at)), list(at), name)
            presses = [float(p.split(":")[0]) for p in re.findall(r"[\d.]+:\w+", options)]
            self.assertEqual(sorted(set(presses)), presses, name)
            files.extend(scenes.file_of(name, t) for t in at)
        self.assertEqual(len(files), len(set(files)))

    def test_scenes_are_chosen_by_parts_of_their_names(self):
        self.assertEqual(list(scenes.chosen("high/region-3,touch/title")), ["high/region-3", "touch/title"])
        self.assertEqual(len(scenes.chosen(None)), len(scenes.scenes()))
        with self.assertRaises(ValueError):
            scenes.chosen("high/region-3,regoin")

    def test_a_changed_asset_is_another_build(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            for name, text in (("target/release/diastole", "program"), ("assets/models/seed.glb", "one"), ("assets/.DS_Store", "x")):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            first = scenes.build(root / "target/release/diastole", False)
            (root / "assets/.DS_Store").write_text("y")
            self.assertEqual(scenes.build(root / "target/release/diastole", False), first)
            (root / "assets/models/seed.glb").write_text("two")
            second = scenes.build(root / "target/release/diastole", False)
        self.assertEqual((first["sha256"], first["commit"]), (second["sha256"], None))
        self.assertNotEqual(first["assets"], second["assets"])

    def test_a_set_is_of_one_build_and_never_overwritten_by_accident(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(scenes, "SETS", scenes.ROOT / "shots" / Path(folder).name), patch.object(scenes, "fly") as fly:
            try:
                (scenes.SETS / "old").mkdir(parents=True)
                for name in ("old", "../old", ".", ""):
                    with self.assertRaises(ValueError):
                        scenes.take(name, game="/bin/echo")
                fly.assert_not_called()
                # Somebody builds the game again while it flies.
                game = scenes.SETS / "diastole"
                game.write_text("one")
                game.chmod(0o755)
                fly.side_effect = lambda *_: (game.write_text("two"), ({}, None))[1]
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, "two builds"):
                    scenes.take("old", only="high/title", game=game, replace=True)
                self.assertTrue((scenes.SETS / "old").is_dir())
                fly.side_effect = ValueError("exit 1")
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(scenes.take("new", only="high/title", game=game), 1)
                self.assertEqual(scenes.load("new")["failed"], {"high/title": "exit 1"})
            finally:
                shutil.rmtree(scenes.SETS)


class Judgement(unittest.TestCase):
    def test_noise_passes_and_a_cluster_does_not(self):
        wide, cells = 32, [0.2] * 32 * 32
        for i in range(0, 32 * 32, 37):
            cells[i] = 20.0
        self.assertEqual(scenes.judge(wide, cells)["tiles"], [])
        # Across the border between two tiles.
        for y in (9, 10, 11, 12):
            for x in range(13, 19):
                cells[y * wide + x] = 9.0
        self.assertEqual([tile[:4] for tile in scenes.judge(wide, cells)["tiles"]], [[0.25, 0.25, 0.25, 0.25], [0.5, 0.25, 0.25, 0.25]])

    def test_every_change_has_its_reason(self):
        calm = {"mean": 0.1, "share": 0.0, "tiles": []}
        self.assertEqual(scenes.weigh(note(), note(), calm, ([], [])), [])
        self.assertIn("another size", scenes.weigh(note(), note(size=[65, 64]), None, ([], []))[0])
        self.assertIn("another light", scenes.weigh(note(), note(), calm | {"mean": 1.4}, ([], []))[0])
        self.assertIn("another screen", scenes.weigh(note(), note(screen="Paused"), calm, ([], []))[0])
        old, new = '"FLY" leaves the picture by 9 pixels', '"QUIT" leaves the picture by 9 pixels'
        self.assertEqual(scenes.weigh(note(faults=[old]), note(faults=[old, new]), calm, ([], [])), [f"new: {new}"])

    def test_a_flight_that_went_another_way_is_called_so(self):
        seen = {"mean": 0.1, "share": 0.02, "tiles": [[0, 0, 0.1, 0.1, 30.0]]}
        here, there = note(shots=[[10, 10, 3]]), note(shots=[[40, 10, 3]])
        self.assertIn("the flight itself went another way", scenes.weigh(here, there, seen, ([40.0], [40.0])))
        self.assertEqual(scenes.weigh(here, here, seen, ([40.0], [5.0]))[-1], "1 of 1 shots are hard to see, was 0")

    def test_a_shot_has_to_differ_from_its_ground(self):
        def pixel(colour):
            return lambda x, y: colour if (x - 30) ** 2 + (y - 30) ** 2 < 25 else (190, 120, 50)
        size, spot = (64, 64), (30, 30, 5)
        self.assertGreater(scenes.stands_out(pixel((240, 240, 240)), size, spot), scenes.FAINT)
        self.assertLess(scenes.stands_out(pixel((200, 126, 56)), size, spot), scenes.FAINT)
        self.assertEqual([round(v) for v in scenes.lab(255, 255, 255)], [100, 0, 0])
        self.assertEqual([round(v) for v in scenes.lab(255, 0, 0)], [53, 80, 67])

    def test_another_mac_is_named(self):
        self.assertEqual(scenes.differences(record(), record()), [])
        other = record(machine=record()["machine"] | {"macos": "27.4"}, renderer="Apple M1, Metal", pictures={"high/title 2s": note(scale=2.0)})
        found = " ".join(scenes.differences(record(), other))
        for part in ("another macOS: 27.4, was 27.3", "another renderer", "another scale in 1 pictures"):
            self.assertIn(part, found)


@unittest.skipUnless(shutil.which("magick"), "ImageMagick is not installed")
class Pictures(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def paint(self, name, *draw):
        path = self.folder / name
        path.parent.mkdir(exist_ok=True)
        subprocess.run(["magick", "-size", "130x66", "xc:rgb(190,120,50)", *draw, str(path)], check=True)
        return path

    def test_the_distance_is_that_of_cielab(self):
        plain, other = self.paint("plain.png"), self.paint("other.png", "-fill", "rgb(150,130,90)", "-draw", "rectangle 64,0 129,65")
        wide, cells = scenes.distances(plain, other, (130, 66))
        self.assertEqual((wide, len(cells)), (33, 33 * 17))
        want = sum((a - b) ** 2 for a, b in zip(scenes.lab(190, 120, 50), scenes.lab(150, 130, 90))) ** 0.5
        self.assertAlmostEqual(cells[30], want, delta=0.5)
        self.assertLess(cells[2], 0.01)

    def test_a_moved_label_is_found_and_ends_up_on_the_page(self):
        text = lambda x: ("-fill", "white", "-draw", f"rectangle {x},30 {x + 8},36")
        self.paint("one/title.png", *text(20)), self.paint("two/title.png", *text(60)), self.paint("three/title.png", *text(20))
        for name in ("one", "two", "three"):
            pictures = {"high/title 2s": note(file="title.png", scene="high/title", size=[130, 66], shots=[[64, 20, 3]])}
            (self.folder / name / "set.json").write_text(json.dumps(record(pictures=pictures)))
        with patch.object(scenes, "SETS", self.folder), patch.object(scenes, "ROOT", self.folder), contextlib.redirect_stdout(io.StringIO()) as said:
            (self.folder / "tools").mkdir()
            shutil.copy(Path(scenes.__file__).with_name("scenes.html"), self.folder / "tools")
            self.assertEqual(scenes.compare("one", "three"), 0)
            self.assertEqual(scenes.compare("one", "two"), 1)
        self.assertIn("LOOK  high/title 2s", said.getvalue())
        page = (self.folder / "two-against-one.html").read_text()
        data = json.loads(page.split('id="data">')[1].split("</script>")[0])
        self.assertEqual(data["pictures"][0]["before"], "one/title.png")
        self.assertTrue(data["pictures"][0]["tiles"])


if __name__ == "__main__":
    unittest.main()
