"""Scores the judged sample of readings grouped with their answers: the judges' verdicts on each answer, apart for the
answers the grouping keeps from being counted ("hidden") and those it still counts ("kept"), and by the bench's
verdict; and the judges' verdicts on each reading as a whole and on whether its answers are one question.

usage: python3 tools/practical/listener/one-reading/score.py SAMPLE.json VERDICTS_DIR
"""

import collections
import json
import pathlib
import sys

LETTERS = "abcdefghijklmnopqrstuvwxyz"


def main():
    sample = {s["name"]: s for s in json.loads(pathlib.Path(sys.argv[1]).read_text())}
    answers, readings, question = collections.Counter(), collections.Counter(), collections.Counter()
    for path in sorted(pathlib.Path(sys.argv[2]).glob("*.json")):
        for verdict in json.loads(pathlib.Path(path).read_text()):
            place = sample[verdict["name"]]
            readings[verdict["reading"]] += 1
            question[verdict["one_question"]] += 1
            for index, label in enumerate(place["labels"]):
                judged = verdict["answers"].get(LETTERS[index], "missing")
                side = "hidden" if label["hidden"] else "kept"
                poor = "poor" if label["verdict"] in ("tendency", "unexplained") else "acceptable"
                answers[(side, judged)] += 1
                answers[(side + " " + poor, judged)] += 1
    print("readings:", dict(readings))
    print("one question:", dict(question))
    for side in ("kept", "hidden", "kept acceptable", "kept poor", "hidden acceptable", "hidden poor"):
        row = {judged: answers[(side, judged)] for judged in ("plausible", "doubtful", "wrong")}
        print(f"{side:18} {row} of {sum(row.values())}")


main()
