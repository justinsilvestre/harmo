"""Draws a blind sample of the unsettled readings the search offers whose options the bench would
have judged differently apart: at least one option acceptable (right, written differently or defensible) and at
least one poor (against a tendency or unexplained). Since 12ab4b5d the bench counts such a reading once, with the
verdict of its best option; the sample checks that counting, not the engine.

The readings come from the offer sources a bench run writes with HARMO_OFFER_SOURCES (one file per piece; the last
column ends with the place of the reading each label is an option of). Labels at one frame sharing a place are one
reading. Each reading is drawn, as tools/practical/listener/draw.py draws, one piece per collection in turn and
weighted by the frames over which the same options are offered at the same slice.

Each place is written as the learner sees it: the key, what the notes have shown (the members heard over the bass;
where they state no chord, only that) and the options, each a chord with its numeral.

usage (from the repository root):
  python3 tools/practical/listener/ch6/draw_unsettled.py SOURCES_DIR OUT.json SEED [COUNT]
"""

import collections
import json
import os
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
from draw import draw_more

LETTERS = "CDEFGAB"
NATURAL = [0, 2, 4, 5, 7, 9, 11]
VERDICTS = {"r": "right", "w": "written differently", "d": "defensible", "t": "tendency", "u": "unexplained"}
# Semitones and letter steps above the root of each member, root first.
QUALITIES = {
    "M": ((0, 0), (4, 2), (7, 4)),
    "m": ((0, 0), (3, 2), (7, 4)),
    "d": ((0, 0), (3, 2), (6, 4)),
    "a": ((0, 0), (4, 2), (8, 4)),
    "Mm7": ((0, 0), (4, 2), (7, 4), (10, 6)),
    "mm7": ((0, 0), (3, 2), (7, 4), (10, 6)),
    "MM7": ((0, 0), (4, 2), (7, 4), (11, 6)),
    "dd7": ((0, 0), (3, 2), (6, 4), (9, 6)),
    "dm7": ((0, 0), (3, 2), (6, 4), (10, 6)),
    "mM7": ((0, 0), (3, 2), (7, 4), (11, 6)),
    # Augmented sixths from the root the engine names them by, as stacked thirds: in A minor It+6 on D#
    # (D#-F-A), Fr+6 on B (B-D#-F-A), Ger+6 on D# (D#-F-A-C).
    "It+6": ((0, 0), (2, 2), (6, 4)),
    "Fr+6": ((0, 0), (4, 2), (6, 4), (10, 6)),
    "Ger+6": ((0, 0), (2, 2), (6, 4), (9, 6)),
}
NAMES = {
    "M": "major triad",
    "m": "minor triad",
    "d": "diminished triad",
    "a": "augmented triad",
    "Mm7": "dominant seventh",
    "mm7": "minor seventh",
    "MM7": "major seventh",
    "dd7": "diminished seventh",
    "dm7": "half-diminished seventh",
    "mM7": "minor-major seventh",
    "It+6": "Italian sixth",
    "Fr+6": "French sixth",
    "Ger+6": "German sixth",
}
# The triad each seventh chord is built on, to tell "triad or seventh" from a quality left open.
THIRDS = {"Mm7": "M", "MM7": "M", "mm7": "m", "mM7": "m", "dd7": "d", "dm7": "d"}
POSITIONS = ["root position", "first inversion", "second inversion", "third inversion"]


def pc_of(name):
    return (NATURAL[LETTERS.index(name[0])] + name.count("#") - name.count("b")) % 12


def spelled(root, quality):
    """Returns the members of a chord, spelled, root (or for an augmented sixth its bass) first."""
    letter, pc = LETTERS.index(root[0]), pc_of(root)
    out = []
    for semis, steps in QUALITIES[quality]:
        name = LETTERS[(letter + steps) % 7]
        diff = (pc + semis - NATURAL[LETTERS.index(name)]) % 12
        diff = diff - 12 if diff > 6 else diff
        out.append(name + ("#" * diff if diff > 0 else "b" * -diff))
    return out


def pretty(note):
    return note.replace("#", "-sharp").replace("b", "-flat") if len(note) > 1 else note


def key_name(key):
    tonic = pretty(key[0].upper() + key[1:])
    return f"{tonic} {'major' if key[0].isupper() else 'minor'}"


def option(label):
    """Returns (key, numeral, root, quality, inversion, members, bass) of a label as the sources write it."""
    shown, exact = label.split("|")
    key, numeral = shown.split(": ")
    _, root, quality, inversion = exact.split(" ")
    members = spelled(root, quality)
    inversion = int(inversion)
    bass = members[inversion]
    return key, numeral, root, quality, inversion, members, bass


