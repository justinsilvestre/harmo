"""Draws the places judged for the offer rules that round 65 restores in a form that reads the music heard by the
point at which each offer is reported, from the keys and chords each adds to those offered by layer.

usage: python3 tools/practical/r65/draw.py LAYERS_DIR OUT.json [SEED]

LAYERS_DIR holds `harmo probe-layer-offers --set tune` from builds of the engine with each restored rule alone:
layers-p0.jsonl (round 64's rules), p1 (the parallel key), p2 (the keys held near), p2b (the same, before the
moment only), p3 (the change of key placed at another chord), p3b (the same, before the moment only) and p4 (the
figure heard at the beat and the arpeggiated bass). A key or chord counts as added by a rule where its build offers
it at a slice and round 64's does not. The groups part the additions by what a narrower form would keep: the
parallel minor of a major key and the parallel major of a minor one; keys held before the moment and keys reached
only since; and the chords of the figure heard at the beat and the arpeggiated bass.

For each group the draw takes PER_GROUP places as round 64's draw did: going round the collections of `tune` with
ten or more pieces in a shuffled order, one place from each in turn, each slice weighted by its labelled frames, and
a piece gives at most one place in the whole sample. The moment is the slice's start.
"""

import json
import pathlib
import random
import sys

PER_GROUP = {
    "parallel_minor": 12,
    "parallel_major": 12,
    "near_before": 12,
    "near_since": 14,
    "pivot_before": 12,
    "pivot_since": 14,
    "figure": 20,
}
SMALL = {"tune-keyboard_other", "tune-variations_and_grounds"}
VARIANTS = ("p0", "p1", "p2", "p2b", "p3", "p3b", "p4")


def load(path):
    return {(row["piece"], row["time"]): row for row in map(json.loads, open(path))}


def added(base, variant, layer):
    """Returns each key or chord that the variant offers at a slice where the base does not, with its row."""
    rows = []
    for at, row in variant.items():
        before = {o["name"] for o in base.get(at, {}).get(layer, [])}
        for offer in row[layer]:
            if offer["name"] not in before:
                rows.append(
                    {
                        **{k: v for k, v in row.items() if k not in ("keys", "chords")},
                        "judged": offer["name"],
                        "verdict": offer["verdict"],
                        "layer": layer[:-1],
                    }
                )
    return rows


def without(rows, others):
    seen = {(r["piece"], r["time"], r["judged"]) for r in others}
    return [r for r in rows if (r["piece"], r["time"], r["judged"]) not in seen]


def groups(layers):
    p0 = layers["p0"]
    parallel = added(p0, layers["p1"], "keys")
    near, near_before = added(p0, layers["p2"], "keys"), added(p0, layers["p2b"], "keys")
    pivot, pivot_before = added(p0, layers["p3"], "keys"), added(p0, layers["p3b"], "keys")
    return {
        "parallel_minor": [r for r in parallel if r["judged"][0].islower()],
        "parallel_major": [r for r in parallel if r["judged"][0].isupper()],
        "near_before": near_before,
        "near_since": without(near, near_before),
        "pivot_before": pivot_before,
        "pivot_since": without(pivot, pivot_before),
        "figure": added(p0, layers["p4"], "chords"),
    }


def main():
    folder = pathlib.Path(sys.argv[1])
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 65
    layers = {v: load(folder / f"layers-{v}.jsonl") for v in VARIANTS}
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in manifest}
    rng = random.Random(seed)
    used, sample = set(), []
    for group, rows in groups(layers).items():
        frames = sum(r["frames"] for r in rows)
        verdicts = {}
        for r in rows:
            verdicts[r["verdict"]] = verdicts.get(r["verdict"], 0) + r["frames"]
        print(f"{group}: {len(rows)} additions over {frames} labelled frames, by verdict {verdicts}")
        pools = {}
        for row in rows:
            coll = collection[row["piece"]]
            if coll and coll not in SMALL:
                pools.setdefault(coll, []).append(row)
        order = sorted(pools)
        rng.shuffle(order)
        taken = 0
        while taken < PER_GROUP[group]:
            progress = False
            for coll in order:
                pool = [row for row in pools[coll] if row["piece"] not in used]
                if not pool or taken == PER_GROUP[group]:
                    continue
                row = rng.choices(pool, weights=[r["frames"] for r in pool])[0]
                used.add(row["piece"])
                sample.append({**row, "group": group, "collection": coll})
                taken += 1
                progress = True
            if not progress:
                break
    rng.shuffle(sample)
    keys = chords = 0
    for place in sample:
        if place["layer"] == "chord":
            chords += 1
            place["name"] = f"C{chords:03d}"
        else:
            keys += 1
            place["name"] = f"K{keys:03d}"
    pathlib.Path(sys.argv[2]).write_text(json.dumps(sample, indent=1, ensure_ascii=False))
    print(len(sample), "places")


main()
