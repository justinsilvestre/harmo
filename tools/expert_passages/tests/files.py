import copy
import tempfile
import unittest
from pathlib import Path

import yaml
from lib import aside, checks, divide, grounds, seen
from lib.paths import DATA, FOLDER
from lib.pieces import read_piece

PASSAGE = {"score": {"file": "x.musicxml"}, "source": "Caplin, Cadence", "page": "228-229"}
MADE_UP = FOLDER / "tests" / "made_up"


def made_up():
    return yaml.safe_load((MADE_UP / "made-up-modulation.yaml").read_text())


def problems(change):
    passage = copy.deepcopy(made_up())
    change(passage)
    return checks.problems_of(passage, "made-up-modulation", None)


class Checks(unittest.TestCase):
    def test_a_passage_as_the_format_asks_has_no_problem(self):
        self.assertEqual(problems(lambda passage: None), [])

    def test_a_missing_field_is_told(self):
        self.assertEqual(problems(lambda passage: passage.pop("bars")), ["bars is missing"])

    def test_a_book_needs_a_page(self):
        self.assertIn("page is missing", problems(lambda passage: passage.update(page=None))[0])

    def test_a_note_in_a_corpus_needs_no_page(self):
        note = {"page": None, "source": "When in Rome corpus, analyst's note"}
        self.assertEqual(problems(lambda passage: passage.update(note)), [])

    def test_reconsiders_may_be_missing(self):
        self.assertEqual(problems(lambda passage: passage.pop("reconsiders")), [])

    def test_a_long_quote_is_told(self):
        self.assertEqual(
            problems(lambda passage: passage.update(quote="a " * 26)), ["the quote has 26 words"]
        )

    def test_an_unknown_kind_is_told(self):
        found = problems(lambda passage: passage.update(kinds=["nonsense"]))
        self.assertEqual(found, ["no such kind of passage: nonsense"])

    def test_a_figure_without_a_name_in_harmo_is_no_problem(self):
        self.assertEqual(
            problems(lambda passage: passage["moments"][0].update(argued_against=["cto7 in C"])), []
        )

    def test_a_key_that_is_none_is_told(self):
        found = problems(lambda passage: passage["moments"][0].update(argued_against=["V in H"]))
        self.assertIn("no key: H", found[0])

    def test_doubt_must_say_why(self):
        found = problems(lambda passage: passage["moments"][2].update(doubt=None))
        self.assertIn("doubt doesn't say why", found[0])

    def test_the_map_has_every_kind_of_reason(self):
        self.assertEqual(checks.kinds_of_reason(), grounds.reasons_map()["kinds"].keys())

    def test_the_format_lists_the_kinds_of_passage(self):
        self.assertTrue({"change of key", "other"} <= checks.kinds_of_passage())


class Pack(unittest.TestCase):
    def packed(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "passages").mkdir()
            Path(folder, "passages", "secret.yaml").write_text("id: secret")
            return aside.pack(folder)

    def test_a_pack_gives_back_its_files(self):
        with aside.opened(self.packed()) as collection:
            self.assertEqual(collection.read(), [{"id": "secret"}])

    def test_a_pack_shows_no_name(self):
        self.assertNotIn("secret", self.packed())

    def test_nothing_is_left_of_an_opened_pack(self):
        with aside.opened(self.packed()) as collection:
            folder = collection.passages
        self.assertFalse(folder.exists())

    def test_an_opening_is_logged_with_its_reason(self):
        with tempfile.TemporaryDirectory() as folder:
            aside.log_opening(Path(folder, "log"), "to  check\nthe totals", "2026-01-02")
            self.assertEqual(Path(folder, "log").read_text(), "2026-01-02  to check the totals\n")

    def test_an_opening_needs_a_reason(self):
        self.assertRaises(ValueError, aside.log_opening, "/nowhere", "  ")


