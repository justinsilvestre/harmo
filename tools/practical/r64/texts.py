"""Writes each place of the sample as text for a judge, blind: the experts' labels and the notes up to half a beat
after the moment, the experts' labels at the moment and the key to judge, with nothing of the engine's view or the
bench's verdict.

The experts' labels and the measure named as those of the moment are read at the moment itself. The draw takes a
frame within a run of frames, and the sample's `experts` and `place` are those of the run's first frame, which round
63's texts, and the first sample of round 64 (`causal/`), named instead.

usage: python3 tools/practical/r64/texts.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import json
import pathlib
import re
import subprocess
import sys

BEFORE, AFTER = 8.0, 0.5
ROW = re.compile(r"^m\S+\s+([\d.]+)\s+(\S+ \S+)")
ONSET = re.compile(r"^\s+m(\S+) ([\d.]+):")


def key_name(key):
    tonic = key[0].upper() + key[1:].replace("b", "-flat").replace("#", "-sharp")
    return f"{key} ({tonic} {'major' if key[0].isupper() else 'minor'})"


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
        # An expert's label that begins after the moment has not been heard yet.
        kept = [
            line
            for line in view.splitlines()
            if not (ROW.match(line) and float(ROW.match(line).group(1)) > place["time"])
        ]
        measure, experts = measure_at(kept, place["time"]), labels_at(kept, place["time"])
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {place['time']} (quarter notes from the start)\n"
            f"expert label(s) at this moment: {' | '.join(experts)}\n"
            f"key to judge: {key_name(place['key'])}\n\n"
        )
        (texts / f"{place['name']}.txt").write_text(head + "\n".join(kept) + "\n")
        places.append(
            {
                "name": place["name"],
                "piece": place["piece"],
                "time": place["time"],
                "measure": measure,
                "experts": experts,
                "key": key_name(place["key"]),
            }
        )
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(len(places), "places")


main()
