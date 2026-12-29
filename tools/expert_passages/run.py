# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Runs harmo on the passages that experts have analyzed in print, and says whether it reaches the author's reading and
whether for similar reasons.

usage: uv run tools/expert_passages/run.py [--harmo BINARY] [--out FILE] [--set open|aside] [--jobs N] [--reveal]

It saves the result and prints the report. Of the part kept aside it saves and prints only totals. `--reveal`, for
auditors, asks for the reason, writes it to aside-opened.log, and then prints every passage. It saves them only with --out.
"""

import argparse
import datetime
import json
import sys
from pathlib import Path

from lib import aside, grounds
from lib.evaluate import evaluate
from lib.harmo import Harmo
from lib.passages import Collection
from lib.paths import BINARY, CACHE, OPENED, OUTPUT, PACK
from lib.tell import tell_places, tell_totals
from lib.totals import FEWEST_ASIDE, totals


def main():
    args = _arguments()
    binary = args.harmo.resolve()
    if args.reveal:
        _ask_for_reason()
    if args.set == "aside":
        run = _run_aside(Harmo(binary), args)
    else:
        run = _describe(
            evaluate(Collection(), Harmo(binary, CACHE), args.jobs, _show_progress), binary, "open"
        )
    print(tell_totals(run))
    if args.reveal:
        print(tell_places(run))
    _tell_problems(run)
    _save(run, args)


def _save(run, args):
    """Saves a run. What `--reveal` shows is saved only where asked, so that no copy is left for others to find."""
    if args.reveal and not args.out:
        return
    out = args.out or OUTPUT / f"{args.set}-{run['binary']}.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(run, ensure_ascii=False, indent=1))
    print(f"Saved in {out}")


def _arguments():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--harmo", type=Path, default=BINARY)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--set", choices=("open", "aside"), default="open")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--reveal", action="store_true")
    args = parser.parse_args()
    if args.reveal and args.set != "aside":
        parser.error("--reveal goes with --set aside")
    return args


def _ask_for_reason():
    try:
        aside.log_opening(OPENED, input("Why must the part kept aside be opened? "))
    except (EOFError, ValueError):
        sys.exit("The part kept aside is opened only for a reason.")


def _run_aside(harmo, args):
    """Judges the part kept aside. Without `--reveal`, no message may name what is in it, not even that of an error."""
    if not PACK.is_file():
        sys.exit("There is no aside.pack yet.")
    try:
        with aside.opened(PACK.read_text()) as collection:
            results = evaluate(collection, harmo, args.jobs)
        run = _describe(results, harmo.binary, "aside", 1 if args.reveal else FEWEST_ASIDE)
    except Exception as error:
        if args.reveal:
            raise
        sys.exit(f"The part kept aside could not be judged ({type(error).__name__}).")
    return run if args.reveal else {name: part for name, part in run.items() if name != "passages"}


def _describe(results, binary, name, fewest=1):
    harmo = Harmo(binary)
    return {
        "set": name,
        "binary": harmo.digest(),
        "made": str(datetime.date.today()),
        "rules_missing": harmo.lacks(grounds.mapped_rules()),
        "totals": totals(results, fewest),
        "passages": results,
    }


def _show_progress(text):
    print(text, file=sys.stderr)


def _tell_problems(run):
    if run["rules_missing"]:
        print(
            "Rules in reasons_in_harmo.yaml that this harmo doesn't have:", *run["rules_missing"], sep="\n  "
        )
    for passage in run.get("passages", []):
        if "error" in passage:
            print(f"Not judged: {passage['id']}: {passage['error']}")


if __name__ == "__main__":
    main()
