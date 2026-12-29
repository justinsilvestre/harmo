"""The ways of writing that say the same. This is the only place where two different figures count as one reading.

Each convention stands in CONVENTIONS with an example. They follow "What counts as written differently" in
docs/measures.md, except that nothing here depends on the music around the moment.
"""

import re
import unicodedata

CONVENTIONS = [
    ("symbols", "vii°7 = viio7, ii%65 = iiø65, ♭II6 = bII6, V⁶₅ = V65, E- = Eb"),
    ("order", "C: V/V = V/V in C. V/V in C is not taken for V in G, which is another key"),
    ("inversions", "V42 = V2, V53 = V"),
    ("Neapolitan", "N6 = bII6"),
    ("augmented sixths", "It+6 = It6, Fr+6 = Fr6 = Fr43, Ger+6 = Ger6 = Ger65"),
    ("raised and lowered degrees in minor", "#viio7 in a = viio7 in a, bVI in a = VI in a"),
    ("leading-tone chord of a degree in either mode", "viio7/v = viio7/V, viio7/III = viio7/iii"),
    ("slashes between numbers", "V6/5 = V65"),
    ("cadential six-four", "recorded as I64, i64 in minor, and never as V64: Cad64 = V64-53 = I64"),
    (
        "cadential six-four as the dominant it delays",
        "author's I64 or i64 = harmo's V, where harmo says that V is delayed",
    ),
]

# The rule by which harmo names the dominant on the bass of a six-four that sounds.
DELAYED_DOMINANT = "chord.propose_cadential_dominant"
SYMBOLS = str.maketrans(
    {"°": "o", "º": "o", "♭": "b", "♯": "#", "%": "ø", "Ø": "ø", "–": "-", "−": "-", " ": ""}
)
WHOLE_FIGURES = [
    (re.compile(r"^N(6?)$"), r"bII\1"),
    (re.compile(r"^It(?:\+?6)?$"), "It6"),
    (re.compile(r"^Fr(?:\+?6|\+?43)?$"), "Fr43"),
    (re.compile(r"^Ger(?:\+?6|\+?65)?$"), "Ger65"),
    (re.compile(r"42$"), "2"),
    (re.compile(r"(?<!\d)53$"), ""),
]
CADENTIAL = re.compile(r"^(?:Cad(?:64)?|V64-?53)$", re.IGNORECASE)
# harmo writes V? where only one note of a chord sounds.
FIGURE = re.compile(
    r"^(?P<shift>[b#]*)(?P<numeral>It|Fr|Ger|[ivIV]+)(?P<quality>[oø+]?)(?P<inversion>\d*)\??$"
)


def plain_figure(figure, is_minor=False):
    """Returns a figure in harmo's notation, or raises ValueError where it is no figure."""
    figure = unicodedata.normalize("NFKC", str(figure)).translate(SYMBOLS)
    if CADENTIAL.match(figure):
        return "i64" if is_minor else "I64"
    chord, *degree = re.sub(r"(\d)/(?=\d)", r"\1", figure).split("/")
    for pattern, written in WHOLE_FIGURES:
        chord = pattern.sub(written, chord)
    if is_minor and not degree:
        chord = re.sub(r"^#(?=vii?(?![ivIV]))|^b(?=(?:III|VII?)(?![ivIV]))", "", chord)
    if not FIGURE.match(chord) or len(degree) > 1 or any(not FIGURE.match(part) for part in degree):
        raise ValueError(f"no figure: {figure}")
    return "/".join([chord, *("V" if part == "v" else part for part in degree)])


def plain_key(key):
    """Returns a key in harmo's notation: C, c, Bb, f#."""
    found = re.match(
        r"^([A-Ga-g])([b#]*)(?:\s*(major|minor|maj|min))?$", key.strip().translate(SYMBOLS).replace("-", "b")
    )
    if not found:
        raise ValueError(f"no key: {key}")
    letter, shift, mode = found.groups()
    letter = letter if mode is None else letter.upper() if mode.startswith("maj") else letter.lower()
    return letter + shift


def split_figure(figure):
    """Returns the numeral with its degree, and the inversion: ("V/V", "65") for V65/V."""
    chord, _, degree = figure.partition("/")
    parts = FIGURE.match(chord)
    quality = "o" if parts["quality"] == "ø" else parts["quality"]
    numeral = parts["shift"] + parts["numeral"] + quality
    degree = degree.lower() if parts["numeral"].lower() == "vii" else degree
    return (f"{numeral}/{degree}" if degree else numeral), parts["inversion"]


def means(author, harmo, rules=()):
    """Returns whether harmo's figure says what the author's says, both plain and in one key."""
    if author == harmo or (same_numeral(author, harmo) and _is_same_leading_tone(author, harmo)):
        return True
    return author in ("I64", "i64") and harmo == "V" and DELAYED_DOMINANT in rules


def _is_same_leading_tone(author, harmo):
    return author.partition("/")[0] == harmo.partition("/")[0]


def same_numeral(author, harmo):
    """Returns whether two figures name one chord, whatever the inversion and with or without a seventh."""
    return split_figure(author)[0] == split_figure(harmo)[0]
