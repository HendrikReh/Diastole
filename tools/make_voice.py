"""Records everything the announcer says with the open speech model Kokoro.

    <python with kokoro> tools/make_voice.py <model folder> [names of lines, or all of them]

It is the voice of the deck in HackerZ: Kokoro's Heart, with the same touch of radio.
The model folder holds config.json, kokoro-v1_0.pth and voices/af_heart.pt from
https://huggingface.co/hexgrad/Kokoro-82M (Apache 2.0). It needs Python 3.12 with the packages kokoro
and soundfile, the language package en_core_web_sm for spaCy, and ffmpeg. None of that is part of
the game, only the recordings in assets/audio/voice are. A test in src/voice.rs says if one is missing.
"""

from pathlib import Path
import re
import subprocess
import sys
import tempfile

import numpy as np
import soundfile
import torch

# Newer versions of PyTorch dropped this. A package that is not used here still asks for it.
if not hasattr(torch.jit, "script"):
    torch.jit.script = lambda function=None, *args, **kwargs: function

from kokoro import KModel, KPipeline

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "assets/audio/voice"
RATE = 24_000
LOUDNESS, PEAK = 0.125, 0.92
# Less bass, less brilliance and a very short echo. Pressed together, to be heard over a fight.
RADIO = "aresample=48000,highpass=f=170,lowpass=f=7500,equalizer=f=2100:t=o:w=1.4:g=2,apad=pad_dur=0.25,aecho=0.95:1:17:0.2,acompressor=threshold=-26dB:ratio=4:attack=4:release=90:makeup=3.2,volume=8dB,alimiter=limit=0.9:level=false"
NUMBERS = ["zero", "one", "two", "three", "four", "five", "six", "seven"]
GUARDIANS = ["Canopy Matron", "Bog Matron", "Reef Matron", "Dune Matron", "Ridge Matron", "Lantern Jaw", "Ember Matron"]
BOSSES = ["The Sunmaw", "The Pale Cap", "The Drowned Lotus", "Old Bones", "The Frost Bloom", "The Long Chain", "The Overgrown Heart"]
# File name, what it is called in the shop, first and last level that can be reached by an upgrade.
GRAFTS = [("thorns", "Gun", 2, 4), ("spines", "Spread", 1, 3), ("backthorn", "Rear gun", 1, 2), ("hornets", "Rockets", 1, 3),
          ("lance", "Laser", 1, 3), ("burrs", "Drones", 1, 2), ("husk", "Shield", 1, 3), ("sap", "Engine", 1, 3), ("breath", "Slow time", 1, 3)]

GIFTS = {"bark": "Thick bark", "bitter": "Bitter thorns", "lungs": "Kelp lungs", "blood": "Cold blood", "nerves": "Bare nerves",
         "tooth": "Sweet tooth", "bones": "Hollow bones", "snail": "Snail's pulse", "spores": "Hungry spores"}


def lines():
    out = {"bomb": "One more bomb.", "repair": "Life restored.", "life": "One more life.", "air": "Breath restored.",
           "shield": "Shield ready.", "overheat": "Shield overheated."}
    out |= {"gift": "The land is grateful. Choose a gift."} | {key: f"{name}." for key, name in GIFTS.items()}
    for i, path in enumerate(sorted((ROOT / "assets/levels").glob("*.txt")), 1):
        title = re.search(r"^title:\s*(.+)$", path.read_text(), re.M).group(1).strip()
        out[f"region_{i}"] = f"Region {NUMBERS[i]}. {title}."
    for i, name in enumerate(GUARDIANS, 1):
        out[f"guardian_{i}"] = f"Guardian ahead. {name}."
    for i, name in enumerate(BOSSES, 1):
        out[f"boss_{i}"] = f"Warning. {name} is awake."
    for key, name, first, last in GRAFTS:
        for level in range(first, last + 1):
            out[f"{key}_{level}"] = f"{name} ready." if level == 1 and key != "husk" else f"{name}, level {NUMBERS[level]}."
    return out


def trimmed(audio):
    """Without the silence around it."""
    loud = np.flatnonzero(np.abs(audio) > 0.012)
    margin = RATE // 40
    return audio[max(0, loud[0] - margin):loud[-1] + 2 * margin]


def spoken(speak, voice, text):
    """Kokoro rushes through short sentences, so each one is spoken by itself."""
    pause = np.zeros(int(RATE * 0.22), dtype=np.float32)
    pieces, sounds = [], []
    for part in speak(text, voice=voice, speed=0.95, split_pattern=r"(?<=[.?]) "):
        pieces += [pause] * bool(pieces) + [trimmed(part.audio.numpy())]
        sounds.append(part.phonemes)
    clip = np.concatenate(pieces)
    level = float(np.sqrt((clip[np.abs(clip) > 0.01] ** 2).mean()))
    return clip * min(LOUDNESS / level, PEAK / float(np.abs(clip).max())), " ".join(sounds)


def main(folder, asked):
    torch.manual_seed(26)
    model = KModel(repo_id="hexgrad/Kokoro-82M", config=str(folder / "config.json"), model=str(folder / "kokoro-v1_0.pth")).eval()
    speak = KPipeline(lang_code="a", repo_id="hexgrad/Kokoro-82M", model=model)
    voice = torch.load(folder / "voices/af_heart.pt", weights_only=True)
    TARGET.mkdir(parents=True, exist_ok=True)
    wanted = lines()
    for old in TARGET.glob("*.flac"):
        if old.stem not in wanted:
            old.unlink()
    for name, text in wanted.items():
        if asked and name not in asked:
            continue
        clip, sounds = spoken(speak, voice, text)
        with tempfile.TemporaryDirectory() as scratch:
            wav = Path(scratch) / "line.wav"
            soundfile.write(wav, clip, RATE, subtype="PCM_16")
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", wav, "-af", RADIO, "-sample_fmt", "s16", TARGET / f"{name}.flac"], check=True)
        print(f"{name:12} {len(clip) / RATE:4.1f} s  {text}  /{sounds}/", flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), sys.argv[2:])
