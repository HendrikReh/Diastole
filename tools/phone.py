"""Flies every region of both worlds on a real iPhone and shows where its graphics chip is too slow for 60 frames a second.

python3 tools/phone.py [--name "<what is new>"] [--only l5,b6] [--seconds 20] [--installed]
python3 tools/phone.py --page

Builds the game and installs it with tools/ios.sh, then the autopilot flies. l1 to l7 are the regions of the living world, b1 to b6
those of the bionic one. --installed flies what is on the phone already. Every run is kept in dist/phone, and dist/phone/index.html
compares any two of them, with pictures. --page only makes that page again.

The iPhone has to be plugged in, unlocked and left alone, with Auto-Lock set to Never. It starts the game once for each region and rests
before each of them, because a warm chip slows itself down. All thirteen take about fifty minutes.
PHONE names one of several iPhones. For variants on this Mac there is tools/measure.py.
"""
import argparse, datetime, json, os, re, shutil, statistics, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUNS = f"{ROOT}/dist/phone"
# For what Apple's tools write on the way.
WORK = tempfile.TemporaryDirectory()
APP = "io.github.hendrikreh.diastole"
# What a frame may take for 60 of them a second.
LIMIT = 1000 / 60
# Seconds at the start of a flight that do not count. New shaders are compiled then.
SETTLE = 5
# The overlay writes the time of every frame into the log. It is made invisible, so that it is not in the pictures.
HUD = {"OS_ACTIVITY_DT_MODE": "YES", "MTL_HUD_ENABLED": "1", "MTL_HUD_LOG_ENABLED": "1", "MTL_HUD_OPACITY": "0"}
# Apple's names for how hot the phone is, from cool to hot.
HEAT = ["Nominal", "Fair", "Serious", "Critical"]
# Every flight starts after the same rest, in seconds. Right after a flight the phone still calls itself cool, and the next one was slower
# by up to 13 frames a second.
REST = 180
# Longest rest, if the phone is still warm after that. Then it flies warm, and the page says so.
PATIENCE = 600


def regions():
    """Key, world, number and title of every region, from the level files."""
    found = []
    for letter, world, folder in ("l", "living", "assets/levels"), ("b", "bionic", "assets/levels/bionic"):
        for file in sorted(os.listdir(f"{ROOT}/{folder}")):
            if file.endswith(".txt"):
                title = re.search(r"^title: *(.+)$", open(f"{ROOT}/{folder}/{file}").read(), re.M)[1]
                found.append({"key": f"{letter}{file[0]}", "world": world, "number": int(file[0]), "title": title})
    return found


def run(*command, seconds=60):
    """What a command prints, or nothing if it fails or hangs."""
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=seconds)
    except subprocess.TimeoutExpired:
        return ""
    return done.stdout if done.returncode == 0 else ""


def ask(*command):
    """The answer of Apple's tool for devices, as data."""
    path = f"{WORK.name}/answer.json"
    if os.path.exists(path):
        os.remove(path)
    run("xcrun", "devicectl", *command, "--json-output", path)
    try:
        return json.load(open(path))["result"]
    except (OSError, KeyError, ValueError):
        return {}


def find_phone():
    want = os.environ.get("PHONE")
    for d in ask("list", "devices").get("devices", []):
        hard, soft = d.get("hardwareProperties", {}), d.get("deviceProperties", {})
        if hard.get("platform") != "iOS" or hard.get("reality") == "simulated" or d.get("connectionProperties", {}).get("tunnelState") == "unavailable":
            continue
        if not want or want in (hard["udid"], soft.get("name")):
            return {"id": hard["udid"], "name": soft.get("name", ""), "model": hard.get("marketingName", "iPhone"), "ios": soft.get("osVersionNumber", "")}
    sys.exit("No iPhone is connected.")


