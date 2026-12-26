"""Draws the places for plan.txt by the method of ../deletions/draw.py, through the readings newly listed first and the others that
become or stop being preferred.

usage: python3 tools/practical/chord-order/draw.py BASE.json RUN.json OUT.json SEED FIRST BECOMES STOPS

FIRST, BECOMES and STOPS are the moments drawn through the readings newly listed first, the others that become preferred, and those that
stop being so.
"""

import importlib.util
import json
import pathlib
import sys

PRACTICAL = pathlib.Path(__file__).parent.parent


def loaded(path):
    spec = importlib.util.spec_from_file_location("deletions_draw", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def grouped(base, others):
    """Returns the readings of each group at a frame, given those offered by the engine before the change and with it."""
    (_, offered), *_ = others
    if not base or not offered:
        return {}
    before, now = ({name for name, is_preferred, _ in held if is_preferred} for held in (base, offered))
    old, new = base[0][0], offered[0][0]
    firsts = {"first-rank": [new], "first-rank-stops": [old]} if old != new else {}
    groups = firsts | {
        "preferred": sorted(now - before - {old, new}),
        "preferred-stops": sorted(before - now - {old, new}),
    }
    if not any(groups.values()):
        return {}
    groups["first"] = [old] if old == new else []
    groups["possible"] = sorted({name for name, _, _ in base} - before - now)
    return {group: tuple(names) for group, names in groups.items() if names}


def main():
    base, run, out, seed, first, becomes, stops = sys.argv[1:]
    deletions = loaded(PRACTICAL / "deletions" / "draw.py")
    earlier = deletions.judged_before()
    for name in ("deletions", "key-end", "together"):
        for place in json.loads((PRACTICAL / name / "sample.json").read_text()):
            earlier.setdefault(place["piece"], []).append(place["time"])
    deletions.judged_before = lambda: earlier
    deletions.grouped = grouped
    counts = {"first-rank": first, "preferred": becomes, "preferred-stops": stops}
    sys.argv[1:] = [base, out, seed, *(f"{group}={count}+:{run}" for group, count in counts.items())]
    deletions.main()


if __name__ == "__main__":
    main()
