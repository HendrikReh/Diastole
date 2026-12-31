"""Measures how long the graphics chip works on a frame, and compares variants of the game with each other.

python3 tools/measure.py [--rounds 3] [--seconds 25] [--game <program>] [options of the game] [--vs="<variant>"]...
python3 tools/measure.py --read <log>...
Add --report <new.json> for startup, update, motion, GPU, display and memory data. Live trials default to seed 44.

The autopilot flies while Metal's own overlay, the HUD, writes down every frame. A variant is what to add: options of the game,
NAME=value for its environment, or @<program> for another build. All of them fly in turns, because every flight is different
and other programs disturb some rounds more than others:

python3 tools/measure.py --level 5 --size 2532x1170 --vs="--size 1266x586" --vs="@/tmp/before/diastole"

An iPhone's log looks the same. Install the game with `tools/ios.sh device`, keep the phone unlocked, write its log, then --read it:

xcrun devicectl device process launch --terminate-existing --console --device <name of the phone> \\
  --environment-variables '{"OS_ACTIVITY_DT_MODE":"YES","MTL_HUD_ENABLED":"1","MTL_HUD_LOG_ENABLED":"1"}' \\
  io.github.hendrikreh.diastole -- --demo --god --level 5 --kit 2 > phone.log
"""
import argparse, hashlib, json, os, platform, re, shlex, statistics, subprocess, sys, tempfile, time

from pathlib import Path

from build import release_binary
from hud import metrics, require_frames, samples

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The HUD writes one line a second. The first ones are spent on loading and compiling shaders.
SETTLE = 6


def frames(log):
    """The GPU time of every frame in milliseconds, and the most memory the game had, in GB."""
    if "window covered: the system stops drawing it" in log:
        raise ValueError("the game window was covered during the flight")
    times, memory = [], 0.0
    for i, (_, used, _, gpu) in enumerate(samples(log)):
        memory = max(memory, used)
        if i >= SETTLE:
            times.extend(gpu)
    require_frames(times)
    return times, memory


def table(rows):
    """`rows` are a name and its rounds each. The first is what the others are compared with."""
    wide = max(len(name) for name, _ in rows) + 2
    print(f"\n{'GPU time of a frame':{wide}}  median           quiet            memory   median of each round")
    first = None
    for name, rounds in rows:
        middle = statistics.mean(statistics.median(times) for times, _ in rounds)
        quiet = statistics.mean(statistics.quantiles(times, n=4)[0] for times, _ in rounds)
        first = first or (middle, quiet)
        cells = [f"{now:5.1f} ms " + (f"{(now / was - 1) * 100:+4.0f} %" if now != was else "      ") for now, was in zip((middle, quiet), first)]
        each = " ".join(f"{statistics.median(times):.1f}" for times, _ in rounds)
        print(f"{name:{wide}}  {cells[0]}  {cells[1]}  {max(m for _, m in rounds):4.1f} GB  {each}")
    print("\nquiet is the fastest quarter of the frames, which other programs disturb least. Trust a difference that both columns show and")
    print("that is larger than the one between the rounds. It is the time of this chip: an iPhone has its own bottlenecks.")


