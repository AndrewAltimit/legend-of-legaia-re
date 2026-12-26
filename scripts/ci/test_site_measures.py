#!/usr/bin/env python3
"""Tests of the home page's comparison section (`site/_measures.py`). Disc-free.

The section is built from baselines that move on their own, so the tests hold what must stay true
whatever the numbers are: it renders with the committed files, with no differences at all, with files
missing, and it never draws a strip that does not belong to its film's committed score.
"""

import copy
import re
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "site"))
import _measures as m  # noqa: E402
import _scores  # noqa: E402

REAL_JSON, REAL_SCORES_JSON = m._json, _scores._json


def text(html: str) -> str:
    return re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", html))


class Committed(unittest.TestCase):
    def test_counts_agree(self):
        for x in m.measures().values():
            with self.subTest(x.id):
                self.assertLessEqual(x.misses, x.total)
                if x.bands:
                    self.assertEqual(sum(n for _, n, _ in x.bands), x.total)
                    self.assertEqual(sum(n for _, n, lv in x.bands if lv), x.misses)
                if x.rows:
                    self.assertLessEqual(len(x.rows), x.misses)
                self.assertTrue(x.compared and x.not_shown)

    def test_every_difference_is_drawn_with_words(self):
        page = m.home_section()
        for svg in re.findall(r"<svg class=\"tl\".*?</svg>", page):
            self.assertRegex(svg, r'role="img" aria-label="[^"]*Differs at ')
        self.assertNotIn("{n}", page)
        self.assertNotIn("{p}", page)

    def test_every_measure_has_a_place(self):
        placed = [i for g in m.GROUPS for i in (*g.lead, *g.more)]
        self.assertEqual(len(placed), len(set(placed)))
        self.assertEqual(set(placed), {f.__name__.replace("_", "-") for f in m.BUILDERS})
        listed = m.score_section()
        for i, x in m.measures().items():
            if i not in ("story", "stills"):
                self.assertIn(f'id="{i}"', listed)

    def test_hand_written_entries_carry_no_figures(self):
        d = m.notes_file()
        ids = {f.__name__.replace("_", "-") for f in m.BUILDERS}
        for e in d["recording"] + d["gap"]:
            self.assertTrue(e.get("measure") in ids or "thread" in e, e)
            for k in ("title", "known", "text"):
                self.assertNotRegex(e.get(k, "").replace("{n}", "").replace("{of}", ""), r"\d", e)

    def test_strip_words_match_the_levels(self):
        for kind, words in m.STRIP_WORDS.items():
            self.assertEqual(len(words), 1 + len(m.timelines.LEVELS[kind]))
        lv = m.timelines.LEVELS
        self.assertEqual((lv["picture"], lv["camera"], lv["sound"], lv["pace"]),
                         ((0.001, 0.01, 0.05), (0.25, 0.5, 0.75), (4.0, 6.0, 10.0), (3, 9, 30)))


class Moving(unittest.TestCase):
    def render(self, change) -> str:
        def scores_json(path):
            return change(path.name, copy.deepcopy(REAL_SCORES_JSON(path)))

        def ci_json(name):
            return change(name, copy.deepcopy(REAL_JSON(name)))
        with mock.patch.object(m, "_json", ci_json), mock.patch.object(_scores, "_json", scores_json):
            return m.home_section() + m.score_section()

    def test_no_difference_left(self):
        def perfect(name, d):
            if name == "film-strict-baseline.json":
                for v in d.values():
                    if isinstance(v, dict) and "exact" in v:
                        v.update(exact=1.0, identical=v["pairs"])
            if name == "npc-talks-baseline.json":
                for v in d["talks"].values():
                    v.update(off=[], fault=[])
            return d
        said = text(self.render(perfect))
        self.assertRegex(said, r"None of [\d,]+ battle recordings have at least one picture that differs")
        self.assertRegex(said, r"None of [\d,]+ conversations differ")
        self.assertNotIn("Cort's Mystic Shield", said)

    def test_files_missing(self):
        self.assertIn("complete playthroughs", self.render(lambda name, d: {}))

    def test_a_strip_of_another_score_is_left_out(self):
        row = {"recording": "r", "off": 10, "of": 90, "mean": 0.002, "vsyncs": 180, "strip": "..11"}
        doc = {"sections": {"motion": {"f": row}}}
        for want, drawn in ((("r", 10, 90, 0.002), True), (("r", 40, 90, 0.002), False), (("r", 10, 90, 0.13), False),
                            (("other", 10, 90, 0.002), False), (("r", 0, 90, 0.0), False)):
            with mock.patch.object(m.timelines, "load", lambda: doc), \
                    mock.patch.object(m.timelines, "baseline", lambda s, w=want: {"f": w}):
                self.assertEqual("f" in m._strips("motion"), drawn, want)

    def test_an_empty_timelines_file(self):
        with mock.patch.object(m.timelines, "load", lambda: {}):
            page = m.home_section()
        self.assertNotIn("<svg", page)
        self.assertIn("still pictures differ", text(page))


class Strips(unittest.TestCase):
    def test_words(self):
        self.assertEqual(m.strip_words("..11..", 60), "Differs at 0:20 to 0:40, of 1:00.")
        self.assertEqual(m.strip_words("......", 60), "No difference shown.")

    def test_bars_grow_with_the_level(self):
        svg = m.strip_svg("1.44", 4, "a <film>")
        self.assertIn('class="l1" d="M0 9h1v3', svg)
        self.assertIn('class="l4" d="M2 0h2v12', svg)
        self.assertIn("a &lt;film&gt;", svg)

    def test_small_shares_do_not_round_to_nothing(self):
        self.assertEqual(m._share(0.00001), "less than 0.01%")
        self.assertEqual(m._bands([0, 1e-9, 0.5], (0.001,), ("a", "b", "c")), [("a", 1, 0), ("b", 1, 1), ("c", 1, 2)])


if __name__ == "__main__":
    unittest.main()
