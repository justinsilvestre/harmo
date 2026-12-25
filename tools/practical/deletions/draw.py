"""Draws the places at which blind judges test what deleting rules does to the preferred readings (plan.txt).

usage: python3 tools/practical/deletions/draw.py BASE.json OUT.json SEED GROUP=COUNT[-|+]:RUN.json ...

BASE.json is a run of `harmo bench` with every rule. Each GROUP is a run without some of them, and COUNT the moments drawn for
it: through the readings that become preferred with `+`, and through those that stop being preferred with `-`. A reading that
several runs bring in or take out belongs to the first of them named.

At each place drawn, for whatever group, one reading of each group present is judged, and beside them the reading that BASE
ranks first and one that is only possible in every run. `weight` is the music that a reading stands for, in eighths of a
quarter note, as in ../preferred/draw.py. No moment is drawn less than 8 quarter notes from one judged before
(`judged_before`).
"""

import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
PREFERRED = HERE.parent / "preferred"
sys.path[:0] = [str(PREFERRED)]
from draw import CLEAR_OF_EARLIER, steps

LETTERS = ["F", "C", "G", "D", "A", "E", "B"]
QUALITIES = {
    "M": "Major", "m": "Minor", "d": "Diminished", "a": "Augmented", "Mm7": "DominantSeventh", "mm7": "MinorSeventh",
    "MM7": "MajorSeventh", "dd7": "DiminishedSeventh", "dm7": "HalfDiminishedSeventh", "mM7": "MinorMajorSeventh",
    "It+6": "ItalianSixth", "Ger+6": "GermanSixth", "Fr+6": "FrenchSixth",
}  # fmt: skip


def frames(piece):
    """Returns, for each frame of a piece of a run, the readings offered in their order, each with whether it is preferred."""
    lists = piece["judged"]["at_end"]["lists"]
    at = {}
    for run, letters in zip(lists["runs"], lists["preferred"]):
        span, offers = run.split(" ", 1)
        first, length = map(int, span.split("+"))
        named = () if offers == "-" else [lists["readings"][int(offer[:-3])] for offer in offers.split(",")]
        verdicts = () if offers == "-" else [offer[-3] for offer in offers.split(",")]
        held = tuple(zip(named, (letter != "-" for letter in letters), verdicts))
        at |= dict.fromkeys(range(first, first + length), held)
    return at


def offered_in(path):
    """Returns the pieces of a run, each with only its name and what is offered at the end of the piece."""
    pieces = json.loads(pathlib.Path(path).read_text())["pieces"]
    return [
        {"id": piece["id"], "judged": {"at_end": {"lists": piece["judged"]["at_end"]["lists"]}}}
        for piece in pieces
    ]


def judged_before():
    """Returns, for each piece, the times judged in earlier samples, in quarter notes."""
    earlier = json.loads((PREFERRED / "earlier.json").read_text())
    for sample in (PREFERRED / "sample.json", PREFERRED / "built" / "sample.json"):
        for place in json.loads(sample.read_text()):
            earlier.setdefault(place["piece"], []).append(place["time"])
    return earlier


def grouped(base, others):
    """Returns the readings of each group at a frame, given those offered by BASE and by the run of each group."""
    before = {name for name, is_preferred, _ in base if is_preferred}
    groups, seen = {}, set()
    for (group, sign), offered in others:
        now = {name for name, is_preferred, _ in offered if is_preferred}
        changed = [name for name in (now - before if sign == "+" else before - now) if name not in seen]
        if changed:
            groups[group] = sorted(changed)
            seen |= set(changed)
    if groups:
        groups["first"] = [base[0][0]] if base else []
        preferred = before.union(*({n for n, p, _ in offered if p} for _, offered in others))
        possible = {name for name, _, _ in base} - preferred
        groups["possible"] = sorted(possible)
        groups["first"] = [name for name in groups["first"] if name not in seen]
    return {group: tuple(names) for group, names in groups.items() if names}


def population(base, runs, manifest):
    """Returns the stretches in which some group has a reading, in the order of collection, piece and time."""
    earlier, found, music = judged_before(), [], 0
    for piece in base:
        name = piece["id"]
        collection = next((s for s in manifest[name]["sets"] if s.startswith("tune-")), "")
        before = frames(piece)
        after = [(group, frames(run[name]) if name in run else {}) for group, run in runs]
        last = None
        for frame in sorted(before):
            if any(abs(frame / 8 - at) < CLEAR_OF_EARLIER for at in earlier.get(name, ())):
                last = None
                continue
            music += 1
            offered = [(group, at.get(frame, ())) for group, at in after]
            groups = grouped(before[frame], offered)
            held = (before[frame], offered)
            if groups and last == held:
                found[-1][3] += 1
            elif groups:
                found.append([collection, name, frame, 1, groups, dict(verdicts_of(before[frame], offered))])
            last = held if groups else None
    return sorted(found, key=lambda entry: entry[:3]), music


def verdicts_of(base, others):
    for offered in (*(offered for _, offered in others), base):
        for name, _, verdict in offered:
            yield name, verdict


def described(name):
    """Returns the label of a reading of a run, and the chord that it names."""
    label, chord = name.split("|")
    applied_to, root, quality, inversion = chord.split(" ")
    pitch = (LETTERS.index(root[0]) - 1 + 7 * (root.count("#") - root[1:].count("b"))) * 7 % 12
    return {
        "label": label,
        "root": pitch,
        "quality": QUALITIES[quality],
        "inversion": int(inversion),
        "applied_to": None if applied_to == "-" else applied_to,
    }


def main():
    base, out, seed = sys.argv[1:4]
    counts, runs, read = {}, [], {}
    for argument in sys.argv[4:]:
        group, rest = argument.split("=")
        count, path = rest.split(":")
        counts[group] = int(count[:-1])
        if path not in read:
            read[path] = offered_in(path)
        runs.append(((group, count[-1]), {piece["id"]: piece for piece in read[path]}))
    manifest = {p["id"]: p for p in json.loads(pathlib.Path("data/manifest.json").read_text())}
    stretches, music = population(offered_in(base), runs, manifest)
    rng = random.Random(int(seed))
    drawn, missed = set(), [1.0] * len(stretches)
    for group, count in counts.items():
        sizes = [length * len(groups.get(group, ())) for _, _, _, length, groups, _ in stretches]
        chosen, chances = steps(sizes, count, rng)
        drawn |= chosen
        missed = [miss * (1 - chance) for miss, chance in zip(missed, chances)]
        print(f"{group:20}{sum(sizes) / music:8.4f} a moment, {sum(size > 0 for size in sizes)} stretches")
    places = []
    for i in sorted(drawn):
        collection, piece, first, length, groups, verdicts = stretches[i]
        readings = [
            described(name)
            | {
                "group": group,
                "weight": round(length / (1 - missed[i]) * len(names), 3),
                "verdict": verdicts[name],
            }
            for group, names in groups.items()
            for name in [rng.choice(names)]
        ]
        places.append(
            {
                "piece": piece,
                "collection": collection,
                "time": first / 8,
                "length": length / 8,
                "readings": readings,
            }
        )
    rng.shuffle(places)
    for number, place in enumerate(places, 1):
        place["name"] = f"D{number:03d}"
    pathlib.Path(out).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(
        f"{len(places)} places, {sum(len(p['readings']) for p in places)} readings, of {music / 8:.0f} quarter notes"
    )


if __name__ == "__main__":
    main()
