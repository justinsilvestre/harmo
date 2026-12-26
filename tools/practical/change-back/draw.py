"""Draws the places at which blind judges test not counting the change back to a key against the keys visited (plan.txt).

usage: python3 tools/practical/change-back/draw.py WITH.json WITHOUT.json OUT.json SEED FIRST PREFERRED THREE

WITH.json is a run of `harmo bench` with the change, WITHOUT.json one of the engine that still counts the change back. FIRST
places are drawn from the moments where the readings ranked first differ, PREFERRED from those where only the readings
preferred differ, and THREE from those where only the first three of the list differ. Without the last three, it only counts
these moments.
"""

import collections
import importlib.util
import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
spec = importlib.util.spec_from_file_location("deletions_draw", HERE.parent / "deletions" / "draw.py")
deletions = importlib.util.module_from_spec(spec)
spec.loader.exec_module(deletions)
CLEAR_OF_EARLIER, described = deletions.CLEAR_OF_EARLIER, deletions.described
judged_before, offered_in = deletions.judged_before, deletions.offered_in

SAMPLES = ("deletions", "key-end", "together", "chord-order", "separate-questions")


def moments(piece):
    """Returns, for each frame of a piece, the readings offered in their order, each with why it is preferred and its verdict."""
    lists, at = piece["judged"]["at_end"]["lists"], {}
    for run, letters in zip(lists["runs"], lists["preferred"]):
        span, offers = run.split(" ", 1)
        first, length = map(int, span.split("+"))
        offers = [] if offers == "-" else offers.split(",")
        held = tuple((lists["readings"][int(o[:-3])], why, o[-3:]) for o, why in zip(offers, letters))
        at |= dict.fromkeys(range(first, first + length), held)
    return at


def stretches(with_change, without):
    """Yields each stretch where the readings at the front of the list differ, with what comes in and what goes out."""
    earlier = judged_before()
    for sample in SAMPLES:
        for place in json.loads((HERE.parent / sample / "sample.json").read_text()):
            earlier.setdefault(place["piece"], []).append(place["time"])
    others = {piece["id"]: piece for piece in without}
    for piece in with_change:
        name, last, found = piece["id"], None, {}
        now, before = moments(piece), moments(others[piece["id"]])
        for frame in sorted(now):
            held = (now[frame], before.get(frame, ()))
            if held == last and found["first"] + found["length"] == frame:
                found["length"] += 1
                continue
            if last is not None:
                yield found
            last = None
            first, preferred = (
                [{n for n, why, _ in side if why in wanted} for side in held] for wanted in ("f", "fsmkvq")
            )
            three = [{n for n, _, _ in side[:3]} for side in held]
            kinds = {"first": first, "preferred": preferred, "three": three}
            kind, (new, old) = next((k for k in kinds.items() if k[1][0] != k[1][1]), ("same", first))
            if new == old:
                continue
            last = held
            listed = [n for n, _, _ in held[0]]
            found = {
                "piece": name,
                "kind": kind,
                "first": frame,
                "length": 1,
                "in": sorted(new - old),
                "out": sorted(old - new),
                "both": [n for n in listed if n in new & old],
                "rest": [n for n in listed if n not in preferred[0] | preferred[1] | three[0] | three[1]],
                "verdicts": {n: v for side in held for n, _, v in side},
                "judged": any(abs(frame / 8 - at) < CLEAR_OF_EARLIER for at in earlier.get(name, ())),
            }
        if last is not None:
            yield found


def main():
    with_change, without = offered_in(sys.argv[1]), offered_in(sys.argv[2])
    found = list(stretches(with_change, without))
    music = sum(len(moments(piece)) for piece in with_change)
    sizes = collections.Counter()
    for place in found:
        shape = " and ".join(side for side in ("in", "out") if place[side])
        sizes[place["kind"], shape, "judged before" if place["judged"] else "free"] += place["length"]
    for shape, size in sorted(sizes.items()):
        print(*shape, f"{100 * size / music:.3f}% of the music, {size / 8:.0f} quarter notes")
    if len(sys.argv) < 8:
        return
    rng, used, places = random.Random(int(sys.argv[4])), set(), []
    counts = dict(zip(("first", "preferred", "three"), map(int, sys.argv[5:8])))
    for kind in ("preferred", "first", "three"):  # the fewest places first, as a piece is used once
        free = [p for p in found if p["kind"] == kind and not p["judged"]]
        for _ in range(counts[kind]):
            free = [p for p in free if p["piece"] not in used]
            if not free:
                break
            place = rng.choices(free, [p["length"] for p in free])[0]
            used.add(place["piece"])
            readings = []
            for group in ("in", "out", "both", "rest"):
                for name in rng.sample(place[group], min(1, len(place[group]))):
                    readings.append(described(name) | {"group": group, "verdict": place["verdicts"][name]})
            places.append(
                {
                    "piece": place["piece"],
                    "kind": kind,
                    "time": place["first"] / 8,
                    "length": place["length"] / 8,
                    "readings": readings,
                }
            )
    rng.shuffle(places)
    for number, place in enumerate(places, 1):
        place["name"] = f"B{number:03d}"
    pathlib.Path(sys.argv[3]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(places)} places, {sum(len(p['readings']) for p in places)} readings")


if __name__ == "__main__":
    main()