def busy(phone):
    """Whether somebody else flies or records on this phone. A second launch would end their flight, and theirs would end ours."""
    # The name of the program on its own, because Xcode may be in a folder with spaces.
    programs = {pid: os.path.basename(path) for pid, _, path in (line.strip().partition(" ") for line in run("ps", "-axo", "pid=,comm=").splitlines())}
    for line in run("ps", "-axwwo", "pid=,command=").splitlines():
        pid, _, command = line.strip().partition(" ")
        if programs.get(pid) in ("devicectl", "xctrace") and re.search(r" (launch|record) ", command) and any(n and n in command for n in (phone["id"], phone["name"])):
            return True
    return False


def quit_game(phone):
    """Ends the game if it still runs on the phone, and says whether it did. Even its title screen keeps the chip warm."""
    ran = False
    for p in ask("device", "info", "processes", "--device", phone["id"]).get("runningProcesses", []):
        if p.get("executable", "").endswith("Diastole.app/Diastole"):
            run("xcrun", "devicectl", "device", "process", "terminate", "--device", phone["id"], "--pid", str(p["processIdentifier"]), "--kill")
            ran = True
    return ran


def heat(phone):
    """How hot the phone says it is, or None if it does not say."""
    path = f"{WORK.name}/heat.trace"
    shutil.rmtree(path, ignore_errors=True)
    run("xcrun", "xctrace", "record", "--instrument", "Thermal State", "--device", phone["id"], "--all-processes", "--time-limit", "1s", "--no-prompt", "--output", path)
    table = run("xcrun", "xctrace", "export", "--input", path, "--xpath", '/trace-toc/run[1]/data/table[@schema="device-thermal-state-intervals"]')
    # A value that comes again is only written as a reference to the first one.
    names, last = {}, None
    for what, key, name in re.findall(r'<thermal-state (id|ref)="(\d+)"(?: fmt="(\w+)")?', table):
        last = names.setdefault(key, name) if what == "id" else names.get(key)
    return last


def obstacle(phone):
    """Why nobody can fly on the phone now, or None."""
    lock = ask("device", "info", "lockState", "--device", phone["id"])
    return "is unplugged or asleep" if not lock else "is locked, please unlock it" if lock.get("passcodeRequired") else "is busy with somebody else's flight" if busy(phone) else None


def ready(phone, cool=True):
    """Waits until the phone is unlocked and free, and has rested if `cool`. Returns its heat, or None if it does not say."""
    said, since, silent, now = None, None, 0, None
    while True:
        why = obstacle(phone)
        if not why and cool:
            # A game that somebody started by hand warms the phone, too.
            if (since is None or time.time() - since >= REST) and (quit_game(phone) or since is None):
                since = time.time()
            if time.time() - since < REST:
                why = f"rests for {REST // 60} minutes"
            else:
                now = heat(phone)
                silent += now is None
                # Reading the heat takes some seconds, in which somebody else may have started.
                why = obstacle(phone)
                if not why and now is None and silent < 3:
                    why = "does not say how hot it is, asking again"
                elif not why and now in HEAT[1:] and time.time() - since < PATIENCE:
                    why = "is still warm, waiting for it to cool"
        # Whoever else flies warms it as well, so the rest begins anew.
        if why and why.startswith("is busy"):
            since = None
        if not why:
            return now
        if why != said:
            print(f"          the iPhone {why}", flush=True)
            said = why
        time.sleep(10)


def stamp(line):
    """The phone's own time of a line in its log."""
    found = re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+", line)
    return datetime.datetime.fromisoformat(found[0]).timestamp() if found else None


def takeoff(log):
    """When the flight began. The title screen has music, too, so it is the second piece that tells."""
    starts = [stamp(line) for line in log.splitlines() if " music: " in line]
    return starts[1] if len(starts) > 1 else None


