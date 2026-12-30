"""Read the same per-frame Metal measurements on the Mac and iPhone."""

import math
import re
import statistics


def samples(log):
    """Yield each complete second once. Each frame has a display interval and a GPU time."""
    if re.search(r"\bgraphics: (Fast|High)\b", log):
        raise ValueError("graphics quality changed during the flight")
    seen = set()
    for line in log.splitlines():
        _, marker, data = line.partition("metal-HUD: ")
        data = data.strip().rstrip(",")
        if not marker or data in seen:
            continue
        seen.add(data)
        try:
            values = [float(n) for n in data.split(",")]
        except ValueError:
            continue
        if len(values) < 5 or len(values) % 2 == 0 or not all(map(math.isfinite, values)):
            continue
        if min(values[3:]) <= 0 or values[2] < 0:
            continue
        yield line, values[2] / 1024, values[3::2], values[4::2]


def require_frames(gpu):
    if len(gpu) < 100:
        raise ValueError(f"fewer than 100 frames ({len(gpu)})")


def metrics(log, gpu, shown, peak):
    """Keep unknown channels empty. A main-app update includes waits and cannot measure presentation latency."""
    def distribution(values):
        if not values:
            return None
        ordered = sorted(values)
        return {"count": len(ordered), "median": statistics.median(ordered),
                "p99": ordered[math.ceil(0.99 * len(ordered)) - 1], "max": ordered[-1]}

    def marker(key):
        match = re.search(r"\btrial " + key + r" ([0-9]+(?:\.[0-9]+)?)\b", log)
        return float(match[1]) if match else None

    phases = [(s, float(t)) for s, t in re.findall(r"\btrial screen (\w+) ([\d.]+)", log)]
    playable = [(int(r), float(t)) for r, t in re.findall(r"\btrial playable (\d+) ([\d.]+)", log)]
    windows = [(int(n), float(mean), float(worst)) for n, mean, worst in
               re.findall(r"\btrial update_ms (\d+) ([\d.]+) ([\d.]+)", log)]
    seeds = re.findall(r"\bflight seed (\d+)", log)
    ready = next((ms for phase, ms in phases if phase == "Title"), None)
    return {
        "seed": int(seeds[0]) if seeds else None,
        "first_update_ms": marker("first_update_ms"), "first_visible_ms": None,
        "title_ms": ready, "world_ready_by_ms": ready,
        "screens_ms": phases, "playable_ms": playable,
        "sample_to_motion_ms": marker("movement_ms"), "input_to_display_ms": None,
        "main_update_windows": windows, "cpu_busy_ms": None, "present_wait_ms": None,
        "gpu_ms": distribution(gpu), "display_ms": distribution(shown), "peak_gb": peak,
        "thermal_start": None, "battery_percent_per_hour": None,
        "thermal_changes": re.findall(r"the phone is (hot|cool again)", log),
    }
