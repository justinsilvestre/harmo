"""As tools/practical/key-let-go/texts.py, except that each text shows the beginning of the piece: its first
OPENING_BARS bars, or all of the music up to the moment where the moment comes soon after them.

usage: python3 tools/practical/opening-key/texts.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import json
import pathlib
import re
import subprocess
import sys

BEFORE, AFTER = 8.0, 24.0
OPENING_BARS = 8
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
    """Marks the onset whose notes sound at the moment, the last at or before it, and the last onset heard, at
    the judging point. Where the moment falls after that onset, the mark gives the moment's time."""
    out = []
    onsets = [i for i, line in enumerate(lines) if ONSET.match(line)]
    at = [i for i in onsets if float(ONSET.match(lines[i]).group(2)) <= time + 1e-6]
    moment = at[-1] if at else (onsets[0] if onsets else None)
    for i, line in enumerate(lines):
        if i == moment:
            struck = float(ONSET.match(line).group(2))
            line += (
                "   <== the moment"
                if abs(struck - time) < 1e-6
                else f"   <== the moment, at time {time:g}, while these notes sound"
            )
        elif onsets and i == onsets[-1]:
            line += "   (last onset heard by the judging point)"
        out.append(line)
    return out


def view_of(work, piece, start, end):
    """Returns the experts' labels and the notes from `start` to `end`, as tools/inspection/place.py prints them."""
    command = ["python3", "tools/inspection/place.py", "--no-engine", work, piece, str(start), "0"]
    command.append(str(end - start))
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout.splitlines()


def opening_end(lines):
    """Returns when the bar after the first OPENING_BARS begins, or infinity where there is none."""
    starts = {}
    for match in filter(None, map(ONSET.match, lines)):
        starts.setdefault(match.group(1), float(match.group(2)))
    times = sorted(starts.values())
    return times[OPENING_BARS] if len(times) > OPENING_BARS else float("inf")


def views(work, piece, time):
    """Returns the stretches of the piece to show: one from the beginning, and another around the moment where the
    two do not meet."""
    end_of_opening = opening_end(view_of(work, piece, 0.0, 100.0))
    if time - BEFORE <= end_of_opening:
        return [], view_of(work, piece, 0.0, time + AFTER)
    opening = view_of(work, piece, 0.0, end_of_opening - 0.01)
    return opening, view_of(work, piece, time - BEFORE, time + AFTER)


def main():
    sample = json.loads(pathlib.Path(sys.argv[1]).read_text())
    work, texts = sys.argv[2], pathlib.Path(sys.argv[3])
    texts.mkdir(parents=True, exist_ok=True)
    places = []
    for place in sample:
        opening, view = views(work, place["piece"], place["time"])
        # An expert's label that begins after the moment analyses music heard after it, which the notes show.
        kept = [
            line for line in view if not (ROW.match(line) and float(ROW.match(line).group(1)) > place["time"])
        ]
        measure, experts = measure_at(kept, place["time"]), labels_at(kept, place["time"])
        is_chord = place["layer"] == "chord"
        time = round(place["time"], 3)
        judged = chord_name(place["judged"]) if is_chord else key_name(place["judged"])
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {time:g} (quarter notes from the start)\n"
            f"judging point: time {time + AFTER:g} (24 quarter notes after the moment), where the notes stop\n"
            f"expert label(s) at this moment: {' | '.join(experts)}\n"
            f"{'chord' if is_chord else 'key'} to judge: {judged}\n\n"
        )
        if opening:
            head += f"THE BEGINNING OF THE PIECE, its first {OPENING_BARS} bars\n" + "\n".join(opening[1:])
            head += "\n\nTHE MUSIC AROUND THE MOMENT\n"
        body = "\n".join(marked(kept[1:], place["time"]))
        (texts / f"{place['name']}.txt").write_text(head + body + "\n")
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


main()
