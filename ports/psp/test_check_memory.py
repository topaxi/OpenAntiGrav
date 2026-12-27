#!/usr/bin/env python3
"""The logic of `check-memory.py` on made-up figures: `python3 -I test_check_memory.py`."""

import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "check_memory", Path(__file__).with_name("check-memory.py")
)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

RESULT = "\n".join(
    [
        r"single_race Data\Environments\07_Track\track.vex Assegai VENOM",
        "lowest free loading the race: 900 B",
        "lowest free in the race: 700 B",
        "lowest free in the race: 650 B",
    ]
)


class Ratchet(unittest.TestCase):
    def test_a_larger_program_fails_and_a_smaller_one_passes(self):
        self.assertFalse(check.judge("program", 1_000_100, 1_000_000, 16)[0])
        self.assertTrue(check.judge("program", 999_900, 1_000_000, 16)[0])

    def test_less_free_memory_fails_and_more_passes(self):
        self.assertFalse(check.judge("race 07_Track", 999_900, 1_000_000, 16)[0])
        self.assertTrue(check.judge("race 07_Track", 1_000_100, 1_000_000, 16)[0])

    def test_an_equal_figure_and_one_within_the_slack_pass(self):
        for figure in ["program", "race 07_Track"]:
            self.assertTrue(check.judge(figure, 1_000_000, 1_000_000, 0)[0])
        self.assertTrue(check.judge("program", 1_000_016, 1_000_000, 16)[0])

    def test_a_clear_gain_asks_for_a_new_row(self):
        gain = check.CLEARLY + 1
        self.assertIn("set the row", check.judge("program", 2_000_000 - gain, 2_000_000, 0)[1])
        self.assertIn("set the row", check.judge("load 03_Track", gain, 0, 0)[1])
        self.assertNotIn("set the row", check.judge("program", 2_000_000, 2_000_000, 0)[1])

    def test_a_race_file_gives_the_least_of_each_figure(self):
        self.assertEqual(
            check.races(RESULT), {("load", "07_Track"): 900, ("race", "07_Track"): 650}
        )

    def test_the_small_model_line(self):
        line = check.small_model(
            1024 * 1024, 40 * 1024 * 1024, {("race", "07_Track"): 10 * 1024 * 1024}
        )
        self.assertIn("07_Track 7,340,032 B over", line)


if __name__ == "__main__":
    unittest.main()
