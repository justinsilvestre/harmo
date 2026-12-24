"""Writes each place of a sample drawn by draw_unsettled.py as text for a judge, blind, as
tools/practical/r66/texts.py does (the experts' labels up to the moment, the notes from 8 quarter notes before it to
the judging point, 8 quarter notes after it), with the unsettled reading to judge written as the learner sees it in
place of a single chord. Nothing of the engine's view or the bench's verdicts is shown.

usage: python3 tools/practical/listener/ch6/texts_unsettled.py SAMPLE.json WORK_DIR TEXT_DIR PLACES.json
"""

import importlib.util
import json
import pathlib
import subprocess
import sys

spec = importlib.util.spec_from_file_location("texts", "tools/practical/r66/texts.py")
texts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(texts)
BEFORE, AFTER, ROW = texts.BEFORE, texts.AFTER, texts.ROW


def main():
    sample = json.loads(pathlib.Path(sys.argv[1]).read_text())
    work, out = sys.argv[2], pathlib.Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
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
        measure, experts = texts["measure_at"](kept, place["time"]), texts["labels_at"](kept, place["time"])
        time = round(place["time"], 3)
        head = (
            f"{place['name']}: {place['piece']}, measure {measure}, time {time:g} (quarter notes from the start)\n"
            f"judging point: time {time + AFTER:g} (8 quarter notes after the moment), where the notes stop\n"
            f"expert label(s) at this moment: {' | '.join(experts)}\n"
            f"reading to judge:\n{place['judged']}\n\n"
        )
        (out / f"{place['name']}.txt").write_text(
            head + "\n".join(texts["marked"](kept, place["time"])) + "\n"
        )
        places.append(
            {
                "name": place["name"],
                "piece": place["piece"],
                "time": time,
                "measure": measure,
                "judging_point": time + AFTER,
                "experts": experts,
                "reading": place["judged"],
            }
        )
    pathlib.Path(sys.argv[4]).write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(len(places), "places")


main()
