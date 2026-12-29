# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Runs the tests of this tool.

usage: uv run tools/expert_passages/test.py [--harmo BINARY]

The tests that need harmo are left out where the binary isn't built.
"""

import os
import sys
import unittest

from lib.paths import FOLDER


def main():
    if "--harmo" in sys.argv:
        os.environ["HARMO_BINARY"] = os.path.abspath(sys.argv[sys.argv.index("--harmo") + 1])
    tests = unittest.defaultTestLoader.discover(
        str(FOLDER / "tests"), pattern="*.py", top_level_dir=str(FOLDER)
    )
    sys.exit(0 if unittest.TextTestRunner().run(tests).wasSuccessful() else 1)


if __name__ == "__main__":
    main()
