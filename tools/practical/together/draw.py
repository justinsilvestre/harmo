"""Draws the places for plan.txt as ../deletions/draw.py does, but away from the places of that sample and of ../key-end too.

usage: python3 tools/practical/together/draw.py BASE.json OUT.json SEED GROUP=COUNT[-|+]:RUN.json ...
"""

import importlib.util
import json
import pathlib

PRACTICAL = pathlib.Path(__file__).parent.parent


def loaded(path):
    spec = importlib.util.spec_from_file_location("deletions_draw", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    deletions = loaded(PRACTICAL / "deletions" / "draw.py")
    earlier = deletions.judged_before()
    for name in ("deletions", "key-end"):
        for place in json.loads((PRACTICAL / name / "sample.json").read_text()):
            earlier.setdefault(place["piece"], []).append(place["time"])
    deletions.judged_before = lambda: earlier
    deletions.main()


if __name__ == "__main__":
    main()
