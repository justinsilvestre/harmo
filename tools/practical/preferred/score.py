"""Scores the judges' verdicts on the line between preferred and possible readings, as plan.txt fixes it.

usage: python3 tools/practical/preferred/score.py [--without COLLECTION] [--narrowed]

`--narrowed` sorts the readings by the narrowed line of sorting.py, which was drawn up from these same verdicts.

It reads sample.json, key-1.json, key-2.json and verdicts/ beside it. Shares are of the judgements, each reading weighted
by the music it stands for; intervals are 95%, from drawing the places again 2000 times.
"""

import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
REASONS = ("strong", "moment", "key", "open")
SETS = {
    "ranked first": ("first",),
    "strong beat": ("strong",),
    "just this moment": ("moment",),
    "close key": ("key",),
    "open question": ("open",),
    "preferred, not first": REASONS,
    "all preferred": ("first", *REASONS),
    "close key left out": ("left key",),
    "other possible": ("possible",),
    "all possible": ("left key", "possible"),
}
DIFFERENCES = [
    ("all possible", "all preferred"),
    *((name, "all possible") for name in ("strong beat", "just this moment", "close key", "open question")),
    ("close key left out", "close key"),
    ("close key left out", "other possible"),
    ("preferred, not first", "ranked first"),
    *((name, "ranked first") for name in ("strong beat", "just this moment", "close key", "open question")),
]
FIGURES = ("wrong", "good", "wrong by both", "wrong by neither", "good by both")


def load():
    """Returns the places, each reading with its two verdicts and reasons and whether each judge put it first."""
    places = json.loads((HERE / "sample.json").read_text())
    for judge in ("1", "2"):
        letters = json.loads((HERE / f"key-{judge}.json").read_text())
        answers = {}
        for path in sorted((HERE / "verdicts").glob(f"{judge}-*.json")):
            answers |= {answer["name"]: answer for answer in json.loads(path.read_text())}
        for place in places:
            answer, named = answers[place["name"]], {label: a for a, label in letters[place["name"]].items()}
            place.setdefault("hearings", []).append(answer["hearing"])
            for reading in place["readings"]:
                letter = named[reading["label"]]
                verdict, reason = answer["readings"][letter]
                if verdict not in ("good", "less usual", "wrong"):
                    raise ValueError(f"{place['name']}: {verdict}")
                reading.setdefault("judged", []).append(verdict)
                reading.setdefault("reasons", []).append(reason)
                reading.setdefault("best", []).append(letter in answer["best"])
    return places


def figures(reading):
    """Returns what a reading counts as under each of FIGURES."""
    wrong, good = (reading["judged"].count(verdict) for verdict in ("wrong", "good"))
    return wrong / 2, good / 2, wrong == 2, wrong == 0, good == 2


def tallies(places):
    """Returns, for each place, the weight of its readings of each group and their weighted figures."""
    table = []
    for place in places:
        row = {}
        for reading in place["readings"]:
            sums = row.setdefault(reading["group"], [0.0] * (len(FIGURES) + 1))
            for i, value in enumerate((1, *figures(reading))):
                sums[i] += value * reading["weight"]
        table.append(row)
    return table


def shares(rows):
    """Returns the share of each figure in each of SETS."""
    sums = {}
    for row in rows:
        for group, values in row.items():
            held = sums.setdefault(group, [0.0] * len(values))
            for i, value in enumerate(values):
                held[i] += value
    found = {}
    for name, groups in SETS.items():
        total = [sum(column) for column in zip(*(sums[g] for g in groups if g in sums))]
        found[name] = [value / total[0] for value in total[1:]] if total else [float("nan")] * len(FIGURES)
    return found


def interval(values):
    ordered = sorted(values)
    return ordered[int(0.025 * len(ordered))], ordered[int(0.975 * len(ordered)) - 1]


def told(value, values):
    low, high = interval(values)
    return f"{100 * value:5.1f} [{100 * low:5.1f}, {100 * high:5.1f}]"


