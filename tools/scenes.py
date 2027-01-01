"""Takes the same pictures of every region, boss, ship and screen from two builds, and shows what has changed between them.

python3 tools/scenes.py take <set> [--only <names>] [--game <program>] [--replace]
python3 tools/scenes.py compare <before> <after>
python3 tools/scenes.py list

A set is a folder in shots/scenes: its pictures, and set.json with the build, the Mac and the system they come from. Take one before
a change and one after it. The usual name for what everything is compared with is `reference`:

python3 tools/scenes.py take reference
python3 tools/scenes.py take softer-light
python3 tools/scenes.py compare reference softer-light

The game flies with --steady: no window, always a sixtieth of a second from frame to frame, and the same chances every time. So two sets
of the same build are the same but for single pixels at edges. `compare` looks at both as an eye would from a step away, writes a
page with everything that stands out, and ends with 1 if there is something to look at. Whether a change is good is for a person to say.
It also names texts that are cut off or cross each other, and shots of enemies that are hard to see on their ground.

--only takes parts of names, such as boss or high/region-3,touch. Frame times of these runs mean nothing: use tools/measure.py.
"""
import argparse, array, datetime, fnmatch, hashlib, json, math, os, platform, re, shlex, shutil, statistics, subprocess, sys, tempfile, time

from pathlib import Path

from build import release_binary
from measure import capture

ROOT = Path(__file__).resolve().parents[1]
SETS = ROOT / "shots" / "scenes"
FORMAT = 1
SEED = 44
# Longer than any scene takes on a busy Mac.
PATIENCE = 180

WINDOW, PHONE, FULL = "1280x720", "1748x804", "1512x982"

# Both worlds: their name in the options, their name in a set, and how many regions they have.
WORLDS = (("living", "", 7), ("bionic", "bionic-", 6))

# From FLY, where the title screen starts, to the lines below it.
MENU = {"regions": 1, "ships": 2, "scores": 4, "settings": 5, "about": 6}


def keys(*steps):
    """Key presses a tenth of a second apart, from the first second on. A number waits until then."""
    at, out = 1.0, []
    for step in steps:
        if isinstance(step, (int, float)):
            at = float(step)
        else:
            out.append(f"{at:.1f}:{step}")
            at += 0.1
    return "--press " + ",".join(out)


def menu(name, *more):
    return keys(*["down"] * MENU[name], "accept", *more)


