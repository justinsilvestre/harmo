# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Adds newly collected passages to the set, by the rule that README.md states. It prints only counts.

usage: uv run tools/expert_passages/add.py DIR ASSIGNED.yaml --used USED.jsonl

DIR holds the passages with their scores beside them. ASSIGNED.yaml gives for each id its `pattern` and its `twins`, the
passages of the set that teach the same. A passage goes aside where a twin is open and its piece is neither open already
nor worked on before; the rest are open.
"""

import argparse
import json
from pathlib import Path

import yaml
from lib import seen
from lib.aside import opened, pack
from lib.passages import Collection, load
from lib.paths import PACK, absolute


def main():
    args = _arguments()
    assigned = yaml.safe_load(args.assigned.read_text())
    files = {path.stem: path for path in sorted(args.dir.glob("*.yaml")) if path.stem in assigned}
    rows = [json.loads(line) for line in args.used.read_text().splitlines() if line.strip()]
    known = seen.Seen(seen.rows_that_count(rows), seen.read_names())
    here = Collection()
    already = {path.stem: load(path) for path in here.files()}
    with opened(PACK.read_text()) as aside:
        if clash := files.keys() & (already.keys() | {path.stem for path in aside.files()}):
            raise SystemExit(f"{len(clash)} of these passages are in the set already.")
        for name, path in files.items():
            passage = load(path)
            is_seen = known.is_used(passage) or known.is_named(passage)
            is_open_piece = any(_is_same(passage, other) for other in already.values())
            has_twin = any(twin in already for twin in assigned[name].get("twins") or [])
            target = aside if has_twin and not is_seen and not is_open_piece else here
            _add(path, passage, target, _marks(passage, assigned[name], is_seen, target is here))
            print("aside" if target is aside else "open")
        PACK.write_text(pack(aside.passages.parent))
        print(f"now {len(here.files())} open, {len(aside.files())} aside")


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("dir", type=absolute)
    parser.add_argument("assigned", type=Path)
    parser.add_argument("--used", type=Path, required=True)
    return parser.parse_args()


def _is_same(one, other):
    return seen.piece_of_passage(one).is_same(seen.piece_of_passage(other)) or one["score"] == other["score"]


def _marks(passage, entry, is_seen, is_open):
    marks = {
        "seen_before": bool(is_seen),
        "pattern": entry["pattern"],
        "also_shows": entry.get("also_shows") or [],
    }
    if is_open and seen.corpus_part(passage) == "test":
        marks["test_piece"] = True
    return marks


def _add(path, passage, collection, marks):
    lines = [line for line in path.read_text().splitlines() if line.split(":")[0] not in marks]
    text = "\n".join(lines) + "\n" + yaml.safe_dump(marks, sort_keys=False)
    (collection.passages / path.name).write_text(text)
    score = passage["score"].get("file")
    if score:
        (collection.scores / score).write_bytes((path.parent / score).read_bytes())


if __name__ == "__main__":
    main()
