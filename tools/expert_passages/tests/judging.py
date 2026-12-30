import unittest

from lib import grounds, reconsider, standing, totals
from lib.harmo import decode
from lib.places import Slice
from lib.readings import parse_reading


def reason(rule, says="", stops=False, onset=None):
    notes = [] if onset is None else [{"name": "C4", "onset": onset}]
    return {
        "rule": rule,
        "says": says,
        "short": says,
        "stops": stops,
        "step": "Let in",
        "slice": 0,
        "notes": notes,
    }


def row(name, rank, *reasons, **parts):
    figure, key = name.split(" in ")
    kept = {"notes": "C E G", "preferred": None, "through": None, **parts}
    return {"figure": figure, "key": key, "rank": rank, "reasons": list(reasons), **kept}


def says(name):
    return parse_reading(name).is_said_by


class Standing(unittest.TestCase):
    def test_a_reading_that_shares_the_first_rank_is_first(self):
        rows = [row("I in C", 1), row("IV in G", 1)]
        self.assertEqual(standing.standing([(rows, 1)], says("IV in G"))["status"], "first")

    def test_a_shared_first_rank_is_told(self):
        rows = [row("I in C", 1), row("IV in G", 1)]
        self.assertTrue(standing.standing([(rows, 1)], says("IV in G"))["shared"])

    def test_a_first_rank_alone_is_not_shared(self):
        self.assertFalse(standing.standing([([row("I in C", 1)], 1)], says("I in C"))["shared"])

    def test_the_longer_part_decides(self):
        moments = [([row("I in C", 1)], 1), ([row("I in C", 2)], 3)]
        self.assertEqual(standing.standing(moments, says("I in C"))["status"], "lower")

    def test_the_time_first_is_told(self):
        moments = [([row("I in C", 1)], 1), ([row("I in C", 2)], 3)]
        self.assertEqual(standing.standing(moments, says("I in C"))["first"], 0.25)

    def test_a_reading_not_offered_tells_the_rule_that_stopped_it(self):
        rows = [row("I in C", 1), row("IV in G", None, reason("key.sign", stops=True))]
        self.assertEqual(standing.standing([(rows, 1)], says("IV in G"))["stopped"]["rule"], "key.sign")

    def test_a_reading_without_a_row_was_not_suggested(self):
        found = standing.standing([([row("I in C", 1)], 1)], says("V in C"))
        self.assertEqual(found["stopped"]["short"], "nothing suggested it")

    def test_a_reading_argued_against_stands_above_one_not_offered(self):
        self.assertEqual(standing.share_above([([row("I in C", 3)], 1)], says("I in C"), says("IV in G")), 1)

    def test_a_reading_of_equal_rank_does_not_stand_above(self):
        rows = [row("I in C", 1), row("IV in G", 1)]
        self.assertEqual(standing.share_above([(rows, 1)], says("I in C"), says("IV in G")), 0)


MAP = {
    "on_almost_every_reading": ["key.held"],
    "kinds": {
        "key held so far": {"agrees": "partly", "for": ["key.held"]},
        "pedal": {"agrees": "closely", "for": ["pedal"], "against": ["no pedal"]},
        "tempo": {"agrees": "nothing"},
        "in both keys": {"agrees": "partly", "beside": ["common"]},
    },
}
BEATS = [Slice("1", 1.0, 0.0, 1.0, "", ""), Slice("1", 2.0, 1.0, 1.0, "", "")]


class Reasons(unittest.TestCase):
    def judge(self, kind, rows, argued="V in F", points_to=None):
        considered = (rows, says("I in C"), says(argued))
        asked = {"kind": kind, "says": "", "points_to": points_to}
        return grounds.judge_reason(asked, considered, BEATS, MAP)["verdict"]

    def test_a_rule_that_the_rival_lacks_gives_the_reason(self):
        rows = [row("I in C", 1, reason("key.held")), row("IV in G", 2)]
        self.assertEqual(self.judge("key held so far", rows), "given")

    def test_a_rule_that_the_rival_has_too_tells_nothing(self):
        rows = [row("I in C", 1, reason("key.held")), row("IV in G", 2, reason("key.held"))]
        self.assertEqual(self.judge("key held so far", rows), "can't tell")

    def test_a_rule_that_names_the_note_pointed_to_gives_the_reason(self):
        rows = [row("I in C", 1, reason("pedal", onset=1.0)), row("IV in G", 2, reason("pedal"))]
        self.assertEqual(self.judge("pedal", rows, points_to="1.2"), "given")

    def test_a_rule_of_almost_every_reading_must_tell_it_apart_even_so(self):
        rows = [row("I in C", 1, reason("key.held", onset=1.0)), row("IV in G", 2, reason("key.held"))]
        self.assertEqual(self.judge("key held so far", rows, points_to="1.2"), "can't tell")

    def test_a_rule_against_what_the_author_argues_against_gives_the_reason(self):
        rows = [row("I in C", 1), row("V in F", None, reason("no pedal", stops=True))]
        self.assertEqual(self.judge("pedal", rows), "given")

    def test_a_rule_against_another_reading_does_not(self):
        rows = [row("I in C", 1), row("ii in F", None, reason("no pedal", stops=True))]
        self.assertEqual(self.judge("pedal", rows), "not given")

    def test_a_missing_rule_that_agrees_closely_is_not_given(self):
        self.assertEqual(self.judge("pedal", [row("I in C", 1)]), "not given")

    def test_a_reason_harmo_has_nothing_like_is_not_given(self):
        self.assertEqual(self.judge("tempo", [row("I in C", 1)]), "not given")

    def test_the_same_chord_in_another_key_may_say_it(self):
        rows = [row("I in C", 1), row("IV in G", 2, reason("common"))]
        self.assertEqual(self.judge("in both keys", rows), "given")

    def test_another_name_has_the_reasons_of_the_reading_behind_it(self):
        behind = {"figure": "V7", "key": "C"}
        rows = [row("I in C", 1, through=behind), row("V7 in C", None, reason("pedal")), row("IV in G", 2)]
        self.assertEqual(self.judge("pedal", rows), "given")


