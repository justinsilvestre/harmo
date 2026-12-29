"""Where the tool finds its files and puts its output."""

from pathlib import Path

FOLDER = Path(__file__).resolve().parent.parent
ROOT = FOLDER.parent.parent
DATA = ROOT / "data"
PASSAGES = FOLDER / "passages"
SCORES = FOLDER / "scores"
PACK = FOLDER / "aside.pack"
OPENED = FOLDER / "aside-opened.log"
FORMAT = FOLDER / "FORMAT.md"
REASONS_MAP = FOLDER / "reasons_in_harmo.yaml"
PIECE_NAMES = FOLDER / "piece_names.yaml"
OUTPUT = ROOT / "target" / "expert_passages"
CACHE = OUTPUT / "runs"
BINARY = ROOT / "target" / "release" / "harmo"
SMALL_SCORE = ROOT / "tests" / "fixtures" / "cadence.musicxml"


def absolute(text):
    """Reads a folder given on the command line. harmo runs from the root of the repository, so a path from elsewhere
    would lead it astray."""
    return Path(text).resolve()
