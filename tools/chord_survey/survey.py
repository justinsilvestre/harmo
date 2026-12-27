"""Shared by the chord survey's tools: the pieces, their notes, and the frames of chord error.

The tools read two environment variables: HARMO, the harmo binary (default target/release/harmo),
and HARMO_DATA, the corpus directory (default data). Each takes a work directory, which
`population.py` fills with one file per piece of `tune`.

A frame is a thirty-second note, as in the bench. A frame of chord error is one where the main
analyst and the main line have the same key and another chord (root, quality or inversion),
and a second analyst, where there is one, agrees with the first.
Each frame says whether it is acceptable: the reading ranked first gets a verdict other than unexplained against
the main analyst (written differently or defensible), or a reading offered there is right, written differently
or defensible, as the page's expert document judges it at the default offer lag.
The survey's population is the frames that are not acceptable, where no acceptable reading is offered.
"""

import bisect
import json
import os
import pathlib
import re

HARMO = os.environ.get("HARMO", "target/release/harmo")
DATA = pathlib.Path(os.environ.get("HARMO_DATA", "data"))
STEP = 0.125
LETTERS = "CDEFGAB"
SEMITONES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
TEMPLATES = {
    "M": (0, 4, 7),
    "m": (0, 3, 7),
    "d": (0, 3, 6),
    "a": (0, 4, 8),
    "Mm7": (0, 4, 7, 10),
    "MM7": (0, 4, 7, 11),
    "mm7": (0, 3, 7, 10),
    "mM7": (0, 3, 7, 11),
    "dm7": (0, 3, 6, 10),
    "dd7": (0, 3, 6, 9),
}
TRIAD_OF = {"MM7": "M", "Mm7": "M", "mm7": "m", "mM7": "m", "dm7": "d", "dd7": "d"}
COLLECTIONS = (
    ("chorales", "Bach chorales"),
    ("monteverdi", "Monteverdi"),
    ("well-tempered", "WTC"),
    ("liedercorpus", "Lieder"),
    ("quartets/beethoven", "Beethoven quartets"),
    ("haydn", "Haydn"),
    ("op20", "Haydn"),
    ("piano_sonatas/mozart", "Mozart sonatas"),
    ("piano_sonatas/beethoven", "Beethoven sonatas"),
    ("/bps/", "Beethoven sonatas"),
    ("tavern", "TAVERN"),
    ("variations", "Variations"),
    ("textbooks", "Textbooks"),
    ("early_choral", "Early choral"),
    ("keyboard_other", "Keyboard other"),
)


def pitch_class(name):
    """Returns the pitch class of a spelled note name such as `F#` or `Bb`; a key's name may be lower case."""
    return (SEMITONES[name[0].upper()] + name.count("#") - name[1:].count("b")) % 12


def members(reading):
    """Returns the pitch classes of a reading's chord from the root up, or None for an augmented sixth."""
    template = TEMPLATES.get(reading["quality"])
    return template and [(pitch_class(reading["root"]) + step) % 12 for step in template]


def bass_of(reading):
    """Returns the pitch class a reading names as its bass, or None where its template is not known."""
    tones = members(reading)
    return tones[reading["inversion"]] if tones and reading["inversion"] < len(tones) else None


def collection(score):
    """Names the collection a score file belongs to."""
    path = score.lower()
    return next((name for part, name in COLLECTIONS if part in path), "other")


def kind(expert, engine):
    """Names how the chord ranked first differs from the expert's; `function` where the chord itself is the same."""
    if pitch_class(expert["root"]) == pitch_class(engine["root"]):
        return _same_root_kind(expert, engine)
    steps = (LETTERS.index(engine["root"][0]) - LETTERS.index(expert["root"][0])) % 7
    return ("root other", "root step", "root third", "root fifth", "root fifth", "root third", "root step")[
        steps
    ]