def capture(call, env, timeout):
    """Bound both the flight and cleanup if macOS leaves a window process stuck on exit."""
    # subprocess.run and Popen's context manager can wait indefinitely after killing a timed-out child.
    child = subprocess.Popen(call, env=env, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        data, _ = child.communicate(timeout=timeout)
    except (subprocess.TimeoutExpired, KeyboardInterrupt) as failure:
        child.kill()
        cleanup = ""
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            cleanup = f"\nprocess {child.pid} still exiting after 5 seconds"
        if isinstance(failure, KeyboardInterrupt):
            raise
        tail = (failure.output or b"")[-1500:].decode(errors="replace").rstrip()
        sys.exit(f"{shlex.join(call)}\n{tail}\nflight timed out after {timeout} seconds{cleanup}")
    finally:
        child.stdout.close()
    return subprocess.CompletedProcess(call, child.returncode, data.decode(errors="replace"))


def fly(game, options, seconds, variant, home, report=None):
    """One flight, as a log."""
    env = os.environ | {"HOME": home, "CARGO_MANIFEST_DIR": ROOT, "MTL_HUD_ENABLED": "1", "MTL_HUD_LOG_ENABLED": "1"}
    more = []
    for word in shlex.split(variant):
        if word.startswith("@"):
            game = os.path.expanduser(word[1:])
        elif re.match(r"[A-Z_]+=", word):
            env |= [word.split("=", 1)]
        else:
            more.append(word)
    # The game announces automatic and manual quality changes at info level.
    env["RUST_LOG"] = "warn,diastole=info"
    if not os.access(game, os.X_OK):
        sys.exit(f"there is no program at {game}")
    # Of two equal options the game takes the last one.
    call = [game, "--demo", "--god", "--mute", "--uncapped", "--size", "1920x1080", *options, *more, "--quit-after", str(seconds)]
    if report is not None:
        env["DIASTOLE_METRICS"] = "1"
        with open(game, "rb") as binary:
            report["build"] = hashlib.file_digest(binary, "sha256").hexdigest()
        report["options"] = call[1:]
        report["seconds"] = seconds
        report["initial_graphics"] = "high" if "--touch" not in call else None
        before = os.times()
        start = time.monotonic()
    done = capture(call, env, seconds + 120)
    if report is not None:
        report["process_seconds"] = time.monotonic() - start
        after = os.times()
        report["cpu_busy_ms"] = 1000 * (after.children_user - before.children_user + after.children_system - before.children_system)
    if done.returncode or "frame times:" not in done.stdout:
        sys.exit(f"{shlex.join(call)}\n{done.stdout[-1500:]}\nincomplete flight (exit {done.returncode})")
    return done.stdout


def details(log, result, record):
    gpu, memory = result
    shown = [t for i, (_, _, times, _) in enumerate(samples(log)) if i >= SETTLE for t in times]
    return metrics(log, gpu, shown, memory) | record


def save(path, records):
    if path:
        with path.open("x") as out:
            json.dump({"format": 1, "settle": SETTLE, "rounds": records}, out, indent=2, allow_nan=False)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter, usage=argparse.SUPPRESS, allow_abbrev=False)
    ask.add_argument("--report", type=Path, help="write timing data to a new local JSON file and enable game markers")
    ask.add_argument("--rounds", type=int, default=3)
    ask.add_argument("--seconds", type=int, default=25)
    ask.add_argument("--game", help="measure this build instead of making a new one")
    ask.add_argument("--vs", action="append", default=[])
    ask.add_argument("--read", nargs="+")
    want, options = ask.parse_known_args()
    records = []
    if want.report and want.report.exists():
        ask.error("choose a new report file")
    if want.read:
        rows = []
        for path in map(Path, want.read):
            try:
                log = path.read_text(errors="replace")
                result = frames(log)
                rows.append((path.name, [result]))
                if want.report:
                    records.append(details(log, result, {"source": path.name, "build": None}))
            except (OSError, ValueError) as error:
                sys.exit(f"{path}: {error}")
        save(want.report, records)
        return table(rows)

    if want.rounds < 1 or want.seconds < 1:
        ask.error("rounds and seconds must be positive")
    game = os.path.abspath(want.game or release_binary())
    others = subprocess.run(["pgrep", "-ix", "diastole"], capture_output=True, text=True).stdout.split()
    if others:
        print(f"Another Diastole is running (process {', '.join(others)}), maybe in a simulator. It takes its share of the GPU.")
    if want.report and any(flag in options or any(flag in shlex.split(v) for v in want.vs) for flag in ("--shots", "--record", "--replay", "--headless")):
        ask.error("timed reports require rendered flights without captures")
    if want.report and "--seed" not in options:
        options.extend(["--seed", "44"])
    variants = ["", *want.vs]
    rounds = [[] for _ in variants]
    with tempfile.TemporaryDirectory() as home:
        for i in range(want.rounds):
            for variant, mine in zip(variants, rounds):
                record = {"round": i + 1, "variant": len(records) % len(variants), "os": platform.platform()} if want.report else None
                log = fly(game, options, want.seconds, variant, home, record)
                # Stop the whole comparison so a failed variant never leaves an unmatched control.
                try:
                    mine.append(frames(log))
                    if record is not None:
                        records.append(details(log, mine[-1], record))
                except ValueError as error:
                    sys.exit(f"round {i + 1}, {variant or 'as it is'}: {error}. Repeat the comparison.")
                print(f"round {i + 1} of {want.rounds}  {statistics.median(mine[-1][0]):5.1f} ms  {variant or 'as it is'}", flush=True)
    save(want.report, records)
    table([(variant or "as it is", mine) for variant, mine in zip(variants, rounds)])


if __name__ == "__main__":
    main()
