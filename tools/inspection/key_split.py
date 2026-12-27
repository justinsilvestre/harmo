"""Splits the music of `tune` that the main line has in another key than the main analysis.

usage: uv run tools/inspection/key_split.py WORK_DIR

It prints three things, each as a share of the labelled music:
- the kinds of key difference: whether the chord (root, quality and inversion) is the same, and
  if so whether the keys share a tonic, whether the expert has the key ranked first within eight
  quarter notes, or whether one side writes the chord as an applied chord;
  each kind is split by whether the expert's key is among the keys offered by layer
  on the span of `harmo analyze --json` that covers it;
- how often the key is right in the key areas of the main line, by their length and by whether
  the main line labels any chord in them as the tonic;
- the pieces whose last chord the expert reads as a tonic in a key the main line does not end in.
"""

import collections
import re
import sys

import corpus

NEAR = 8.0
TONIC = re.compile(r"^[Ii](6|7|65|\+)?$")


def kind_of_difference(rows, at):
    """Names how the key ranked first differs from the expert's on one row."""
    expert, engine = rows[at]["expert"], rows[at]["engine"]
    if expert["chord"] != engine["chord"]:
        return "the chord differs too"
    if expert["key"].lower() == engine["key"].lower():
        return "same chord: the same tonic in the other mode"
    near = (row for row in rows if abs(row["time"] - rows[at]["time"]) <= NEAR)
    if any(row["expert"]["key"] == engine["key"] for row in near):
        return f"same chord: the expert has the key ranked first within {NEAR:g} quarter notes"
    if "/" in expert["figure"] or "/" in engine["figure"]:
        return "same chord: one side writes it as an applied chord"
    return "same chord: another key, not near"


def key_areas(rows):
    """Returns the stretches the reading ranked first has in one key: (length, length with the key right, tonic sounds)."""
    areas = []
    for row in rows:
        if not areas or areas[-1]["key"] != row["engine"]["key"]:
            areas.append({"key": row["engine"]["key"], "length": 0.0, "right": 0.0, "tonic": False})
        area = areas[-1]
        area["length"] += row["length"]
        area["right"] += row["length"] if row["expert"]["key"] == area["key"] else 0.0
        area["tonic"] |= bool(TONIC.match(row["engine"]["figure"]))
    return areas


def is_key_offered(spans, row):
    """Reports whether the expert's key on a row is among the keys offered by layer on the span that covers it."""
    span = corpus.span_at(spans, row["time"])
    return bool(span) and row["expert"]["key"] in {key["key"] for key in span["offered"]["keys"]}


def length_class(length):
    return "under 4 quarter notes" if length < 4 else "4 to 16" if length < 16 else "16 or more"


def main():
    work = sys.argv[1]
    kinds, areas, endings = collections.Counter(), collections.defaultdict(lambda: [0.0, 0.0, 0]), []
    music = 0.0
    pieces = corpus.manifest()
    for pid in corpus.tune_pieces(pieces):
        rows = corpus.labelled_rows(work, pid)
        spans = corpus.segments(work, pid, pieces) if rows else []
        music += sum(row["length"] for row in rows)
        for at, row in enumerate(rows):
            if row["expert"]["key"] != row["engine"]["key"]:
                kinds[kind_of_difference(rows, at), is_key_offered(spans, row)] += row["length"]
        for area in key_areas(rows):
            cell = areas[length_class(area["length"]), area["tonic"]]
            cell[0] += area["length"]
            cell[1] += area["right"]
            cell[2] += 1
        last = rows[-1] if rows else None
        if last and TONIC.match(last["expert"]["figure"]) and last["expert"]["key"] != last["engine"]["key"]:
            endings.append(f"{pid}: {corpus.label(last['expert'])} | {corpus.label(last['engine'])}")
    share = lambda length: f"{100 * length / music:5.2f}%"
    print(f"in another key than the expert: {share(sum(kinds.values()))} of {music:.0f} quarter notes")
    offered = sum(length for (_, found), length in kinds.items() if found)
    print(f"  of which the expert's key is offered by layer: {share(offered)}")
    for (kind, found), length in kinds.most_common():
        print(f"  {share(length)} {kind}; the expert's key {'offered' if found else 'not offered'}")
    print("key areas of the main line:")
    for (length, tonic), (total, right, count) in sorted(areas.items()):
        sounds = "its tonic sounds" if tonic else "no tonic chord"
        print(
            f"  {length:22s} {sounds:16s} {count:5d} areas, {share(total)} of the music, key right in {100 * right / total:4.1f}%"
        )
    print(
        f"pieces whose last chord the expert reads as the tonic of a key the main line does not end in: {len(endings)}"
    )
    for line in endings:
        print(f"  {line}")


main()
