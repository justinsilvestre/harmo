"""Draws a blind sample of the readings that one change to the search adds and drops, from the places
where its condition fires alone (docs/measures.md, "Samples of a change"). A condition on which chords enter
(`entry_*`) acts on no key, so its readings are drawn whatever key they are named in.

The places come from a run with `HARMO_LISTENER_FIRES` set (crates/harmo/src/engine/search/listener/fires.rs), one
piece at a time, each line prefixed with the piece: `PIECE FIRE KIND START AT KEY`. A reading is drawn from a place
where it is offered at the moment the condition fired, AT (for a chord named anew, any moment from where the chord
began, START, to AT), and is about the key the condition acted on: named in that key, or applied to it, as "C: V/V"
is about G. A condition on the chord in whatever key it is named, such as "line_rest", prints no key (`-`), and every
reading added or dropped at the moment it fired is drawn. A condition that rules a chord out (`CHORDED`) names the
chord in place of a key, and the readings drawn are tied to it (`ties`). The readings offered elsewhere, or about other keys, are
knock-on effects of the states held earlier, and are left out.

As tools/practical/listener/draw.py otherwise: the compare file is `harmo compare-runs ALTERNATIVE.json CHANGE.json
--json`; "added" are the readings offered with the change and not with its alternative, "dropped" the other way
round; each side is drawn across collections and pieces, weighted by frames, with a fixed seed.

usage (from the repository root):
  python3 tools/practical/listener/draw_fires.py COMPARE.jsonl FIRES OUT.json SEED KIND[,KIND...] [COUNT_PER_SIDE]

It prints how many places each kind fires at, in how many pieces, and at how many a reading is drawable.
"""

import collections
import json
import pathlib
import random
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from draw import VERDICTS, draw_more

LETTERS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
SCALES = {"major": [0, 2, 4, 5, 7, 9, 11], "minor": [0, 2, 3, 5, 7, 8, 10]}
ROMAN = {"I": 1, "II": 2, "III": 3, "IV": 4, "V": 5, "VI": 6, "VII": 7}
TARGET = re.compile(r"^([b#]*)([IViv]+)")
SIX_FOUR_SPAN = 12.0
# The kinds that act on the chord in whatever key it is named: every reading added or dropped where they fire is drawn.
# The kinds whose effect runs on after the place: clearing the settled keys at a restart changes what the opening
# reading admits from there on, so every reading added or dropped from the place to the piece's end is drawn.
ONWARD = {"settled_cleared"}
KEYLESS = {
    "line_rest",
    "unanswered",
    "ninth",
    "altered",
    "pedal_rest",
    "settled_cleared",
    "group_after_rest",
    "resolve_in_chord",
    "resolve_figure",
    "resolve_run",
}
# The kinds that rule a chord out, whose places name the chord as the pitch classes of its root and third,
# `ROOT:THIRD`, in place of a key. A reading dropped there is drawn where its root is the chord's root and it is a
# seventh chord, the chord ruled out, in whatever key it is named; a reading added there, where its root is the
# chord's root or third, the root of a triad the chord contains.
CHORDED = {"seventh_stated"}
SEVENTH = re.compile(r"(7|65|43|42|2)$")


def key_of(name):
    """Returns a key name such as "Eb" or "c#" as (pitch class, mode)."""
    pc = LETTERS[name[0].upper()] + name[1:].count("#") - name[1:].count("b") - name[1:].count("-")
    return pc % 12, "major" if name[0].isupper() else "minor"


def tonicized(key, target):
    """Returns the key an applied numeral's target such as "V" or "bVI" names within `key`, or None."""
    match = TARGET.match(target)
    if not match or match.group(2).upper() not in ROMAN:
        return None
    shift = match.group(1).count("#") - match.group(1).count("b")
    pc = key[0] + SCALES[key[1]][ROMAN[match.group(2).upper()] - 1] + shift
    return pc % 12, "major" if match.group(2).isupper() else "minor"


def keys_named(label):
    """Returns the keys a label is about: the key it is named in and, for an applied chord, the key it points to."""
    name, numeral = label.split(": ", 1)
    keys = [key_of(name)]
    for target in reversed(numeral.split("/")[1:]):
        local = tonicized(keys[-1], target)
        if local is None:
            break
        keys.append(local)
    return keys


def root_of(label):
    """Returns the pitch class of the root a label such as "C: vi65" or "g: V7/IV" names, or None."""
    name, numeral = label.split(": ", 1)
    key = key_of(name)
    parts = numeral.split("/")
    for target in reversed(parts[1:]):
        key = tonicized(key, target)
        if key is None:
            return None
    match = TARGET.match(parts[0])
    if not match or match.group(2).upper() not in ROMAN:
        return None
    degree = ROMAN[match.group(2).upper()]
    shift = match.group(1).count("#") - match.group(1).count("b")
    raised = key[1] == "minor" and degree == 7 and match.group(2).islower()
    return (key[0] + SCALES[key[1]][degree - 1] + shift + raised) % 12