def scenes():
    """Every scene: its name, the options of the game, and the seconds at which it is pictured."""
    flights, screens, touch, wide = {}, {}, {}, {}
    for world, short, regions in WORLDS:
        here = f"--world {world}"
        for n in range(1, regions + 1):
            # About what a player has by then.
            pilot = f"--demo --god {here} --level {n} --kit {n // 2}"
            flights[f"{short}region-{n}"] = pilot, (10, 20, 32)
            flights[f"{short}guardian-{n}"] = f"{pilot} --at guardian", (4, 8, 12)
            flights[f"{short}boss-{n}"] = f"{pilot} --at boss", (4, 8, 14, 22)
        for ship in ("samara", "dandelion", "burr", "coconut"):
            flights[f"{short}ship-{ship}"] = f"--demo --god {here} --level 2 --kit 4 --ship {ship}", (7,)
        flights[f"{short}bomb"] = f"--god {here} --level 4 --kit 2 " + keys("accept", 10, "bomb"), (10.3, 10.7, 11.2)
        flights[f"{short}bursts"] = f"{here} --bursts", (3.2, 3.6, 4.8, 5.2)
        screens[f"{short}title"] = here, (2,)
        screens[f"{short}regions"] = f"--god {here} " + menu("regions", 2, "right", 2.5, "right"), (5,)
        screens[f"{short}shop"] = f"{here} --level 4 --at shop --kit 1 --nectar 1480 " + keys("accept", 6, "accept"), (4, 8)
        screens[f"{short}gift"] = f"--demo --god {here} --level 1 --at boss --kit 4", ((21.5, 24) if short else (25.2, 27))
        screens[f"{short}won"] = f"{here} --over won " + keys("accept"), (9,)
        screens[f"{short}lost"] = f"{here} --over lost " + keys("accept"), (9,)
    screens["ships"] = "--god " + menu("ships", 4.2, "right", 6.2, "right", 8.2, "right"), (4, 6, 8, 10)
    screens["scores"] = menu("scores"), (4,)
    screens["settings"] = menu("settings"), (4,)
    screens["controller"] = menu("settings", 2.5, "up", "up", "accept"), (4,)
    screens["keyboard"] = menu("settings", 2.5, "up", "up", "up", "accept"), (4,)
    screens["music"] = menu("settings", 2.5, *["down"] * 6, "accept"), (4,)
    screens["about"] = menu("about"), (4,)
    screens["pause"] = "--god --level 4 " + keys("accept", 8, "pause"), (9,)
    screens["equip"] = "--god --level 4 --nectar 900 " + keys("accept", 8, "pause", 8.5, "down", "accept"), (11,)

    for name in ("title", "regions", "ships", "settings", "about", "shop", "gift", "pause", "won", "lost"):
        touch[name] = screens[name][0], screens[name][1][:2]
    for name in ("region-3", "boss-4", "bionic-region-2", "bionic-boss-5"):
        touch[name] = flights[name][0], flights[name][1][1:3]
        touch[f"hot-{name}"] = flights[name][0] + " --hot 0", flights[name][1][1:3]
    for name in ("title", "regions", "settings", "shop"):
        wide[name] = screens[name]
    for name in ("region-4", "bionic-boss-1"):
        wide[name] = flights[name]

    out = {}
    for mode in ("high", "fast"):
        for name, (options, at) in (flights | screens).items():
            out[f"{mode}/{name}"] = f"--size {WINDOW} --graphics {mode} {options}", at
    # An iPhone lying on its side, which starts in fast graphics, and the whole display of a MacBook, which is higher than the play field.
    out |= {f"touch/{name}": (f"--size {PHONE} --touch --graphics fast {options}", at) for name, (options, at) in touch.items()}
    out |= {f"full/{name}": (f"--size {FULL} --graphics high {options}", at) for name, (options, at) in wide.items()}
    return out


def chosen(only):
    """`only` is a list of parts of names with commas between them, or None for all."""
    parts = only.split(",") if only is not None else ["*"]
    every = scenes()
    for part in parts:
        if not fnmatch.filter(every, f"*{part}*"):
            raise ValueError(f"no scene is called {part}: see `python3 tools/scenes.py list`")
    return {name: scene for name, scene in every.items() if any(fnmatch.fnmatch(name, f"*{part}*") for part in parts)}


def output(*command):
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else None


def machine():
    return {"model": output("sysctl", "-n", "hw.model"), "chip": output("sysctl", "-n", "machdep.cpu.brand_string"),
            "memory_gb": int(output("sysctl", "-n", "hw.memsize") or 0) >> 30, "macos": platform.mac_ver()[0], "macos_build": output("sw_vers", "-buildVersion")}


def assets(game):
    """One hash for everything the game loads while it runs. It looks for the folder in the same places as `asset_dir` in src/main.rs."""
    places = [parent / place for parent in game.parents[:4] for place in ("Resources/assets", "assets")]
    folder = next((place for place in places if place.is_dir()), ROOT / "assets")
    whole = hashlib.sha256()
    for path in sorted(p for p in folder.rglob("*") if p.is_file() and not p.name.startswith(".")):
        with open(path, "rb") as asset:
            whole.update(f"{path.relative_to(folder)} {hashlib.file_digest(asset, 'sha256').hexdigest()}\n".encode())
    return whole.hexdigest()


