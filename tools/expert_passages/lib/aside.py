"""The part kept aside: one file that shows nothing to a search or a glance, and a log of who opened it and why."""

import base64
import contextlib
import datetime
import io
import tarfile
import tempfile
import textwrap
from pathlib import Path

from lib.passages import Collection

HEADER = "# Passages kept aside. Please don't unpack this by hand: README.md says who may open it, and how.\n"


def pack(folder):
    """Returns the text that holds a folder's `passages` and `scores`, the same for the same files."""
    contents = io.BytesIO()
    with tarfile.open(fileobj=contents, mode="w:xz") as archive:
        for path in sorted(path for path in Path(folder).rglob("*") if path.is_file()):
            entry = tarfile.TarInfo(path.relative_to(folder).as_posix())
            entry.size = path.stat().st_size
            archive.addfile(entry, io.BytesIO(path.read_bytes()))
    return HEADER + "\n".join(textwrap.wrap(base64.b64encode(contents.getvalue()).decode(), 120)) + "\n"


@contextlib.contextmanager
def opened(packed):
    """Unpacks a pack's text into a temporary folder, which is deleted afterwards."""
    contents = base64.b64decode("".join(packed.splitlines()[1:]))
    with tempfile.TemporaryDirectory() as folder:
        with tarfile.open(fileobj=io.BytesIO(contents), mode="r:xz") as archive:
            archive.extractall(folder, filter="data")
        yield Collection(Path(folder) / "passages", Path(folder) / "scores")


def log_opening(log, reason, today=None):
    """Adds the date and the reason to the log, or raises ValueError where no reason is given."""
    reason = " ".join(reason.split())
    if not reason:
        raise ValueError("the part kept aside is opened only for a reason")
    with Path(log).open("a") as lines:
        lines.write(f"{today or datetime.date.today()}  {reason}\n")
