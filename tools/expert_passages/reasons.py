# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Sets the author's reasons beside harmo's own explanation, for a reader to judge whether they are the same.

usage: uv run tools/expert_passages/reasons.py --sheet [RUN.json] [--count N] [--seed N] [--harmo BINARY] [--out DIR]
       uv run tools/expert_passages/reasons.py --read ANSWERS.yaml [RUN.json]

`--sheet` writes a page for each moment at which harmo ranks the author's reading first, or for N of them, and an
answers.yaml to fill in. `--read` puts the answers into the run, and report.py then counts them. RUN is the latest run
of the open set unless given, and the binary must be the one that made it.
"""

import argparse
import json
import sys
from pathlib import Path

import yaml
from lib import sheets
from lib.harmo import WHOLE_PIECE, Harmo
from lib.moments import span_of
from lib.passages import Collection, names_for_harmo
from lib.paths import BINARY, CACHE, OUTPUT
from report import latest_run, read_run


def main():
    args = _arguments()
    path = args.run or latest_run()
    if args.read:
        run = sheets.with_answers(read_run(path), yaml.safe_load(args.read.read_text()))
        path.write_text(json.dumps(run, ensure_ascii=False, indent=1))
        print(f"The answers stand in {path}. Print them with report.py.")
    else:
        _write_sheets(read_run(path), path.stem, args)


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    todo = parser.add_mutually_exclusive_group(required=True)
    todo.add_argument("--sheet", action="store_true")
    todo.add_argument("--read", type=Path)
    parser.add_argument("run", type=Path, nargs="?")
    parser.add_argument("--count", type=int)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--harmo", type=Path, default=BINARY)
    parser.add_argument("--out", type=Path)
    return parser.parse_args()


def _write_sheets(run, name, args):
    harmo = Harmo(args.harmo.resolve(), CACHE)
    if harmo.digest() != run["binary"]:
        sys.exit(f"The run was made by harmo {run['binary']}, and this binary is {harmo.digest()}.")
    out = args.out or OUTPUT / "sheets" / name
    if (out / "answers.yaml").exists():
        sys.exit(f"{out} holds answers already. Choose another folder with --out.")
    out.mkdir(parents=True, exist_ok=True)
    chosen = sheets.draw(sheets.moments_reached(run), args.count, args.seed)
    collection = Collection()
    passages = {passage["id"]: passage for passage in collection.read()}
    entries = []
    for number, (result, judged) in enumerate(chosen, 1):
        page = f"R{number:03}"
        (out / f"{page}.md").write_text(_page(page, passages[result["id"]], judged, (harmo, collection)))
        entries.append((page, result["id"], judged["at"], judged["asks"]))
    (out / "answers.yaml").write_text(sheets.blank_answers(entries))
    print(f"{len(entries)} pages in {out}")


def _page(name, passage, judged, sources):
    harmo, collection = sources
    score = collection.score_of(passage)
    slices = harmo.slices(score)
    moment = next(
        moment
        for moment in passage["moments"]
        if (str(moment["at"]), moment["asks"]) == (judged["at"], judged["asks"])
    )
    shown = _first_reached(moment, score, slices, (harmo, passage))
    place = f"{slices[shown[0]].measure}.{slices[shown[0]].beat:g}"
    explained = sheets.cut(harmo.explain(score, place, shown[1]), shown[1])
    return sheets.page(name, passage, moment, (sheets.notes_around(moment, slices), shown[1], explained))


def _first_reached(moment, score, slices, asked):
    """Returns the first slice of the moment at which harmo ranks the author's reading first, and what to compare there."""
    harmo, passage = asked
    names = names_for_harmo([passage])
    refused = harmo.unwritable(names)
    span = [number for number, _ in span_of(moment, slices)]
    table = harmo.tables(score, span, [name for name in names if name not in refused], WHOLE_PIECE)
    for number in span:
        if sheets.leads(moment, table[number]["rows"]):
            return number, sheets.own_and_rival(moment, table[number]["rows"])
    raise ValueError(f"{passage['id']} at {moment['at']}: not reached")


if __name__ == "__main__":
    main()