def option_text(label):
    _key, numeral, root, quality, inversion, members, bass = option(label)
    where = f"{pretty(bass)} in the bass" if quality.endswith("+6") else POSITIONS[inversion]
    return f"{numeral}: {pretty(root)} {NAMES[quality]}, {where} ({'-'.join(members)})"


def heard_names(mask, options):
    """Spells the pitch classes of `mask` as the options spell them."""
    spelling = {}
    for label in options:
        for note in option(label)[5]:
            spelling.setdefault(pc_of(note), note)
    return [
        pretty(spelling.get(pc, LETTERS[NATURAL.index(pc)] if pc in NATURAL else f"pc{pc}"))
        for pc in range(12)
        if mask >> pc & 1
    ]


def written(group):
    labels, kind = group["labels"], group["kinds"][0].split(":")
    key = option(labels[0])[0]
    lines = [f"In {key_name(key)} ({key}).", ""]
    if kind[0] == "Implied":
        lines.append(
            f"The notes here state no full chord. The harmony they imply is not yet clear; it could be any "
            f"of these {len(labels)} chords:"
        )
    else:
        basses = {option(label)[6] for label in labels}
        roots = {option(label)[2] for label in labels}
        qualities = {THIRDS.get(option(label)[3], option(label)[3]) for label in labels}
        notes = heard_names(int(kind[1], 16), labels)
        heard = f"{notes[0]} has" if len(notes) == 1 else f"{', '.join(notes[:-1])} and {notes[-1]} have"
        bass = " or ".join(pretty(b) for b in sorted(basses))
        what = f"a chord on {pretty(next(iter(roots)))}" if len(roots) == 1 else "its root not yet clear"
        if len(roots) == 1 and len({option(label)[3] for label in labels}) > 1:
            what += (
                ", triad or seventh not yet clear" if len(qualities) == 1 else ", its quality not yet clear"
            )
        lines.append(
            f"So far {heard} sounded over {bass} in the bass: {what}. It could be any of "
            f"these {len(labels)} chords:"
        )
    lines += [f"  - {option_text(label)}" for label in labels]
    return "\n".join(lines)


def groups_of(sources):
    spans = {}
    for f in sorted(os.listdir(sources)):
        if f.endswith(".layer.tsv"):
            continue
        piece = f[:-4]
        per = collections.defaultdict(list)
        for line in pathlib.Path(os.path.join(sources, f)).read_text().splitlines():
            x = line.rstrip("\n").split("\t")
            per[int(x[0])].append(x)
        for frame, rows in sorted(per.items()):
            places = collections.defaultdict(list)
            for x in rows:
                places[x[9].split(":")[3]].append(x)
            for g in places.values():
                acceptable = [r[5][0] in "rwd" for r in g]
                if len(g) < 2 or all(acceptable) or not any(acceptable):
                    continue
                ident = (piece, int(g[0][1]), tuple(r[3] for r in g))
                span = spans.setdefault(
                    ident,
                    {
                        "piece": piece,
                        "first_frame": frame,
                        "frames": 0,
                        "labels": [r[3] for r in g],
                        "letters": [r[5] for r in g],
                        "kinds": [r[9] for r in g],
                    },
                )
                span["frames"] += 1
    return list(spans.values())


def main():
    sources, out, seed = sys.argv[1], sys.argv[2], int(sys.argv[3])
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 16
    manifest = json.loads(pathlib.Path("data/manifest.json").read_text())
    pieces = manifest["pieces"] if isinstance(manifest, dict) else manifest
    collection = {p["id"]: next((s for s in p["sets"] if s.startswith("tune-")), None) for p in pieces}
    groups = groups_of(sources)
    print(
        len(groups),
        "readings with an acceptable and a poor option, in",
        len({g["piece"] for g in groups}),
        "pieces over",
        sum(g["frames"] for g in groups),
        "frames",
    )
    for g in groups:
        g["time"] = g["first_frame"] / 8
        g["judged"] = written(g)
        g["verdict"] = VERDICTS[min((l[0] for l in g["letters"]), key="rwdtu".index)]
        g["options"] = [
            f"{label.split('|')[0]} {letters}" for label, letters in zip(g["labels"], g["letters"])
        ]
        g["kind"] = g["kinds"][0].split(":")[0]
        g["layer"] = "unsettled"
    sample = draw_more(groups, collection, random.Random(seed), count)
    for index, place in enumerate(sample, 1):
        place["name"] = f"U{index:03d}"
        place["side"] = "grouped"
        for k in ("kinds",):
            place.pop(k)
    pathlib.Path(out).write_text(json.dumps(sample, indent=1, ensure_ascii=False) + "\n")
    print(len(sample), "places")


if __name__ == "__main__":
    main()
