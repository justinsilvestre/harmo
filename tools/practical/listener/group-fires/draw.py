"""Draws a blind sample of the phrase endings that a new group heard in the melody alone adds and drops in the
listener states' phrase conditions (docs/measures.md, "Samples of a change"), with the notes of each place as text.

The places come from a `bench --cadences` run with a build that also computed, for the
same readings offered, whether they end a phrase without that cue: each line of its error stream
`PHRASEDIFF PIECE SLICE TIME MEASURE_INDEX NEW OLD NEAREST_LABEL CADENCES` is a moment at which some offered reading
ends a phrase by one and none does by the other. Neither changes the readings offered, so every such moment is a
place where the change fires. Each side is drawn with a fixed seed, at most one place per piece and side.

usage (from the repository root):
  python3 tools/practical/listener/group-fires/draw.py RUN.err WORK_DIR OUT_DIR SEED [COUNT_PER_SIDE]
"""

import collections
import json
import pathlib
import random
import subprocess
import sys


def main():
    err, work, out, seed = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]), int(sys.argv[4])
    count = int(sys.argv[5]) if len(sys.argv) > 5 else 20
    sides = collections.defaultdict(list)
    for line in pathlib.Path(err).read_text().splitlines():
        if not line.startswith("PHRASEDIFF"):
            continue
        _, piece, _slice, time, _, new, _old, near, cadences = line.rstrip("\n").split("\t")
        side = "added" if new == "true" else "dropped"
        sides[side].append({"piece": piece, "time": float(time), "cadences": cadences, "near": near})
    print({side: len(rows) for side, rows in sides.items()}, file=sys.stderr)
    rng = random.Random(seed)
    drawn = []
    for side in ("added", "dropped"):
        rows = sides[side][:]
        rng.shuffle(rows)
        seen = set()
        for row in rows:
            if row["piece"] in seen:
                continue
            seen.add(row["piece"])
            drawn.append({"side": side, **row})
            if len(seen) == count:
                break
    rng.shuffle(drawn)
    out.mkdir(parents=True, exist_ok=True)
    (out / "text").mkdir(exist_ok=True)
    places = []
    for index, place in enumerate(drawn, 1):
        name = f"P{index:03d}"
        command = [
            "python3",
            "tools/inspection/place.py",
            "--no-engine",
            work,
            place["piece"],
            str(place["time"]),
            "12",
            "8",
        ]
        view = subprocess.run(command, check=True, capture_output=True, text=True).stdout
        head = (
            f"{name}: {place['piece']}, time {place['time']} (quarter notes from the start)\n"
            f"moment to judge: time {place['time']}; the music is heard to time {place['time'] + 8}\n\n"
        )
        (out / "text" / f"{name}.txt").write_text(head + view)
        places.append({"name": name, **place})
    (out / "sample.json").write_text(json.dumps(places, indent=1))
    blind = [{"name": p["name"], "piece": p["piece"], "time": p["time"]} for p in places]
    (out / "places.json").write_text(json.dumps(blind, indent=1))
    print(f"{len(places)} places", file=sys.stderr)


main()
