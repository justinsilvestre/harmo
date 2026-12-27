"""Draws the places at which blind judges test what each of four rules leaves out (plan.txt).

usage: python3 tools/practical/four-rules/draw.py BASE.json OUT.json SEED RULE=PREFERRED,STOPS,ADDED:RUN.json ...

BASE.json is a run of `harmo bench` with every rule, and each RUN a run without one RULE. Each rule has places of its own,
drawn through the readings that become preferred without it, those that stop being so, and those that are newly offered but
only possible. At each place one reading of each group present is judged, and beside them the reading that BASE ranks first
and one that BASE offers as only possible. `weight` is the music that a reading stands for, in eighths of a quarter note, as
in ../preferred/draw.py. No moment is drawn less than 8 quarter notes from one judged in an earlier sample or for another rule.
"""

import importlib.util
import json
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).parent
SPEC = importlib.util.spec_from_file_location("deletions_draw", HERE.parent / "deletions" / "draw.py")
deletions = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(deletions)

EARLIER = ("deletions", "together", "key-end", "chord-order", "separate-questions")


def judged_before():
    """Returns, for each piece, the times judged in earlier samples, in quarter notes."""
    earlier = deletions.judged_before()
    for name in EARLIER:
        for place in json.loads((HERE.parent / name / "sample.json").read_text()):
            earlier.setdefault(place["piece"], []).append(place["time"])
    return earlier


def grouped(rule, base, offered):
    """Returns the readings of each group at a frame, given those offered by BASE and by the run without the rule."""
    before = {name for name, is_preferred, _ in base if is_preferred}
    now = {name for name, is_preferred, _ in offered if is_preferred}
    known = {name for name, _, _ in base}
    groups = {
        rule: now - before,
        f"{rule}-stops": before - now,
        f"{rule}-added": {name for name, _, _ in offered} - known - now,
    }
    if not any(groups.values()):
        return {}
    changed = set().union(*groups.values())
    groups["first"] = {base[0][0]} - changed if base else set()
    groups["possible"] = known - before - now
    return {group: tuple(sorted(names)) for group, names in groups.items() if names}


def population(rule, base, run, near):
    """Returns the stretches in which the rule changes something, in the order of collection, piece and time."""
    found, music = [], 0
    for collection, name, before in base:
        after, last = run.get(name, {}), None
        for frame in sorted(before):
            if any(abs(frame / 8 - at) < deletions.CLEAR_OF_EARLIER for at in near.get(name, ())):
                last = None
                continue
            music += 1
            offered = after.get(frame, ())
            groups = grouped(rule, before[frame], offered)
            held = (before[frame], offered)
            if groups and last == held:
                found[-1][3] += 1
            elif groups:
                verdicts = dict(deletions.verdicts_of(before[frame], [(rule, offered)]))
                found.append([collection, name, frame, 1, groups, verdicts])
            last = held if groups else None
    return sorted(found, key=lambda entry: entry[:3]), music


def main():
    base_path, out, seed = sys.argv[1:4]
    manifest = {p["id"]: p for p in json.loads(pathlib.Path("data/manifest.json").read_text())}
    base = []
    for piece in deletions.offered_in(base_path):
        sets = manifest[piece["id"]]["sets"]
        base.append(
            (next((s for s in sets if s.startswith("tune-")), ""), piece["id"], deletions.frames(piece))
        )
    near, rng, places = judged_before(), random.Random(int(seed)), []
    for argument in sys.argv[4:]:
        rule, rest = argument.split("=")
        counts, path = rest.split(":")
        run = {piece["id"]: deletions.frames(piece) for piece in deletions.offered_in(path)}
        stretches, music = population(rule, base, run, near)
        drawn, missed = set(), [1.0] * len(stretches)
        for group, count in zip((rule, f"{rule}-stops", f"{rule}-added"), map(int, counts.split(","))):
            sizes = [length * len(groups.get(group, ())) for _, _, _, length, groups, _ in stretches]
            chosen, chances = deletions.steps(sizes, count, rng)
            drawn |= chosen
            missed = [miss * (1 - chance) for miss, chance in zip(missed, chances)]
            print(
                f"{group:20}{sum(sizes) / music:8.4f} a moment, {sum(size > 0 for size in sizes)} stretches"
            )
        for i in sorted(drawn):
            collection, piece, first, length, groups, verdicts = stretches[i]
            readings = [
                deletions.described(name)
                | {
                    "group": group,
                    "weight": round(length / (1 - missed[i]) * len(names), 3),
                    "verdict": verdicts[name],
                }
                for group, names in groups.items()
                for name in [rng.choice(names)]
            ]
            place = {
                "piece": piece,
                "collection": collection,
                "rule": rule,
                "time": first / 8,
                "length": length / 8,
            }
            places.append(place | {"readings": readings})
            near.setdefault(piece, []).append(first / 8)
    rng.shuffle(places)
    for number, place in enumerate(places, 1):
        place["name"] = f"R{number:03d}"
    pathlib.Path(out).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(places)} places, {sum(len(p['readings']) for p in places)} readings")


if __name__ == "__main__":
    main()
