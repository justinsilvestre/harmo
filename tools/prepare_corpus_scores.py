"""Corrects scores whose MusicXML writes a part in the wrong octave."""

import io
import re
import zipfile

# Parts that a score writes an octave away from where they are sung, by score and part id, with the octaves
# to add. In these Monteverdi madrigals from the music21 corpus, the encoder dropped or added the octave of a
# treble clef read an octave lower, so the part lies an octave above the canto or below the tenor or bass
# throughout (its mean pitch is about twelve semitones away from where the voice's range puts it). The analyses
# were written from the sung pitches: their inversions follow the corrected voices.
OCTAVE_CORRECTIONS = {
    "monteverdi/madrigal.3.2.mxl": {"P3": 1},  # Alto, mean G3 under a tenor around D4
    "monteverdi/madrigal.3.3.mxl": {"P3": 1},  # Alto, mean F3
    "monteverdi/madrigal.3.4.mxl": {"P3": 1, "P5": -1},  # Alto, mean F3; Basso, mean G4 above the tenor
    "monteverdi/madrigal.3.5.mxl": {"P3": -1},  # Alto, mean D5 above the canto
    "monteverdi/madrigal.3.10.mxl": {"P3": 1},  # Alto, mean F3
    "monteverdi/madrigal.4.6.mxl": {"P3": -1, "P4": -1},  # Alto, mean D5, and tenor, mean A4, above the canto
    "monteverdi/madrigal.4.9.mxl": {"P3": -1, "P4": -1},  # third and fourth voices, means D5 and G#4
    "monteverdi/madrigal.5.4.mxl": {"P3": 1},  # Alto, mean G3
    "monteverdi/madrigal.5.6.mxl": {"P3": 1},  # Alto, mean G3
}
OCTAVE = re.compile(r"<octave>(\d)</octave>")


def corrected_score(name, data):
    """Returns the bytes of a compressed MusicXML score with the parts that OCTAVE_CORRECTIONS lists for
    `name` moved by their octaves, or the bytes unchanged."""
    shifts = OCTAVE_CORRECTIONS.get(name)
    if shifts is None:
        return data
    source = zipfile.ZipFile(io.BytesIO(data))
    output = io.BytesIO()
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as target:
        for entry in source.infolist():
            content = source.read(entry)
            if entry.filename.endswith(".xml") and not entry.filename.startswith("META"):
                content = shift_parts(content, shifts)
            target.writestr(entry, content)
    return output.getvalue()


def shift_parts(content, shifts):
    """Moves the notes of each part in `shifts` by its number of octaves, keeping the file's encoding."""
    encoding = "utf-16" if content[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8"
    text = content.decode(encoding)
    for part, octaves in shifts.items():
        start = re.search(rf"<part id=[\"']{part}[\"']", text).start()
        end = text.index("</part>", start)
        body = OCTAVE.sub(
            lambda match, octaves=octaves: f"<octave>{int(match.group(1)) + octaves}</octave>",
            text[start:end],
        )
        text = text[:start] + body + text[end:]
    return text.encode(encoding)
