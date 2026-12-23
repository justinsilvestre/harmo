"""Sorts the misses of figure 4 that `HARMO_SHARED_MISSES=1 harmo bench` prints, by kind.

usage: python3 tools/inspection/shared_misses.py RUN.json MISSES.txt [--examples N]

RUN.json is the bench run saved with the misses, and MISSES.txt its standard error (lines other than `SHAREDMISS`
and `SHAREDMISS_TWO_BARS` are ignored). Pieces absent from RUN.json are skipped. A miss is a frame where two experts give the same whole
reading and no reading offered at the end of the piece is right or written differently.

It prints, in frames and as a share of the misses, the layer missed: the key alone, the chord alone, both, or
neither alone (the key and the chord are each offered, but not together). Then, for the misses whose key is offered
but not the chord, it compares the shared chord with the first reading offered in the shared key (or the first
reading offered, if none is in that key): another inversion of the same chord, the same root with another quality
or seventh, or roots a third, a fifth, a step or a tritone apart. Each class is split by whether the shared chord's
bass is the bass of that reading, of another reading offered, or of none ("other" where either chord has no simple
list of intervals, as augmented sixths). Each class gives its most common pairs of numerals (shared against
offered) and up to N example places (3 by default).

Every count is split into misses lost by the end (offered two bars after the moment, gone at the end of the piece) and
misses not offered at either point. `--settled-lag N` in the bench run compares the end with another delay than two bars.
"""

import argparse
import collections
import json

LETTERS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
INTERVALS = {
    "M": [0, 4, 7],
    "m": [0, 3, 7],
    "d": [0, 3, 6],
    "a": [0, 4, 8],
    "Mm7": [0, 4, 7, 10],
    "mm7": [0, 3, 7, 10],
    "MM7": [0, 4, 7, 11],
    "mM7": [0, 3, 7, 11],
    "dd7": [0, 3, 6, 9],
    "dm7": [0, 3, 6, 10],
}
LAYERS = {("0", "1"): "key alone", ("1", "0"): "chord alone", ("0", "0"): "both", ("1", "1"): "neither alone"}
ROOT_DISTANCES = {0: "same root", 1: "step", 2: "step", 3: "third", 4: "third", 5: "fifth", 6: "tritone"}
RELATIONS = [
    "another inversion",
    "same root, other quality",
    "roots a third apart",
    "roots a fifth apart",
    "roots a step apart",
    "roots a tritone apart",
    "nothing offered",
]
BASSES = ["bass of that reading", "bass of another offered", "bass not offered", "other"]

Miss = collections.namedtuple("Miss", "piece frame place shared key_kept chord_kept")


def main():
    args = parse_arguments()
    with open(args.run) as file:
        offered = {
            p["id"]: frames_offered(p["judged"]["at_end"]["lists"]) for p in json.load(file)["pieces"]
        }
    misses = [m for m in read_misses(args.misses, "SHAREDMISS") if m.piece in offered]
    early = {(m.piece, m.frame) for m in read_misses(args.misses, "SHAREDMISS_TWO_BARS")}

    def timing(miss):
        return "not offered" if (miss.piece, miss.frame) in early else "lost"

    print(f"{len(misses)} frames missed")
    print_counts(
        "layer missed", collections.Counter((LAYERS[m.key_kept, m.chord_kept], m) for m in misses), timing
    )
    chord_misses = [m for m in misses if (m.key_kept, m.chord_kept) == ("1", "0")]
    print_chord_misses(chord_misses, offered, timing, args.examples)


def parse_arguments():
    parser = argparse.ArgumentParser(description="Sorts the misses of figure 4 by kind.")
    parser.add_argument("run")
    parser.add_argument("misses")
    parser.add_argument("--examples", type=int, default=3)
    return parser.parse_args()


def read_misses(path, mark):
    with open(path) as lines:
        rows = [line.rstrip("\n").split("\t") for line in lines if line.startswith(f"{mark}\t")]
    return [Miss(r[1], int(r[2]), r[3], r[4], r[5], r[6]) for r in rows]


