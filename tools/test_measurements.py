"""Replay Metal logs and build phone reports without launching the game or accessing any device."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import measure
import phone


def log():
    lines = []
    for second in range(10):
        line = f"2026-12-30 10:00:{second:02d}.000 metal-HUD: {second},200,1024" + ",16.67,7" * 50
        lines.extend([line, line])
    return "\n".join(lines)


class Rounds(unittest.TestCase):
    def test_markers_are_optional_and_display_outliers_are_not_gpu_cost(self):
        data = log() + """
trial first_update_ms 33.25
trial screen Title 135.0
trial screen Playing 505.5
trial playable 1 510.0
trial movement_ms 0.151
trial update_ms 55 2.4 11.6
flight seed 44
the phone is hot: the picture gets coarser
"""
        report = measure.details(data, measure.frames(data), {})
        self.assertEqual((report["first_update_ms"], report["title_ms"], report["playable_ms"]), (33.25, 135.0, [(1, 510.0)]))
        self.assertEqual(report["sample_to_motion_ms"], 0.151)
        self.assertEqual(report["main_update_windows"], [(55, 2.4, 11.6)])
        self.assertEqual((report["seed"], report["thermal_changes"]), (44, ["hot"]))
        self.assertIsNone(report["input_to_display_ms"])
        shown = measure.metrics("", [7.0] * 100, [16.0] * 99 + [200.0], 1.0)
        self.assertEqual((shown["display_ms"]["p99"], shown["display_ms"]["max"], shown["gpu_ms"]["max"]), (16, 200, 7))
        self.assertIsNone(shown["title_ms"])

    def test_report_is_exclusive_and_a_failed_comparison_writes_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            good, bad, report = (Path(folder) / s for s in ("first", "second", "report.json"))
            good.write_text(log())
            bad.write_text(log() + "\ngraphics: Fast")
            with patch.object(sys, "argv", ["measure.py", "--report", str(report), "--read", str(good), str(bad)]):
                with self.assertRaises(SystemExit):
                    measure.main()
            self.assertFalse(report.exists())
            measure.save(report, [{"source": "first"}])
            with self.assertRaises(FileExistsError):
                measure.save(report, [])
            self.assertEqual(json.loads(report.read_text())["rounds"], [{"source": "first"}])

    def test_live_metrics_use_a_scratch_home_and_keep_measured_cpu_time(self):
        with patch.object(measure.subprocess, "Popen") as run:
            run.return_value.returncode = 0
            run.return_value.communicate.return_value = ((log() + "\nframe times: done").encode(), None)
            record = {}
            data = measure.fly(sys.executable, ["--seed", "44"], 10, "", "scratch", record)
            env = run.call_args.kwargs["env"]
            self.assertEqual((env["HOME"], env["DIASTOLE_METRICS"]), ("scratch", "1"))
            self.assertEqual(len(record["build"]), 64)
            self.assertGreaterEqual(measure.details(data, measure.frames(data), record)["cpu_busy_ms"], 0)

    def test_timeout_keeps_the_log_tail_and_bounds_a_stuck_exit(self):
        for stuck in (False, True):
            with self.subTest(stuck=stuck), patch.object(measure.subprocess, "Popen") as launch:
                child = launch.return_value
                child.pid = 42
                child.communicate.side_effect = subprocess.TimeoutExpired("game", 130, output=b"loading\xff")
                if stuck:
                    child.wait.side_effect = subprocess.TimeoutExpired("game", 5)
                with self.assertRaises(SystemExit) as failure:
                    measure.fly(sys.executable, [], 10, "", "scratch")
                self.assertIn("loading", str(failure.exception))
                self.assertIn("timed out after 130 seconds", str(failure.exception))
                self.assertEqual("process 42 still exiting" in str(failure.exception), stuck)
                child.kill.assert_called_once_with()
                child.wait.assert_called_once_with(timeout=5)
                child.stdout.close.assert_called_once_with()

    def test_duplicates_warmup_and_incomplete_pairs(self):
        data = log() + "\nmetal-HUD: 10,0,20,16,NaN\nmetal-HUD: 11,0,20,16,9,16\nmetal-HUD: 12,0,20,16,0"
        self.assertEqual(measure.frames(data), ([7.0] * 200, 1.0))
        start = phone.stamp(data)
        self.assertEqual(phone.frames(data, start, 2), ([7.0] * 100, [16.67] * 100, 1.0))
        for bad in ["metal-HUD: 1", data + "\ngraphics: High", data + "\ngraphics: Fast, because frames were arriving late"]:
            with self.assertRaises(ValueError):
                measure.frames(bad)
            with self.assertRaises(ValueError):
                phone.frames(bad, start, 2)

    def test_a_covered_window_invalidates_even_a_long_recording(self):
        data = log() + "\nwindow covered: the system stops drawing it\nwindow visible"
        with self.assertRaisesRegex(ValueError, "window was covered"):
            measure.frames(data)

    def test_many_frames_from_a_truncated_flight_are_insufficient(self):
        data = log()
        with self.assertRaisesRegex(ValueError, "only 4 HUD samples"):
            phone.frames(data, phone.stamp(data), 20)
        self.assertEqual(len(phone.frames(data, phone.stamp(data), 5)[0]), 200)

    def test_read_rejects_an_invalid_pair_before_printing_comparisons(self):
        with tempfile.TemporaryDirectory() as folder:
            control, variant = Path(folder) / "control", Path(folder) / "variant"
            control.write_text(log())
            for data, reason in [(log(), ""), ("", "fewer than"), (log() + "\ngraphics: Fast", "quality changed")]:
                variant.write_text(data)
                result = subprocess.run([sys.executable, measure.__file__, "--read", control, variant], capture_output=True, text=True)
                self.assertEqual(result.returncode == 0, not reason, result.stderr)
                self.assertEqual("median of each round" in result.stdout, not reason)
                self.assertIn(reason, result.stderr)

    def test_second_variant_cannot_leave_an_unmatched_control(self):
        args = ["measure.py", "--game", "test", "--rounds", "1", "--vs=--touch"]
        with patch.object(sys, "argv", args), patch.object(measure.subprocess, "run") as run, patch.object(measure, "table") as table:
            run.return_value.stdout = ""
            with patch.object(measure, "fly", side_effect=[log(), log() + "\ngraphics: Fast"]):
                with self.assertRaisesRegex(SystemExit, "quality changed"):
                    measure.main()
            table.assert_not_called()


class Reports(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name) / "phone"
        self.folder.mkdir()
        runs = patch.object(phone, "RUNS", str(self.folder))
        runs.start()
        self.addCleanup(runs.stop)
        self.run_data = {"phone": "iPhone 14", "alias": phone.device_alias("private phone id"), "ios": "27.3",
                         "rest": 180, "seconds": 20, "build": "first", "flights": [{"key": "l5", "heat": "Nominal"}]}

    def test_compatible_builds_require_same_known_cool_device_and_scenario(self):
        a = self.run_data
        self.assertEqual(phone.REST, 180)
        self.assertEqual((self.folder.parent / ".phone-key").stat().st_mode & 0o077, 0)
        self.assertEqual(a["alias"], phone.device_alias("private phone id"))
        self.assertTrue(phone.alike(a, a | {"build": "second"}))
        for mismatch in [{"metrics": True}, {"phone": "iPhone 15"}, {"alias": phone.device_alias("another")}, {"ios": "27.4"}, {"alias": None},
                         {"rest": 120}, {"seconds": 19}, {"build": None}, {"installed": True}, {"flights": [{"key": "l5"}]},
                         {"flights": [{"key": "l5", "heat": "Fair"}]}, {"flights": [{"key": "l6", "heat": "Nominal"}]}]:
            self.assertFalse(phone.alike(a, a | mismatch), mismatch)
        self.assertFalse(phone.alike(a | {"rest": 120}, a | {"rest": 120}))

    def test_legacy_and_installed_runs_stay_visible_without_comparisons(self):
        a = self.run_data
        legacy = {key: value for key, value in a.items() if key not in ("alias", "build")}
        for i, record in enumerate([legacy, a, a | {"installed": True, "build": None}, a | {"build": "second"}]):
            folder = self.folder / str(i)
            folder.mkdir()
            (folder / "run.json").write_text(json.dumps(record))
        phone.page()
        page = (self.folder / "index.html").read_text()
        data = json.loads(page.split('id="data">')[1].split("</script>")[0])
        self.assertEqual([r["compare"] for r in data["runs"]], [[], [3], [], [1]])
        self.assertNotIn("private phone id", page)
        self.assertIn("device unknown", page)
        self.assertIn("58 FPS or above", page)


if __name__ == "__main__":
    unittest.main()
