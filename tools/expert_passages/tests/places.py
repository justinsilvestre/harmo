import unittest

from lib import checks, moments, places

PRINTED = """\
m0     1        0.000 len 1     level 2  G4*
m1     1        1.000 len 2     level 4  C3* E4*
m1     3        3.000 len 6     level 3
m3     2        9.000 len 3     level 3  C3*
"""
SLICES = places.parse_slices(PRINTED)


class Places(unittest.TestCase):
    def test_a_line_without_notes_is_a_slice(self):
        self.assertEqual(len(SLICES), 4)

    def test_a_place_within_a_slice_is_in_it(self):
        self.assertEqual(places.slice_at(SLICES, places.time_of(SLICES, "1.2")), 1)

    def test_the_beat_may_have_a_fraction(self):
        self.assertEqual(places.time_of(SLICES, "1.2.5"), 2.5)

    def test_a_measure_may_begin_before_its_first_slice(self):
        self.assertEqual(places.time_of(SLICES, "3.1"), 8)

    def test_a_measure_without_a_slice_lies_between_its_neighbors(self):
        self.assertEqual(places.time_of(SLICES, "2.1"), 4.5)

    def test_a_measure_past_the_end_is_no_place(self):
        self.assertFalse(places.is_place(SLICES, "9.1"))

    def test_a_reading_that_lasts_takes_part_of_a_slice(self):
        self.assertEqual(places.slices_between(SLICES, 2, 5), [(1, 1), (2, 2)])

    def test_a_reading_may_hold_to_the_end_of_the_score(self):
        self.assertEqual(moments.span_of({"at": "1.3", "to": "end"}, SLICES), [(2, 6), (3, 3)])

    def test_the_end_of_the_score_is_no_problem(self):
        self.assertEqual(self.problems("end"), [])

    def test_a_reading_that_ends_before_it_begins_is_told(self):
        self.assertEqual(self.problems("1.1"), ["moment 1.3: 1.1 doesn't come after 1.3"])

    def problems(self, to):
        moment = {
            "at": "1.3",
            "to": to,
            "asks": "key",
            "accepts": [{"reading": "G", "stands": "chosen"}],
            "stated": "words",
            "reasons": [],
        }
        passage = {field: "x" for field in checks.REQUIRED} | {"page": "1", "kinds": ["other"]}
        return checks.problems_of({**passage, "moments": [moment]}, "x", SLICES)


if __name__ == "__main__":
    unittest.main()
