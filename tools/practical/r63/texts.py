"""Writes each place of the sample as text for a judge, blind: the experts' labels and the notes up to half a beat
after the moment, the experts' labels at the moment and the key to judge, with nothing of the engine's view or the
bench's verdict.

usage: python3 tools/practical/r63/texts.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import json
import pathlib
import re
import subprocess
import sys

BEFORE, AFTER = 8.0, 0.5
ROW = re.compile(r"^m\S+\s+([\d.]+)\s")


def key_name(key):
    tonic = key[0].upper() + key[1:].replace("b", "-flat").replace("#", "-sharp")
    return f"{key} ({tonic} {'major' if key[0].isupper() else 'minor'})"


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
        measure = place["place"].split(".")[0]
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {place['time']} (quarter notes from the start)\n"
            f"expert label(s) at this moment: {' | '.join(place['experts'])}\n"
            f"key to judge: {key_name(place['key'])}\n\n"
        )
        (texts / f"{place['name']}.txt").write_text(head + "\n".join(kept) + "\n")
        places.append(
            {
                "name": place["name"],
                "piece": place["piece"],
                "time": place["time"],
                "measure": measure,
                "experts": place["experts"],
                "key": key_name(place["key"]),
            }
        )
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(len(places), "places")


main()
