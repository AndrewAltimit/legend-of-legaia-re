"""`check-plain-phrases.py` finds the listed phrases in prose and leaves code and quotes alone."""

import importlib.util
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("check_plain_phrases", HERE / "check-plain-phrases.py")
c = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = c
spec.loader.exec_module(c)

# One sentence per phrase that must be found.
SAMPLES = {
    "load-bearing": "The order is load-bearing.",
    "worked-case": "PROT 0949 is the worked case.",
    "end-to-end": "## One routine, end to end",
    "register-of": "This page is the register of open threads.",
    "as-it-shipped": "It starts with the game as it shipped.",
    "whatever": "It fades out, whatever the frame step.",
    "nothing-else": "It reads one byte and nothing else.",
    "which-is-what": "It has no frame, which is why no sweep finds it.",
    "answers-nothing": "The call answers nothing on this arm.",
    "held-or-not": "It runs on every pass, held or not.",
    "fails-soft": "A missed match fails soft.",
    "by-construction": "The two agree by construction.",
    "never-asks": "The walker never sees the marker.",
    "half-a-turn": "The shot is half a turn round.",
    "is-what-makes": "The word is what makes the ghost translucent.",
    "sits-out": "The counterer sits out the round.",
}


def found(text, name="docs/x.md"):
    return [(line, p.id) for line, p, _ in c.scan(name, text)]


class Phrases(unittest.TestCase):
    def test_every_phrase_has_a_sample_and_advice(self):
        self.assertEqual(set(SAMPLES), {p.id for p in c.PHRASES})
        for p in c.PHRASES:
            self.assertTrue(p.instead, p.id)

    def test_samples_are_found_in_each_kind_of_file(self):
        for i, text in SAMPLES.items():
            with self.subTest(i):
                self.assertEqual(found(f"Intro.\n\n{text}\n"), [(3, i)])
                tag = "h2" if text.startswith("#") else "p"
                self.assertEqual(found(f"<p>Intro.</p>\n<{tag}>{text.lstrip('# ')}</{tag}>\n", "site/_content/x.html"), [(2, i)])
        self.assertEqual(found('X = 1\nY = "<p>The order is load-bearing.</p>"\n', "site/_gen.py"), [(2, "load-bearing")])

    def test_a_phrase_over_a_line_break_or_markup_is_found(self):
        self.assertEqual(found("The two agree by\nconstruction, always.\n"), [(1, "by-construction")])
        self.assertEqual(found("It has none, *which* is\nwhy.\n"), [(1, "which-is-what")])
        self.assertEqual(found("<p>agree by <em>construction</em></p>", "site/_content/x.html"), [(1, "by-construction")])

    def test_a_phrase_does_not_cross_a_paragraph(self):
        self.assertEqual(found("They stand by\n\nconstruction sites.\n"), [])
        self.assertEqual(found("<p>stand by</p><p>construction</p>", "site/_content/x.html"), [])

    def test_code_quotes_links_and_comments_are_exempt(self):
        for text in (
            "`by construction`",
            "```\nby construction\n```",
            'The log says "agree by construction" here.',
            "The log says \u201cagree by construction\u201d here.",
            "[text](https://example.org/load-bearing)",
            "<!-- by construction -->",
        ):
            with self.subTest(text):
                self.assertEqual(found(text + "\n"), [])
        for text in ("<code>load-bearing</code>", '<a href="load-bearing.html">x</a>', "<p>&ldquo;by construction&rdquo;</p>"):
            with self.subTest(text):
                self.assertEqual(found(text, "site/_content/x.html"), [])
        self.assertEqual(found('def f():\n    """Agree by construction."""\n', "site/_gen.py"), [])

    def test_visible_attributes_are_read(self):
        self.assertEqual(found('<svg aria-label="They agree by construction">', "site/_content/x.html"), [(1, "by-construction")])

    def test_plain_uses_are_left_alone(self):
        for text in (
            "The end to end run takes a minute.",
            "The box closes and nothing else happens.",
            "This is a failure that a player never sees.",
            "Whatever the cause, report it.",
        ):
            with self.subTest(text):
                self.assertEqual(found(text + "\n"), [])


class Waivers(unittest.TestCase):
    TEXT = "The two agree by construction.\n"

    def test_a_waiver_with_a_reason_covers_its_own_line_and_the_next(self):
        w = "<!-- plain-phrases: allow by-construction - term of the cited proof -->"
        for text in (f"{w}\n{self.TEXT}", self.TEXT.strip() + f" {w}\n"):
            self.assertEqual(c.check("docs/x.md", text), ([], [], []))

    def test_bad_waivers_are_reported(self):
        for w, words in (
            ("allow by-construction", "gives no reason"),
            ("allow no-such-phrase - some long reason", "unknown phrase"),
            ("allow load-bearing - some long reason", "matches nothing"),
        ):
            with self.subTest(w):
                fails, _, problems = c.check("docs/x.md", f"<!-- plain-phrases: {w} -->\n{self.TEXT}")
                self.assertEqual(len(fails), 1)
                self.assertIn(words, " ".join(problems))


class Scope(unittest.TestCase):
    def test_scope(self):
        for p in ("README.md", "crates/README.md", "crates/lzs/README.md", "docs/a/b.md", "docs/reference/re-settled-threads.md", "site/_content/home.html", "site/_gen.py"):
            self.assertTrue(c.in_scope(p), p)
        for p in ("site/index.html", "crates/lzs/src/lib.rs", "crates/x/y/README.md"):
            self.assertFalse(c.in_scope(p), p)


if __name__ == "__main__":
    unittest.main()