def build(game, own):
    """Which program it was. The revision is only known of one that was just made here."""
    with open(game, "rb") as program:
        digest = hashlib.file_digest(program, "sha256").hexdigest()
    known = {"commit": output("git", "rev-parse", "HEAD"), "changed_files": len((output("git", "status", "--porcelain") or "").splitlines())} if own else {"commit": None, "changed_files": None}
    return known | {"sha256": digest, "assets": assets(game)}


def command(options, at, shots):
    return ["--mute", *shlex.split(options), "--seed", str(SEED), "--steady", ",".join(f"{t:g}" for t in at), "--shots", str(shots)]


def file_of(name, at):
    return f"{name.replace('/', '-')}-{at:g}s.png"


def fly(game, name, options, at, folder):
    """Lets the game take one scene. Returns what is noted of its pictures, and which renderer drew them."""
    with tempfile.TemporaryDirectory(prefix="diastole-scene-") as scratch:
        home, shots = Path(scratch, "home"), Path(scratch, "shots")
        home.mkdir()
        # Only what the system itself needs: switches for trials would end up in the picture.
        env = {k: v for k, v in os.environ.items() if k in ("PATH", "TMPDIR", "USER", "LANG")} | {"HOME": str(home)}
        done = capture([str(game), *command(options, at, shots)], env, PATIENCE)
        log = re.sub(r"\x1b\[[0-9;]*m", "", done.stdout).replace(scratch, "")
        faults = [line.split(" ERROR ", 1)[1].strip() for line in log.splitlines() if " ERROR " in line]
        if done.returncode or faults:
            raise ValueError("; ".join(faults) or f"exit {done.returncode}: {log[-300:].strip()}")
        pictures = {}
        for i, t in enumerate(at, 1):
            picture = shots / f"shot-{i:04}.png"
            note = json.loads(picture.with_suffix(".json").read_text())
            shutil.move(picture, folder / file_of(name, t))
            pictures[f"{name} {t:g}s"] = {"file": file_of(name, t), "scene": name} | note
    adapter = re.search(r'AdapterInfo \{ name: "([^"]*)".*?backend: (\w+)', log)
    return pictures, f"{adapter[1]}, {adapter[2]}" if adapter else None


def take(name, only=None, game=None, replace=False):
    if not re.fullmatch(r"[\w.-]*\w[\w.-]*", name):
        raise ValueError(f"{name} is no name for a folder")
    wanted = chosen(only)
    folder = SETS / name
    if folder.exists() and not replace:
        raise ValueError(f"{folder.relative_to(ROOT)} is there already. Choose another name, or add --replace")
    own = game is None
    game = Path(release_binary() if own else game).resolve()
    if not os.access(game, os.X_OK):
        raise ValueError(f"there is no program at {game}")
    record = {"format": FORMAT, "taken": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"), "build": build(game, own), "machine": machine(),
              "renderer": None, "seed": SEED, "scenes": {n: shlex.join(command(o, at, "<folder>")) for n, (o, at) in wanted.items()}, "failed": {}, "pictures": {}}
    # An old set stays until the new one is complete.
    fresh = SETS / f".{name}.new"
    shutil.rmtree(fresh, ignore_errors=True)
    fresh.mkdir(parents=True)
    start = time.monotonic()
    for i, (scene, (options, at)) in enumerate(wanted.items(), 1):
        print(f"{i:3}/{len(wanted)}  {scene}", flush=True)
        try:
            pictures, renderer = fly(game, scene, options, at, fresh)
        except (OSError, ValueError) as error:
            print(f"         FAILED  {error}", flush=True)
            record["failed"][scene] = str(error)
            continue
        record["pictures"] |= pictures
        record["renderer"] = renderer
        for key, picture in pictures.items():
            for fault in picture["faults"]:
                print(f"         {key}: {fault}", flush=True)
    now = build(game, own)
    if any(now[k] != record["build"][k] for k in ("sha256", "assets")):
        shutil.rmtree(fresh)
        raise ValueError("the program or its assets changed while it was pictured, so these would be pictures of two builds. Take them again")
    (fresh / "set.json").write_text(json.dumps(record, indent=1))
    shutil.rmtree(folder, ignore_errors=True)
    fresh.rename(folder)
    print(f"{len(record['pictures'])} pictures of {len(wanted)} scenes in {folder.relative_to(ROOT)}, {(time.monotonic() - start) / 60:.1f} minutes")
    return 1 if record["failed"] else 0


