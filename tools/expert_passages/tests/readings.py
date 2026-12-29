import unittest

from lib import nearest
from lib.conventions import means, plain_figure, plain_key
from lib.figures import notes_of
from lib.readings import parse_reading


def row(figure, key="C", notes="C E G", rules=()):
    return {"figure": figure, "key": key, "notes": notes, "reasons": [{"rule": rule} for rule in rules]}


class Notation(unittest.TestCase):
    def test_symbols_are_written_as_harmo_writes_them(self):
        self.assertEqual(plain_figure("vii°7/V"), "viio7/V")

    def test_superscripts_are_numbers(self):
        self.assertEqual(plain_figure("V⁶₅"), "V65")

    def test_the_neapolitan_is_a_lowered_second_degree(self):
        self.assertEqual(plain_figure("N6"), "bII6")

    def test_an_italian_sixth_may_have_a_plus(self):
        self.assertEqual(plain_figure("It+6"), "It6")

    def test_an_inverted_german_sixth_keeps_its_figure(self):
        self.assertEqual(plain_figure("Ger2"), "Ger2")

    def test_an_augmented_triad_keeps_its_sign(self):
        self.assertEqual(plain_figure("III+6"), "III+6")

    def test_the_sixth_degree_of_minor_needs_no_flat(self):
        self.assertEqual(plain_figure("bVI6", is_minor=True), "VI6")

    def test_the_second_degree_of_minor_keeps_its_flat(self):
        self.assertEqual(plain_figure("bII6", is_minor=True), "bII6")

    def test_the_leading_tone_of_minor_needs_no_sharp(self):
        self.assertEqual(plain_figure("#viio7", is_minor=True), "viio7")

    def test_what_is_no_figure_is_refused(self):
        self.assertRaises(ValueError, plain_figure, "tonic")

    def test_a_key_may_have_a_minus_for_a_flat(self):
        self.assertEqual(plain_key("E-"), "Eb")

    def test_a_key_may_name_its_mode(self):
        self.assertEqual(plain_key("F# minor"), "f#")


class SameReading(unittest.TestCase):
    def test_a_key_may_stand_first(self):
        self.assertEqual(parse_reading("C: V/V"), parse_reading("V/V in C"))

    def test_an_applied_dominant_is_not_the_dominant_of_another_key(self):
        self.assertFalse(parse_reading("V/V in C").is_said_by(row("V", "G", "D F# A")))

    def test_a_dominant_six_four_is_no_cadential_one_in_harmo(self):
        self.assertFalse(means("V64", "I64"))

    def test_a_dominant_six_four_is_no_delayed_dominant(self):
        self.assertFalse(means("V64", "V", {"chord.propose_cadential_dominant"}))

    def test_a_cadential_six_four_with_its_resolution_is_one_on_the_tonic(self):
        self.assertEqual(plain_figure("V64-53", is_minor=True), "i64")

    def test_a_true_dominant_six_four_is_no_cadential_one(self):
        self.assertFalse(means("I64", "V64"))

    def test_a_delayed_dominant_is_a_cadential_six_four(self):
        self.assertTrue(means("I64", "V", {"chord.propose_cadential_dominant"}))

    def test_another_dominant_is_not(self):
        self.assertFalse(means("I64", "V"))

    def test_a_leading_tone_chord_may_name_its_degree_in_either_mode(self):
        self.assertTrue(means("viio7/III", "viio7/iii"))

    def test_an_inversion_is_another_reading(self):
        self.assertFalse(parse_reading("V in C").is_said_by(row("V6", notes="G B D")))

    def test_an_inversion_has_the_same_chord(self):
        self.assertTrue(parse_reading("V in C").has_chord_of(row("V65", notes="G B D F")))

    def test_the_other_mode_is_another_chord(self):
        self.assertFalse(parse_reading("IV in C").has_chord_of(row("iv", notes="F Ab C")))


