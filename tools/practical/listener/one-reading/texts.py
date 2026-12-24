"""Writes each reading of the sample as text for a judge, blind, as tools/practical/r66/texts.py does for a chord: the
experts' labels up to the moment and the notes from 8 quarter notes before the moment to the judging point, 8 quarter
notes after it. The reading is shown as a learner would see it: one reading with the question it leaves open, and
each answer it offers as a Roman numeral in its key, in the order offered. Nothing of the engine's view, the bench's
verdicts or which answers counted before is shown.

usage: python3 tools/practical/listener/one-reading/texts.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import json
import pathlib
import re
import subprocess
import sys

BEFORE, AFTER = 8.0, 8.0
ROW = re.compile(r"^m\S+\s+([\d.]+)\s+(\S+ \S+)")
ONSET = re.compile(r"^\s+m(\S+) ([\d.]+):")


def key_name(key):
    tonic = key[0].upper() + key[1:].replace("b", "-flat").replace("#", "-sharp")
    return f"{key} ({tonic} {'major' if key[0].isupper() else 'minor'})"


def answer_name(label):
    key, numeral = label.split(": ")
    return f"{numeral} in {key_name(key)}"


def labels_at(lines, time):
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
    onsets = [match for line in lines if (match := ONSET.match(line)) and float(match.group(2)) <= time]
    return onsets[-1].group(1) if onsets else "?"


def marked(lines, time):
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


def letter(index):
    return "abcdefghijklmnopqrstuvwxyz"[index] if index < 26 else f"z{index - 25}"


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
        kept = [
            line
            for line in view.splitlines()
            if not (ROW.match(line) and float(ROW.match(line).group(1)) > place["time"])
        ]
        measure, experts = measure_at(kept, place["time"]), labels_at(kept, place["time"])
        time = round(place["time"], 3)
        answers = {letter(i): answer_name(label["label"]) for i, label in enumerate(place["labels"])}
        listed = "\n".join(f"  {name}) {answer}" for name, answer in answers.items())
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {time:g} (quarter notes from the start)\n"
            f"judging point: time {time + AFTER:g} (8 quarter notes after the moment), where the notes stop\n"
            f"expert label(s) at this moment: {' | '.join(experts)}\n"
            f"reading to judge: one reading, offered with the answers below to the question it leaves open\n"
            f"{listed}\n\n"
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
                "answers": answers,
            }
        )
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(len(places), "places")


main()
