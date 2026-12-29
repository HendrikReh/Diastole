"""Collects the licences of everything the program contains into one text for the app.

python3 tools/licences.py <file to write> [the target it is built for, this Mac if none is given]

The libraries' licences ask for their text to travel with every copy of the program. Texts that several libraries share
appear once.
"""
import json, os, re, subprocess, sys

meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", (sys.argv[2:] or ["aarch64-apple-darwin"])[0]]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = meta["resolve"]["root"]

# What ends up in the program: ordinary dependencies, not build scripts or tests.
todo, used = [root], set()
while todo:
    i = todo.pop()
    if i not in used:
        used.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
libraries = sorted((packages[i] for i in used if i != root), key=lambda p: (p["name"], p["version"]))

texts, bare = {}, []
for p in libraries:
    folder = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(folder) if re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f) and os.path.isfile(os.path.join(folder, f)))
    for f in files:
        text = open(os.path.join(folder, f), encoding="utf-8", errors="replace").read().strip()
        texts.setdefault(" ".join(text.split()), [text, []])[1].append(f'{p["name"]} {p["version"]}')
    if not files:
        bare.append(p)

line = "=" * 100
with open(sys.argv[1], "w", encoding="utf-8") as out:
    print("Diastole contains these open source libraries. Their licences follow below.\n", file=out)
    for p in libraries:
        print(f'{p["name"]} {p["version"]}: {p["license"]}, {p["repository"] or "https://crates.io/crates/" + p["name"]}', file=out)
    print("\nThe typeface is Fira Mono. Digitized data copyright 2012-2015, The Mozilla Foundation and Telefonica S.A.\n"
          "Licensed under the SIL Open Font License, version 1.1: https://openfontlicense.org\n\n"
          "The announcer was recorded with the speech model Kokoro-82M, Apache 2.0, which is not part of the game.", file=out)
    print("\nThese libraries name their licence but come without its text. The general texts are among those below:", file=out)
    for p in bare:
        print(f'{p["name"]} {p["version"]}: {p["license"]}, by {", ".join(p["authors"]) or "its contributors"}', file=out)
    for text, names in sorted(texts.values(), key=lambda t: -len(t[1])):
        print(f'\n{line}\n{", ".join(names)}\n{line}\n\n{text}', file=out)
print(f"{len(libraries)} libraries, {len(texts)} licence texts, {len(bare)} without their own")