def side_by_side(places, group, rng):
    """Where a place has a reading ranked first and one of the group: which the judges put first, weighted by the
    music that the reading of the group stands for."""
    rows = []
    for place in places:
        first = next(r for r in place["readings"] if r["group"] == "first")
        for other in (r for r in place["readings"] if r["group"] in group):
            for ahead, behind in zip(other["best"], first["best"]):
                rows.append(
                    (
                        place["name"],
                        other["weight"] / 2,
                        ahead and not behind,
                        ahead and behind,
                        behind and not ahead,
                    )
                )
    names = sorted({row[0] for row in rows})
    of = {name: [row for row in rows if row[0] == name] for name in names}

    def share(chosen):
        total = sum(row[1] for row in chosen)
        return [sum(row[1] for row in chosen if row[i]) / total for i in (2, 3, 4)]

    drawn = [
        share([row for name in rng.choices(names, k=len(names)) for row in of[name]]) for _ in range(2000)
    ]
    alone, level, first = share(rows)
    either = told(alone + level, [a + b for a, b, _ in drawn])
    return f"{len(rows) // 2:4d}  first or level {either}  alone {100 * alone:4.1f}  level {100 * level:4.1f}  behind {100 * first:4.1f}"


def main():
    places = load()
    if "--without" in sys.argv:
        places = [p for p in places if p["collection"] != sys.argv[sys.argv.index("--without") + 1]]
    if "--narrowed" in sys.argv:
        for reading in (r for p in places for r in p["readings"]):
            reading["group"] = reading["narrowed"]
    rng, rows = random.Random(1), tallies(places)
    found = shares(rows)
    drawn = [shares(rng.choices(rows, k=len(rows))) for _ in range(2000)]
    counts = {
        name: sum(r["group"] in groups for p in places for r in p["readings"])
        for name, groups in SETS.items()
    }
    print(f"{len(places)} places\n\n{'':22}readings  " + "  ".join(f"{name:>19}" for name in FIGURES))
    for name in SETS:
        cells = [
            told(found[name][i], [d[name][i] for d in drawn if d[name][i] == d[name][i]])
            for i in range(len(FIGURES))
        ]
        print(f"{name:22}{counts[name]:8}  " + "  ".join(f"{cell:>19}" for cell in cells))
    print("\nDifferences in points: wrong, good")
    for a, b in DIFFERENCES:
        cells = [told(found[a][i] - found[b][i], [d[a][i] - d[b][i] for d in drawn]) for i in (0, 1)]
        print(f"{a:>20} - {b:14}  " + "   ".join(cells))
    ratio = [d["all possible"][0] / d["all preferred"][0] for d in drawn]
    low, high = interval(ratio)
    print(
        f"\npossible called wrong {found['all possible'][0] / found['all preferred'][0]:.2f} times as often [{low:.2f}, {high:.2f}]"
    )
    played_down = lambda table: (
        sum(row[g][5] for row in table for g in SETS["all possible"] if g in row)
        / sum(values[5] for row in table for values in row.values())
    )
    drawn_rows = [played_down(rng.choices(rows, k=len(rows))) for _ in range(2000)]
    print(f"\nOf the readings both judges call good, only possible: {told(played_down(rows), drawn_rows)}")
    print("\nPut first by the judges, beside the reading ranked first")
    for name, groups in SETS.items():
        if "first" not in groups:
            print(f"{name:22}{side_by_side(places, groups, rng)}")
    trust(places)


def trust(places):
    """Prints how far the judges agree, and what they say of readings that both experts of a piece wrote."""
    pairs = [r["judged"] for p in places for r in p["readings"]]
    same = sum(a == b for a, b in pairs) / len(pairs)
    on_wrong = sum((a == "wrong") == (b == "wrong") for a, b in pairs) / len(pairs)
    share = sum(pair.count("wrong") for pair in pairs) / 2 / len(pairs)
    chance = share**2 + (1 - share) ** 2
    print(
        f"\nThe judges give the same verdict on {100 * same:.0f}% of the readings, and agree whether it is wrong on"
    )
    print(f"{100 * on_wrong:.0f}% (kappa {(on_wrong - chance) / (1 - chance):.2f})")
    for name, wanted in (("both experts'", 2), ("the only expert's", 1)):
        theirs = [
            r["judged"]
            for p in places
            for r in p["readings"]
            if len(p["experts"]) == wanted and all(p["experts"]) and all(r["exact"])
        ]
        wrong = sum(pair.count("wrong") for pair in theirs)
        good = sum(pair.count("good") for pair in theirs)
        print(
            f"{name} own reading: {len(theirs)} readings, {wrong} of {2 * len(theirs)} judgements wrong, {good} good"
        )


if __name__ == "__main__":
    main()
