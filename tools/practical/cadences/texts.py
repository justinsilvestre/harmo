"""Writes one text per place of the cadence sample, from the notes and the experts' labels only.

usage: python3 tools/practical/cadences/texts.py DIR, from the repository, where DIR holds sample.json
"""

import json
import pathlib
import subprocess
import sys

S = pathlib.Path(sys.argv[1])
places = json.loads((S / "sample.json").read_text())
texts = S / "text"
texts.mkdir(parents=True, exist_ok=True)
named = []
for index, place in enumerate(places, 1):
    name = f"K{index:03d}"
    command = [
        "python3",
        "tools/inspection/place.py",
        "--no-engine",
        str(S / "work"),
        place["piece"],
        str(place["time"]),
        "12",
        "8",
    ]
    view = subprocess.run(command, check=True, capture_output=True, text=True).stdout
    expert = place["expert"]
    if expert == "phrase end":
        expert = "a phrase ending (the analyst marks phrase endings, not cadence types)"
    head = (
        f"{name}: {place['piece']}, measure {place['measure']}, time {place['time']}\n"
        f"expert's cadence label: {expert}, at time {place['label_time']}\ncadence to judge: {place['judge']}, arriving at time {place['time']}\n\n"
    )
    (texts / f"{name}.txt").write_text(head + view)
    named.append({"name": name, **place})
(S / "places.json").write_text(json.dumps(named, indent=1))
blind = [{k: v for k, v in p.items() if k not in ("group", "corpus")} for p in named]
(S / "blind.json").write_text(json.dumps(blind, indent=1))
print(len(named), file=sys.stderr)