def frames(log, start, seconds):
    """GPU time of every frame in that part of the flight, how long each stayed on the screen, and the most memory, in GB."""
    seen, gpu, shown, memory = set(), [], [], 0.0
    for line in log.splitlines():
        found = re.search(r"metal-HUD: ([\d.,]+)", line)
        # Every line is there twice, and each tells about the second before it.
        if not found or found[1] in seen or not start + SETTLE + 1 <= (stamp(line) or 0) <= start + SETTLE + seconds + 1:
            continue
        seen.add(found[1])
        # First three numbers about this second, then two for each frame: since the last one, and on the GPU.
        numbers = [float(n) for n in found[1].split(",") if n]
        memory = max(memory, numbers[2] / 1024)
        pairs = numbers[3:]
        shown += pairs[: len(pairs) // 2 * 2 : 2]
        gpu += pairs[1::2]
    return gpu, shown, memory


def fly(phone, region, seconds, folder):
    """One flight and its picture. Returns nothing if it was cut short."""
    path, shot = f"{folder}/{region['key']}.log", f"{folder}/{region['key']}.png"
    options = ["--demo", "--god", "--mute", "--kit", "2", "--world", region["world"], "--level", str(region["number"])]
    with open(path, "w") as out:
        game = subprocess.Popen(["xcrun", "devicectl", "device", "process", "launch", "--terminate-existing", "--console", "--environment-variables", json.dumps(HUD), "--device", phone["id"], APP, "--", *options], stdout=out, stderr=subprocess.STDOUT)
    log = lambda: open(path, errors="replace").read()
    try:
        patience = time.time() + 45
        while not takeoff(log()):
            if game.poll() is not None or time.time() > patience:
                return None
            time.sleep(0.25)
        # The picture comes after the last frame that counts, because taking it costs the phone time. Always at the same moment of
        # the flight, so that two builds show the same land.
        end = time.time() + SETTLE + seconds + 1.5
        while time.time() < end:
            if game.poll() is not None:
                return None
            time.sleep(0.05)
        run("xcrun", "devicectl", "device", "capture", "screenshot", "--device", phone["id"], "--destination", shot)
        if game.poll() is not None:
            return None
    finally:
        # Ending the console ends the game, too, so that the phone can cool.
        game.terminate()
        game.wait()
    gpu, shown, memory = frames(log(), takeoff(log()), seconds)
    if len(gpu) < 100:
        return None
    tenths = statistics.quantiles(gpu, n=10)
    found = {"gpu": statistics.median(gpu), "quiet": tenths[0], "slow": tenths[8], "fps": 1000 / statistics.mean(shown), "memory": memory}
    if os.path.exists(shot):
        run("sips", "-s", "format", "jpeg", "-s", "formatOptions", "82", "--resampleWidth", "1600", shot, "--out", f"{folder}/{region['key']}.jpg")
        os.remove(shot)
        found["picture"] = f"{region['key']}.jpg"
    return found


def runs():
    """All runs so far, the oldest first."""
    found = []
    for name in sorted(os.listdir(RUNS)):
        try:
            found.append(json.load(open(f"{RUNS}/{name}/run.json")) | {"folder": name})
        except (OSError, ValueError):
            pass
    return [r for r in found if r["flights"]]


def alike(a, b):
    """Whether two runs can be compared: the same phone, the same part of the flight and the same rest before it."""
    return a["phone"] == b["phone"] and a["seconds"] == b["seconds"] and a.get("rest") == b.get("rest")


def page():
    data = json.dumps({"limit": LIMIT, "runs": runs()}, ensure_ascii=False).replace("<", "\\u003c")
    with open(f"{RUNS}/index.html", "w") as out:
        out.write(open(f"{ROOT}/tools/phone.html").read().replace("RUNS_GO_HERE", data))


def table(now, before):
    print(f"\n{'':24}typical    9 of 10 within   frames/s         {'since ' + (before['name'] or before['when']) if before else ''}")
    old = {f["key"]: f for f in before["flights"]} if before else {}
    for f in now["flights"]:
        change = f"{(f['quiet'] / old[f['key']]['quiet'] - 1) * 100:+.0f} %" if f["key"] in old else ""
        rate = f"{f['fps']:.0f}, was {old[f['key']]['fps']:.0f}" if f["key"] in old else f"{f['fps']:.0f}        "
        print(f"{f['key']} {f['title']:20} {f['gpu']:5.1f} ms   {f['slow']:8.1f} ms   {rate:>14}   {change:>8}")
    print(f"\n60 frames a second need {LIMIT:.1f} ms. The change is that of the chip and compares the fastest tenth of its frames. Where the frames/s")
    print(f"moved, go by those: a chip that never rests gets hot and slows down. Everything with pictures: {os.path.relpath(RUNS, os.getcwd())}/index.html")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter, usage=argparse.SUPPRESS, allow_abbrev=False)
    asks.add_argument("--name", default="")
    asks.add_argument("--only", default="")
    asks.add_argument("--seconds", type=int, default=20)
    asks.add_argument("--installed", action="store_true")
    asks.add_argument("--page", action="store_true")
    want = asks.parse_args()
    os.makedirs(RUNS, exist_ok=True)
    if want.page:
        return page() if runs() else sys.exit("There are no runs yet.")

    every = regions()
    only = [k for k in want.only.split(",") if k]
    if unknown := set(only) - {r["key"] for r in every}:
        sys.exit(f"no such region: {', '.join(sorted(unknown))}. There are {', '.join(r['key'] for r in every)}")
    # The developer folder that is selected may be the small one without iPhones.
    if not run("xcrun", "--find", "devicectl") or not run("xcrun", "--find", "xctrace"):
        places = ["/Applications", os.path.expanduser("~/Applications"), *(f"/Volumes/{v}/Applications" for v in os.listdir("/Volumes"))]
        os.environ["DEVELOPER_DIR"] = next((f"{p}/Xcode.app/Contents/Developer" for p in places if os.path.isdir(f"{p}/Xcode.app")), "")
    phone = find_phone()
    # Before the build, because somebody may commit while it runs.
    commit = run("git", "-C", ROOT, "rev-parse", "--short", "HEAD").strip()
    changed = bool(run("git", "-C", ROOT, "status", "--porcelain", "--", "src", "assets", "Cargo.toml", "Cargo.lock", "tools/ios.sh").strip())
    if not want.installed:
        # It takes minutes, so nobody has to wait for the phone meanwhile. Installing would end a flight, so that waits for its turn.
        subprocess.run([f"{ROOT}/tools/ios.sh", "device"], env=os.environ | {"PHONE": phone["id"], "BUILD": "only"}, check=True)
        ready(phone, cool=False)
        subprocess.run(["xcrun", "devicectl", "--quiet", "device", "install", "app", "--device", phone["id"], f"{ROOT}/dist/ios/device/Diastole.app"], check=True)

    now = datetime.datetime.now()
    folder = f"{RUNS}/{now:%Y-%m-%d-%H%M%S}"
    os.makedirs(folder)
    record = {"name": want.name, "when": now.isoformat(timespec="minutes"), "phone": phone["model"], "ios": phone["ios"], "seconds": want.seconds, "rest": REST, "commit": commit, "changed": changed, "installed": want.installed, "flights": []}
    flown = [r for r in every if not only or r["key"] in only]
    # The flight, its picture and reading the heat take three quarters of a minute.
    print(f"{len(flown)} regions, about {len(flown) * (REST + 45) / 60:.0f} minutes, most of them to let the iPhone cool", flush=True)
    try:
        for region in flown:
            for _ in range(3):
                warm = ready(phone)
                if flight := fly(phone, region, want.seconds, folder):
                    break
                print(f"{region['key']} {region['title']}: the flight was cut short, once more", flush=True)
            else:
                print(f"{region['key']} {region['title']}: gave up, see {os.path.relpath(folder, os.getcwd())}/{region['key']}.log", flush=True)
                continue
            record["flights"].append(region | flight | {"heat": warm})
            print(f"{region['key']} {region['title']:20} {flight['gpu']:5.1f} ms {flight['fps']:4.0f} frames/s   {warm or ''}", flush=True)
            # After every flight, so that nothing is lost when somebody unplugs the phone.
            with open(f"{folder}/run.json", "w") as out:
                json.dump(record, out, ensure_ascii=False, indent=1)
            page()
    except KeyboardInterrupt:
        print("\nstopped")
    if not record["flights"]:
        shutil.rmtree(folder)
        sys.exit("No flight could be measured.")
    earlier = [r for r in runs() if r["folder"] != os.path.basename(folder) and alike(r, record)]
    table(record, earlier[-1] if earlier else None)


if __name__ == "__main__":
    main()
