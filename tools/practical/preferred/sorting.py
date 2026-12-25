"""Sorts the readings offered at a moment by the proposed line between preferred and possible readings
(docs/design/preferred-readings.md, "The first proposal").

It reads what `harmo doubtful RUN.json` writes for each piece with dump.patch applied and HARMO_PREF_DUMP naming a
folder: one line for each stretch of the music in which nothing changes, with the readings offered and what the
comparisons find in each.
"""

import hashlib
import json
from collections import defaultdict

CHANGE_OF_KEY = 9.3516  # the cost of a change of key, as crates/harmo/src/offers/order/cost.rs has it
STRONG, BEAT = 3, 2  # the metric levels at which a bar or a half bar starts, and a beat
GROUPS = ("first", "strong", "moment", "key", "open", "left key", "possible")


class Reading:
    """A reading offered, with the comparisons' findings that the line uses."""

    def __init__(self, entry, rank):
        self.label, self.verdicts, self.option_of, self.exact, facts = entry
        self.rank = rank
        self.key = self.label.split(":")[0]
        self.unexplained = facts[0] + facts[1]
        self.unexplained_in_part, *_ = facts[14]
        self.passage_gap, self.bars_gap, self.key_speaks = facts[15:18]
        self.sounds_whole, self.another_stated, self.outside = facts[20:23]
        self.root, self.quality, self.inversion, self.applied_to = facts[29:33]
        self.triad = self.quality.replace("Seventh", "").replace("Dominant", "Major").replace("Half", "")

    @property
    def chord(self):
        return self.root, self.quality, self.inversion


class Stretch:
    """A stretch of the music with the same notes, labels and readings; times are in eighths of a quarter note."""

    def __init__(self, line):
        entry = json.loads(line)
        self.piece, self.first, self.length, self.place = entry["p"], entry["f"], entry["n"], entry["pl"]
        self.level, self.experts, self.thin = entry["level"], entry["x"], entry["thin"]
        sizes = [int(size) for size in entry["t"].split(",")] if entry["t"] else [1] * len(entry["r"])
        ranks = [rank for rank, size in enumerate(sizes) for _ in range(size)]
        self.readings = [Reading(reading, rank) for reading, rank in zip(entry["r"], ranks)]
        self.strong_firsts, self.given_way = set(), set()


def half(piece):
    """Returns the half of the pieces that a piece falls in: the line was chosen on one and checked on the other."""
    return "choose" if int(hashlib.md5(piece.encode()).hexdigest(), 16) % 2 == 0 else "check"


def stretches(path):
    """Returns the stretches of a piece, each knowing what ranked first at the last strong beat, and which readings have
    since given way: at a beat from there on, the notes stated another chord in full."""
    found = [Stretch(line) for line in path.read_text().splitlines()]
    firsts, given_way = set(), set()
    for stretch in found:
        if stretch.level >= STRONG:
            firsts = {reading.label for reading in stretch.readings if reading.rank == 0}
            given_way = set()
        if stretch.level >= BEAT:
            given_way = given_way | {reading.label for reading in stretch.readings if reading.another_stated}
        stretch.strong_firsts, stretch.given_way = firsts, given_way
    return found


def chords_of_the_moment(readings, preferred):
    """Reason 2: in a preferred key, the chord that holds every note sounding and explains this part of the beat best."""
    added = set()
    for key in {readings[i].key for i in preferred}:
        in_key = [i for i, reading in enumerate(readings) if reading.key == key]
        ahead = readings[min(preferred & set(in_key), key=lambda i: readings[i].rank)]
        best = min(in_key, key=lambda i: (readings[i].unexplained_in_part, readings[i].rank))
        reading = readings[best]
        better = reading.unexplained_in_part < ahead.unexplained_in_part
        if better and reading.sounds_whole and reading.outside == 0:
            added.add(best)
    return added


def close_keys(readings, preferred):
    """Reason 3: a preferred chord in another key close to the first. Returns those for whose key something more
    speaks, and the rest."""
    least = min(reading.passage_gap for reading in readings)
    spoken_for, all_close = set(), set()
    for i, reading in enumerate(readings):
        for j in preferred:
            held = readings[j]
            if i in preferred or reading.key == held.key or reading.chord != held.chord:
                continue
            if reading.passage_gap - least < CHANGE_OF_KEY:
                all_close.add(i)
                if reading.bars_gap < held.bars_gap or reading.key_speaks:
                    spoken_for.add(i)
    return spoken_for, all_close - spoken_for


def other_answers(readings, preferred, narrowed):
    """Reason 4: the other answer to an open question (seventh, bass, V or vii°), with no more notes unexplained;
    narrowed, only V⁷ where vii° is preferred."""
    added = set()
    for j in preferred:
        held = readings[j]
        for i, reading in enumerate(readings):
            if i in preferred or reading.key != held.key or reading.unexplained > held.unexplained:
                continue
            same_root = reading.root == held.root
            seventh = same_root and reading.quality != held.quality and reading.triad == held.triad
            bass = same_root and reading.quality == held.quality
            kinds = {reading.quality[:4], held.quality[:4]}
            dominant = kinds in ({"Domi", "Dimi"}, {"Domi", "Half"})
            dominant = dominant and (reading.root - held.root) % 12 in (4, 8)
            if (
                dominant
                and reading.quality == "DominantSeventh"
                or not narrowed
                and (seventh or bass or dominant)
            ):
                added.add(i)
    return added


def sort(stretch, narrowed=False):
    """Returns the group of each reading offered: the first reason found to prefer it, or "left key" (a preferred chord
    in a close key for which nothing more speaks) or "possible". `narrowed` gives the line as the blind test suggests
    changing it: the chord of the strong beat only until a later beat states another chord in full, and of the open
    questions only V⁷ for vii°."""
    readings = stretch.readings
    group = {i: "first" for i, reading in enumerate(readings) if reading.rank == 0}

    def add(name, found):
        group.update({i: name for i in found if i not in group})

    strong = stretch.strong_firsts - stretch.given_way if narrowed else stretch.strong_firsts
    add("strong", {i for i, reading in enumerate(readings) if reading.label in strong})
    add("moment", chords_of_the_moment(readings, set(group)))
    spoken_for, left = close_keys(readings, set(group))
    add("key", spoken_for)
    add("open", other_answers(readings, set(group), narrowed))
    add("left key", left)
    return [group.get(i, "possible") for i in range(len(readings))]


def by_group(groups):
    """Returns the places of the readings of each group."""
    places = defaultdict(list)
    for i, name in enumerate(groups):
        places[name].append(i)
    return places
