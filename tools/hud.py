"""Read the same per-frame Metal measurements on the Mac and iPhone."""

import math
import re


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
