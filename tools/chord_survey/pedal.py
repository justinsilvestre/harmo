"""Tests cheaply whether setting a pedal aside would let the expert's chord lead over a held bass.

usage: uv run tools/chord_survey/pedal.py WORK_DIR

A label lies over a pedal, as a listener could know it, when its lowest note is the lowest note of
the label before it, with another root, and that note sounds through both, held or struck again. The
first chord over the note is left alone, since the pedal is known only once a chord above it has
changed. Each such label is scored by the surface split's fit (crates/harmo-bench/src/surface/fit.rs) three ways: with
every note; with the pedal's notes in the bass register removed for every chord ("removed"); and with
them removed only for chords that leave the pedal out ("neutral"), so that it still counts for the
chords it belongs to. For the frames of chord error over these labels, it counts those where the
expert's chord fits better than the one ranked first;
for the frames the reading ranked first has right, those where the expert's chord fits better than every chord on another root.
"""

import collections
import itertools
import sys

import survey

ROOTS = range(12)
CANDIDATES = [(root, quality) for root in ROOTS for quality in survey.TEMPLATES]


def tones(root, quality):
    return {(root + step) % 12 for step in survey.TEMPLATES[quality]}


def weights(notes, start, end):
    """Returns the duration each pitch class sounds within a span."""
    out = collections.Counter()
    for onset, duration, pitch in notes:
        out[pitch % 12] += max(0.0, min(end, onset + duration) - max(start, onset))
    return out


def fit(chord_tones, weight):
    total = sum(weight.values())
    inside = sum(w for pc, w in weight.items() if pc in chord_tones)
    missing = sum(1 for pc in chord_tones if weight[pc] <= 0) / len(chord_tones)
    return 2 * inside - total - 0.3 * total * missing - (0.1 * total if len(chord_tones) == 4 else 0)


def scorer(full, bare, pedal, mode):
    """Returns a function scoring a chord's tones under one of the three ways."""
    if mode == "all":
        return lambda chord_tones: fit(chord_tones, full)
    if mode == "removed":
        return lambda chord_tones: fit(chord_tones, bare)
    return lambda chord_tones: fit(chord_tones, full if pedal in chord_tones else bare)


def pedal_labels(piece):
    """Yields each label heard over a known pedal, with the pedal's pitch."""
    labels = piece.labels.spans
    for before, label in itertools.pairwise(labels):
        if before["reading"]["root"] == label["reading"]["root"] or before["end"] != label["start"]:
            continue
        low = piece.notes.lowest(label["start"], label["end"])
        if low is None or piece.notes.lowest(before["start"], before["end"]) != low:
            continue
        if is_sounding_throughout(piece, low, before["start"], label["end"]):
            yield label, low


def is_sounding_throughout(piece, pitch, start, end):
    """Reports whether a pitch sounds, held or struck again, through a stretch with no gap."""
    spans = sorted((n[0], n[0] + n[1]) for n in piece.notes.between(start, end) if n[2] == pitch)
    reach = start
    for onset, release in spans:
        if onset > reach + 1e-6:
            return False
        reach = max(reach, release)
    return reach >= end - 1e-6


def bass_register(piece, label, pedal):
    """Returns the label's notes without the pedal's pitch class below every other pitch class."""
    notes = piece.notes.between(label["start"], label["end"])
    others = [n[2] for n in notes if n[2] % 12 != pedal % 12]
    ceiling = min(others, default=pedal + 1)
    return notes, [n for n in notes if not (n[2] % 12 == pedal % 12 and n[2] < ceiling)]


def leads(score, expert, rivals):
    return all(score(expert) > score(rival) for rival in rivals)


def main():
    counts = collections.Counter()
    for piece in survey.pieces(sys.argv[1]):
        errors, kinds = {}, {}
        for time, label, segment, how, acceptable in piece.chord_errors():
            if not acceptable:
                errors[round(time / survey.STEP)] = segment["reading"]
                kinds[round(time / survey.STEP)] = how
        for label, pedal in pedal_labels(piece):
            count_label(piece, label, pedal, errors, counts)
            if pedal % 12 not in (survey.members(label["reading"]) or [pedal % 12]):
                first, last = round(label["start"] / survey.STEP), round(label["end"] / survey.STEP)
                counts.update(("kind", kinds[f]) for f in range(first, last) if f in kinds)
    report(counts)


def count_label(piece, label, pedal, errors, counts):
    expert = survey.members(label["reading"])
    if not expert:
        return
    expert = set(expert)
    notes, bare_notes = bass_register(piece, label, pedal)
    full, bare = (weights(n, label["start"], label["end"]) for n in (notes, bare_notes))
    is_inside = pedal % 12 in expert
    first, last = round(label["start"] / survey.STEP), round(label["end"] / survey.STEP)
    rivals = [tones(r, q) for r, q in CANDIDATES if r != survey.pitch_class(label["reading"]["root"])]
    for mode in ("all", "removed", "neutral"):
        score = scorer(full, bare, pedal % 12, mode)
        expert_leads = leads(score, expert, rivals)
        for frame in range(first, last):
            engine = errors.get(frame)
            where = "inside" if is_inside else "outside"
            if engine is None and is_right(piece, label, frame):
                counts[("right", where, mode)] += expert_leads
                counts[("right", where, "frames")] += mode == "all"
            elif engine is not None and survey.members(engine):
                counts[("error", where, mode)] += score(expert) > score(set(survey.members(engine)))
                counts[("error", where, "frames")] += mode == "all"


def is_right(piece, label, frame):
    """Reports whether the reading ranked first at the end names the expert's chord, any inversion, at a frame."""
    segment = piece.segments.at(frame * survey.STEP)
    same = ("root", "quality")
    return bool(segment) and all(segment["reading"][k] == label["reading"][k] for k in same)


def report(counts):
    print("errors over a known pedal that the expert's chord leaves out, by kind:")
    for key, frames in sorted(counts.items(), key=lambda item: -item[1]):
        if key[0] == "kind":
            print(f"  {frames:6d}  {key[1]}")
    print("frames over a known pedal; expert's chord contains the pedal (inside) or not (outside)")
    for kind, what in (("error", "beats the chord ranked first"), ("right", "beats every other root")):
        for where in ("inside", "outside"):
            frames = counts[(kind, where, "frames")]
            shares = "  ".join(
                f"{mode} {counts[(kind, where, mode)]:7d}" for mode in ("all", "removed", "neutral")
            )
            print(f"{kind:5s} {where:7s} {frames:7d} frames; expert {what}: {shares}")


main()
