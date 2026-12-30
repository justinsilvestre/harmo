"""Runs the tool from end to end on the invented passages, with the binary that HARMO_BINARY names or the release build."""

import json
import os
import tempfile
import unittest
from pathlib import Path

from lib import sheets
from lib.evaluate import evaluate
from lib.grounds import mapped_rules
from lib.harmo import Harmo
from lib.passages import Collection
from lib.paths import BINARY, FOLDER, ROOT
from lib.tell import WIDTH, tell_totals
from lib.totals import totals

HARMO = Harmo(Path(os.environ.get("HARMO_BINARY", BINARY)))
MADE_UP = Collection(FOLDER / "tests" / "made_up", ROOT / "tests" / "fixtures")


@unittest.skipUnless(HARMO.binary.exists(), "harmo isn't built")
class Whole(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.results = evaluate(MADE_UP, HARMO)

    def test_every_passage_is_judged(self):
        self.assertEqual([result.get("error") for result in self.results], [None, None, None])

    def test_the_common_chord_is_heard_in_both_keys(self):
        """The passage allows either key, so either may come first."""
        end = self.results[1]["moments"][0]["end"]
        found = [end["author"]["status"], *(other["status"] for other in end["others"])]
        self.assertIn(sorted(found), (["first", "lower"], ["first", "first"]))

    def test_a_ninth_chord_stays_in_the_set_without_a_name(self):
        self.assertEqual(self.results[2]["moments"][0]["end"]["author"]["status"], "no name")

    def test_what_comes_first_instead_is_told(self):
        self.assertEqual(self.results[2]["moments"][0]["instead"]["first"], ["V7 in C"])

    def test_the_report_has_no_long_lines(self):
        run = {"set": "open", "binary": "", "made": "", "totals": totals(self.results)}
        self.assertLessEqual(max(map(len, tell_totals(run).splitlines())), WIDTH)

    def test_a_reading_harmo_cannot_write_is_told(self):
        self.assertEqual(HARMO.unwritable(["V9 in C", "V7 in C"]), ["V9 in C"])

    def test_a_rule_that_harmo_lacks_is_told(self):
        self.assertEqual(HARMO.lacks({"no.such_rule", "chord.goes_on"}), ["no.such_rule"])

    def test_every_rule_of_the_map_is_in_harmo(self):
        self.assertEqual(HARMO.lacks(mapped_rules()), [])

    def test_the_second_reading_of_a_score_comes_from_the_cache(self):
        score = ROOT / "tests" / "fixtures" / "cadence.musicxml"
        with tempfile.TemporaryDirectory() as folder:
            kept = Harmo(HARMO.binary, Path(folder))
            both = [kept.tables(score, [0, 1]) for _ in range(2)]
            self.assertEqual((both[0], len(list(Path(folder).rglob("*.gz")))), (both[1], 1))

    def test_an_answer_is_counted(self):
        run = {"passages": json.loads(json.dumps(self.results))}
        answered = sheets.with_answers(
            run, [{"id": "made-up-modulation", "at": "4.1", "asks": "key", "answer": "partly"}]
        )
        self.assertEqual(totals(answered["passages"])["reasons"]["judged"], {"partly": 1})


class Cutting(unittest.TestCase):
    TEXT = "Heard as vii°⁶/V in C, it is one.\nHeard as V⁴₃ in G, another.\nNothing named."

    def test_lines_about_other_readings_go(self):
        self.assertNotIn("another", sheets.cut(self.TEXT, ["viio6/V in C"]))

    def test_lines_about_the_reading_and_about_none_stay(self):
        self.assertEqual(len(sheets.cut(self.TEXT, ["viio6/V in C"]).splitlines()), 2)


if __name__ == "__main__":
    unittest.main()
