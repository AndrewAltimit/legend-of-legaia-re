# Release notes guideline

Release notes answer one question: **what is different for someone who updates?**
The reader plays the port, plays a patched disc, or makes mods. They know Legend of
Legaia; they do not know this codebase. The PR body stays the record for reviewers,
and the notes link to it.

## Shape

```markdown
One or two sentences: what this release is mostly about, biggest change first.

## Highlights

- **Short name.** What changed, as the player sees it. How to turn it on or off, if that applies.

## Fixes

- What used to go wrong, and where; now fixed. (#123)

## Closer to the original

- What now looks, sounds or plays the way it does on the PlayStation.

## Modding and tools

- Patcher, randomizer, mod SDK, Explorer, save editor, command-line tools.

## Under the hood

- Reverse engineering, docs, tests and performance work, in one to three bullets.

## Known issues

- Only problems a player can run into.

**Pull requests:** #123, #124
**Full changelog:** <compare URL, copied from the existing notes>
```

- Sections keep this order. **Leave out any section with nothing in it.** Only the
  opening sentences and the two closing lines are always present.
- Highlights: at most five. A release with only fixes has none and goes straight to Fixes.
- Each change appears once, in the first section it fits. New features and large
  visible improvements go in Highlights; a bug in the port goes in Fixes; a match to
  retail behaviour that nobody would have reported as a bug goes in Closer to the original.
- Length follows content: about 60-150 words for a one-fix release, 200-350 for a large
  one, never above 400. Merge or drop the small items rather than listing everything.

## Wording

- Describe the effect, not the mechanism. "The shop sometimes refused to open after you
  used the save point", not "the Done flag was consumed by the wrong context".
- Use the names players know: characters, towns, spells, menu labels, keys. Scene labels
  (`town0c`, `map01`), function addresses, opcodes, struct or crate names, internal
  toggles and environment variables stay out. Keep a flag or key when a player would
  type it (`--retail`, `F9`). PR bodies sometimes capitalise a scene label so
  it reads like a name ("Rugi", "Garmel", "Vozz"); use the real place name or leave it out.
- Project shorthand stays out: wave, lane, ladder, seed (in the test sense), ratchet,
  ledger, gate, film, still, arm, host, parity score, correlation figures. Say "the desktop and browser
  versions" for "both hosts". "Seed" is fine for the randomizer.
- If an item cannot be put in player terms from what the PR says, fold it into a general
  bullet ("Several enemy spells now match the original more closely") or drop it. Never guess at a
  visible effect or translate a scene label you are not sure of.
- One or two short sentences a bullet. Plain and factual: no hype, no "we're excited".
  Present tense for how it is now, past tense for the old bug.
- Numbers only when a player would feel them. "The world map takes about a seventh of
  the draw calls it did in the browser" is fine; ".974 to 1.0" is not.
- State defaults: say whether a new option is on or off, and how to change it.

## Accuracy

- Every claim comes from the PR body. If the PR says something is partial or
  opt-in, the notes do not say more than that.
- No "untested" caveats: nothing about what was or was not tried, or on which platform.
  Players run every platform and report what breaks. Known issues lists confirmed problems only.
- A change to the comparison tools, or to a timing mode that is not the default, is not a
  change for players. A comparison score that drops is not by itself a known issue.
- Test results, verification steps, baselines and internal follow-ups stay in the PR.
- Reference an issue as `(#123)` on the bullet that fixes it. No `@` mentions.
- Plain ASCII punctuation, no emoji. No session links and no "generated with" line.
- The port is a "port" or "reimplementation", never "clean-room" or "decompilation".
- The release title stays the bare tag (`v1.50.0`).

## Example

```markdown
Fixes two bugs at the Rim Elm Variety Store and widens the see-through area around your character.

## Highlights

- **Wider see-through walls.** The area where walls fade out around your character is two and a half times as wide.

## Fixes

- The merchant's last line could stay on screen over the whole shop menu. It now clears when the shop opens.
- After you used the village save point, the merchant could skip his shop and go straight to "thank you". The shop now opens every time.

**Pull requests:** #675
**Full changelog:** https://github.com/AndrewAltimit/legend-of-legaia-re/compare/v1.46.0...v1.46.1
```
