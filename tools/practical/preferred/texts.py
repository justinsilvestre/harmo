"""Writes what each judge reads: the notes around each place, and the readings to judge, in an order of their own.

usage (from the repository root):
  python3 tools/practical/preferred/texts.py HARMO PLACES.json OUT_DIR SEED BATCHES

HARMO is a build of harmo, whose `notes` command gives the notes. For each of two judges a place, OUT_DIR gets a folder
with a file for each place, one list of names for each batch and, in key.json, the reading that each letter stands for.
The judges see neither the piece's name nor the experts' labels nor how many readings a place offers.
"""

import json
import pathlib
import random
import re
import subprocess
import sys

sys.path.insert(0, "tools/inspection")
from score_notes import score_root

BEFORE, AFTER = 32.0, 24.0
SLICE = re.compile(r"^m(\S+)\s+(\S+)\s+([\d.]+) len (\S+)\s+level \d\s*(.*)$")
STEPS = "FCGDAEB"
# Each chord's members, as steps along the line of fifths from its root, which also give the spelling.
MEMBERS = {
    "Major": (0, 4, 1),
    "Minor": (0, -3, 1),
    "Diminished": (0, -3, -6),
    "Augmented": (0, 4, 8),
    "DominantSeventh": (0, 4, 1, -2),
    "MinorSeventh": (0, -3, 1, -2),
    "MajorSeventh": (0, 4, 1, 5),
    "DiminishedSeventh": (0, -3, -6, -9),
    "HalfDiminishedSeventh": (0, -3, -6, -2),
    "MinorMajorSeventh": (0, -3, 1, 5),
}
# The members of the augmented sixths, as steps along the line of fifths from the tonic, in the order of their inversions.
SIXTHS = {"ItalianSixth": (6, -4, 0), "GermanSixth": (6, -4, 0, -3), "FrenchSixth": (2, 6, -4, 0)}
SHARPS = {n: f"{abs(n)} {'sharp' if n > 0 else 'flat'}{'s' if abs(n) > 1 else ''}" for n in range(-7, 8) if n}


def spelled(fifths):
    """Returns the name of a note by its place on the line of fifths, where F is -1."""
    octave, step = divmod(fifths + 1, 7)
    return STEPS[step] + ("#" * octave if octave > 0 else "b" * -octave)


def tonic_of(key):
    return STEPS.index(key[0].upper()) - 1 + 7 * (key.count("#") - key[1:].count("b"))


def notes_of(reading):
    """Returns the notes of a reading's chord, lowest first from its root, and the note in its bass."""
    around = tonic_of(reading["applied_to"] or reading["label"].split(":")[0])
    if reading["quality"] in SIXTHS:
        notes = [spelled(around + step) for step in SIXTHS[reading["quality"]]]
    else:
        root = min(
            (f for f in range(-15, 21) if f * 7 % 12 == reading["root"]), key=lambda f: abs(f - around - 0.5)
        )
        notes = [spelled(root + step) for step in MEMBERS[reading["quality"]]]
    return notes, notes[reading["inversion"]]


def described(reading):
    key, numeral = reading["label"].split(": ")
    name = key[0].upper() + key[1:].replace("b", "-flat").replace("#", "-sharp")
    notes, bass = notes_of(reading)
    return f"{numeral} in {name} {'major' if key[0].isupper() else 'minor'} (chord {' '.join(notes)}, bass {bass})"


def signs(score):
    """Returns, for each measure number of the score, the key and time signature in force, as the lowest part has them."""
    fifths, metre, found = 0, "", {}
    for measure in score_root(score).findall("part")[-1].findall("measure"):
        for attributes in measure.findall("attributes"):
            fifths = int(attributes.findtext("key/fifths") or fifths)
            if attributes.find("time/beats") is not None:
                metre = f"{attributes.findtext('time/beats')}/{attributes.findtext('time/beat-type')}"
        found.setdefault(measure.get("number"), (SHARPS.get(fifths, "no sharps or flats"), metre))
    return found


def music(harmo, score, time):
    """Returns the measure of the moment and the lines that give the notes from BEFORE it to AFTER it."""
    text = subprocess.run(
        [harmo, "notes", score, "start", "end"], check=True, capture_output=True, text=True
    ).stdout
    lines, at = [], None
    for match in filter(None, map(SLICE.match, text.splitlines())):
        measure, beat, start, length, notes = match.groups()
        if not time - BEFORE <= float(start) < time + AFTER:
            continue
        struck = " ".join(note[:-1] for note in notes.split() if note.endswith("*"))
        held = " ".join(note for note in notes.split() if not note.endswith("*"))
        sounding = f"{struck} [{held}]" if held else struck
        line = f"  m{measure} beat {round(float(beat), 2):g}, lasting {round(float(length), 2):g}: {sounding or '(silence)'}"
        since = time - float(start)
        if -0.01 < since < float(length) - 0.01:
            into = f", {round(since, 2):g} quarter notes into this" if since > 0.13 else ""
            at, line = measure, f"{line}   <== THE MOMENT{into}"
        lines.append(line)
    if at is None:
        raise ValueError(f"no slice at {time} in {score}")
    return at, lines


def main():
    harmo, places = sys.argv[1], json.loads(pathlib.Path(sys.argv[2]).read_text())
    out, rng, batches = pathlib.Path(sys.argv[3]), random.Random(int(sys.argv[4])), int(sys.argv[5])
    scores = {
        p["id"]: f"data/{p['score']}" for p in json.loads(pathlib.Path("data/manifest.json").read_text())
    }
    shown = {place["name"]: music(harmo, scores[place["piece"]], place["time"]) for place in places}
    for judge in ("1", "2"):
        folder, letters = out / judge, {}
        folder.mkdir(parents=True, exist_ok=True)
        for place in places:
            measure, lines = shown[place["name"]]
            sharps, metre = signs(scores[place["piece"]]).get(measure, ("not known", "not known"))
            readings = rng.sample(place["readings"], len(place["readings"]))
            letters[place["name"]] = {"abcdefghij"[i]: reading["label"] for i, reading in enumerate(readings)}
            listed = [f"  {'abcdefghij'[i]}. {described(reading)}" for i, reading in enumerate(readings)]
            head = f"{place['name']}: measure {measure}. Key signature: {sharps}. Time signature: {metre}."
            text = [head, "", "Notes:", *lines, "", "Readings of the moment, in random order:", *listed]
            (folder / f"{place['name']}.txt").write_text("\n".join(text) + "\n")
        names = rng.sample(list(letters), len(letters))
        for batch in range(batches):
            (folder / f"batch-{batch + 1:02d}.txt").write_text("\n".join(names[batch::batches]) + "\n")
        (out / f"key-{judge}.json").write_text(json.dumps(letters, indent=1) + "\n")


if __name__ == "__main__":
    main()