def frames_offered(lists):
    """Maps each frame to the readings offered there, in their order."""
    frames = {}
    for run in lists["runs"]:
        span, _, items = run.partition(" ")
        start, count = map(int, span.split("+"))
        readings = [lists["readings"][int(item[:-3])] for item in items.split(",") if item not in ("", "-")]
        for frame in range(start, start + count):
            frames[frame] = readings
    return frames


def parse_reading(reading):
    """Splits "C: ii6|- D m 1" into its key, numeral, root, quality and inversion."""
    head, tail = reading.split("|")
    key, numeral = head.split(": ")
    _, root, quality, inversion = tail.split(" ")
    return key, numeral, root, quality, int(inversion)


def pitch_class(name):
    return (LETTERS[name[0]] + name.count("#") - name.count("b")) % 12


def bass(reading):
    _, _, root, quality, inversion = parse_reading(reading)
    intervals = INTERVALS.get(quality)
    return None if intervals is None else (pitch_class(root) + intervals[inversion]) % 12


def relation(shared, other):
    _, _, root, quality, _ = parse_reading(shared)
    _, _, other_root, other_quality, _ = parse_reading(other)
    distance = (pitch_class(other_root) - pitch_class(root)) % 12
    name = ROOT_DISTANCES[min(distance, 12 - distance)]
    if name == "same root":
        return "another inversion" if quality == other_quality else "same root, other quality"
    return f"roots a {name} apart"


def bass_relation(shared, compared, readings):
    if bass(shared) is None or bass(compared) is None:
        return "other"
    if bass(shared) == bass(compared):
        return "bass of that reading"
    return "bass of another offered" if bass(shared) in map(bass, readings) else "bass not offered"


def compared_reading(shared, readings):
    key = parse_reading(shared)[0]
    return next((r for r in readings if parse_reading(r)[0] == key), readings[0] if readings else None)


def print_chord_misses(misses, offered, timing, examples):
    classes, pairs, places = collections.Counter(), collections.defaultdict(collections.Counter), {}
    for m in misses:
        readings = offered[m.piece].get(m.frame, [])
        compared = compared_reading(m.shared, readings)
        if compared is None:
            classes["nothing offered", m] += 1
            continue
        kind = relation(m.shared, compared)
        bass_kind = bass_relation(m.shared, compared, readings)
        classes[kind, m] += 1
        classes[f"{kind} / {bass_kind}", m] += 1
        pairs[kind][f"{parse_reading(m.shared)[1]} against {parse_reading(compared)[1]}"] += 1
        beat = ".".join(m.place.split(".")[:2])
        places.setdefault(kind, {}).setdefault((m.piece, beat, m.shared), (m.place, readings))
    print_counts("chord alone missed, by the shared chord against the reading offered", classes, timing)
    for kind in RELATIONS:
        if kind in pairs:
            print_class_details(kind, pairs[kind], places[kind], examples)


def print_counts(title, counter, timing):
    """Prints frames per class, ordered by RELATIONS and BASSES where they apply, else by count."""
    totals, splits = collections.Counter(), collections.defaultdict(collections.Counter)
    for (name, miss), count in counter.items():
        totals[name] += count
        splits[name][timing(miss)] += count
    whole = sum(n for name, n in totals.items() if " / " not in name)
    print(f"\n{title} ({whole} frames)")
    for name in sorted(totals, key=lambda n: class_order(n, totals)):
        split = "".join(f", {label} {splits[name][label]}" for label in ("lost", "not offered"))
        indent = "      " if " / " in name else "  "
        label = name.split(" / ")[-1]
        print(
            f"{indent}{label:<{40 - len(indent)}}{totals[name]:>7} {100 * totals[name] / max(whole, 1):5.1f}%{split}"
        )


def class_order(name, totals):
    kind, _, bass_kind = name.partition(" / ")
    rank = RELATIONS.index(kind) if kind in RELATIONS else -totals[name]
    return rank, BASSES.index(bass_kind) if bass_kind else -1


def print_class_details(kind, pairs, places, examples):
    print(f"\n{kind}: " + ", ".join(f"{pair} {n}" for pair, n in pairs.most_common(6)))
    for (piece, _, shared), (place, readings) in list(places.items())[:examples]:
        print(f"    {piece} {place}: {shared}  offered {' ; '.join(readings) or '-'}")


if __name__ == "__main__":
    main()
