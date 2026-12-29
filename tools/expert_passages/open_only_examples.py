# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Opens passages that were kept aside where no open one teaches the same, and writes each passage's pattern into it.

usage: uv run tools/expert_passages/open_only_examples.py ASSIGNED.yaml

ASSIGNED.yaml, which only the readers who compared the passages may see, gives for each id its `pattern` and `twins`, the
passages from whose explanation the same reading could be reached, and likewise `also_shows` and `twins_of_second_point`
where it teaches a second thing. It prints only counts. Nothing open is ever put aside.
"""

import sys
from pathlib import Path

import yaml
from lib import seen
from lib.aside import opened, pack
from lib.divide import pieces_together
from lib.passages import Collection, load
from lib.paths import PACK
from lib.twins import both_ways, to_open


def main():
    assigned = yaml.safe_load(Path(sys.argv[1]).read_text())
    with opened(PACK.read_text()) as aside:
        passages = {path.stem: load(path) for path in aside.files()}
        chosen = _choose(passages, assigned)
        for name in chosen:
            _move(aside, name, passages[name])
        for collection in (Collection(), aside):
            _write_patterns(collection, assigned)
        PACK.write_text(pack(aside.passages.parent))
        _tell(passages, chosen, aside)


def _choose(passages, assigned):
    groups = pieces_together(sorted(passages), lambda one, other: _is_same(passages[one], passages[other]))
    main = both_ways({name: entry.get("twins") or [] for name, entry in assigned.items()})
    twins = {name: [main[name]] + _second(assigned, name) for name in passages}
    test = [group for group in groups if any(_is_test(passages[name]) for name in group)]
    return [name for group in to_open(groups, twins, test) for name in group]


def _second(assigned, name):
    entry = assigned[name]
    return [set(entry.get("twins_of_second_point") or [])] if entry.get("also_shows") else []


def _is_same(one, other):
    return seen.piece_of_passage(one).is_same(seen.piece_of_passage(other)) or one["score"] == other["score"]


def _is_test(passage):
    return seen.corpus_part(passage) == "test"


def _move(aside, name, passage):
    target = Collection()
    file = aside.passages / f"{name}.yaml"
    mark = "test_piece: true\n" if _is_test(passage) else ""
    (target.passages / file.name).write_text(file.read_text() + mark)
    file.unlink()
    score = passage["score"].get("file")
    if score:
        (target.scores / score).write_bytes((aside.scores / score).read_bytes())
        if not any(load(path)["score"].get("file") == score for path in aside.files()):
            (aside.scores / score).unlink()


def _write_patterns(collection, assigned):
    for path in collection.files():
        entry = assigned[path.stem]
        also = entry.get("also_shows") or []
        lines = [
            line for line in path.read_text().splitlines() if not line.startswith(("pattern:", "also_shows:"))
        ]
        path.write_text("\n".join([*lines, f"pattern: {entry['pattern']}", f"also_shows: {also}"]) + "\n")


def _tell(passages, chosen, aside):
    print(f"{len(passages)} were aside; {len(chosen)} opened, {len(aside.files())} stay aside")
    print("  opened on test pieces:", sum(_is_test(passages[name]) for name in chosen))
    parts = [seen.corpus_part(passage) for passage in aside.read()]
    print("  aside by part:", {str(part): parts.count(part) for part in sorted(set(parts), key=str)})


if __name__ == "__main__":
    main()
