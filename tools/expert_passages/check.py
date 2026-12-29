# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Checks every passage file against FORMAT.md.

usage: uv run tools/expert_passages/check.py [DIR] [--harmo BINARY]

DIR holds passage files at any depth, each beside its score where it has one of its own. Without DIR the open set is
checked. A reading that this harmo has no name for is listed but is no problem, since the author may well mean it.
Look through that list for slips of the pen.
"""

import argparse
import sys
from pathlib import Path

import yaml
from lib.checks import kinds_of_reason, problems_of
from lib.grounds import reasons_map
from lib.harmo import Harmo, HarmoError
from lib.passages import Collection, load, names_for_harmo, unnamed_in
from lib.paths import BINARY, absolute


def main():
    args = _arguments()
    harmo = Harmo(args.harmo.resolve())
    collection = Collection(args.dir, args.dir) if args.dir else Collection()
    found = {path: check_file(path, collection, harmo) for path in collection.files()}
    found = {path: problems for path, problems in found.items() if problems}
    for path, problems in found.items():
        print(path.name, *problems, sep="\n  ")
    clean = [path for path in collection.files() if path not in found]
    unnamed = _unnamed(clean, harmo)
    unmapped = sorted(kinds_of_reason() ^ reasons_map()["kinds"].keys())
    print(*(f"harmo has no name for {name}" for name in unnamed), sep="\n", end="\n" if unnamed else "")
    print(
        *(f"reasons_in_harmo.yaml and FORMAT.md differ on: {kind}" for kind in unmapped),
        end="\n" if unmapped else "",
    )
    print(f"{len(clean)} of {len(clean) + len(found)} passages are as FORMAT.md asks")
    sys.exit(1 if found or unmapped else 0)


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("dir", type=absolute, nargs="?")
    parser.add_argument("--harmo", type=Path, default=BINARY)
    return parser.parse_args()


def check_file(path, collection, harmo):
    """Returns what is wrong with a file and its score."""
    try:
        passage = yaml.safe_load(path.read_text())
    except yaml.YAMLError as error:
        return [f"no YAML: {error}".replace("\n", " ")]
    beside = Collection(
        collection.passages, path.parent if collection.passages == collection.scores else collection.scores
    )
    try:
        return problems_of(passage, path.stem, harmo.slices(beside.score_of(passage)))
    except (ValueError, KeyError, TypeError, AttributeError, HarmoError) as error:
        return [f"score: {error}", *_without_score(passage, path)]


def _without_score(passage, path):
    try:
        return problems_of(passage, path.stem, None)
    except (ValueError, KeyError, TypeError, AttributeError) as error:
        return [f"can't be read as FORMAT.md writes it: {error}"]


def _unnamed(paths, harmo):
    passages = [load(path) for path in paths]
    return sorted({*unnamed_in(passages), *harmo.unwritable(names_for_harmo(passages))})


if __name__ == "__main__":
    main()
