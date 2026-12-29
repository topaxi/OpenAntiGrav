"""Tests of `order.py`'s count of stale places: `python3 -I test_order.py`."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from order import LINE, stale

ROWS = [(0, 500_000, 10, "_RNvCs_4race4draw"), (3, 20_000, 2, "memcpy")]


class Stale(unittest.TestCase):
    def count(self, *known):
        return [(share, what) for share, _, what in stale([(0, *k) for k in known], ROWS)]

    def test_the_searched_program_fits_whatever_its_crates_hash_and_copy(self):
        self.assertEqual(self.count((10 * LINE, "_RNvCsab1_4race4draw.7"), (2 * LINE, "memcpy")), [])

    def test_one_line_more_counts_and_a_shorter_one_does_not(self):
        known = (10 * LINE + 4, "_RNvCsab1_4race4draw"), (4, "memcpy")
        self.assertEqual(self.count(*known), [(50.0, "10 lines, now 11")])

    def test_a_missing_one_counts(self):
        self.assertEqual(self.count((2 * LINE, "memcpy")), [(50.0, "gone or renamed")])

    def test_a_new_one_does_not(self):
        known = (10 * LINE, "_RNvCs1_4race4draw"), (LINE, "memcpy"), (99 * LINE, "new")
        self.assertEqual(self.count(*known), [])


if __name__ == "__main__":
    unittest.main()
