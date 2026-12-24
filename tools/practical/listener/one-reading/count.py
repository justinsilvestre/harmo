"""Counts the readings offered per moment, poor and acceptable, by the places of two offer-source traces of the same
labels (HARMO_OFFER_SOURCES with HARMO_OFFER_CLASSES): each place counts once, with the verdict of its best label, as
the bench counts it. Writes the readings whose count NEW changes, those joining labels that OLD counts apart, for
draw.py.

usage: python3 tools/practical/listener/one-reading/count.py OLD_DIR NEW_DIR [CHANGED.json]
"""

import collections
import glob
import json
import os
import pathlib
import sys

R = "rwdtu"


def rank(v):
    return (R.index(v[0]), R.index(v[2]), R.index(v[1]))


def frames(path):
    out = collections.OrderedDict()
    for l in pathlib.Path(path).read_text().splitlines():
        t = l.rstrip("\n").split("\t")
        out.setdefault(t[0], []).append(t)
    return out


def place(t):
    return t[9].split(":")[-1]


def groups(rows):
    g = collections.OrderedDict()
    for t in rows:
        g.setdefault(place(t), []).append(t)
    return list(g.values())


def tally(S, gs):
    for g in gs:
        v = min((t[5] for t in g), key=rank)
        for i, lay in enumerate("WKC"):
            S[lay + ("p" if v[i] in "tu" else "a")] += 1


old, new = sys.argv[1], sys.argv[2]
SO, SN = collections.Counter(), collections.Counter()
F = 0
changed = []
for f in sorted(glob.glob(new + "/*.tsv")):
    if f.endswith(".layer.tsv"):
        continue
    name = os.path.basename(f)
    fo, fn = frames(old + "/" + name), frames(f)
    for fr, rows in fn.items():
        F += 1
        orows = fo[fr]
        assert [t[3] for t in orows] == [t[3] for t in rows], (name, fr)
        tally(SO, groups(orows))
        tally(SN, groups(rows))
        oplace = [place(t) for t in orows]
        for g in groups(rows):
            idx = [int(t[2]) for t in g]
            olds = sorted({oplace[i] for i in idx}, key=lambda p: oplace.index(p))
            if len(olds) > 1:
                changed.append(
                    {
                        "piece": name[:-4],
                        "frame": int(fr),
                        "slice": int(g[0][1]),
                        "labels": [
                            [t[3].split("|")[0], t[4], t[5], oplace[int(t[2])], t[10], t[14]] for t in g
                        ],
                    }
                )
for k in ("Wp", "Kp", "Cp", "Wa", "Ka", "Ca"):
    print(f"{k}  old {SO[k] / F:6.2f}  new {SN[k] / F:6.2f}  diff {(SN[k] - SO[k]) / F:+6.2f}")
print("frames", F, "groups changed", len(changed))
# what the merge hides: per changed group, old groups beyond the best
hid = collections.Counter()
kept = collections.Counter()
for c in changed:
    byold = collections.OrderedDict()
    for lab in c["labels"]:
        byold.setdefault(lab[3], []).append(lab[2])
    bests = [min(v, key=rank) for v in byold.values()]
    top = min(bests, key=rank)
    i = bests.index(top)
    kept["W" + ("p" if top[0] in "tu" else "a")] += 1
    for j, b in enumerate(bests):
        if j != i:
            hid["W" + ("p" if b[0] in "tu" else "a")] += 1
            hid["K" + ("p" if b[1] in "tu" else "a")] += 1
            hid["C" + ("p" if b[2] in "tu" else "a")] += 1
print("kept (group verdict)", dict(kept))
print("hidden old readings", dict(hid))
if len(sys.argv) > 3:
    pathlib.Path(sys.argv[3]).write_text(json.dumps(changed))