def _same_root_kind(expert, engine):
    if expert["quality"] == engine["quality"]:
        return "inversion" if expert["inversion"] != engine["inversion"] else "function"
    if TRIAD_OF.get(expert["quality"], expert["quality"]) != TRIAD_OF.get(
        engine["quality"], engine["quality"]
    ):
        return "quality other"
    return (
        "seventh added"
        if engine["quality"] in TRIAD_OF and expert["quality"] not in TRIAD_OF
        else "seventh missing"
    )


def numeral(figure):
    """Strips the inversion figures from a Roman numeral, keeping what it is applied to."""
    return re.sub(r"[0-9]+", "", figure)


class Spans:
    """Labels or segments in order of time, with the one that covers a time."""

    def __init__(self, spans):
        self.spans = spans
        self.starts = [span["start"] for span in spans]

    def at(self, time):
        index = bisect.bisect_right(self.starts, time + 1e-9) - 1
        covers = index >= 0 and self.spans[index]["start"] <= time + 1e-9 < self.spans[index]["end"]
        return self.spans[index] if covers else None


class Notes:
    """The notes of a piece as `[onset, duration, MIDI pitch]`, with what sounds in a stretch of time."""

    def __init__(self, notes):
        self.notes = sorted(notes)
        self.onsets = [note[0] for note in self.notes]
        self.longest = max((note[1] for note in self.notes), default=0)

    def between(self, start, end):
        low = bisect.bisect_left(self.onsets, start - self.longest - 1e-6)
        high = bisect.bisect_left(self.onsets, end - 1e-6)
        return [note for note in self.notes[low:high] if note[0] + note[1] > start + 1e-6]

    def classes(self, start, end):
        return {note[2] % 12 for note in self.between(start, end)}

    def lowest(self, start, end):
        return min((note[2] for note in self.between(start, end)), default=None)


class Piece:
    """One piece as `population.py` wrote it."""

    def __init__(self, document):
        self.id = document["id"]
        self.score = document["score"]
        self.segments = Spans(document["segments"])
        analysts = document["expert"]["analysts"]
        self.labels = Spans(analysts[0]["labels"])
        self.differences = analysts[0]["differences"]
        self.others = [Spans(analyst["labels"]) for analyst in analysts[1:]]
        self.notes = Notes(document["notes"])

    def frames(self):
        """Returns the number of frames the main analyst labels."""
        return sum(label["end"] - label["start"] for label in self.labels.spans) / STEP

    def experts_agree(self, label, time):
        """Reports whether every other analyst gives the main analyst's key and chord at a time."""
        same = ("chord", "inversion", "key")
        seconds = (other.at(time) for other in self.others)
        return all(
            all(second["reading"][k] == label["reading"][k] for k in same) for second in seconds if second
        )

    def chord_errors(self):
        """Yields `(time, label, segment, kind, acceptable)` for each frame of chord error."""
        for difference in self.differences:
            for index in range(round((difference["end"] - difference["start"]) / STEP)):
                time = difference["start"] + index * STEP
                label, segment = self.labels.at(time), self.segments.at(time)
                if not label or not segment or not self.experts_agree(label, time):
                    continue
                if label["reading"]["key"] != segment["reading"]["key"]:
                    continue
                how = kind(label["reading"], segment["reading"])
                if how != "function":
                    yield time, label, segment, how, is_acceptable(difference)


def is_acceptable(difference):
    """Reports whether the reading ranked first is acceptable in a difference, or an acceptable reading is offered."""
    return difference["verdict"] != "unexplained" or difference["acceptable_offered"]


def pieces(work):
    """Yields every piece in a work directory."""
    for path in sorted((pathlib.Path(work) / "pieces").glob("*.json")):
        yield Piece(json.loads(path.read_text()))


def report(counts, total):
    """Prints counts of frames with their share of all labelled frames, the largest first."""
    for name, frames in sorted(counts.items(), key=lambda item: -item[1]):
        print(f"{frames:8d} {100 * frames / total:5.2f}%  {name}")
