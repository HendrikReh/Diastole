"""Measures how long the graphics chip works on a frame, and compares variants of the game with each other.

python3 tools/measure.py [--rounds 3] [--seconds 25] [--game <program>] [options of the game] [--vs="<variant>"]...
python3 tools/measure.py --read <log>...

The autopilot flies while Metal's own overlay, the HUD, writes down every frame. A variant is what to add: options of the game,
NAME=value for its environment, or @<program> for another build. All of them fly in turns, because every flight is different
and other programs disturb some rounds more than others:

python3 tools/measure.py --level 5 --size 2532x1170 --vs="--size 1266x586" --vs="@/tmp/before/diastole"

An iPhone's log looks the same. Install the game with `tools/ios.sh device`, keep the phone unlocked, write its log, then --read it:

xcrun devicectl device process launch --terminate-existing --console --device <name of the phone> \\
  --environment-variables '{"OS_ACTIVITY_DT_MODE":"YES","MTL_HUD_ENABLED":"1","MTL_HUD_LOG_ENABLED":"1"}' \\
  io.github.hendrikreh.diastole -- --demo --god --level 5 --kit 2 > phone.log
"""
import argparse, os, re, shlex, statistics, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# The HUD writes one line a second. The first ones are spent on loading and compiling shaders.
SETTLE = 6


def frames(log):
    """The GPU time of every frame in milliseconds, and the most memory the game had, in GB."""
    seen, times, memory = set(), [], 0.0
    for line in log.splitlines():
        found = re.search(r"metal-HUD: ([\d.,]+)", line)
        # An iPhone writes each line twice.
        if not found or found[1] in seen:
            continue
        seen.add(found[1])
        # First three numbers about this second, then two for each frame: since the last one, and on the GPU.
        numbers = [float(n) for n in found[1].split(",") if n]
        memory = max(memory, numbers[2] / 1024)
        if len(seen) > SETTLE:
            times += numbers[4::2]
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


def fly(game, options, seconds, variant, home):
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
    if not os.access(game, os.X_OK):
        sys.exit(f"there is no program at {game}")
    # Of two equal options the game takes the last one.
    call = [game, "--demo", "--god", "--mute", "--uncapped", "--size", "1920x1080", *options, *more, "--quit-after", str(seconds)]
    done = subprocess.run(call, env=env, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=seconds + 120)
    if done.returncode or len(frames(done.stdout)[0]) < 100:
        sys.exit(f"{shlex.join(call)}\n{done.stdout[-1500:]}\nended with {done.returncode}, and {len(frames(done.stdout)[0])} frames to measure")
    return done.stdout


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter, usage=argparse.SUPPRESS, allow_abbrev=False)
    ask.add_argument("--rounds", type=int, default=3)
    ask.add_argument("--seconds", type=int, default=25)
    ask.add_argument("--game", help="measure this build instead of making a new one")
    ask.add_argument("--vs", action="append", default=[])
    ask.add_argument("--read", nargs="+")
    want, options = ask.parse_known_args()
    if want.read:
        rows = [(os.path.basename(p), [frames(open(p, errors="replace").read())]) for p in want.read]
        silent = [name for name, rounds in rows if len(rounds[0][0]) < 100]
        if silent:
            sys.exit(f"fewer than 100 frames in {', '.join(silent)}")
        return table(rows)

    if not want.game:
        subprocess.run(["cargo", "build", "--release"], cwd=ROOT, check=True)
    game = os.path.abspath(want.game or f"{ROOT}/target/release/diastole")
    others = subprocess.run(["pgrep", "-ix", "diastole"], capture_output=True, text=True).stdout.split()
    if others:
        print(f"Another Diastole is running (process {', '.join(others)}), maybe in a simulator. It takes its share of the GPU.")
    variants = ["", *want.vs]
    rounds = [[] for _ in variants]
    with tempfile.TemporaryDirectory() as home:
        for i in range(want.rounds):
            for variant, mine in zip(variants, rounds):
                log = fly(game, options, want.seconds, variant, home)
                mine.append(frames(log))
                # The game does that by itself on a slow or busy chip, and such a round says nothing about the variant.
                lighter = "   it switched to Fast graphics on the way, so do not compare this round" if "graphics: Fast, because" in log else ""
                print(f"round {i + 1} of {want.rounds}  {statistics.median(mine[-1][0]):5.1f} ms  {variant or 'as it is'}{lighter}", flush=True)
    table([(variant or "as it is", mine) for variant, mine in zip(variants, rounds)])


main()