# How pictures are compared. An eye does not see single pixels, so every CELL by CELL of them count as one, with their mean colour.
# The unit is the distance in CIELAB: from about 2 on, two colours side by side can be told apart.
CELL = 4
# So many cells along each side of a tile.
TILE = 8
# A cell has changed from this distance on. Flights of the same build stay below it, but for a few cells at edges that shimmer.
NOTICED = 6.0
# That many changed cells in one tile are worth a look.
CLUSTER = 6
# A change of the whole picture is seen much earlier, as another light.
DRIFT = 1.0
# Shots whose colours are closer than this to the ground around them are hard to see.
FAINT = 18.0


def distances(before, after, size):
    """The distance between both pictures in every cell, row by row."""
    wide, high = (math.ceil(n / CELL) for n in size)
    small = lambda path: ["(", str(path), "-alpha", "off", "-filter", "box", "-resize", f"{wide}x{high}!", "-colorspace", "Lab", ")"]
    data = subprocess.run(["magick", *small(before), *small(after), "-compose", "difference", "-composite", "-separate", "-depth", "16", "-endian", "LSB", "gray:-"], check=True, capture_output=True).stdout
    values, count = array.array("H", data), wide * high
    if len(values) != 3 * count:
        raise ValueError(f"{after}: expected {3 * count} values, got {len(values)}")
    # Lightness goes from 0 to 100 and both colours over 255 steps, but all three are stored over the same range.
    return wide, [math.sqrt((l * 100) ** 2 + (a * 255) ** 2 + (b * 255) ** 2) / 65535 for l, a, b in zip(values[:count], values[count:2 * count], values[2 * count:])]


def judge(wide, cells):
    """What stands out: the mean distance, the share of cells that changed, and every tile with a cluster of them, as shares of the picture."""
    high = len(cells) // wide
    tiles = []
    for top in range(0, high, TILE):
        for left in range(0, wide, TILE):
            part = [d for y in range(top, min(top + TILE, high)) for d in cells[y * wide + left:min((y + 1) * wide, y * wide + left + TILE)]]
            count = sum(d >= NOTICED for d in part)
            if count >= CLUSTER:
                tiles.append([round(left / wide, 4), round(top / high, 4), round(min(TILE, wide - left) / wide, 4), round(min(TILE, high - top) / high, 4), round(max(part), 1)])
    return {"mean": round(statistics.fmean(cells), 3), "share": round(sum(d >= NOTICED for d in cells) / len(cells), 5), "tiles": tiles}


def lab(r, g, b):
    """A colour of the screen in CIELAB."""
    r, g, b = ((c / 255 / 12.92 if c <= 10 else ((c / 255 + 0.055) / 1.055) ** 2.4) for c in (r, g, b))
    x, y, z = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089
    f = lambda t: t ** (1 / 3) if t > 0.008856 else 7.787 * t + 16 / 116
    return 116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))


def stands_out(pixel, size, spot):
    """How far the colours of something round are from those of the ground around it. `pixel` gives the colour at x and y."""
    x, y, r = spot
    reach = math.ceil(r * 4)
    inside, around = [], []
    for v in range(max(0, int(y) - reach), min(size[1], int(y) + reach + 1)):
        for u in range(max(0, int(x) - reach), min(size[0], int(x) + reach + 1)):
            far = math.hypot(u - x, v - y) / r
            if far <= 1.5:
                inside.append(lab(*pixel(u, v)))
            elif 2.5 <= far <= 4 and (u + v) % 2 == 0:
                around.append(lab(*pixel(u, v)))
    if not inside or not around:
        return None
    ground = [statistics.median(c[i] for c in around) for i in range(3)]
    # Its brightest and its darkest parts are what the eye follows, not its mean.
    return statistics.quantiles([math.dist(c, ground) for c in inside] * 2, n=10)[-2]


