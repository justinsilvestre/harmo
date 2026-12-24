"""Round 66: as round 65's texts.py, except that a whole reading to judge, written as "F: V2/V", is named as its
Roman numeral in its key.

Writes each place of the sample as text for a judge, blind: the experts' labels up to the moment, and the notes
from 8 quarter notes before the moment to the judging point, 8 quarter notes after it, which is the music the
listener has heard when the bench judges the offers for the moment. It adds the experts' labels at the moment and the
key or chord to judge, with nothing of the engine's view or the bench's verdict.

As in round 64 (tools/practical/r64/texts.py), the experts' labels after the moment are left out: they analyse music
that the listener hears after the moment, and the judge reads that music from the notes.

usage: python3 tools/practical/r66/texts.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import json
import pathlib
import re
import subprocess
import sys

BEFORE, AFTER = 8.0, 8.0
ROW = re.compile(r"^m\S+\s+([\d.]+)\s+(\S+ \S+)")
ONSET = re.compile(r"^\s+m(\S+) ([\d.]+):")
QUALITIES = {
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
POSITIONS = {
    "": "root position",
    "6": "first inversion",
    "64": "second inversion",
    "7": "root position",
    "65": "first inversion",
    "43": "second inversion",
    "42": "third inversion",
}


def key_name(key):
    tonic = key[0].upper() + key[1:].replace("b", "-flat").replace("#", "-sharp")
    return f"{key} ({tonic} {'major' if key[0].isupper() else 'minor'})"


def chord_name(chord):
    if ": " in chord:
        key, numeral = chord.split(": ")
        return f"{numeral} in {key_name(key)}, as a Roman numeral"
    root, quality, *figure = chord.split()
    figure = figure[0] if figure else ""
    spelled = root.replace("b", "-flat").replace("#", "-sharp") if len(root) > 1 else root
    return f"{chord} ({spelled} {QUALITIES.get(quality, quality)}, {POSITIONS.get(figure, figure)})"


def labels_at(lines, time):
    """Returns the label of each expert at the moment: the last row of the expert's block that begins by then."""
    labels, current = [], None
    for line in lines:
        if line.startswith("--- "):
            if current:
                labels.append(current)
            current = None
        elif (row := ROW.match(line)) and float(row.group(1)) <= time:
            current = row.group(2)
    return labels + [current] if current else labels


def measure_at(lines, time):
    """Returns the measure of the last onset by the moment."""
    onsets = [match for line in lines if (match := ONSET.match(line)) and float(match.group(2)) <= time]
    return onsets[-1].group(1) if onsets else "?"


def marked(lines, time):
    """Marks the first onset at or after the moment, and the last onset heard, at the judging point."""
    out, moment_marked = [], False
    onsets = [i for i, line in enumerate(lines) if ONSET.match(line)]
    for i, line in enumerate(lines):
        match = ONSET.match(line)
        if match and not moment_marked and float(match.group(2)) >= time - 1e-6:
            line += "   <== the moment"
            moment_marked = True
        elif onsets and i == onsets[-1]:
            line += "   (last onset heard by the judging point)"
        out.append(line)
    return out


def main():
    sample = json.loads(pathlib.Path(sys.argv[1]).read_text())
    work, texts = sys.argv[2], pathlib.Path(sys.argv[3])
    texts.mkdir(parents=True, exist_ok=True)
    places = []
    for place in sample:
        command = [
            "python3",
            "tools/inspection/place.py",
            "--no-engine",
            work,
            place["piece"],
            str(place["time"]),
            str(BEFORE),
            str(AFTER),
        ]
        view = subprocess.run(command, check=True, capture_output=True, text=True).stdout
        # An expert's label that begins after the moment analyses music heard after it, which the notes show.
        kept = [
            line
            for line in view.splitlines()
            if not (ROW.match(line) and float(ROW.match(line).group(1)) > place["time"])
        ]
        measure, experts = measure_at(kept, place["time"]), labels_at(kept, place["time"])
        is_chord = place["layer"] == "chord"
        time = round(place["time"], 3)
        judged = chord_name(place["judged"]) if is_chord else key_name(place["judged"])
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {time:g} (quarter notes from the start)\n"
            f"judging point: time {time + AFTER:g} (8 quarter notes after the moment), where the notes stop\n"
            f"expert label(s) at this moment: {' | '.join(experts)}\n"
            f"{'chord' if is_chord else 'key'} to judge: {judged}\n\n"
        )
        (texts / f"{place['name']}.txt").write_text(head + "\n".join(marked(kept, place["time"])) + "\n")
        places.append(
            {
                "name": place["name"],
                "piece": place["piece"],
                "time": time,
                "measure": measure,
                "judging_point": time + AFTER,
                "experts": experts,
                ("chord" if is_chord else "key"): judged,
            }
        )
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(len(places), "places")


if __name__ == "__main__":
    main()
