"""Draws the places at which blind judges test the line between preferred and possible readings.

usage: python3 tools/practical/preferred/draw.py DUMP_DIR EARLIER.json OUT.json SEED

DUMP_DIR holds what sorting.py reads. EARLIER.json gives, for each piece, the times (in quarter notes) judged in earlier
samples; plan.txt says which music is left out for that.

Every reading offered in the music drawn from has a known chance of being judged, so that the readings judged can be
weighted to speak for all of them (`weight`, in eighths of a quarter note of music):
- For each group of sorting.py, `COUNTS` moments are drawn in equal steps through all the music that its readings last,
  in the order of the collections, pieces and time, from a random start. A moment is a stretch in which nothing changes.
- At each place drawn, for whatever group, one reading of each group is judged, chosen at random, and two of those
  that are possible only.
"""

import json
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sorting

COUNTS = {"first": 60, "strong": 40, "moment": 30, "key": 50, "open": 40, "left key": 60, "possible": 20}
TAKEN = {name: 2 if name == "possible" else 1 for name in sorting.GROUPS}
CLEAR_OF_EARLIER = 8.0  # quarter notes to the nearest place judged before
LOOKED_AT = "crates/harmo-bench/src/sets/tune-order100.txt"


def population(dumps, earlier, manifest):
    """Returns the stretches drawn from, with their readings' groups, in the order of collection, piece and time."""
    looked_at = set(pathlib.Path(LOOKED_AT).read_text().split())
    found = []
    for path in dumps.glob("*.jsonl"):
        piece = path.stem
        if sorting.half(piece) != "check" or piece in looked_at:
            continue
        collection = next((s for s in manifest[piece]["sets"] if s.startswith("tune-")), "")
        for stretch in sorting.stretches(path):
            time = stretch.first / 8
            if stretch.readings and all(abs(time - at) >= CLEAR_OF_EARLIER for at in earlier.get(piece, ())):
                found.append(
                    (collection, piece, stretch.first, stretch, sorting.by_group(sorting.sort(stretch)))
                )
    return sorted(found, key=lambda entry: entry[:3])


def steps(sizes, count, rng):
    """Returns the places that `count` equal steps through the sizes fall in, and each place's chance."""
    if not count:
        return set(), [0.0] * len(sizes)
    step = sum(sizes) / count
    at, reached, drawn = rng.random() * step, 0.0, set()
    for i, size in enumerate(sizes):
        reached += size
        while at < reached:
            drawn.add(i)
            at += step
    return drawn, [min(1.0, size / step) for size in sizes]


def draw(stretches, rng):
    """Returns the readings to judge at each place drawn, with their weights."""
    drawn, missed = set(), [1.0] * len(stretches)
    for name, count in COUNTS.items():
        sizes = [stretch.length * len(groups.get(name, ())) for *_, stretch, groups in stretches]
        chosen, chances = steps(sizes, count, rng)
        drawn |= chosen
        missed = [miss * (1 - chance) for miss, chance in zip(missed, chances)]
    places = []
    for i in sorted(drawn):
        collection, piece, first, stretch, groups = stretches[i]
        readings = []
        for name, members in groups.items():
            taken = rng.sample(members, min(TAKEN[name], len(members)))
            weight = stretch.length / (1 - missed[i]) * len(members) / len(taken)
            readings += [
                {
                    "label": stretch.readings[k].label,
                    "group": name,
                    "rank": stretch.readings[k].rank + 1,
                    "weight": round(weight, 3),
                    "root": stretch.readings[k].root,
                    "quality": stretch.readings[k].quality,
                    "inversion": stretch.readings[k].inversion,
                    "applied_to": stretch.readings[k].applied_to,
                    "option_of": min(
                        (
                            sorting.GROUPS.index(g)
                            for g, others in groups.items()
                            for o in others
                            if stretch.readings[o].option_of == stretch.readings[k].option_of
                        ),
                    ),
                    "verdict": stretch.readings[k].verdicts[0],
                    "exact": stretch.readings[k].exact,
                }
                for k in taken
            ]
        places.append(
            {
                "piece": piece,
                "collection": collection,
                "place": stretch.place,
                "time": first / 8,
                "length": stretch.length / 8,
                "thin": bool(stretch.thin),
                "experts": stretch.experts,
                "offered": len(stretch.readings),
                "readings": readings,
            }
        )
    return places


def main():
    dumps, earlier = pathlib.Path(sys.argv[1]), json.loads(pathlib.Path(sys.argv[2]).read_text())
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    stretches = population(dumps, earlier, {piece["id"]: piece for piece in manifest})
    rng = random.Random(int(sys.argv[4]))
    places = draw(stretches, rng)
    rng.shuffle(places)
    for number, place in enumerate(places, 1):
        place["name"] = f"P{number:03d}"
    pathlib.Path(sys.argv[3]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    music = sum(stretch.length for *_, stretch, _ in stretches) / 8
    print(
        f"{len(places)} places, {sum(len(p['readings']) for p in places)} readings, from {music:.0f} quarter notes"
    )


if __name__ == "__main__":
    main()