class Nameless(unittest.TestCase):
    def test_a_figure_harmo_has_no_place_for_is_no_error(self):
        self.assertFalse(parse_reading("cto7 in C").is_named)

    def test_no_reading_says_it(self):
        self.assertFalse(parse_reading("iv(add6) in C").is_said_by(row("iv", notes="F Ab C")))

    def test_its_chord_is_known_by_its_notes(self):
        self.assertTrue(parse_reading("V/ii/IV in C").has_notes_of(row("V/V", notes="D F# A")))

    def test_its_notes_in_another_key_are_another_reading(self):
        self.assertFalse(parse_reading("V/ii/IV in C").has_notes_of(row("V", "G", notes="D F# A")))

    def test_a_ninth_chord_has_the_chord_of_the_seventh(self):
        self.assertTrue(parse_reading("V9 in C").has_chord_of(row("V7", notes="G B D F")))

    def test_a_common_tone_chord_may_be_spelled_otherwise(self):
        self.assertTrue(parse_reading("cto7/I in C").has_notes_of(row("viio7/iii", notes="F# A C Eb")))

    def test_a_key_that_is_none_is_an_error(self):
        self.assertRaises(ValueError, parse_reading, "V in H")

    def test_an_augmented_dominant_has_its_seventh_in_the_bass(self):
        self.assertEqual(notes_of("V+42/IV", "C"), ((0, 4, 8, -2), -2))

    def test_the_leading_tone_of_minor_is_raised(self):
        self.assertEqual(notes_of("viio7", "a")[1], 8)


class Nearest(unittest.TestCase):
    def near(self, name, *rows, asks="reading"):
        ranked = [({**one, "rank": 1}) for one in rows]
        return nearest.instead([(ranked, 1)], [parse_reading(name)], asks)["nearest"]

    def test_an_inversion_is_the_same_chord(self):
        self.assertEqual(self.near("I in C", row("I6")), nearest.KINDS[0])

    def test_the_dominant_of_the_dominant_is_the_chord_of_another_key(self):
        self.assertEqual(self.near("V/V in C", row("V", "G", "D F# A")), nearest.KINDS[1])

    def test_another_chord_may_keep_the_key(self):
        self.assertEqual(self.near("I in C", row("vi", notes="A C E")), nearest.KINDS[2])

    def test_neither_may_be_the_same(self):
        self.assertEqual(self.near("I in C", row("V", "G", "D F# A")), nearest.KINDS[3])

    def test_the_nearest_of_those_that_tie_counts(self):
        self.assertEqual(self.near("I in C", row("V", "G", "D F# A"), row("IV", "G")), nearest.KINDS[1])

    def test_where_only_the_key_is_asked_nothing_is_nearest(self):
        self.assertIsNone(self.near("C", row("V", "G", "D F# A"), asks="key"))


class ChordAlone(unittest.TestCase):
    def test_a_chord_is_known_by_its_notes_and_bass(self):
        seventh = row("viio65/iii", notes="D# F# A C")
        self.assertTrue(parse_reading("D# dim7 / F#", "chord").is_said_by(seventh))

    def test_another_bass_is_another_chord(self):
        self.assertFalse(parse_reading("C major / E", "chord").is_said_by(row("I")))

    def test_another_bass_leaves_the_triad(self):
        self.assertTrue(parse_reading("C major / E", "chord").has_chord_of(row("I")))

    def test_the_quality_may_be_written_out(self):
        self.assertTrue(parse_reading("G dominant seventh", "chord").is_said_by(row("V7", notes="G B D F")))

    def test_a_french_sixth_has_harmos_notes(self):
        self.assertTrue(parse_reading("D Fr+6", "chord").is_said_by(row("Fr43", "c", "D F# Ab C")))

    def test_a_german_sixth_has_harmos_notes(self):
        self.assertTrue(parse_reading("D# Ger+6 / F", "chord").is_said_by(row("Ger65", "a", "D# F A C")))


if __name__ == "__main__":
    unittest.main()
