"""Counts the two judges' verdicts on a sample drawn by draw_unsettled.py: the reading as written, its key, and how
often each judge called each option plausible on its own, by the bench's verdict on that option.

usage: python3 tools/practical/listener/ch6/score_unsettled.py tools/practical/listener/ch6/unsettled
"""

import collections
import json
import pathlib
import sys

d = sys.argv[1]
s = {x["name"]: x for x in json.loads(pathlib.Path(f"{d}/sample.json").read_text())}
judges = [
    {x["name"]: x for x in json.loads(pathlib.Path(f"{d}/verdicts/{j}.json").read_text())} for j in "AB"
]
by_kind = collections.defaultdict(collections.Counter)
key, options = collections.Counter(), collections.defaultdict(collections.Counter)
for n, x in s.items():
    for J in judges:
        by_kind[x["kind"]][J[n]["verdict"]] += 1
        by_kind["all"][J[n]["verdict"]] += 1
        key[J[n]["key_verdict"]] += 1
        for option in x["options"]:
            numeral, letters = option.split(": ", 1)[1].rsplit(" ", 1)
            bench = "acceptable" if letters[0] in "rwd" else "poor"
            options[bench]["plausible" if numeral in J[n]["options"] else "not"] += 1
for kind, counts in by_kind.items():
    print("reading", kind, dict(counts))
print("key", dict(key))
for bench, counts in options.items():
    print("options the bench calls", bench, "judged plausible alone:", dict(counts))
print(
    "agree",
    sum(judges[0][n]["verdict"] == judges[1][n]["verdict"] for n in s),
    "of",
    len(s),
    "key",
    sum(judges[0][n]["key_verdict"] == judges[1][n]["key_verdict"] for n in s),
)