class SamePiece(unittest.TestCase):
    def assert_same(self, one, other, is_same=True):
        self.assertEqual(read_piece(*one).is_same(read_piece(*other)), is_same)

    def test_a_sonata_is_known_by_its_number_and_movement(self):
        corpus = "piano-sonatas-beethoven-ludwig-van-op027-no2-moonlight-1"
        self.assert_same(("Beethoven, Piano Sonata op. 27 no. 2, i, bars 23-27",), (None, corpus))

    def test_another_movement_is_another_piece(self):
        corpus = "piano-sonatas-beethoven-ludwig-van-op027-no2-moonlight-1"
        self.assert_same(("Beethoven, Piano Sonata op. 27 no. 2, iii",), (None, corpus), is_same=False)

    def test_a_piece_without_a_movement_may_be_any_of_them(self):
        self.assert_same(("Mozart, K. 330",), ("Mozart, Piano Sonata K. 330, ii, bars 0-4",))

    def test_a_nickname_stands_for_the_number(self):
        self.assert_same(("Beethoven, Appassionata, i",), ("Beethoven, Sonata op. 57, i",))

    def test_a_sonata_may_go_by_its_number_among_the_sonatas(self):
        self.assert_same(("Beethoven, Piano Sonata No. 1, i",), ("Beethoven, op. 2 no. 1, i",))

    def test_a_prelude_goes_by_its_key(self):
        corpus = "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-03"
        self.assert_same(("Bach, Prelude in C-sharp major, Well-Tempered Clavier I",), (None, corpus))

    def test_a_song_goes_by_its_title(self):
        self.assert_same(
            ("Haydn, 'She Never Told Her Love', bars 11-16",), ("Haydn, She Never Told Her Love",)
        )

    def test_two_songs_of_a_cycle_are_two_pieces(self):
        cycle = "openscore-liedercorpus-schumann-robert-dichterliebe-op-48-"
        self.assert_same(
            ("Schumann, op. 48 no. 7",), (None, cycle + "11-ein-jungling-liebt-ein-madchen"), is_same=False
        )

    def test_a_piece_without_a_name_is_no_other(self):
        self.assert_same(("the authors' own example",), ("",), is_same=False)


class SeenBefore(unittest.TestCase):
    def is_used(self, passage, **row):
        rows = ({"why": "study", "source": None, "page": None, "piece": None, "score": None, **row},)
        return seen.Seen(rows, frozenset()).is_used({**PASSAGE, "piece": passage})

    def test_a_piece_of_the_list_was_used(self):
        self.assertTrue(self.is_used("Mozart, K. 330, i", piece="Mozart, Piano Sonata K. 330, i, bars 1-8"))

    def test_a_row_without_a_piece_goes_by_its_page(self):
        source = "Caplin, Cadence: A Study of Closure in Tonal Music"
        self.assertTrue(self.is_used("Mozart, K. 330, i", source=source, page="229"))

    def test_the_same_page_of_another_book_is_no_use(self):
        self.assertFalse(
            self.is_used("Mozart, K. 330, i", source="Caplin, Classical Form (1998)", page="229")
        )

    @unittest.skipUnless(DATA.exists(), "the corpus isn't there")
    def test_a_test_piece_is_known_by_another_name(self):
        moonlight = {**PASSAGE, "piece": "Beethoven, Moonlight Sonata, i"}
        self.assertEqual(seen.corpus_part(moonlight), "test")

    @unittest.skipUnless(DATA.exists(), "the corpus isn't there")
    def test_a_piece_of_no_corpus_is_outside(self):
        self.assertEqual(seen.corpus_part({**PASSAGE, "piece": "Grieg, op. 12 no. 1"}), "outside the corpus")

    def test_rows_only_listed_do_not_count(self):
        self.assertEqual(seen.rows_that_count([{"why": "listed only"}]), ())

    def test_the_second_page_may_be_cut_short(self):
        self.assertEqual(seen.pages_in("pp. 229-31, Ex. 5.11"), {229, 230, 231})


class Divide(unittest.TestCase):
    def test_passages_on_one_piece_stay_together(self):
        self.assertEqual(
            len(divide.pieces_together([1, 2, 12, 3], lambda one, other: one % 10 == other % 10)), 3
        )

    def test_half_of_each_kind_goes_aside(self):
        groups = [[(kind, n)] for kind in "ab" for n in range(10)]
        chosen = divide.draw_half(groups, lambda item: [item[0]], seed=1)
        self.assertEqual(sum(groups[number][0][0] == "a" for number in chosen), 5)

    def test_the_seed_settles_the_draw(self):
        groups = [[n] for n in range(12)]
        draws = [divide.draw_half(groups, lambda _: [], seed=3) for _ in range(2)]
        self.assertEqual(*draws)


if __name__ == "__main__":
    unittest.main()
