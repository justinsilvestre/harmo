"""What an author's reading is, and whether a reading of harmo's says the same."""

from dataclasses import dataclass

from lib import chords, conventions, figures


@dataclass(frozen=True)
class Reading:
    """What is looked for: a chord in a key, a key alone or a chord alone. The parts that are not asked are None.
    `notes` holds the members and bass of the chord where they are known. A reading that isn't `is_named` is written in
    a way that harmo's notation has no place for, so that no reading of harmo's can say it."""

    figure: str | None = None
    key: str | None = None
    notes: tuple | None = None
    is_named: bool = True

    def is_said_by(self, row):
        """Returns whether a row of harmo's table says this."""
        if not self.is_named:
            return False
        if self.key is None:
            return self.has_notes_of(row)
        if self.key != row["key"]:
            return False
        return self.figure is None or conventions.means(self.figure, row["figure"], rules_of(row))

    def has_notes_of(self, row):
        """Returns whether a row has the same notes over the same bass, and the same key where one is asked."""
        if self.notes is None or self.key not in (None, row["key"]):
            return False
        inversion = conventions.split_figure(row["figure"])[1]
        is_dim7 = not self.is_named and chords.is_same_dim7(self.notes, row["notes"])
        return is_dim7 or chords.is_same_chord(self.notes, row["notes"], inversion)

    def has_triad_of(self, row):
        """Returns whether a row has this chord in any key, perhaps with another inversion or seventh."""
        return self.notes is not None and chords.is_same_triad(self.notes, row["notes"])

    def has_chord_of(self, row):
        """Returns whether a row has this chord in this key, perhaps with another inversion or seventh."""
        if self.key not in (None, row["key"]):
            return False
        is_same_numeral = (
            self.is_named and self.figure and conventions.same_numeral(self.figure, row["figure"])
        )
        return (
            bool(is_same_numeral) or self.is_said_by(row) or self.has_triad_of(row) or self.has_notes_of(row)
        )

    def has_key_of(self, row):
        return self.key == row["key"]

    def name(self):
        """Returns the name by which harmo can be asked for it, or None."""
        return f"{self.figure} in {self.key}" if self.figure and self.is_named else None


def rules_of(row):
    return {reason["rule"] for reason in row["reasons"]}


def parse_reading(text, asks=None):
    """Reads what an author holds, as FORMAT.md writes it. Where `asks` is not given, the text itself tells. Only a key
    that is none raises ValueError."""
    if asks == "chord":
        return _parse_chord(text)
    if asks == "key" or not (" in " in text or ": " in text):
        return _parse_alone(text, asks)
    figure, key = text.rsplit(" in ", 1) if " in " in text else reversed(text.split(": ", 1))
    key = conventions.plain_key(key)
    try:
        plain = conventions.plain_figure(figure, is_minor=key[0].islower())
    except ValueError:
        return Reading(figure.strip(), key, figures.notes_of(figure, key), is_named=False)
    return Reading(plain, key, figures.notes_of(plain, key))


def _parse_chord(text):
    try:
        return Reading(notes=chords.parse_chord(text))
    except ValueError:
        return Reading(figure=text, is_named=False)


def _parse_alone(text, asks):
    try:
        return Reading(key=conventions.plain_key(text))
    except ValueError:
        if asks:
            raise
        return _parse_chord(text)
