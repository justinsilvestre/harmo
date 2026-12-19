"""Analyses every piece of `tune` and keeps what the survey's tools read.

usage: uv run tools/chord_survey/population.py WORK_DIR

For each piece it runs `harmo view --expert` and writes WORK_DIR/pieces/PIECE.json with the
segments of the reading ranked first at the end, each with the readings offered for it, the experts' labels
with the differences the page marks, and the notes. The offered readings are kept without their traces.
"""

import json
import pathlib
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import survey


def embedded(page, name):
    """Returns one of the JSON documents a viewer page holds."""
    return json.loads(re.search(rf'id="{name}"[^>]*>(.*?)</script>', page, re.DOTALL).group(1))


def segment_of(span):
    segment = {key: span[key] for key in ("start", "end", "measure", "reading")}
    segment["offered"] = offered_of(span["offered"])
    return segment


def offered_of(offered):
    """Keeps the readings offered for a span, whole and by layer, without their traces."""
    chord_fields = ("chord", "inversion", "heard_at_beat", "heard_as", "held_by")
    return {
        "joint": [{"reading": entry["reading"]} for entry in offered["joint"]],
        "keys": [{"key": entry["key"]} for entry in offered["keys"]],
        "chords": [
            {field: entry[field] for field in chord_fields if field in entry} for entry in offered["chords"]
        ],
    }


def write_piece(entry, out):
    target = out / f"{entry['id']}.json"
    if target.exists():
        return
    with tempfile.NamedTemporaryFile(suffix=".html") as page:
        command = [survey.HARMO, "view", str(survey.DATA / entry["score"]), "--expert", "--out", page.name]
        if subprocess.run(command, capture_output=True, check=False).returncode:
            print("failed:", entry["id"])
            return
        text = pathlib.Path(page.name).read_text()
    document = {
        "id": entry["id"],
        "score": entry["score"],
        "segments": [segment_of(span) for span in embedded(text, "harmo-analysis")["segments"]],
        "expert": embedded(text, "harmo-expert"),
        "notes": embedded(text, "harmo-outline")["notes"],
    }
    target.write_text(json.dumps(document))


def main():
    out = pathlib.Path(sys.argv[1]) / "pieces"
    out.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((survey.DATA / "manifest.json").read_text())
    tune = [entry for entry in manifest if "tune" in entry["sets"] and "main" in entry["analyses"]]
    with ThreadPoolExecutor(8) as pool:
        list(pool.map(lambda entry: write_piece(entry, out), tune))
    print(len(list(out.glob("*.json"))), "pieces")


main()