class Harmo:
    """Answers as harmo would that names a chord in G from quarter note `turns` on, and listens `past` slices further."""

    def __init__(self, turns, past=0):
        self.turns, self.past = turns, past

    def table_at(self, _score, _place, lag):
        first = "IV in G" if lag >= self.turns else "I in C"
        return {"given": min(int(lag) + self.past, 19), "rows": [row(first, 1)]}


QUARTERS = [Slice(str(n // 4 + 1), n % 4 + 1.0, float(n), 1.0, "", "") for n in range(20)]
ANEW = {"at": "1.1", "first": "I in C", "then": "IV in G", "once": "2.1"}


class Reconsidering(unittest.TestCase):
    def judge(self, turns, past=0, **anew):
        return reconsider.judge_reconsidering({**ANEW, **anew}, Harmo(turns, past), None, QUARTERS)

    def test_harmo_moves_as_the_author(self):
        self.assertEqual(self.judge(4)["outcome"], "moved as the author")

    def test_a_later_move_tells_how_much_later(self):
        self.assertEqual(self.judge(6)["later"], 2)

    def test_a_move_after_two_bars_does_not_count(self):
        self.assertEqual(self.judge(13)["outcome"], "kept the first")

    def test_the_new_hearing_may_be_there_from_the_start(self):
        self.assertEqual(self.judge(0)["outcome"], "heard so from the start")

    def test_the_first_hearing_is_read_before_harmo_has_listened_to_the_change(self):
        self.assertFalse(self.judge(4, past=2)["listened_past"])

    def test_a_harmo_that_always_listens_past_the_change_says_so(self):
        self.assertTrue(self.judge(4, past=9)["listened_past"])

    def test_after_an_uncertain_start_the_move_alone_counts(self):
        self.assertEqual(self.judge(4, first=None)["outcome"], "moved as the author")

    def test_after_an_uncertain_start_harmo_may_stay_where_it_was(self):
        self.assertEqual(self.judge(13, first=None)["outcome"], "did not move")


def passage(name, *firsts, kinds=("cadence",), sure=True):
    moments = [
        {
            "sure": sure,
            "asks": "reading",
            "decorates": None,
            "beneath": {"says": None, "verdict": "silent", "demotes": False},
            "key_beneath": {"says": None, "verdict": "silent"},
            "reasons": [],
            **{
                point: {"author": {"status": status}, "others": [], "argued": []}
                for point in ("end", "two_bars")
            },
        }
        for status in firsts
    ]
    kept = {
        "id": name,
        "piece_key": name,
        "kinds": kinds,
        "source": "A",
        "from": "print",
        "seen_before": False,
        "part": "tune",
    }
    return {**kept, "moments": moments, "reconsiders": []}


class Totals(unittest.TestCase):
    def test_a_passage_with_every_moment_first_is_reached(self):
        self.assertEqual(totals.passage_status(passage("a", "first", "first")), "reached")

    def test_a_passage_with_one_moment_first_is_partly_reached(self):
        self.assertEqual(totals.passage_status(passage("a", "first", "lower")), "partly")

    def test_a_passage_harmo_has_no_name_for_is_a_group_of_its_own(self):
        self.assertEqual(totals.passage_status(passage("a", "no name")), "no name")

    def test_a_moment_without_a_name_is_not_reached(self):
        self.assertEqual(totals.passage_status(passage("a", "first", "no name")), "partly")

    def test_moments_not_sure_are_counted_apart(self):
        found = totals.totals([passage("a", "first"), passage("b", "lower", sure=False)])
        self.assertEqual((found["all"]["moments"]["all"], found["not sure"]["moments"]["all"]), (1, 1))

    def test_small_groups_are_left_out(self):
        many = [passage(f"p{n}", "first") for n in range(6)]
        found = totals.totals([*many, passage("q", "first", kinds=("pedal",))], fewest=5)
        self.assertNotIn("pedal", found["groups"]["kind of passage"])

    def test_a_group_that_would_tell_a_small_one_by_subtraction_goes_too(self):
        holders = {"large": set(range(9)), "middle": set(range(10, 16)), "small": {20}}
        self.assertEqual(totals.names_shown(holders, 5), {"large"})

    def test_the_interval_holds_the_share(self):
        mixed = [passage(f"p{n}", "first" if n % 2 else "lower") for n in range(20)]
        low, high = totals.intervals(mixed)["reached"]
        self.assertTrue(low < 0.5 < high)


class Decoding(unittest.TestCase):
    def test_a_row_has_its_reading_and_reasons_in_full(self):
        document = {
            "steps": [{"name": "Suggested"}],
            "readings": [{"key": "C", "figure": "I", "chord": "CM", "notes": "C E G"}],
            "reasons": [
                {"step": 0, "stops": False, "rule": "r", "short": "", "says": "", "slice": 0, "notes": [0]}
            ],
            "notes": [{"name": "C4", "onset": 0.0}],
            "preferences": [],
            "moments": [
                {"slice": 0, "until": 0, "given": 0, "rows": [{"reading": 0, "rank": 1, "reasons": [0]}]}
            ],
        }
        found = decode(document)[0]["rows"][0]
        self.assertEqual((found["figure"], found["reasons"][0]["notes"][0]["name"]), ("I", "C4"))


if __name__ == "__main__":
    unittest.main()
