"""Build the game and return the executable Cargo actually produced."""

import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def release_binary(target=None):
    command = ["cargo", "build", "--release", "--locked", "--bin", "diastole", "--message-format=json-render-diagnostics"]
    if target:
        command.extend(["--target", target])
    result = subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE)
    binaries = []
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if (item["reason"] == "compiler-artifact" and item["target"]["kind"] == ["bin"]
                and item["target"]["name"] == "diastole" and Path(item["manifest_path"]).resolve() == ROOT / "Cargo.toml"
                and item["executable"]):
            binaries.append(Path(item["executable"]))
    if len(binaries) != 1 or not binaries[0].is_file():
        raise SystemExit("Expected one Diastole executable from Cargo.")
    return binaries[0]


if __name__ == "__main__":
    print(release_binary(*sys.argv[1:]))
