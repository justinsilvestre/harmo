"""Writes a viewer page and the experts' labels for each piece of tools/inspection/places.json.

usage: uv run tools/inspection/pages.py WORK_DIR PAGES_DIR

PAGES_DIR gets PIECE.html, written by `harmo view`, and PIECE.expert.json, which holds for each
analyst the start (in quarter notes), key and figure of every label; whether the main line
differs there (`differs`, which the screenshots mark); and, from the differences of `harmo view --expert`,
the best verdict among the readings offered there (`verdict`), None where one of them is the expert's label. The pages load Verovio from PAGES_DIR/verovio-toolkit-wasm.js, so put a copy of
that file there (see "view" in docs/commands.md). `viewer/e2e/expertShots.mjs` takes the
screenshots from these files.
"""

import json
import pathlib
import subprocess
import sys

import corpus


def expert_labels(work, pid, pieces, analyst):
    """Returns an analyst's labels as the screenshot script draws them, each with its verdict."""
    found = corpus.differences(work, pid, pieces, analyst)
    return [
        dict(time=row["time"], differs=row["differs"], **row["expert"], **verdict_at(found, row["time"]))
        for row in corpus.labelled_rows(work, pid, analyst)
    ]


def verdict_at(found, time):
    difference = corpus.difference_at(found, time)
    if not difference:
        return {"verdict": None}
    return {"verdict": difference["verdict"]}


def write_piece(work, pages, pieces, pid):
    page = pages / f"{pid}.html"
    if not page.exists():
        score = corpus.DATA / pieces[pid]["score"]
        command = [
            corpus.HARMO,
            "view",
            str(score),
            "--out",
            str(page),
            "--verovio",
            "verovio-toolkit-wasm.js",
        ]
        subprocess.run(command, check=True, capture_output=True)
    experts = {analyst: expert_labels(work, pid, pieces, analyst) for analyst in pieces[pid]["analyses"]}
    (pages / f"{pid}.expert.json").write_text(json.dumps(experts))


def main():
    work, pages = sys.argv[1], pathlib.Path(sys.argv[2])
    pages.mkdir(parents=True, exist_ok=True)
    pieces = corpus.manifest()
    places = json.loads(pathlib.Path(__file__).with_name("places.json").read_text())
    for pid in sorted({place["piece"] for place in places}):
        write_piece(work, pages, pieces, pid)
        print(pid)


main()
