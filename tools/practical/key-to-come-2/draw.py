"""Draws a blind sample of the readings that naming a common chord only in a key to come or tonicized around it
(docs/design/listener-state.md, decision 6) adds and drops, with readings kept beside those added.

As tools/practical/opening-key/draw.py.

usage (from the repository root):
  ./target/release/harmo compare-runs BEFORE.json AFTER.json --json > compare.jsonl
  python3 tools/practical/key-to-come-2/draw.py compare.jsonl DIR SEED
  python3 tools/practical/opening-key/texts.py DIR/sample.json WORK_DIR DIR/text DIR/places.json
"""

import importlib.util
import pathlib

PATH = pathlib.Path(__file__).parent.parent / "opening-key" / "draw.py"
spec = importlib.util.spec_from_file_location("opening_key_draw", PATH)
opening_key = importlib.util.module_from_spec(spec)
spec.loader.exec_module(opening_key)

opening_key.draw_sample(opening_key.QUOTAS, "V")
