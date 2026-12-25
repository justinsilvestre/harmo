"""Draws the places at which blind judges test the two reasons narrowed in the rule for preferred readings (plan.txt).

usage: python3 tools/practical/preferred/built/draw.py DUMP_DIR RUN.json EARLIER.json OUT.json SEED

DUMP_DIR holds what ../sorting.py reads, which gives what the first proposal prefers. RUN.json is a run of `harmo bench` of
the engine as built, which records what it prefers and for which reason. EARLIER.json gives, for each piece, the times (in
quarter notes) judged in earlier samples.
"""

import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
sys.path[:0] = [str(HERE.parent)]
import draw as first_test
import sorting

COUNTS = {"strong out": 45, "strong in": 40, "question out": 45, "seventh in": 40}
FIRST_SAMPLE = HERE.parent / "sample.json"
BUILT = {"f": "first", "s": "strong in", "m": "other", "k": "other", "v": "seventh in"}
OUT = {"strong": "strong out", "open": "question out"}


def offered_lists(piece):
    """Returns the readings offered at each frame of a piece of the run, with the letters of why each is preferred."""
    lists = piece["judged"]["at_end"]["lists"]
    names = [reading.split("|")[0] for reading in lists["readings"]]
    at = {}
    for run, letters in zip(lists["runs"], lists["preferred"]):
        span, offers = run.split(" ", 1)
        first, length = map(int, span.split("+"))
        labels = [] if offers == "-" else [names[int(offer[:-3])] for offer in offers.split(",")]
        at |= dict.fromkeys(range(first, first + length), (labels, letters))
    return at


def groups(stretch, letters):
    """Returns the group of each reading of a stretch: "possible" where neither line prefers it, and "other" where one of them does
    for a reason that isn't tested."""
    first_proposal = sorting.sort(stretch)
    is_possible = lambda group: group in ("possible", "left key")
    return [
        BUILT[letter]
        if letter != "-"
        else "possible"
        if is_possible(before)
        else OUT.get(before, "other")
        for before, letter in zip(first_proposal, letters)
    ]


def population(dumps, run, earlier, manifest):
    """Returns the stretches drawn from, with their readings' groups, in the order of collection, piece and time."""
    found = []
    for piece in run["pieces"]:
        name, at = piece["id"], offered_lists(piece)
        collection = next((s for s in manifest[name]["sets"] if s.startswith("tune-")), "")
        for stretch in sorting.stretches(dumps / f"{name}.jsonl"):
            labels, letters = at[stretch.first]
            if labels != [reading.label for reading in stretch.readings]:
                raise ValueError(f"{name}, {stretch.place}: the run offers other readings than the dump")
            time = stretch.first / 8
            is_new = all(abs(time - at) >= first_test.CLEAR_OF_EARLIER for at in earlier.get(name, ()))
            if stretch.readings and is_new:
                its = sorting.by_group(groups(stretch, letters))
                its.pop("other", None)
                found.append((collection, name, stretch.first, stretch, its))
    return sorted(found, key=lambda entry: entry[:3])


def main():
    dumps, run, earlier, out, seed = sys.argv[1:]
    earlier = json.loads(pathlib.Path(earlier).read_text())
    for place in json.loads(FIRST_SAMPLE.read_text()):
        earlier.setdefault(place["piece"], []).append(place["time"])
    manifest = {p["id"]: p for p in json.loads(pathlib.Path("data/manifest.json").read_text())}
    run = json.loads(pathlib.Path(run).read_text())
    stretches = population(pathlib.Path(dumps), run, earlier, manifest)
    names = ("first", *COUNTS, "possible")
    first_test.COUNTS, first_test.TAKEN = COUNTS, dict.fromkeys(names, 1)
    sorting.GROUPS = names
    rng = random.Random(int(seed))
    places = first_test.draw(stretches, rng)
    rng.shuffle(places)
    for number, place in enumerate(places, 1):
        place["name"] = f"B{number:03d}"
    pathlib.Path(out).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    music = sum(stretch.length for *_, stretch, _ in stretches)
    for name in names:
        share = sum(s.length * len(its.get(name, ())) for *_, s, its in stretches) / music
        count = sum(r["group"] == name for p in places for r in p["readings"])
        print(f"{name:14}{share:7.3f} a moment  {count:4} drawn")
    print(f"{len(places)} places from {music / 8:.0f} quarter notes")


if __name__ == "__main__":
    main()
