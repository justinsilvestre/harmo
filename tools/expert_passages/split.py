# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Divides the collected passages into the open set and the part kept aside. It prints only counts.

usage: uv run tools/expert_passages/split.py PRIVATE_DIR --used USED.jsonl --seed N

PRIVATE_DIR holds folders with a YAML file for each passage and their scores beside them; check it with check.py first.
All passages on one piece go the same way:
- on a piece of the benchmark's test split: aside, always
- on a piece worked on before, or named with its number in docs/, crates/ or tools/practical/: open
- of the rest, half aside, evenly over authors and kinds

That the files of past rounds in tools/practical/ hold a piece's id doesn't count: they hold those of most pieces, since
judges were shown moments drawn at random.
"""

import argparse
import json
import shutil
import sys
import tempfile
from pathlib import Path

from lib import seen
from lib.aside import pack
from lib.divide import draw_half, pieces_together
from lib.passages import Collection, load
from lib.paths import PACK, PASSAGES, SCORES, absolute


def main():
    args = _arguments()
    if PACK.exists() or list(PASSAGES.glob("*.yaml")):
        sys.exit("The set is divided already. Dividing it again would mix what was seen with what was not.")
    files = _files(args.private)
    known = seen.Seen(_used(args.used), seen.read_names())
    judged = {path: _judge(passage, known) for path, passage in files.items()}
    groups = pieces_together(list(files), lambda one, other: _is_same(files[one], files[other]))
    aside = _choose(groups, judged, files, args.seed)
    marked = {path: any(judged[other]["seen"] for other in group) for group in groups for path in group}
    _write_open([path for path in files if path not in aside], marked)
    _write_aside(sorted(aside), marked)
    _tell(files, judged, aside, len(groups))


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("private", type=absolute)
    parser.add_argument("--used", type=Path, required=True)
    parser.add_argument("--seed", type=int, required=True)
    return parser.parse_args()


def _files(private):
    files = {path: load(path) for path in sorted(private.rglob("*.yaml"))}
    if len({path.name for path in files}) < len(files):
        sys.exit("Two passages have the same id. Run check.py on the folder.")
    for path, passage in files.items():
        try:
            Collection(private, path.parent).score_of(passage)
        except (ValueError, KeyError, TypeError):
            sys.exit("A passage has no score that can be found. Run check.py on the folder.")
    return files


def _used(path):
    return seen.rows_that_count(json.loads(line) for line in path.read_text().splitlines() if line.strip())


def _judge(passage, known):
    return {
        "part": seen.corpus_part(passage),
        "seen": known.is_used(passage) or known.is_named(passage),
    }


def _is_same(one, other):
    return seen.piece_of_passage(one).is_same(seen.piece_of_passage(other)) or one["score"] == other["score"]


def _choose(groups, judged, files, seed):
    """Returns the files that go aside."""
    test = [group for group in groups if any(judged[path]["part"] == "test" for path in group)]
    free = [
        group for group in groups if group not in test and not any(judged[path]["seen"] for path in group)
    ]
    half = draw_half(free, lambda path: [files[path]["source"], *files[path]["kinds"]], seed)
    return {path for group in [*test, *(free[number] for number in half)] for path in group}


def _write_open(paths, marked):
    PASSAGES.mkdir(exist_ok=True)
    SCORES.mkdir(exist_ok=True)
    for path in paths:
        _copy(path, PASSAGES, SCORES, marked[path])


def _write_aside(paths, marked):
    with tempfile.TemporaryDirectory() as folder:
        passages, scores = Path(folder, "passages"), Path(folder, "scores")
        passages.mkdir()
        scores.mkdir()
        for path in paths:
            _copy(path, passages, scores, marked[path])
        PACK.write_text(pack(folder))


def _copy(path, passages, scores, was_seen):
    """Copies a passage, with whether its piece was seen before, and its own score where it has one."""
    lines = [line for line in path.read_text().splitlines() if not line.startswith("seen_before:")]
    (passages / path.name).write_text("\n".join([*lines, f"seen_before: {str(was_seen).lower()}"]) + "\n")
    own = load(path)["score"].get("file")
    if own:
        (scores / own).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path.parent / own, scores / own)


def _tell(files, judged, aside, pieces):
    print(f"{len(files)} passages on {pieces} pieces: {len(files) - len(aside)} open, {len(aside)} aside")
    print(f"  on pieces worked on before: {sum(found['seen'] for found in judged.values())}")
    print("Of those aside:")
    for part, title in (
        ("tune", "on pieces of tune"),
        ("test", "on test pieces"),
        ("outside the corpus",) * 2,
    ):
        count = sum(judged[path]["part"] == part for path in aside)
        print(f"  {title}: {count} ({100 * count / max(len(aside), 1):.0f}%)")


if __name__ == "__main__":
    main()
