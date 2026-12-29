"""Chords written by root, quality and bass, such as "F# dim7 / A", as sets of spelled notes."""

import re

# The place of each letter on the line of fifths, and of each member of a chord counted from its root.
LETTERS = {"F": -1, "C": 0, "G": 1, "D": 2, "A": 3, "E": 4, "B": 5}
TRIADS = {"maj": (0, 4, 1), "min": (0, -3, 1), "dim": (0, -3, -6), "aug": (0, 4, 8)}
QUALITIES = {
    **TRIADS,
    "dom7": (0, 4, 1, -2),
    "maj7": (0, 4, 1, 5),
    "min7": (0, -3, 1, -2),
    "dim7": (0, -3, -6, -9),
    "hdim7": (0, -3, -6, -2),
    "minmaj7": (0, -3, 1, 5),
    "aug7": (0, 4, 8, -2),
    "augmaj7": (0, 4, 8, 5),
    "it6": (0, -10, -6),
    "ger6": (0, -10, -6, -9),
    "fr6": (0, 4, -6, -2),
}
OTHER_NAMES = {
    "": "maj", "major": "maj", "M": "maj", "minor": "min", "m": "min", "diminished": "dim", "o": "dim",
    "augmented": "aug", "+": "aug", "7": "dom7", "Mm7": "dom7", "dominant7": "dom7", "major7": "maj7", "M7": "maj7",
    "MM7": "maj7", "minor7": "min7", "m7": "min7", "mm7": "min7", "o7": "dim7", "diminished7": "dim7",
    "halfdim7": "hdim7", "half-dim7": "hdim7", "half-diminished7": "hdim7", "ø7": "hdim7", "ø": "hdim7",
    "m7b5": "hdim7", "mM7": "minmaj7", "It+6": "it6", "It6": "it6", "Ger+6": "ger6", "Ger6": "ger6", "Fr+6": "fr6",
    "Fr6": "fr6",
}  # fmt: skip
BASS_MEMBERS = {"": 0, "7": 0, "6": 1, "65": 1, "64": 2, "43": 2, "2": 3}


def parse_chord(text):
    """Returns (members on the line of fifths from the root, bass or None), or raises ValueError."""
    chord, _, bass = text.replace("♯", "#").replace("♭", "b").replace("°", "o").partition("/")
    found = re.match(r"^\s*([A-G](?:#+|b+)?)\s*(.*?)\s*$", chord)
    quality = found and re.sub(
        r"\s+(seventh|triad)?", lambda gap: "7" if gap[1] == "seventh" else "", found[2]
    )
    quality = OTHER_NAMES.get(quality, quality)
    if quality not in QUALITIES:
        raise ValueError(f"no chord: {text}")
    root = fifths(found[1])
    return tuple(root + step for step in QUALITIES[quality]), (fifths(bass.strip()) if bass.strip() else None)


def fifths(note):
    if not re.match(r"^[A-G](#*|b*)$", note):
        raise ValueError(f"no note: {note}")
    return LETTERS[note[0]] + 7 * note.count("#") - 7 * note[1:].count("b")


def is_same_chord(author, notes, inversion):
    """Returns whether harmo's chord, by its notes from the root and its inversion, is the author's with its bass."""
    members, bass = author
    harmo = [fifths(note) for note in notes.split()]
    if set(harmo) != set(members) or harmo[0] != members[0]:
        return False
    return bass is None or harmo[BASS_MEMBERS.get(inversion, 0) % len(harmo)] == bass


def is_same_dim7(author, notes):
    """Returns whether two diminished sevenths sound the same, however they are spelled."""
    members = {place % 12 for place in author[0]}
    return len(members) == 4 and {(place + 3) % 12 for place in members} == members == _sounding(notes)


def _sounding(notes):
    return {fifths(note) % 12 for note in notes.split()}


def is_same_triad(author, notes):
    """Returns whether two chords have one root and one triad, whatever their bass and seventh."""
    return tuple(fifths(note) for note in notes.split()[:3]) == author[0][:3]
