"""Draws the places of the chord survey.

usage: uv run tools/chord_survey/sample.py WORK_DIR > places.json

A run is a stretch of frames of chord error with one pair of labels, where the main line
is unexplained against the main analyst and no acceptable reading is offered (see `survey.py`).
It draws 24 runs at random, with a chance proportional to their length and a fixed number from each
collection, and a moment within each; then, for each kind of difference, the longest run in each of
two collections, in a piece not yet drawn. Two places that the earlier
inspection judged are left out. `time` is in quarter notes from the start of the piece.
"""

import json
import random
import sys

import survey

RANDOM = {
    "Beethoven quartets": 7,
    "Beethoven sonatas": 3,
    "Lieder": 3,
    "TAVERN": 2,
    "Mozart sonatas": 2,
    "Haydn": 2,
    "Bach chorales": 2,
    "Monteverdi": 1,
    "WTC": 1,
    "Variations": 1,
}
CHOSEN = {
    "inversion": ("Beethoven sonatas", "Lieder"),
    "root third": ("Beethoven quartets", "Bach chorales"),
    "root fifth": ("Mozart sonatas", "Monteverdi"),
    "root step": ("Haydn", "Lieder"),
    "seventh added": ("Bach chorales", "TAVERN"),
    "seventh missing": ("WTC", "Beethoven quartets"),
    "quality other": ("Beethoven sonatas", "Monteverdi"),
    "root other": ("Lieder", "WTC"),
}
ALREADY_READ = ("op031-no2-1", "op131-5")


def runs_of(piece):
    """Joins the frames of each difference the page marks into runs with one pair of labels.

    A run is kept when its first frame is a chord error that is not acceptable.
    """
    runs = []
    for difference in piece.differences:
        last = None
        for index in range(round((difference["end"] - difference["start"]) / survey.STEP)):
            time = difference["start"] + index * survey.STEP
            label, segment = piece.labels.at(time), piece.segments.at(time)
            if not label or not segment:
                last = None
                continue
            pair = (f"{label['reading']['key']}: {label['reading']['figure']}", segment["reading"]["figure"])
            if last and (last["expert"], last["engine"]) == pair:
                last["end"] = time + survey.STEP
                continue
            key_differs = label["reading"]["key"] != segment["reading"]["key"]
            how = "key" if key_differs else survey.kind(label["reading"], segment["reading"])
            kept = (
                how not in ("key", "function")
                and not survey.is_acceptable(difference)
                and piece.experts_agree(label, time)
            )
            fields = {
                "start": time,
                "end": time + survey.STEP,
                "kind": how,
                "expert": pair[0],
                "engine": pair[1],
                "kept": kept,
            }
            last = dict(
                piece=piece.id,
                collection=survey.collection(piece.score),
                measure=segment["measure"],
                **fields,
            )
            runs.append(last)
    return [run for run in runs if run["kept"]]


def length(run):
    return run["end"] - run["start"]


def place(name, run, time, how):
    kept = {key: run[key] for key in ("piece", "measure", "kind", "expert", "engine")}
    return dict(name=name, time=time, how=how, **kept)


def random_places(runs, chance):
    places = []
    for group, count in RANDOM.items():
        pool = [run for run in runs if run["collection"] == group]
        for run in chance.choices(pool, weights=[length(run) for run in pool], k=count):
            time = run["start"] + survey.STEP * chance.randrange(round(length(run) / survey.STEP))
            places.append(place(f"R{len(places) + 1:02d}", run, time, "random"))
    return places


def chosen_places(runs, used):
    places = []
    for how, groups in CHOSEN.items():
        for group in groups:
            pool = [run for run in runs if (run["kind"], run["collection"]) == (how, group)]
            pool = [
                run for run in pool if run["piece"] not in used and not run["piece"].endswith(ALREADY_READ)
            ]
            if pool:
                run = max(pool, key=length)
                middle = (run["start"] + min(run["end"], run["start"] + 4)) / 2
                places.append(place(f"C{len(places) + 1:02d}", run, middle, f"longest {how} in {group}"))
                used.add(run["piece"])
    return places


def main():
    runs = [run for piece in survey.pieces(sys.argv[1]) for run in runs_of(piece)]
    drawn = random_places(runs, random.Random(20261208))
    chosen = chosen_places(runs, {place["piece"] for place in drawn})
    json.dump(drawn + chosen, sys.stdout, indent=1)


main()
