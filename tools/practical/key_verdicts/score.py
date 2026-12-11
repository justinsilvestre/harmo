"""Scores the judges' verdicts on the keys whose verdict a change to the key verdicts moved (draw.py).

usage: python3 tools/practical/key_verdicts/score.py SAMPLE.json VERDICTS_DIR

Prints, for each group of the draw, the judgements plausible, doubtful and wrong, the places where
the two judges agree, and each place with both verdicts and the experts' labels, so that the places
themselves can be read.
"""

import collections
import json
import pathlib
import sys

VERDICTS = ("plausible", "doubtful", "wrong")


def main():
    sample = {place["name"]: place for place in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    places_path = pathlib.Path(sys.argv[1]).with_name("places.json")
    places = {p["name"]: p for p in json.loads(places_path.read_text())} if places_path.exists() else {}
    judged = collections.defaultdict(list)
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for answer in json.loads(path.read_text()):
            judged[answer["name"]].append(answer["verdict"])
    by_group = collections.defaultdict(list)
    for name, place in sample.items():
        by_group[place["group"]].append(name)
    for group, names in sorted(by_group.items()):
        counts = collections.Counter(v for name in names for v in judged[name])
        agreed = sum(len(set(judged[name])) == 1 for name in names if judged[name])
        cells = ", ".join(f"{v} {counts[v]}" for v in VERDICTS)
        print(f"{group}: {cells} of {sum(counts.values())}; judges agree at {agreed} of {len(names)} places")
        for name in sorted(names):
            experts = " | ".join(places.get(name, {}).get("experts", []))
            print(f"  {name} {sample[name]['judged']:<3} against {experts:<28} {' / '.join(judged[name])}")


main()