def visibility(path, note):
    """How well the ship and every shot of an enemy stand out in a picture."""
    spots = ([note["ship"]] if note["ship"] else []) + note["shots"]
    if not spots:
        return None, []
    data = subprocess.run(["magick", str(path), "-alpha", "off", "-depth", "8", "rgb:-"], check=True, capture_output=True).stdout
    wide, high = note["size"]
    found = [stands_out(lambda u, v: data[(v * wide + u) * 3:(v * wide + u) * 3 + 3], (wide, high), spot) for spot in spots]
    return (found[0], found[1:]) if note["ship"] else (None, found)


def same_flight(before, after):
    """Whether everything is where it was. If not, the game itself went another way, and a picture of it has to look different."""
    spots = lambda note: sorted([note["ship"] or [0, 0, 0], *note["shots"]])
    a, b = spots(before), spots(after)
    return len(a) == len(b) and all(math.dist(p[:2], q[:2]) < 1.5 for p, q in zip(a, b))


def weigh(before, after, seen, pair):
    """Everything about one picture that a person should look at, in words. `seen` is what `judge` and `visibility` found."""
    reasons = []
    if before["size"] != after["size"]:
        reasons.append("another size: {}x{}, was {}x{}".format(*after["size"], *before["size"]))
    if before["screen"] != after["screen"]:
        reasons.append(f"another screen: {after['screen']}, was {before['screen']}")
    if seen:
        if seen["tiles"]:
            reasons.append(f"{len(seen['tiles'])} {'place differs' if len(seen['tiles']) == 1 else 'places differ'}, {seen['share'] * 100:.1f} % of the picture")
        if seen["mean"] >= DRIFT:
            reasons.append(f"another light or colour all over: {seen['mean']:.1f}")
    reasons.extend(f"new: {fault}" for fault in after["faults"] if fault not in before["faults"])
    if not reasons or same_flight(before, after):
        was, now = ([s for s in shots if s is not None] for shots in pair)
        if was and now and sum(s < FAINT for s in now) > sum(s < FAINT for s in was):
            reasons.append(f"{sum(s < FAINT for s in now)} of {len(now)} shots are hard to see, was {sum(s < FAINT for s in was)}")
    else:
        reasons.append("the flight itself went another way")
    return reasons


def load(name):
    path = SETS / name / "set.json"
    if not path.is_file():
        raise ValueError(f"there is no set in {path.parent.relative_to(ROOT)}")
    record = json.loads(path.read_text())
    if record.get("format") != FORMAT:
        raise ValueError(f"{name} was taken by another version of this tool. Take it again")
    return record


def differences(before, after):
    """What both sets do not have in common apart from the build. Pictures from another Mac or system differ without any change to the game."""
    words = {"model": "Mac", "chip": "chip", "memory_gb": "memory", "macos": "macOS", "macos_build": "build of macOS"}
    out = [f"another {word}: {after['machine'][k]}, was {before['machine'][k]}" for k, word in words.items() if before["machine"][k] != after["machine"][k]]
    for k in ("renderer", "seed"):
        if before[k] != after[k]:
            out.append(f"another {k}: {after[k]}, was {before[k]}")
    both = before["pictures"].keys() & after["pictures"].keys()
    for k in ("scale", "graphics", "hot"):
        other = sorted(p for p in both if before["pictures"][p][k] != after["pictures"][p][k])
        if other:
            out.append(f"another {k} in {len(other)} pictures, such as {other[0]}: {after['pictures'][other[0]][k]}, was {before['pictures'][other[0]][k]}")
    other = sorted(s for s in before["scenes"].keys() & after["scenes"].keys() if before["scenes"][s] != after["scenes"][s])
    if other:
        out.append(f"other options in {len(other)} scenes, such as {other[0]}")
    return out


