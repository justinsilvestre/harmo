"""Lists the places for the judged sample of the cadence changes: the cadences offered that the reinterpreted
half cadence makes defensible (group R) and the half cadences that the readings newly offer (group A).

usage: python3 places.py DIR > sample.json

DIR holds the output of `harmo probe-cadences --set SET` for tune-mps, tune-bps and tune-early_choral, run before
the change as p0-SET.jsonl and after it as p3-SET.jsonl. The sample was drawn with seed 81.
"""

import json
import pathlib
import random
import sys

S = sys.argv[1]
FIFTHS = [
    "Fb",
    "Cb",
    "Gb",
    "Db",
    "Ab",
    "Eb",
    "Bb",
    "F",
    "C",
    "G",
    "D",
    "A",
    "E",
    "B",
    "F#",
    "C#",
    "G#",
    "D#",
    "A#",
]


def fifth(name):
    return FIFTHS.index(name[0].upper() + name[1:])


def offers(rows):
    found = set()
    for r in rows:
        if r["site"] == "false":
            found.add((r["piece"], round(r["time"], 3), r["detected"], r["detected_key"]))
        else:
            for dist, kind, key, _ in r["offered"]:
                found.add((r["piece"], round(r["time"] + dist, 3), kind, key))
    return found


def load(prefix, corpus):
    return [
        json.loads(line)
        for line in pathlib.Path(f"{S}/{prefix}-{corpus}.jsonl").read_text().splitlines()
        if line.startswith("{")
    ]


def reinterpreted(r):
    home, key = r.get("label_key_after"), r["label_key"]
    if not home or not key or home != home[0].upper() + home[1:] or fifth(key) == -1:
        return []
    out = []
    for dist, kind, okey, _ in r["offered"]:
        if abs(dist) > 1.0001:
            continue
        dominant_of_home = okey == home and kind == "HC" and r["label"] in ("PAC", "IAC")
        if dominant_of_home and fifth(key) == fifth(home) + 1 and key[0].isupper():
            out.append((dist, kind, okey))
        if (
            r["label"] == "HC"
            and key == home
            and kind in ("PAC", "IAC")
            and okey[0].isupper()
            and fifth(okey) == fifth(home) + 1
        ):
            out.append((dist, kind, okey))
    return out


places = []
for corpus in ["tune-mps", "tune-bps"]:
    for r in load("p3", corpus):
        if r["site"] == "label":
            for dist, kind, okey in reinterpreted(r):
                places.append(
                    {
                        "group": "R",
                        "piece": r["piece"],
                        "measure": r["measure"],
                        "time": round(r["time"] + dist, 3),
                        "label_time": r["time"],
                        "expert": f"{r['label']} in {r['label_key']}",
                        "judge": f"{kind} in {okey}",
                    }
                )
added = []
for corpus in ["tune-mps", "tune-bps", "tune-early_choral"]:
    before, after = offers(load("p0", corpus)), offers(load("p3", corpus))
    rows = {(r["piece"], round(r["time"], 3)): r for r in load("p3", corpus)}
    for piece, time, kind, key in sorted(after - before):
        row = rows.get((piece, time))
        added.append(
            {
                "group": "A",
                "piece": piece,
                "measure": row["measure"] if row else None,
                "time": time,
                "label_time": time,
                "expert": (row["label"] or "phrase ending") if row and row["site"] == "label" else "none",
                "judge": f"{kind} in {key}",
                "corpus": corpus,
            }
        )
print(len(places), len(added), file=sys.stderr)
random.seed(81)
sample = random.sample(added, min(16, len(added)))
json.dump(places + sample, sys.stdout, indent=1)
pathlib.Path(f"{S}/added.json").write_text(json.dumps(added, indent=1))
