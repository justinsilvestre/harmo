"""Tests of lib/twins.py."""

import unittest

from lib.twins import both_ways, to_open


class Twins(unittest.TestCase):
    def test_a_twin_is_one_both_ways(self):
        self.assertEqual(both_ways({"a": ["b"], "b": []})["b"], {"a"})

    def test_a_passage_with_an_open_twin_stays_aside(self):
        self.assertEqual(to_open([["a"]], {"a": [{"open"}]}), [])

    def test_the_only_example_is_opened(self):
        self.assertEqual(to_open([["a"]], {"a": [set()]}), [["a"]])

    def test_one_of_two_twins_aside_is_opened(self):
        self.assertEqual(len(to_open([["a"], ["b"]], {"a": [{"b"}], "b": [{"a"}]})), 1)

    def test_a_test_piece_is_opened_only_where_another_helps_less(self):
        self.assertEqual(to_open([["a"], ["b"]], {"a": [{"b"}], "b": [{"a"}]}, [["b"]]), [["a"]])

    def test_the_second_thing_a_passage_teaches_needs_an_open_twin_too(self):
        self.assertEqual(to_open([["a"]], {"a": [{"open"}, set()]}), [["a"]])
