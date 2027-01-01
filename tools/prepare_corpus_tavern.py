"""Puts back the labels that When in Rome's conversion of the TAVERN variations lost.

TAVERN's joined files write some chords with a name of their own: "Cc" for the cadential six-four, "Gn", "Lt" and
"Fr" for the augmented sixths, "N" for the Neapolitan and "Cto7" for the common-tone diminished seventh. The
conversion read these names before a slash ("Cc/V") but dropped them when they stood alone, and the next label then
started in their place. In bar 3 of K. 573 both analysts wrote a six-four for two beats and then V7, and the converted
files have V7 for the whole bar. The conversion also placed a few other labels at the wrong beat.

tavern_labels.tsv lists each bar with its line in the converted file, the corrected line, and the file and lines of
TAVERN that the labels come from. A bar is listed only if:
- the notes of the TAVERN phrase agree with those of our score there, with the same barlines;
- the bar's other labels are the same in the original and the converted file.
The labels are the analysts' own, even where the notes contradict them. TAVERN gives no inversion for the chords named
above, so they are written as the conversion writes them elsewhere: Cad64, and Ger65, It6 and Fr43 with the lowered
sixth degree in the bass. "Cto7" is written #iio7, the chord that shares its tonic with I.
"""

import csv
from pathlib import Path

TABLE = Path(__file__).resolve().parent / "tavern_labels.tsv"


def tavern_corrections():
    """Returns the corrections of each analysis, by piece and analyst, as pairs of texts to replace in order."""
    inserted, replaced = {}, {}
    for row in read_table():
        key = (row["piece"], row["analyst"])
        if row["converted"]:
            replaced.setdefault(key, []).append((as_line(row["converted"]), as_line(row["corrected"])))
        else:
            inserted.setdefault(key, {}).setdefault(row["after"], []).append(row["corrected"])
    # Bars are inserted first, while the lines they follow still read as published.
    return {
        key: [insertion(after, lines) for after, lines in inserted.get(key, {}).items()]
        + replaced.get(key, [])
        for key in inserted.keys() | replaced.keys()
    }


def read_table():
    with TABLE.open(encoding="utf-8", newline="") as file:
        lines = [line for line in file if not line.startswith("#")]
    return list(csv.DictReader(lines, delimiter="\t", quoting=csv.QUOTE_NONE))


def as_line(text):
    return f"\n{text}\n"


def insertion(after, lines):
    return as_line(after), as_line("\n".join([after, *lines]))
