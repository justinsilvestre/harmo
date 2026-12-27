"""Counts the music of `tune` where the main line has the wrong key at the start or the end of a piece.

usage: uv run tools/inspection/key_ends.py WORK_DIR

It prints, as shares of the labelled music:
- the pieces whose first or last label the main line gives in another key, by key relation;
- the music from the start of each piece until the main line first has the expert's key,
  and from the last place it has the expert's key to the end;
- the same by collection, and the longest of these stretches;
- whether the expert's key is among the keys offered by layer on the first or last span there.
"""

import collections
import concurrent.futures
import sys

import corpus

STEPS = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}


def pitch_class(key):
    return (STEPS[key[0].lower()] + sum(1 if c == "#" else -1 if c in "b-" else 0 for c in key[1:])) % 12


def relation(expert, engine):
    """Names how the key ranked first relates to the expert's."""
    a, b, major = pitch_class(expert), pitch_class(engine), expert[0].isupper()
    if a == b:
        return "parallel"
    if major != engine[0].isupper() and b == (a + (9 if major else 3)) % 12:
        return "relative"
    if major == engine[0].isupper() and (b - a) % 12 in (5, 7):
        return "a fifth away"
    return "other"


def wrong_stretches(rows):
    """Returns the length with the key wrong from the start, and to the end, of a piece."""

    def leading(ordered):
        length = 0.0
        for row in ordered:
            if row["expert"]["key"] == row["engine"]["key"]:
                return length, False
            length += row["length"]
        return length, True

    head, everywhere = leading(rows)
    tail = 0.0 if everywhere else leading(reversed(rows))[0]
    return head, tail


def collection(pieces, pid):
    return next((s for s in pieces[pid]["sets"] if s.startswith("tune-")), "?")


def offered_keys(work, pieces, pid):
    """Returns the keys offered by layer on the first and on the last span of the main line."""
    spans = corpus.segments(work, pid, pieces)
    return [{k["key"] for k in span["offered"]["keys"]} for span in (spans[0], spans[-1])]


def main():
    work = sys.argv[1]
    pieces = corpus.manifest()
    ids = corpus.tune_pieces(pieces)
    with concurrent.futures.ThreadPoolExecutor(16) as pool:
        labelled = {
            pid: rows
            for pid, rows in zip(ids, pool.map(lambda p: corpus.labelled_rows(work, p), ids))
            if rows
        }
    music = sum(row["length"] for rows in labelled.values() for row in rows)
    share = lambda length: f"{length / music * 100:.2f}%"

    ends = {"first": [], "last": []}
    stretches, by_collection = {}, collections.defaultdict(lambda: [0.0, 0.0])
    for pid, rows in labelled.items():
        for end, row in (("first", rows[0]), ("last", rows[-1])):
            if row["expert"]["key"] != row["engine"]["key"]:
                ends[end].append((pid, row))
        stretches[pid] = wrong_stretches(rows)
        for i, length in enumerate(stretches[pid]):
            by_collection[collection(pieces, pid)][i] += length

    print(f"{len(labelled)} pieces, {music:.0f} quarter notes labelled")
    for end, found in ends.items():
        kinds = collections.Counter(relation(row["expert"]["key"], row["engine"]["key"]) for _, row in found)
        print(f"{end} label in another key: {len(found)} pieces, {dict(kinds)}")
    print(
        f"key wrong from the start: {share(sum(h for h, _ in stretches.values()))};"
        f" to the end: {share(sum(t for _, t in stretches.values()))}, of which"
        f" {share(sum(stretches[p][1] for p, row in ends['last'] if relation(row['expert']['key'], row['engine']['key']) != 'parallel'))}"
        " where the last label's keys are not parallel"
    )
    print("by collection, key wrong from the start and to the end (% of all labelled music):")
    for name, (head, tail) in sorted(by_collection.items()):
        print(f"  {name:32} {share(head):>7} {share(tail):>7}")
    for i, end in enumerate(("start", "end")):
        print(f"longest stretches with the key wrong to the {end}:")
        for pid in sorted(stretches, key=lambda p: -stretches[p][i])[:12]:
            row = labelled[pid][-i]
            print(
                f"  {pid[:70]:70} {stretches[pid][i]:6.1f}  {corpus.label(row['expert'])} | {corpus.label(row['engine'])}"
            )

    with concurrent.futures.ThreadPoolExecutor(16) as pool:
        wanted = sorted({pid for found in ends.values() for pid, _ in found})
        offers = dict(zip(wanted, pool.map(lambda p: offered_keys(work, pieces, p), wanted)))
    for i, (end, found) in enumerate(ends.items()):
        hits = sum(row["expert"]["key"] in offers[pid][i] for pid, row in found)
        print(
            f"{end} label in another key: the expert's key is offered by layer there in {hits} of {len(found)}"
        )


if __name__ == "__main__":
    main()
