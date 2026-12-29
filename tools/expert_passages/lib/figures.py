"""Works out the notes that a figure stands for in a key, also for figures that harmo has no name for."""

import re
import unicodedata

from lib.chords import QUALITIES, TRIADS, fifths
from lib.conventions import SYMBOLS

# The degrees of each scale on the line of fifths, from the tonic. Minor is natural.
MAJOR = (0, 2, 4, -1, 1, 3, 5)
MINOR = (0, 2, -3, -1, 1, -4, -2)
NUMERALS = {name: place for place, name in enumerate(("i", "ii", "iii", "iv", "v", "vi", "vii"))}
CHORD = re.compile(r"^(?P<shift>[b#]*)(?P<numeral>[ivIV]+)(?P<quality>[oø+]?)(?P<rest>.*)$")
SIXTHS = {"It": ("it6", 6), "Ger": ("ger6", 6), "Fr": ("fr6", 2)}
COMMON_TONE = re.compile(r"^cto?(7|65|43|42|2)$", re.IGNORECASE)
# The place in the chord of the note that each inversion has in the bass.
BASS = {"": 0, "7": 0, "9": 0, "add6": 0, "6": 1, "65": 1, "64": 2, "43": 2, "42": 3, "2": 3}
SEVENTHS = {"7", "65", "43", "42", "2", "9"}
MAJOR_SEVENTHS = {(False, "I"), (False, "IV"), (True, "III"), (True, "VI")}


def notes_of(figure, key):
    """Returns (members on the line of fifths from the root, bass) of a figure in a plain key, or None where they can't
    be worked out. A degree after a slash is taken as the tonic, and several are read from the last to the first."""
    parts = re.sub(r"(\d)/(?=\d)", r"\1", unicodedata.normalize("NFKC", figure).translate(SYMBOLS)).split("/")
    tonic, is_minor = fifths(key[0].upper() + key[1:]), key[0].islower()
    for degree in reversed(parts[1:]):
        found = CHORD.match(degree)
        root = found and _root(found, tonic, is_minor)
        if root is None:
            return None
        tonic, is_minor = root, found["numeral"].islower()
    return _chord(parts[0], tonic, is_minor, is_applied=len(parts) > 1)


def _chord(chord, tonic, is_minor, is_applied):
    if COMMON_TONE.match(chord):
        return _common_tone(COMMON_TONE.match(chord)[1], tonic) if is_applied else None
    sixth = re.match(r"^(It|Ger|Fr)(\d*)$", chord)
    if sixth:
        quality, root = SIXTHS[sixth[1]]
        return _placed(tonic + root, QUALITIES[quality], sixth[2])
    found = CHORD.match(chord)
    root = found and _root(found, tonic, is_minor)
    rest = found and found["rest"].replace("(", "").replace(")", "")
    if root is None or rest not in BASS:
        return None
    return _placed(root, _members(found, rest, (tonic, is_minor)), rest)


def _root(found, tonic, is_minor):
    place = NUMERALS.get(found["numeral"].lower())
    if place is None:
        return None
    root = (MINOR if is_minor else MAJOR)[place]
    is_raised = is_minor and not found["shift"] and found["numeral"].islower() and place in (5, 6)
    if is_raised and (place == 6 or found["quality"]):
        root += 7
    return tonic + root + 7 * found["shift"].count("#") - 7 * found["shift"].count("b")


def _members(found, rest, key):
    """Returns a chord's members as steps from its root."""
    is_minor = key[1]
    triad = {"o": "dim", "ø": "dim", "+": "aug"}.get(
        found["quality"], "maj" if found["numeral"].isupper() else "min"
    )
    members = TRIADS[triad]
    if rest == "add6":
        return (*members, 3)
    if rest not in SEVENTHS:
        return members
    name = (is_minor, found["numeral"])
    is_major_seventh = triad == "maj" and (found["shift"] == "b" or name in MAJOR_SEVENTHS)
    if found["shift"] == "b" and found["numeral"] == "VII":
        is_major_seventh = False
    seventh = -9 if found["quality"] == "o" else 5 if is_major_seventh else -2
    ninth = (-5 if is_minor and found["numeral"] == "V" else 2,) if rest == "9" else ()
    return (*members, seventh, *ninth)


def _placed(root, steps, inversion):
    members = tuple(root + step for step in steps)
    return members, members[BASS.get(inversion, 0) % len(members)]


def _common_tone(inversion, tonic):
    """The diminished seventh that keeps the root of the chord it leads to: D# F# A C before C E G."""
    return _placed(tonic + 9, QUALITIES["dim7"], inversion)
