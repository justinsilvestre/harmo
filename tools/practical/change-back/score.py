"""Prints how the blind judges take the readings that come in when the change back isn't counted, and those that go out (plan.txt).

usage: python3 tools/practical/change-back/score.py [--places]
"""

import collections
import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
ORDER = ("good", "less usual", "wrong")
KINDS = {
    "first": ("first",),
    "preferred": ("preferred",),
    "first or preferred": ("first", "preferred"),
    "first three": ("three",),
}
FIGURES = ("in wrong", "out wrong", "in good", "out good", "in ahead", "out ahead")


def judged():
    """Returns the places, each reading with the verdicts and reasons of the two judges."""
    places = json.loads((HERE / "sample.json").read_text())
    for judge in (1, 2):
        letters = json.loads((HERE / f"key-{judge}.json").read_text())
        files = sorted((HERE / "verdicts").glob(f"{judge}-*.json"))
        answers = {entry["name"]: entry for path in files for entry in json.loads(path.read_text())}
        for place in places:
            answer = answers[place["name"]]
            place.setdefault("hearing", []).append(answer["hearing"])
            for letter, label in letters[place["name"]].items():
                reading = next(r for r in place["readings"] if r["label"] == label)
                verdict, reason = answer["readings"][letter]
                reading.setdefault("judged", []).append(verdict)
                reading.setdefault("reasons", []).append(reason)
    return places


def figures(places):
    """Returns each figure as a share of the judgements: of the readings of its side, or of the places with both sides."""
    count, of = collections.Counter(), collections.Counter()
    for place in places:
        sides = {r["group"]: r["judged"] for r in place["readings"]}
        for side in ("in", "out"):
            for verdict in sides.get(side, ()):
                for name in ("wrong", "good"):
                    of[f"{side} {name}"] += 1
                    count[f"{side} {name}"] += verdict == name
        for new, old in zip(sides.get("in", ()), sides.get("out", ())):
            for name, ahead in (
                ("in", ORDER.index(new) < ORDER.index(old)),
                ("out", ORDER.index(old) < ORDER.index(new)),
            ):
                of[f"{name} ahead"] += 1
                count[f"{name} ahead"] += ahead
    return {name: 100 * count[name] / of[name] if of[name] else 0.0 for name in FIGURES}


def main():
    places, rng = judged(), random.Random(1)
    for kind, held in KINDS.items():
        some = [place for place in places if place["kind"] in held]
        found, draws = figures(some), [figures(rng.choices(some, k=len(some))) for _ in range(2000)]
        print(f"{kind}: {len(some)} places")
        for name in FIGURES:
            spread = sorted(draw[name] for draw in draws)
            print(f"  {name:10} {found[name]:4.0f}%  ({spread[50]:.0f} to {spread[1949]:.0f})")
        for name in ("wrong", "ahead"):
            spread = sorted(draw[f"in {name}"] - draw[f"out {name}"] for draw in draws)
            print(
                f"  {name}, in less out {found[f'in {name}'] - found[f'out {name}']:+.0f}  ({spread[50]:+.0f} to {spread[1949]:+.0f})"
            )
    readings = [r for place in places for r in place["readings"]]
    agreed = sum((r["judged"][0] == "wrong") == (r["judged"][1] == "wrong") for r in readings)
    own = [v for r in readings if r["verdict"][0] in "rw" for v in r["judged"]]
    print(f"the judges agree whether a reading is wrong for {agreed} of {len(readings)}")
    print(f"they call the experts' own readings wrong in {own.count('wrong')} of {len(own)} judgements")
    if "--places" in sys.argv:
        for place in places:
            print(
                f"\n{place['name']} {place['kind']} {place['piece']} at {place['time']}: {' / '.join(place['hearing'])}"
            )
            for r in place["readings"]:
                print(
                    f"  {r['group']:4} {r['label']} {r['verdict']} {r['judged']} {' / '.join(r['reasons'])}"
                )


if __name__ == "__main__":
    main()
