import unittest

from lib.keys_beneath import judge_key_beneath


def moment(name, asks="reading"):
    return {"asks": asks, "accepts": [{"reading": name, "stands": "chosen"}]}


def statement(from_home, home="D", key="f#"):
    return {"from_home": from_home, "home": home, "key": key, "says": "The music is in F♯ minor here."}


def verdict(name, *statements, asks="reading"):
    told = [([said] if said else [], length) for said, length in statements]
    return judge_key_beneath(moment(name, asks), told)["verdict"]


class KeysBeneath(unittest.TestCase):
    def test_a_chord_named_from_home_is_as_the_author(self):
        self.assertEqual(verdict("iii in D", (statement("iii"), 1)), "as the author")

    def test_a_chord_applied_to_a_degree_of_home_is_as_the_author(self):
        self.assertEqual(verdict("V7/iii in D", (statement("V7/iii"), 1)), "as the author")

    def test_the_home_key_alone_is_enough_where_only_a_key_is_asked(self):
        self.assertEqual(verdict("D", (statement("V7/iii"), 1), asks="key"), "as the author")

    def test_another_chord_in_the_home_key_is_told(self):
        self.assertEqual(verdict("vi in D", (statement("iii"), 1)), "the author's key, another chord")

    def test_an_author_who_names_the_key_visited_is_told(self):
        self.assertEqual(verdict("i in f#", (statement("iii"), 1)), "the author names only the key visited")

    def test_a_key_that_the_author_does_not_name_is_told(self):
        self.assertEqual(verdict("I in G", (statement("iii"), 1)), "another key")

    def test_what_is_said_for_the_longest_part_decides(self):
        self.assertEqual(verdict("iii in D", (statement("iii"), 1), (None, 2)), "silent")

    def test_of_two_home_keys_the_one_nearer_to_the_author_counts(self):
        both = [statement("iii"), statement("vi", home="A")]
        self.assertEqual(judge_key_beneath(moment("vi in A"), [(both, 1)])["verdict"], "as the author")


if __name__ == "__main__":
    unittest.main()
