"""Records everything the announcer says with the open speech model Kokoro.

    <python with kokoro> tools/make_voice.py <model folder> [living|unison] [names of lines, or all of them]

In the living world two girls say everything together, one in each ear. They are calm, friendly and a little too much alike.
In the bionic world the machine itself speaks, as a woman with many others in her: four voices that start and end every
sentence together, with one more under them that has no melody left. Its lines are in assets/audio/voice/unison.
The model folder holds config.json, kokoro-v1_0.pth and, in voices/, af_heart.pt and bf_emma.pt from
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
# The twins stand close, in a small hard room.
CLOSE = "aresample=48000,highpass=f=120,equalizer=f=3000:t=o:w=1.2:g=2.5,apad=pad_dur=0.25,acompressor=threshold=-24dB:ratio=3:attack=5:release=140:makeup=2.2,aecho=0.9:0.5:37:0.14,volume=10.5dB,alimiter=limit=0.9:level=false"
# How much of each is Emma (the rest is Heart), how small she is, how high she speaks, and how many seconds late. The first one leads.
TWINS = [(1.0, 1.20, 1.20, 0.0), (0.35, 1.15, 1.05, 0.030)]
# How much of the rise and fall is left in their voices, and how much of each girl reaches the other ear.
CALM, ACROSS = 0.45, 0.22
# The machine: a big room of plate, and nothing taken away below.
HALL = "aresample=48000,highpass=f=70,lowpass=f=9000,equalizer=f=2600:t=o:w=1.2:g=4,apad=pad_dur=0.6,aecho=0.9:0.75:43|71|113:0.26|0.20|0.13,acompressor=threshold=-24dB:ratio=4:attack=4:release=110:makeup=2.6,volume=6.5dB,alimiter=limit=0.9:level=false"
# Who is in it: how much of her is Heart (the rest is Emma), semitones down, loudness, place from left to right, and how many
# seconds late. The first one leads. More than three semitones down, and a woman turns into a man.
CROWD = [(0.35, 1.0, 1.00, 0.0, 0.0), (1.0, 0.0, 0.50, -0.8, 0.012), (0.0, 2.2, 0.55, 0.8, 0.018), (0.65, 3.0, 0.50, 0.0, 0.007)]
NUMBERS = ["zero", "one", "two", "three", "four", "five", "six", "seven"]
GUARDIANS = ["Canopy Matron", "Bog Matron", "Reef Matron", "Dune Matron", "Ridge Matron", "Lantern Jaw", "Ember Matron"]
WARDENS = ["Plate", "Valve", "Cradle", "Bone", "Mind", "Engine"]
# The machine says "we".
MACHINES = ["The Unblinking. We see you.", "The Siphon. We drink for everyone.", "The Midwife. You will be made again.",
            "The Millwheel. What does not fit is ground.", "The Choir. We are one word.", "The Metronome. Your heart will beat with ours."]
BOSSES = ["The Sunmaw", "The Pale Cap", "The Drowned Lotus", "Old Bones", "The Frost Bloom", "The Long Chain", "The Overgrown Heart"]
# File name, what it is called in the shop, first and last level that can be reached by an upgrade.
GRAFTS = [("thorns", "Gun", 2, 4), ("spines", "Spread", 1, 3), ("backthorn", "Rear gun", 1, 2), ("hornets", "Rockets", 1, 3),
          ("lance", "Laser", 1, 3), ("burrs", "Drones", 1, 2), ("husk", "Shield", 1, 3), ("sap", "Engine", 1, 3), ("breath", "Slow time", 1, 3)]

SHIPS = {"samara": "Winged seed", "dandelion": "Dandelion", "burr": "Burr", "coconut": "Coconut"}

GIFTS = {"bark": "Thick bark", "bitter": "Bitter thorns", "lungs": "Kelp lungs", "blood": "Cold blood", "nerves": "Bare nerves",
         "tooth": "Sweet tooth", "bones": "Hollow bones", "snail": "Snail's pulse", "spores": "Hungry spores"}


def lines(unison):
    out = {"world": "The bionic world. We keep the time." if unison else "The living world.", "bomb": "One more bomb.", "repair": "Life restored.", "life": "One more life.", "air": "Breath restored.",
           "shield": "Shield ready.", "overheat": "Shield overheated."}
    out |= {"gift": "You have set a part of us free. Choose a gift." if unison else "The land is grateful. Choose a gift."} | {key: f"{name}." for key, name in (GIFTS | SHIPS).items()}
    out["ship"] = "Something of yours has grown in here. We did not count it." if unison else "A new ship has grown."
    for i, path in enumerate(sorted((ROOT / "assets/levels" / ("bionic" if unison else ".")).glob("*.txt")), 1):
        title = re.search(r"^title:\s*(.+)$", path.read_text(), re.M).group(1).strip()
        out[f"region_{i}"] = f"Region {NUMBERS[i]}. {title}."
    for i, name in enumerate(WARDENS if unison else GUARDIANS, 1):
        out[f"guardian_{i}"] = f"You have been counted. {name} Warden." if unison else f"Guardian ahead. {name}."
    for i, name in enumerate(MACHINES if unison else BOSSES, 1):
        out[f"boss_{i}"] = name if unison else f"Warning. {name} is awake."
    for key, name, first, last in GRAFTS:
        for level in range(first, last + 1):
            out[f"{key}_{level}"] = f"{name} ready." if level == 1 and key != "husk" else f"{name}, level {NUMBERS[level]}."
    return out


def trimmed(audio):
    """Without the silence around it."""
    loud = np.flatnonzero(np.abs(audio) > 0.012)
    margin = RATE // 40
    return audio[max(0, loud[0] - margin):loud[-1] + 2 * margin]


class Melody:
    """Sits between the model and its sound and changes the melody: `tune` moves it, `life` is how much of it is left."""

    def __init__(self, decoder):
        self.tune = self.life = 1.0
        self.sound, decoder.forward = decoder.forward, self.bend

    def bend(self, words, pitch, loudness, style):
        sung = pitch > 40
        if (self.tune, self.life) != (1.0, 1.0) and sung.any():
            middle = pitch[sung].median()
            pitch = torch.where(sung, (middle + (pitch - middle) * self.life) * self.tune, pitch)
        return self.sound(words, pitch, loudness, style)


def in_two(speak, voices, melody, text):
    """Both girls say a sentence, and the second one takes as long as the first."""
    # Kokoro rushes through short sentences, so each one is spoken by itself.
    pause, pieces, sounds = np.zeros((int(RATE * 0.24), 2)), [], []
    for sentence in re.split(r"(?<=[.?]) ", text):
        out = None
        for ear, (emma, small, tune, late) in enumerate(TWINS):
            melody.tune, melody.life = tune, CALM
            said = next(iter(speak(sentence, voice=emma * voices["bf_emma"] + (1 - emma) * voices["af_heart"], speed=0.86 / small)))
            clip = lowered(trimmed(said.audio.numpy()), -12 * np.log2(small))
            if out is None:
                long = len(clip)
                out = np.zeros((long + RATE // 20, 2))
                sounds.append(said.phonemes)
            clip = np.interp(np.linspace(0, len(clip) - 1, long), np.arange(len(clip)), clip)
            clip /= np.sqrt((clip ** 2).mean())
            late = int(late * RATE)
            out[late:late + long, ear] += clip
            out[late:late + long, 1 - ear] += clip * ACROSS
        pieces += [pause] * bool(pieces) + [out]
    melody.tune = melody.life = 1.0
    x = np.concatenate(pieces)
    level = float(np.sqrt((x[np.abs(x) > 0.05 * np.abs(x).max()] ** 2).mean()))
    return x * min(LOUDNESS / level, PEAK / float(np.abs(x).max())), " ".join(sounds)


def lowered(x, semitones):
    """Played slower: lower, and as if from a larger body."""
    at = np.arange(0, len(x) - 1, 2 ** (-semitones / 12))
    return np.interp(at, np.arange(len(x)), x)


def flat(x, pitch):
    """The same words with every breath and melody taken out: the phase of each short piece is thrown away."""
    n, hop = 1024, int(RATE / pitch)
    window = np.hanning(n)
    x = np.pad(x, n)
    out = np.zeros(len(x) + n)
    for i in range(0, len(x) - n, hop):
        out[i:i + n] += np.fft.fftshift(np.fft.irfft(np.abs(np.fft.rfft(x[i:i + n] * window)))) * window
    out = out[n:len(x) - n]
    return out * np.abs(x).max() / max(1e-9, np.abs(out).max())


def in_unison(speak, voices, text):
    """All of them say a sentence at the speed that makes them end together."""
    pause, pieces, sounds = np.zeros((int(RATE * 0.26), 2)), [], []
    for sentence in re.split(r"(?<=[.?]) ", text):
        say = lambda heart, speed: next(iter(speak(sentence, voice=heart * voices["af_heart"] + (1 - heart) * voices["bf_emma"], speed=speed)))
        long = None
        crowd = []
        for heart, down, loud, side, late in CROWD:
            first = say(heart, 0.95)
            length = len(trimmed(first.audio.numpy())) * 2 ** (down / 12)
            if long is None:                                        # the first one leads
                long = length * 0.98
                sounds.append(first.phonemes)
            clip = lowered(trimmed(say(heart, 0.95 * length / long).audio.numpy()), down)
            clip = np.interp(np.linspace(0, len(clip) - 1, int(long)), np.arange(len(clip)), clip)
            crowd.append((clip / np.sqrt((clip ** 2).mean()), loud, side, int(late * RATE)))
        out = np.zeros((int(long) + RATE // 8, 2))
        lead = crowd[0][0]
        crowd.append((flat(lead, 185.0), 0.50, 0.0, 0))
        for clip, loud, side, late in crowd:
            for ear, gain in enumerate((np.sqrt((1 - side) / 2), np.sqrt((1 + side) / 2))):
                out[late:late + len(clip), ear] += clip * loud * gain
        pieces += [pause] * bool(pieces) + [out]
    x = np.concatenate(pieces)
    t = np.arange(len(x)) / RATE
    x = 0.80 * x + 0.28 * x * np.sin(2 * np.pi * 46 * t)[:, None]     # a hum that opens and shuts the throat
    ring = int(RATE / 370)                                          # and plate that rings along
    for i in range(1, 5):
        x[ring * i:] += x[:-ring * i] * 0.34 ** i
    level = float(np.sqrt((x[np.abs(x) > 0.05 * np.abs(x).max()] ** 2).mean()))
    return x * min(LOUDNESS / level, PEAK / float(np.abs(x).max())), " ".join(sounds)


def main(folder, asked):
    torch.manual_seed(26)
    model = KModel(repo_id="hexgrad/Kokoro-82M", config=str(folder / "config.json"), model=str(folder / "kokoro-v1_0.pth")).eval()
    melody = Melody(model.decoder)
    # The machine speaks as in America, the girls as in England.
    speak, english = (KPipeline(lang_code=code, repo_id="hexgrad/Kokoro-82M", model=model) for code in "ab")
    voices = {name: torch.load(folder / f"voices/{name}.pt", weights_only=True) for name in ("af_heart", "bf_emma")}
    worlds = [w for w in ("living", "unison") if w in asked] or ["living", "unison"]
    asked = [name for name in asked if name not in worlds]
    for world in worlds:
        unison = world == "unison"
        target = TARGET / "unison" if unison else TARGET
        target.mkdir(parents=True, exist_ok=True)
        wanted = lines(unison)
        for old in target.glob("*.flac"):
            if old.stem not in wanted:
                old.unlink()
        for name, text in wanted.items():
            if asked and name not in asked:
                continue
            clip, sounds = in_unison(speak, voices, text) if unison else in_two(english, voices, melody, text)
            with tempfile.TemporaryDirectory() as scratch:
                wav = Path(scratch) / "line.wav"
                soundfile.write(wav, clip, RATE, subtype="PCM_16")
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", wav, "-af", HALL if unison else CLOSE, "-sample_fmt", "s16", target / f"{name}.flac"], check=True)
            print(f"{world} {name:12} {len(clip) / RATE:4.1f} s  {text}  /{sounds}/", flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), sys.argv[2:])
