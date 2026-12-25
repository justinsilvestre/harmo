"""Adds to each reading of sample.json the group that the narrowed line of sorting.py gives it (`narrowed`).

usage: python3 tools/practical/preferred/narrow.py DUMP_DIR
"""

import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import sorting

SAMPLE = pathlib.Path(__file__).parent / "sample.json"


def main():
    places = json.loads(SAMPLE.read_text())
    for place in places:
        found = sorting.stretches(pathlib.Path(sys.argv[1]) / f"{place['piece']}.jsonl")
        stretch = next(s for s in found if s.first == round(place["time"] * 8))
        before, after = sorting.sort(stretch), sorting.sort(stretch, narrowed=True)
        for reading in place["readings"]:
            at = zip(stretch.readings, before, after)
            reading["narrowed"] = next(
                new for r, old, new in at if (r.label, old) == (reading["label"], reading["group"])
            )
    SAMPLE.write_text(json.dumps(places, indent=1, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
