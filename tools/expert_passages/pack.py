# /// script
# requires-python = ">=3.12"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Packs a folder of passages and their scores into one file that shows nothing to a search or a glance.

usage: uv run tools/expert_passages/pack.py DIR [--out FILE] [--replace]

DIR holds `passages/` and `scores/`. The file is aside.pack here unless --out names another. Only `--replace` writes over
one that exists.
"""

import argparse
import sys
from pathlib import Path

from lib.aside import pack
from lib.paths import PACK


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("dir", type=Path)
    parser.add_argument("--out", type=Path, default=PACK)
    parser.add_argument("--replace", action="store_true")
    args = parser.parse_args()
    if not (args.dir / "passages").is_dir():
        sys.exit("The folder needs a `passages` folder in it.")
    if args.out.exists() and not args.replace:
        sys.exit(f"{args.out} exists. --replace writes over it.")
    args.out.write_text(pack(args.dir))
    print(f"{len(list((args.dir / 'passages').rglob('*.yaml')))} passages packed")


if __name__ == "__main__":
    main()