def ties(place, label, side):
    """Reports whether a reading added or dropped at a place is about what the condition acted on there."""
    if place[3] not in CHORDED:
        return place[2] is None or place[2] in keys_named(label)
    root, third = place[2]
    numeral = label.split(": ", 1)[1].split("/")[0]
    if side == "dropped":
        return root_of(label) == root and SEVENTH.search(numeral) is not None
    return root_of(label) in (root, third)


def places_of(path, kinds):
    """Returns, by piece, each place fired by one of the kinds: (first moment, last moment, key, kind).

    The kind "six_four_lapse" is a lapse of a local tonic that a tonic six-four brought in: a "lapse" of a key within
    SIX_FOUR_SPAN quarter notes after a "six_four_sign" of the same key, the place where the six-four's stage differs
    from what the alternative of decision 19 gives. Such a lapse is not counted among decision 17's lapses."""
    places, signs = collections.defaultdict(set), collections.defaultdict(list)
    lines = [line.split() for line in pathlib.Path(path).read_text().splitlines()]
    for piece, _, kind, start, at, key in lines:
        if kind == "six_four_sign":
            signs[(piece, key)].append(float(at))
    for piece, _, kind, start, at, key in lines:
        if kind == "lapse" and any(0 < float(at) - t <= SIX_FOUR_SPAN for t in signs[(piece, key)]):
            kind = "six_four_lapse"
        if kind in kinds and (key != "-" or kind in KEYLESS or kind.startswith("entry_")):
            first = float(start) if kind == "named_anew" else float(at)
            last = float("inf") if kind in ONWARD else float(at)
            about = (
                tuple(map(int, key.split(":"))) if kind in CHORDED else None if key == "-" else key_of(key)
            )
            places[piece].add((first, last, about, kind))
    return places


def rows_of(compare, places):
    """Returns the added and dropped readings at the places, each as draw.py's rows, at the moment it falls on."""
    added, dropped, seen, drawable = [], [], set(), collections.defaultdict(set)
    for line in pathlib.Path(compare).read_text().splitlines():
        row = json.loads(line)
        if "piece" not in row or (row["piece"], row["first_frame"]) in seen:
            continue
        seen.add((row["piece"], row["first_frame"]))
        start, end = row["first_frame"] / 8, (row["first_frame"] + row["frames"]) / 8
        labels = {side: [r.rsplit(" ", 1) for r in row[side]] for side in ("before", "after")}
        for side, other, out in (("after", "before", added), ("before", "after", dropped)):
            others = {label for label, _ in labels[other]}
            for label, letters in labels[side]:
                if label in others:
                    continue
                side_name = "added" if out is added else "dropped"
                hits = [
                    p
                    for p in places.get(row["piece"], ())
                    if p[0] < end and start <= p[1] and ties(p, label, side_name)
                ]
                if not hits:
                    continue
                for place in hits:
                    drawable[place[3]].add((row["piece"], place[1]))
                moment = max(start, min(p[0] for p in hits))
                frame = round(moment * 8)
                out.append(
                    {
                        "piece": row["piece"],
                        "place": row["place"],
                        "time": frame / 8,
                        "first_frame": frame,
                        "frames": max(1, row["first_frame"] + row["frames"] - frame),
                        "first": labels[side][0][0],
                        "judged": label,
                        "verdict": VERDICTS[letters[0]],
                        "layer": "chord",
                        "kinds": sorted({p[3] for p in hits}),
                    }
                )
    return added, dropped, drawable


def main():
    compare, fires, out, seed, kinds = sys.argv[1:6]
    count = int(sys.argv[6]) if len(sys.argv) > 6 else 16
    kinds = kinds.split(",")
    places = places_of(fires, kinds)
    added, dropped, drawable = rows_of(compare, places)
    for kind in kinds:
        fired = {(piece, p[1]) for piece, ps in places.items() for p in ps if p[3] == kind}
        print(
            f"{kind}: fires at {len(fired)} places in {len({p for p, _ in fired})} pieces; "
            f"a reading added or dropped about its key at {len(drawable[kind])}"
        )
    for name, rows in (("added", added), ("dropped", dropped)):
        print(
            f"{name}: {len(rows)} readings in {len({r['piece'] for r in rows})} pieces "
            f"over {sum(r['frames'] for r in rows)} frames"
        )
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    pieces = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in pieces}
    rng = random.Random(int(seed))
    sample = [{**r, "side": "added"} for r in draw_more(added, collection, rng, count)]
    sample += [{**r, "side": "dropped"} for r in draw_more(dropped, collection, rng, count)]
    rng.shuffle(sample)
    for index, place in enumerate(sample, 1):
        place["name"] = f"C{index:03d}"
    pathlib.Path(out).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


if __name__ == "__main__":
    main()
