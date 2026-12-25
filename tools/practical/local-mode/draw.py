"""Draws a blind sample of the readings that holding a major local tonic in both modes (docs/design/listener-state.md,
decision 63) adds and drops, with readings kept beside those added.

As tools/practical/opening-key/draw.py, with fewer readings dropped, since the decision drops few.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/local-mode/draw.py compare.jsonl DIR SEED
  python3 tools/practical/opening-key/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json
"""

import importlib.util
import pathlib

PATH = pathlib.Path(__file__).parent.parent / "opening-key" / "draw.py"
spec = importlib.util.spec_from_file_location("opening_key_draw", PATH)
opening_key = importlib.util.module_from_spec(spec)
spec.loader.exec_module(opening_key)

# How many readings to draw of each side: the acceptable ones, and the others.
QUOTAS = {"added": (8, 16), "dropped": (4, 4), "kept": (8, 8)}

opening_key.draw_sample(QUOTAS, "Y")
