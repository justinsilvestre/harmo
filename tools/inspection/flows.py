"""Counts the music that later listening corrects and the music it spoils, on `tune`.

usage: uv run tools/inspection/flows.py WORK_DIR

At each change in the notes it compares two readings with the main analysis: the reading held at
the moment (the first reading offered two quarter notes later) and the main line. A label matches when
its key and its figure are the expert's, as `harmo inspect` writes them. Music is weighted by its
length. The music the main line loses is split by what it has wrong there.
Each line also gives the share of its music where the expert's label is among the readings offered
(`offered.joint`) on the span of the main line that covers it.
"""

import bisect
import collections
import sys
from concurrent.futures import ThreadPoolExecutor

import corpus

LAG = 2.0


def held_at_the_moment(document):
    """Returns, for each slice, the reading that the best hypothesis LAG quarter notes later gives it."""
    starts = [piece_slice["start"] for piece_slice in document["slices"]]
    held, segments = {}, []
    for index, moment in enumerate(document["moments"]):
        if moment["segments"]:
            first = moment["segments"][0]["start"]
            segments = [segment for segment in segments if segment["start"] < first] + moment["segments"]
        # This beam is the last to begin within LAG of the slices from `earliest` on.
        earliest = bisect.bisect_left(starts, starts[index] - LAG)
        latest = bisect.bisect_left(starts, starts[index + 1] - LAG) if index + 1 < len(starts) else index + 1
        for read in range(earliest, min(latest, index + 1)):
            held[read] = corpus.reading_at(segments, starts[read])
    return held


def kind_of_loss(rows, at, first, held):
    """Names what the main line has wrong where the reading held at the moment was right."""
    expert_key = rows[at]["expert"]["key"]
    if first is None or first["key"] == expert_key:
        same_chord = first and (first["root"], first["quality"]) == (held["root"], held["quality"])
        return "in the key: only the inversion" if same_chord else "in the key: another chord"
    other = lambda found: next(
        (row["expert"]["key"] for row in found if row["expert"]["key"] != expert_key), None
    )
    following, before = other(rows[at + 1 :]), other(reversed(rows[:at]))
    if first["key"] == following == before:
        return "key: the key on both sides (the excursion is not taken)"
    if first["key"] == following:
        return "key: the next key, taken early"
    return "key: the previous key, kept late" if first["key"] == before else "key: another key"


def flows_of(work, pieces, pid):
    """Returns the lengths of music by (first right, held right), the same where the expert's label is offered,
    and the lost music by kind."""
    rows = corpus.labelled_rows(work, pid)
    counts, offered, losses = collections.Counter(), collections.Counter(), collections.Counter()
    if not rows:
        return counts, offered, losses
    document = corpus.analysis(pid, pieces)
    held = held_at_the_moment(document)
    times = [row["time"] for row in rows]
    for index, piece_slice in enumerate(document["slices"]):
        at = bisect.bisect_right(times, piece_slice["start"] + 1e-9) - 1
        if at < 0:
            continue
        expert = corpus.label(rows[at]["expert"])
        span = corpus.span_at(document["segments"], piece_slice["start"])
        first = span and span["reading"]
        length = piece_slice["end"] - piece_slice["start"]
        right = (corpus.label(first) == expert, corpus.label(held.get(index)) == expert)
        counts[right] += length
        if span and expert in {corpus.label(entry["reading"]) for entry in span["offered"]["joint"]}:
            offered[right] += length
        if right == (False, True):
            losses[kind_of_loss(rows, at, first, held[index])] += length
    return counts, offered, losses


def main():
    work = sys.argv[1]
    pieces = corpus.manifest()
    counts, offered, losses = collections.Counter(), collections.Counter(), collections.Counter()
    with ThreadPoolExecutor(8) as pool:
        for piece_counts, piece_offered, piece_losses in pool.map(
            lambda pid: flows_of(work, pieces, pid), corpus.tune_pieces(pieces)
        ):
            counts.update(piece_counts)
            offered.update(piece_offered)
            losses.update(piece_losses)
    music = sum(counts.values())
    share = lambda length: f"{100 * length / music:5.1f}%"
    print(f"{music:.0f} quarter notes of tune")
    print(
        f"main line right {share(counts[True, True] + counts[True, False])}, held at the moment right {share(counts[True, True] + counts[False, True])}"
    )
    print(f"expert's label offered {share(sum(offered.values()))}")
    for right, name in (
        ((True, True), "right at the moment and in the main line"),
        ((True, False), "wrong at the moment, right in the main line"),
        ((False, True), "right at the moment, wrong in the main line"),
        ((False, False), "wrong in both"),
    ):
        print(f"{name} {share(counts[right])}; expert's label offered in {share(offered[right])}")
    for kind, length in losses.most_common():
        print(f"  {share(length)} {kind}")


main()
