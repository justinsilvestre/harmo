# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Prints the report of a run that run.py saved, and what changed since another.

usage: uv run tools/expert_passages/report.py [RUN.json] [--compare OTHER_RUN.json] [--places] [--confirmed]

Without RUN it takes the latest run of the open set. `--places` lists every moment with where the reading stands.
`--confirmed` leaves out the passages whose score no independent source confirms.
"""

import argparse
import json
import sys
from pathlib import Path

from lib.compare import compare
from lib.paths import OUTPUT
from lib.tell import tell_places, tell_totals
from lib.totals import totals


def main():
    args = _arguments()
    run = read_run(args.run or latest_run(), args.confirmed)
    print(tell_totals(run))
    if args.places:
        print(tell_places(run))
    if args.compare:
        print(compare(read_run(args.compare, args.confirmed), run))


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("run", type=Path, nargs="?")
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--places", action="store_true")
    parser.add_argument("--confirmed", action="store_true")
    return parser.parse_args()


def latest_run():
    runs = sorted(OUTPUT.glob("open-*.json"), key=lambda path: path.stat().st_mtime)
    return runs[-1] if runs else sys.exit("There is no run yet: uv run tools/expert_passages/run.py")


def read_run(path, confirmed_only=False):
    """Reads a run. The totals are counted again where the passages are there, since answers may have been read in."""
    run = json.loads(Path(path).read_text())
    if "passages" not in run:
        return run
    passages = [p for p in run["passages"] if not (confirmed_only and p.get("score_unconfirmed"))]
    return {**run, "passages": passages, "totals": totals(passages)}


if __name__ == "__main__":
    main()
