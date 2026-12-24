"""Draws a blind sample of the keys and the chords offered by layer, whatever their rank, by their verdict on the key
alone or the chord alone, to measure the weight of a poor key or chord offered by layer (for the earned
rule, since dropped), as draw.py does for whole readings.

The input is `harmo probe-layer-offers --set tune`: one line per slice covering labelled frames, with each key and
chord offered by layer and its verdict. Each offer is a candidate in its layer, put in a group by its verdict
(defensible, tendency, unexplained). Within a group every labelled frame has the same chance, each piece is drawn at
most once, and the moment is the slice's start. It also prints the layer's frames by verdict, of every offer and of
those after the first; score.py weights the groups by the latter, as it does for whole readings.

usage: python3 tools/practical/earned/draw_layers.py LAYERS.jsonl LAYER OUT.json [SEED [COUNT]]
       (LAYER: keys or chords)
"""

import collections
import json
import pathlib
import random
import sys

GROUPS = ["defensible", "tendency", "unexplained"]


def main():
    layer, out = sys.argv[2], sys.argv[3]
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 69
    count = int(sys.argv[5]) if len(sys.argv) > 5 else 20
    groups, frames, after = collections.defaultdict(list), collections.Counter(), collections.Counter()
    for line in pathlib.Path(sys.argv[1]).read_text().splitlines():
        row = json.loads(line)
        for rank, offer in enumerate(row[layer]):
            frames[offer["verdict"]] += row["frames"]
            after[offer["verdict"]] += row["frames"] if rank > 0 else 0
            if offer["verdict"] in GROUPS:
                groups[offer["verdict"]].append((row, offer["name"]))
    print("frames by verdict:", dict(frames))
    print("after the first:", dict(after))
    rng = random.Random(seed)
    places = []
    for group in GROUPS:
        candidates, drawn, pieces = groups[group], [], set()
        weights = [row["frames"] for row, _ in candidates]
        while (
            candidates and len(drawn) < count and len(pieces) < len({row["piece"] for row, _ in candidates})
        ):
            row, name = rng.choices(candidates, weights)[0]
            if row["piece"] in pieces:
                continue
            pieces.add(row["piece"])
            drawn.append(
                {
                    "piece": row["piece"],
                    "time": row["time"],
                    "frame": row["first_frame"],
                    "layer": layer[:-1],
                    "judged": name,
                    "group": group,
                }
            )
        places += drawn
    rng.shuffle(places)
    letter = "K" if layer == "keys" else "C"
    for index, place in enumerate(places):
        place["name"] = f"{letter}{index + 1:03}"
    with open(out, "w") as file:
        file.write(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    print(collections.Counter(place["group"] for place in places))


if __name__ == "__main__":
    main()
