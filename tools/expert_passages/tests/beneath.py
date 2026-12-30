import unittest

from lib import totals
from lib.beneath import judge_beneath


def statement(reading, main, how="passing"):
    def named(text):
        return dict(zip(("figure", "key"), text.split(" in "), strict=True))

    return {"reading": named(reading), "main": named(main), "how": how, "says": f"{reading} decorates {main}"}


def moment(name, main=None):
    decorates = main and {"reading": main, "how": "passing"}
    return {
        "asks": "reading",
        "accepts": [{"reading": name, "stands": "chosen"}],
        "decorates": decorates,
    }


PASSING = statement("viio6 in C", "I6 in C")


class Beneath(unittest.TestCase):
    def test_the_authors_main_chord_counts_over_any_bass(self):
        found = judge_beneath(moment("viio6 in C", main="I in C"), [(PASSING, 1)])
        self.assertEqual(found["verdict"], "as the author")

    def test_another_main_chord_is_told(self):
        found = judge_beneath(moment("viio6 in C", main="V in C"), [(PASSING, 1)])
        self.assertEqual(found["verdict"], "another chord")

    def test_what_is_said_for_the_longest_part_decides(self):
        found = judge_beneath(moment("viio6 in C", main="I in C"), [(PASSING, 1), (None, 2)])
        self.assertEqual(found["verdict"], "silent")

    def test_a_chord_that_the_author_names_without_a_word_of_decorating_is_demoted(self):
        self.assertTrue(judge_beneath(moment("viio6 in C"), [(PASSING, 1)])["demotes"])

    def test_a_chord_between_that_the_author_leaves_unnamed_is_not_demoted(self):
        self.assertFalse(judge_beneath(moment("I in C"), [(PASSING, 1)])["demotes"])

    def test_a_cadential_six_four_is_not_demoted(self):
        delays = statement("I64 in C", "V in C", how="cadential_six_four")
        self.assertFalse(judge_beneath(moment("I64 in C"), [(delays, 1)])["demotes"])

    def test_a_passage_can_be_reached_by_what_is_said_beneath(self):
        verdict = judge_beneath(moment("viio6 in C", main="I in C"), [(PASSING, 1)])
        lower = {"author": {"status": "lower"}}
        judged = {"sure": True, "decorates": {"reading": "I in C"}, "beneath": verdict, "end": lower}
        passage = {"moments": [judged]}
        self.assertEqual(
            [totals.passage_status(passage), totals.passage_status(passage, with_beneath=True)],
            ["missed", "reached"],
        )


if __name__ == "__main__":
    unittest.main()
