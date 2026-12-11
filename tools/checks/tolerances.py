"""Writes the tolerances of the checks from runs of harmless changes, for `harmo bench` to read.

usage: uv run tools/checks/tolerances.py CHANGES.json... [--out crates/harmo-bench/src/tolerances.json]

Each CHANGES.json is written by `harmo bench ... --compare BASE.json --checks-json CHANGES.json`, run once for
each harmless change in tools/checks/harmless/ against a run of the engine without it. A figure's tolerance in a
set or collection is the largest change, either way, that any of these changes made to it there, rounded up at
the decimals `bench` prints: two for shares in points, four for counts per moment.
"""

import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
DEFAULT_OUT = HERE.parent.parent / "crates" / "harmo-bench" / "src" / "tolerances.json"
PER_MOMENT = {"poor readings offered per moment", "poor layer offers per moment"}


def rounded_up(value, check):
    scale = 10 ** (4 if check in PER_MOMENT else 2)
    return math.ceil(value * scale - 1e-9) / scale


def largest_changes(paths):
    largest = {}
    for path in paths:
        for set_name, checks in json.loads(pathlib.Path(path).read_text()).items():
            for check, columns in checks.items():
                kept = largest.setdefault(set_name, {}).setdefault(check, [0.0] * len(columns))
                for index, (change, _low, _high) in enumerate(columns):
                    kept[index] = max(kept[index], abs(change))
    return largest


def main():
    args = sys.argv[1:]
    out = DEFAULT_OUT
    if "--out" in args:
        at = args.index("--out")
        out = pathlib.Path(args[at + 1])
        del args[at : at + 2]
    largest = largest_changes(args)
    tolerances = {
        set_name: {check: [rounded_up(v, check) for v in columns] for check, columns in checks.items()}
        for set_name, checks in largest.items()
    }
    out.write_text(json.dumps(tolerances, indent=2, sort_keys=True) + "\n")
    print(f"wrote the tolerances of {len(tolerances)} sets and collections to {out}")


if __name__ == "__main__":
    main()