def compare(first, second):
    before, after = load(first), load(second)
    warnings = differences(before, after)
    warnings.extend(f"{scene} failed in {name}: {why}" for name, record in ((first, before), (second, after)) for scene, why in record["failed"].items())
    both = [p for p in before["pictures"] if p in after["pictures"]]
    if not both:
        raise ValueError("the two sets have no picture in common")
    for name, record, other in ((first, before, after), (second, after, before)):
        alone = len(record["pictures"].keys() - other["pictures"].keys())
        if alone:
            warnings.append(f"{alone} pictures are only in {name}")
    rows = []
    for key in both:
        was, now = before["pictures"][key], after["pictures"][key]
        paths = SETS / first / was["file"], SETS / second / now["file"]
        seen = judge(*distances(*paths, now["size"])) if was["size"] == now["size"] else None
        (_, shots_was), (ship, shots) = visibility(paths[0], was), visibility(paths[1], now)
        faint = [[round(v / n, 4) for v, n in zip(spot, (*now["size"], now["size"][0]))] for spot, s in zip(now["shots"], shots) if s is not None and s < FAINT]
        rows.append({"name": key, "before": f"{first}/{was['file']}", "after": f"{second}/{now['file']}", "size": now["size"], "reasons": weigh(was, now, seen, (shots_was, shots)),
                     "faults": now["faults"], "faint": faint, "shots": len(now["shots"]), "ship": ship and round(ship, 1), "lowest": round(min((s for s in shots if s is not None), default=0), 1), **(seen or {"mean": None, "share": None, "tiles": []})})
    rows.sort(key=lambda r: (not r["reasons"], -(r["share"] or 0)))
    page = SETS / f"{second}-against-{first}.html"
    data = {"before": about(first, before), "after": about(second, after), "warnings": warnings, "pictures": rows}
    page.write_text((ROOT / "tools" / "scenes.html").read_text().replace("PICTURES_GO_HERE", json.dumps(data).replace("</", "<\\/")))
    for warning in warnings:
        print(f"NOTE  {warning}")
    review = [r for r in rows if r["reasons"]]
    for r in review:
        print(f"LOOK  {r['name']}: {'; '.join(r['reasons'])}")
    print(f"{len(review)} of {len(rows)} pictures need a look. {page.relative_to(ROOT)}")
    return 1 if review or after["failed"] else 0


def about(name, record):
    made, mac = record["build"], record["machine"]
    source = f"revision {made['commit'][:7]}" + (f" with {made['changed_files']} changed files" if made["changed_files"] else "") if made["commit"] else "a program from elsewhere"
    return {"name": name, "text": f"{source}, program {made['sha256'][:12]}, assets {made['assets'][:12]}, {record['taken'][:16].replace('T', ' ')} UTC, {mac['chip']} ({mac['model']}, {mac['memory_gb']} GB), macOS {mac['macos']} ({mac['macos_build']}), {record['renderer']}, seed {record['seed']}"}


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter, usage=argparse.SUPPRESS, allow_abbrev=False)
    what = ask.add_subparsers(dest="what", required=True)
    one = what.add_parser("take")
    one.add_argument("name")
    one.add_argument("--only")
    one.add_argument("--game", help="take them from this program instead of building one")
    one.add_argument("--replace", action="store_true")
    two = what.add_parser("compare")
    two.add_argument("before")
    two.add_argument("after")
    what.add_parser("list")
    want = ask.parse_args()
    try:
        if want.what == "list":
            for name, (options, at) in scenes().items():
                print(f"{name:28} {', '.join(f'{t:g}' for t in at):16} {options}")
            return 0
        if want.what == "take":
            return take(want.name, want.only, want.game, want.replace)
        return compare(want.before, want.after)
    except ValueError as error:
        ask.exit(2, f"{error}\n")


if __name__ == "__main__":
    sys.exit(main())
