"""Draws a blind sample of the readings that one decision of docs/design/listener-state.md adds to what the search
offers, and those it drops, against a run with the decision's alternative.

As tools/practical/r68/draw.py, with three differences: the collections with fewer than ten pieces in `tune` are
drawn from too, since the small set the decisions are run on holds several; pieces whose id contains a text given
with --leave-out are left out; and each reading is marked to be judged as a whole label by
tools/practical/r66/texts.py (layer "chord"), as the earlier rounds did.

usage (from the repository root):
  ./target/release/harmo compare-runs ALTERNATIVE.json DECISION.json --json > compare.jsonl
  python3 tools/practical/listener/draw.py compare.jsonl OUT.json SEED [COUNT_PER_SIDE] [--leave-out TEXT]

"added" are the readings offered with the decision and not with its alternative; "dropped" the other way round.
"""

import json
import pathlib
import random
import sys

VERDICTS = {"r": "right", "w": "written differently", "d": "defensible", "t": "tendency", "u": "unexplained"}


def rows_of(path, leave_out):
    added, dropped, seen = [], [], set()
    for line in pathlib.Path(path).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row or (row["piece"], row["first_frame"]) in seen:
            continue
        if leave_out and leave_out in row["piece"]:
            continue
        seen.add((row["piece"], row["first_frame"]))
        labels = {side: [r.rsplit(" ", 1) for r in row[side]] for side in ("before", "after")}
        for side, other, out in (("after", "before", added), ("before", "after", dropped)):
            others = {label for label, _ in labels[other]}
            for label, letters in labels[side]:
                if label in others:
                    continue
                out.append(
                    {
                        "piece": row["piece"],
                        "place": row["place"],
                        "time": row["first_frame"] / 8,
                        "first_frame": row["first_frame"],
                        "frames": row["frames"],
                        "first": labels[side][0][0],
                        "judged": label,
                        "verdict": VERDICTS[letters[0]],
                        "layer": "chord",
                    }
                )
    return added, dropped


def draw(rows, collection, rng, count):
    pools = {}
    for row in rows:
        coll = collection.get(row["piece"])
        if coll:
            pools.setdefault(coll, []).append(row)
    order = sorted(pools)
    rng.shuffle(order)
    used, sample = set(), []
    while len(sample) < count:
        progress = False
        for coll in order:
            pool = [row for row in pools[coll] if row["piece"] not in used]
            if not pool or len(sample) == count:
                continue
            row = rng.choices(pool, weights=[r["frames"] for r in pool])[0]
            used.add(row["piece"])
            sample.append({**row, "group": "whole", "collection": coll})
            progress = True
        if not progress:
            break
    return sample


def draw_more(rows, collection, rng, count):
    """Draws as `draw`, then, where the pieces run out, further places of pieces already drawn, at most one per
    place, weighted by frames."""
    sample = draw(rows, collection, rng, count)
    taken = {(r["piece"], r["first_frame"], r["judged"]) for r in sample}
    rest = [
        r
        for r in rows
        if (r["piece"], r["first_frame"], r["judged"]) not in taken and collection.get(r["piece"])
    ]
    while len(sample) < count and rest:
        row = rng.choices(rest, weights=[r["frames"] for r in rest])[0]
        rest.remove(row)
        sample.append({**row, "group": "whole", "collection": collection[row["piece"]]})
    return sample


def summary(name, rows):
    frames = {}
    for r in rows:
        frames[r["verdict"]] = frames.get(r["verdict"], 0) + r["frames"]
    pieces = len({r["piece"] for r in rows})
    print(
        f"{name}: {len(rows)} readings in {pieces} pieces over {sum(r['frames'] for r in rows)} frames, "
        f"by verdict {frames}"
    )


def main():
    args = sys.argv[1:]
    leave_out = None
    if "--leave-out" in args:
        at = args.index("--leave-out")
        leave_out = args[at + 1]
        del args[at : at + 2]
    seed = int(args[2])
    count = int(args[3]) if len(args) > 3 else 16
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    pieces = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in pieces}
    added, dropped = rows_of(args[0], leave_out)
    summary("added", added)
    summary("dropped", dropped)
    rng = random.Random(seed)
    sample = [{**r, "side": "added"} for r in draw_more(added, collection, rng, count)]
    sample += [{**r, "side": "dropped"} for r in draw_more(dropped, collection, rng, count)]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"C{index:03d}"
    pathlib.Path(args[1]).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


if __name__ == "__main__":
    main()
