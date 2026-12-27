# Randomizer: Delilas Challenge, custom items and party swap

Three [`legaia-patcher`](randomizer.md) features built around the Delilas siblings (Gi, Lu and Che), three recurring bosses. They
are the patcher's largest features, and combine script edits, model and animation
rebuilds, new voices and injected MIPS code. This page describes what each pass
edits, where, why, and which test checks it.

| Feature | Flag | What the player gets |
|---|---|---|
| [Delilas Challenge](#delilas-challenge) | `--delilas-challenge` | a fourth Muscle Dome enrollment option: a new 2-round arena course (Che and Lu together, then Gi) paying 5000 coins and a reward item |
| [Custom items](#completion-reward---a-honey-or-three-custom-items) | `--custom-items` | three new items (Nature's Elixir, Ra-Seru Tear, Fury Bloom) in cut item slots; standalone, and the course's reward when both are set |
| [Delilas party swap](#delilas-party-swap) | `--delilas-party V,N,G` | play as the siblings: the party has their battle models, names, voices and elements, and the opponents in the story duels are Vahn, Noa and Gala |

```bash
legaia-patcher randomize --input DISC.bin --delilas-challenge --custom-items
legaia-patcher randomize --input DISC.bin --delilas-party gi,lu,che --delilas-moves delilas
```

Sub-options of the swap: `--delilas-moves hybrid|delilas` (default `hybrid`),
`--delilas-arts-voice original|adjusted|removed` (default `original`) and
`--delilas-che-hammer`. Read-only checkers: `legaia-patcher delilas-verify` and
`delilas-audit`. The flag summary is on
[`randomizer.md`](randomizer.md#added-mechanics); the shared write path and the
injected-code arenas are on [`randomizer-internals.md`](randomizer-internals.md).

Terms: **PROT** is the disc archive `PROT.DAT`, addressed by entry number;
**SCUS** is the executable `SCUS_942.54`; PROT 0898 is the battle overlay, 0977
the Muscle Dome arena overlay; a **cave** is unused bytes that contain injected code; `koin1` is the Sol casino scene that holds the dome clerk;
a **MAN** is a scene's script-and-placement file; **VA** is a runtime address.

## Delilas Challenge

`--delilas-challenge` adds a fourth option to the Muscle Dome enrollment
clerk's "who will be entering" menu: a new dome *course* of two rounds -
**Che and Lu together (1v2), then Gi (1v1)** - paying **5000 coins** into the
dome winnings counter on a full clear, plus a [reward item](#completion-reward---a-honey-or-three-custom-items).
Retail has no such fight: each Nivora Ravine duel is against one sibling, and no retail
formation has two different Delilas.

It is a dome course because a normal battle started from `koin1` freezes on any spell: the
scene never loads the battle-effect, summon or player-magic assets. The Muscle Dome disables
magic for the same reason.

The feature has two parts that are applied together (`apply_delilas_challenge` installs both): a `koin1` script edit (`delilas_challenge` module) and an arena
code injection (`delilas_dome` module). It needs no seed, and applying it again changes
nothing (the arena injection checks its seed-hook detour). It is on by default in the web
patcher's Balanced and Full Chaos presets.

```mermaid
flowchart TD
    clerk["koin1 clerk: who-menu, 4th option"] --> gate{"story flag 0x378 set?"}
    gate -->|"no"| brush["clerk brushes the player off"]
    gate -->|"yes"| confirm["confirm picker"]
    confirm --> flags["set 0x509; clear 0x536/0x537/0x538; set 0x539"]
    flags --> warp["arena warp (op 3E 69)"]
    warp --> seed["arena seed hook 0x801CEBCC: 0x539 -> course 3, clear 0x539"]
    seed --> r0["round 0, course word 0x131: Lu + Che (slim clones)"]
    r0 -->|"win"| r1["round 1, course word 0x132: Gi"]
    r0 -->|"loss"| lose["dome loss scenes: winnings halved, back to Sol"]
    r1 -->|"loss"| lose
    r1 -->|"win"| settle["settle: cleared latch DAT_801D1ADC"]
    settle --> pay["5000 coins + reward grant; flag 0x50A"]
    pay --> ceremony["koin1 award ceremony names the reward"]
```

### The koin1 menu and warp

This part changes only script and data (`delilas_challenge` module).

- **Picker.** The 3-option `0x28` who-enrolls picker becomes the 4-option `0x29` form, which
  is the maximum, and the new branch is added at the end of the record.
- **Quick-path skip.** Retail permanently hides the who-menu once Noa or Gala
  has refused enrollment (flags `0x559` / `0x558`) and auto-registers Vahn,
  so the new option could not be reached on most saves. The tests for this are **changed to
  flags that are never set, and not removed**: `0x21` is the field VM's
  frame-yield/stop opcode
  ([script-vm.md](../subsystems/script-vm.md#per-frame-scheduling)), not a
  no-op, so filling the space with `0x21` breaks the clerk's dialog. Only the flag id in the
  tests changes.
- **The new branch** shows a confirm picker and then does the same as a retail difficulty
  branch: test `0x378`, set the dome-active flag `0x509`, clear the three
  course-unlock flags `0x536` / `0x537` / `0x538`, set the course-3 request
  flag `0x539`, then the same BGM and wait ops and the same `3E 69` arena warp.
- **Condition.** `0x378` is the flag that the Koru death event sets. The world map reads it to
  change the ravine entrance from `nilboa` to `nilboa2`. Until it is set, the clerk refuses the
  player.
- **Fit.** The `koin1` MAN is sector-aligned with no free space, so the longer script fits
  only with the optimal LZS packer. Every MAN re-pack in the patcher uses `compress_optimal` if
  the greedy result is too large (`compress_within`). If another edit (such as a language pack
  with longer text) has used the space, this part is skipped with a note and the run continues.

Losing a round returns to the Sol venue without a game over, as in any dome course. The dome uses the fighter that the arena normally selects. How to choose the party member for the arena is not known yet.

### The arena course

The arena overlay (PROT 0977) has no course beyond Master, so course 3 is added with same-size
edits there and caves in SCUS.

| Edit | Site | Effect |
|---|---|---|
| Seed detour | `FUN_801CEA6C` @ `0x801CEBCC` (course-select init) | decodes flag `0x539` into the packed course/round word as course 3, then clears `0x539` |
| Course descriptor | `0x801D1A08 + 3*8` | `{round_count=3, roster_ptr}` for course 3; all four readers compute `base + course*8`, so one write is enough |
| Hub actor template | relocated into a SCUS routine cave | it was in the course-3 descriptor slot; its one `lui`/`addiu` reference is changed |
| Roster | SCUS cave | Gi / Che / Lu, with the name strings from the dome |
| Payout detour | `FUN_801D0F60` @ `0x801D1118` (settlement payout-table load) | returns 5000 for course 3 |
| Intermission score detour | `FUN_801D1184` @ `0x801D1258` (score read between rounds) | scores 0 for course 3 in `DAT_801D1AAC`, which the tally screen pays into the tally |
| Reward detour | `0x801D1148` (the settle's `lui s0` join) | gives the reward item(s) when course 3 has been won; routine at `0x800352EC` |

Details of these edits:

- **When course 3 is set.** This happens only if retail's code has left the course word at `1`
  (no course). Only the Delilas branch does this, because it clears all three course-unlock
  flags. `0x539` is always cleared, so that an old request flag (from a save state made during
  the warp animation) cannot change a Beginner / Expert / Master enrollment.
- **The course word has bit `0x100` set** (`0x131`, and not only the course and round). The battle-exit selector `FUN_80046A20` tests
  `_DAT_8007BAC0 & 0x100` to return to arena mode `0x18` after a round. Without it, a lost
  round gives the normal game over and a won round exits to the field. Every retail course word
  (`0x101` / `0x111` / `0x321`) has it.
- **Payout.** Courses 0-2 pay from `0x801D1860 + course*0x40 + (round-1)*4`;
  the index of course 3 is past the end of that 3-course table, in the round roster after it.
  The payout is read only if the cleared latch is set (`DAT_801D1ADC`, set when *all rounds are
  over and the fighter has survived*). A loss therefore pays nothing, and retail still halves the
  winnings.
- **The intermission also pays.** The table has a second reader: after every leg
  but the last, `FUN_801D1184` copies the round's cell to `DAT_801D1AAC`, and the tally screen
  adds it to the tally (`0x801CF244..0x801CF288`), so it is paid and not only displayed. Without
  the detour, the course-3 intermission after the Che and Lu round reads roster 0's name pointer
  `0x801CE864` (about 2.1 billion), which the settlement then adds to the casino coins
  `0x800845A4`. The total goes above `i32::MAX`, the game treats it as negative, and the signed
  limit of 9,999,999 at the exit has no effect. With the detour, that read scores 0 for course 3, so the
  course pays its 5000 once, at the settlement. It is at the course add `addu v0,v0,v1` at
  `0x801D1258`, whose delay slot (the base add) leaves `v1 =
  course << 6` intact for the test; its code replaces `FUN_800260DC`, the SCUS per-mode camera
  preset, which nothing references. An earlier build
  hooked one word later, putting the stock table read `lw v1,0(v0)` in the
  delay slot, so the course test read the loaded word and never matched; a
  re-run of the patcher over such an image moves the hook
  (`DomeInjection::plan_display_refresh`). The site's save editor repairs a save from such a
  build (`crates/web-save-editor`), which reports a coin count outside `0..=9,999,999`. The
  repair (`legaia_save::coin_repair`) subtracts the pointer payout `0x801CE864` if this leaves
  the 5000 of the course and a valid coin count, and otherwise sets the count to the maximum
  ([installing mods](../guides/installing-mods.md#coins-lost-to-an-older-delilas-challenge)).
- **The old menu selection.** At the end of a round, the arena hub (`0x801CEE44`) reads the
  last koin1 menu selection at `0x80084448` and treats the value **4** as "the player chose
  quit": it clears the win latch and sets the winnings to zero. The Delilas course is the 4th
  option of the who-menu, so this value is 4. The seat routine therefore clears it when round 0
  is set up. Once is enough, because the intermission menu later writes its own selection there.
  Leaving during the course counts as a loss (winnings halved) and not as quitting (zero).

<a id="the-1v2-round-slim-clones"></a>

### The 1v2 round

Two full Delilas blocks (163-166 KB of pre-texture bytes) do not fit in the battle heap's ~145
KB for distinct monsters. The malloc returns NULL and the loader does not check it, so an
ordinary 1v2 freezes at the round-1 load (calculation:
[`battle.md`](../subsystems/battle.md#the-battle-heap-budget---why-a-formation-of-large-distinct-bosses-cannot-load)).
The course therefore loads smaller copies, the **slim clones**, and leaves the originals as
they are.

- **What a clone leaves out.** `legaia_actor_formats::monster_archive::slim_castables`
  rebuilds Che's and Lu's blocks minus most castable spell entries
  (policy: `delilas_dome::slim_policy`). Mesh, stats, name and reactions stay
  byte-identical. The number of entries and their indices do not change: a removed entry
  points to the basic attack. The two clones need ~137 KB, which leaves ~8 KB for the battle.
- **Constraint 1: one spell that the AI can choose is kept** (Che's entry 6, Lu's
  entry 7). The AI's cast pick is `rand % castable_count`, and with an empty list the division
  by zero reaches `break 0x1C00`, which stops the game in the BIOS
  ([AI picker](../subsystems/battle.md#monster-ai-fun_801e9fd4-action-picker--fun_801e7320-target-resolver)).
- **Constraint 2: the entries used by the signature special are kept without changes.** Each
  sibling's signature module selects block entries **by index**: Lu's Plasma Strike (action
  `0x7B`) uses `14 -> 12 -> 13`, Che's (action `0x7A`) uses `10 -> 11`. With a replacement entry
  the module would wait forever, and the caster would repeat its approach run. To make space for
  them, Lu loses her unused `0x23` special at entry 11. Entries for choreography are not casts of
  their own: if the AI could choose Lu's entry 12, her first normal cast would hang.
- **Where the clones are stored.** Archive slots 190 / 191, two ids that no formation,
  encounter or dome roster on the disc references (full-disc sweep; also
  outside the `--unused-enemies` pool). The real slots 163 / 164 are never
  modified, so the ravine duels and the Master course have every move.
- **How they are reached.** The formation uses the **real ids** 163 / 164, so the AI, the
  names and every table with ids work as usual. Two 10-word
  cave routines hook the loader's two id-to-slot-offset sites - `0x8005451C` in
  the streamer, and one instruction *before* the first-enemy pre-streamer's
  conversion at `0x80054B70` (the conversion's delay slot overwrites the id register, so the
  hook cannot be placed there). They add 27 to the id **only when reading the archive**, and only
  while the course word is `0x131`. Every other battle loads the originals.
- **Lu is in seat 0, Che seat 1.** Lu's Plasma Strike (PROT 0960) reads the
  monster record table's first entry, `*0x801C9348` (seat 3), takes word 32
  (`+0x80`) as a pointer and stores through it at two sites (`0x801F7BF8..`,
  `0x801F85E4..`). Retail only casts it from seat 0, where that word is Lu's own
  fixed-up entry pointer (16 entries). Che's block has 12, so her `+0x80` is the middle of her
  name (`"Deli"`) and the store goes to `0x696C6550`. This address is not mapped: it is a bus
  error on hardware, PCSX-Redux stops in the debugger, and some emulators ignore the store. The
  roster therefore has Lu for round 0 and the seat routine adds Che beside her; Che's module (PROT
  0959) addresses its caster by seat and never reads the table. Earlier builds had Che first.
  Running the patcher again changes the order of the two
  (`dome::plan_roster_refresh`).

<a id="battle-rule-edits-the-course-needs"></a>

### Battle-rule edits

| Edit | Site | Why |
|---|---|---|
| Magic lockout | two mask words in PROT 0898 (`overlay_0898_801d0748`) | widen `_DAT_8007BAC0 & 0x200` to `& 0x300` |
| Special cadence | AI arm ctx reload `0x801EB7C4` -> cave over `FUN_80035274` | stagger the two siblings' specials |
| Gi's borrowed casts | second branch of the cave over `FUN_80050d40` | Divide and Spore Gas, once each |
| `PRG ERR%d` paint | reporter `0x80016444` | hide a counter of harmless malloc failures |

- **Magic lockout.** The battle round driver's two input branches for the Magic command reject
  the selection when `_DAT_8007BAC0 & 0x200`, the Master course's
  lockout bit (Beginner / Expert seeds lack it and allow magic). The mask `0x300` also tests
  the bit `0x100` that every dome contest has, including this course (`0x131`). This is needed
  because the arena never loads the sound and art for summons and player magic, so casting Meta
  in the course corrupts the audio state (as in the koin1 magic freeze). Magic is therefore also
  locked in the retail Beginner / Expert courses, where the same corruption is possible.
- **Special cadence.** The AI branch for the Delilas (`case 0xa2..0xa4` in the
  monster picker `FUN_801E9FD4`) queues the signature special whenever the
  shared battle turn counter `ctx[0x28A]` is `% 3 == 2`, so both siblings would use it at the
  same time in a 1v2. The branch's ctx reload jumps to added code that checks the course. In
  every other fight, the original code continues with the same registers. In the Che and Lu round
  (course word `0x131`) a sibling uses the special when `(counter + offset) % 4 == 3`, Lu offset 2 and
  Che offset 0: one special every four turns, two turns apart.
- **Where that code is stored.** It replaces the SCUS passive-name draw `FUN_80035274`, a
  48-instruction function that no image references in any form
  (five-form address scan; `port-catalog-ignore.toml` `[unreferenced]`). The
  shared rodata gap is full and the battle overlay's image is packed
  (`static-overlays.toml`: all `.text+.rodata` RAM-matched live), so an unreferenced SCUS
  function is the only remaining space that is always in memory.
- **Gi's round** (course word `0x132` exactly, seat 0 only, so a Divide clone never casts it
  again). The second branch queues **Divide** (`0x50`, Green Slime's
  split) on Gi's first pick with HP strictly below half of max
  (`+0x14C < +0x14E >> 1`) and **Spore Gas** (`0x4F`, Berserker's status cloud)
  on his first pick with the shared counter at or past 3. It writes the actor's
  cast queue (`+0x1DE = 2`, `+0x1DF` = the spell id), like the signature specials. Both are
  capture-class spells whose modules are loaded from PROT 0940 / 0939 when they are cast
  ([`spell-table.md`](../formats/spell-table.md)). Each is used once, controlled by two bits
  in the data at the end of the display cave. The Che and Lu branch clears them on every round-0
  pick (a course always starts at round 0). Before Divide, other picks continue in the original
  code, and Blazing Slash is as frequent as in retail. After Divide they skip it, so the normal
  attack picker runs and Blazing Slash is never queued again. Gi's monster block does not change.
- **`PRG ERR%d`.** The 1v2 leaves little heap space, so some short effect allocations fail
  (retail tolerates the missing effects). Every failure increases the malloc counter `gp+0x510`,
  which the error display prints on the screen. The `beqz` before that print becomes an
  unconditional branch; the WORK / READ / CD error messages and the counter stay. The spawner's
  `ori 0x4000` failure flag at `0x800211A0` is not the cause: nothing on the disc references the
  word that it writes.

### Arena sharing

The course's seed routine and template cave are in the unused SCUS region at `0x8007AE00`, which [shiny Seru](randomizer-internals.md#shiny-seru)
and the arts AP override also use; the region is full, and the zero runs around it are padding
of tables in use. See
[the arena budget](randomizer-internals.md#the-injected-code-arena-budget).

| Requested with the challenge | Outcome |
|---|---|
| `--shiny-seru` | the challenge is installed and shiny Seru is skipped with a note (the Balanced and Full Chaos web presets enable the challenge and leave shiny Seru off) |
| `--arts-ap-grant` / `--arts-ap-cost`, `--show-super-arts`, `--super-arts-pack`, `--oscillating-ap` | refused up front |

### Verification

- **Disc oracles** `delilas_challenge_real` and `delilas_dome_real`: the retail
  image locates as unpatched and every hooked address matches the known US
  build. The patched koin1 MAN re-parses with the 4-option picker targeting the
  new branch (gate, confirm picker, dome-active and course-unlock flags,
  course-3 request and arena warp asserted at decode level, and no
  scripted-battle op). The seed hook becomes a `j` into the cave, the course-3
  descriptor and roster land, and the edit is byte-deterministic, idempotent,
  composes with the Earth Egg price edit in either order, and keeps every
  touched sector EDC/ECC-valid. `delilas_dome_compose_real` covers composition
  with the other gap features.
- **Played**: the clerk offers the option, the confirm prompt appears, the warp leads to the
  arena, both rounds take place, a lost round leads through the dome's loss scenes back to the
  venue, and the settlement works.
- **Interpreter oracle**: `parity` `delilas_reward_settle_real` runs the
  patched intermission scorer and settlement in `psx-retail-exec`, alone and
  under the Balanced preset's other cave features: the intermission scores 0,
  a won contest pays the tally plus 5000 (up to the maximum of 9,999,999) and gives the reward
  once, a lost one halves the tally and running away sets it to zero, both without a reward, and
  every retail course scores and settles with the same bytes as on the retail disc.
- **Emulator**: `autorun_delilas_reward_trace.lua` with `LEGAIA_COURSE3=1`
  (the flags and menu selection of the koin1 branch) and `LEGAIA_SCUS_POKES` runs the
  whole course on PCSX-Redux from a retail field state and logs the tally and
  coin bank at each mode change.

<a id="completion-reward---a-honey-or-three-custom-items"></a>

### Completion reward and custom items

A win gives a reward together with the 5000 coins. A one-word detour at the settlement's
`lui s0,0x8007` (`0x801D1148`) calls a routine at the end of the AI cave (`0x800352EC`). It
calls `FUN_800421D4(id, 1)` for each reward item if the cleared latch `DAT_801D1ADC` is set and
the course is 3, then restores `s0` and continues at the original `jal 0x800266E0` (`custom_items::assemble_grant_routine_for`).
Lost and abandoned contests also run the code at `0x801D1148`, so the routine must test the
latch. An earlier build tested only the course, at `0x801D114C`, and also gave the reward after
a loss. If you run the patcher again on such an image, it moves the hook and keeps the reward
that was set (`plan_grant`).

| `--custom-items` | Reward | What is written |
|---|---|---|
| off (default) | one retail **Honey** (`0x65`, the permanent all-stats-+4 consumable) | only the grant cave and the arena settle hook (`custom_items::plan_grant` over `[HONEY_ITEM_ID]`) |
| on | **Nature's Elixir**, **Ra-Seru Tear** and **Fury Bloom** | the grant plus the item set below |

`--custom-items` is a standalone feature, not a Delilas sub-option (the web
patcher's "Custom items" toggle; on in the Balanced and Full Chaos presets).
The item set (`CustomItemsInjection::plan_item_set`, applier
`apply::inject_custom_item_set`) installs records, descriptors, jump-table
arms, item-machinery caves and battle-overlay hooks, and **no** arena writes.
A `random` drop / chest / steal mode then adds the three ids to its fill pool
(`custom_items::CUSTOM_ITEM_IDS`, the `--unused-items` `extend_pool` shape).
Without a `random` mode or the challenge, the items cannot be obtained; both CLIs print a
note. `inject_custom_items` combines the item set with the Delilas reward. Each part recognises
whether it is already installed (applier jump-table word / arena hook word), so they can be
applied in either order.

**The three items** use records of the item table with empty names: `0xB9` (the cut
Ra-Seru-egg item), `0x12` (the blank slot after Terra's stages) and `0x52` (a
blank weapon slot whose equipment row is the Astral Sword's). Two checks, the curated gamedata
and the patcher's lists of drops, chests, steals, shops, casino, fishing and starting items,
show that every id with a name can be obtained in retail and that nothing gives `0x52`.

An older patcher put Fury Bloom on `0x1A`, which is Vahn Fist, his first weapon
([item table](../formats/item-table.md#name-strings)). Patching such an image
again moves the item, its reward grant included, and restores the weapon
(`custom_items::plan_fury_move`). A save keeps its bytes: on a disc with the
current layout, a Vahn Fist worn there is a weapon again, and any Fury Bloom in
that save's bag is a Vahn Fist.

| Item | Where usable | Effect | Mechanism |
|---|---|---|---|
| Nature's Elixir | field menu and battle | full HP *and* MP for one ally | new applier jump-table arm `0x48`: fills MP (with the retail `-amount` mirror write) and tail-jumps into the retail tier-2 HP-restore arm, so the popup and displayed-HP accounting are retail's |
| Ra-Seru Tear | battle | a free cast of the **user's own** Ra-Seru summon (Vahn Meta, Noa Terra, Gala Ozma) | hooks the action-seed category dispatch (`0x801E2D60`): spell id = `0x9D +` roster char id, with the 240-MP cost skipped: a one-shot flag makes the summon leg's unconditional MP deduct (`0x801E4584`, which underflows a `u16` when unchecked) write a zero-cost mirror |
| Fury Bloom | battle | Fury Boost on every living party member | a custom arm writes the action-gauge extension (`actor+0x1F9`, the retail class-5 arm's write) per member, with the retail Fury cue on the user; party-wide needs its own arm because group targeting lives inside each retail class arm, not the dispatcher |

- The Tear's item is already deducted at menu commit. It must use the user's own Ra-Seru: the
  big summons load the caster's choreography, and with another character's summon (Gala casting
  Meta) the battle waits forever for it to end.
- All three play the heal-item chime (`FUN_8004FCC8` cue `0x20C`) from their
  own arms. The cast-audio dispatcher `FUN_801F3990` maps item classes to cues with a 9-entry
  table, so a new class has no sound unless its own code plays the cue.
- The menu validator's class table points both new classes at its existing
  always-usable arm.
- An item that casts a sibling signature attack is not shipped; see
  [Casting a sibling signature attack from a party slot](#casting-a-sibling-signature-attack-from-a-party-slot).

**Space for the code.** The new code is stored like that of the course: in five SCUS functions
that nothing references (`FUN_80025054`, `FUN_8003EDAC`, `FUN_8003F210`, `FUN_80035764`
for the Fury Bloom arm, `FUN_80055974` for the MP-deduct skip and the three
descriptions) and at the end of the course's two caves.

**A routine without a descriptor may still be in use.** The applier's class-14 arm
(`0x8004209C..0x800421A0`) has no effect descriptor, but it is the Point Card
strike: battle action state `0x3E` reaches it by item id `0xFE`
([item-effect-table.md](../formats/item-effect-table.md)). Fury Bloom was once placed there,
and every Point Card used in battle then ran Fury Bloom: there was no damage, the heal-item
chime played, and the points stayed the same. `point_card_strike_real`
runs the patched executable's arm in `psx-retail-exec` after every
battle-side feature, and the web patcher's byte pin holds its bytes to
retail for each option set.

**Every cave is also watched from a cold boot.** The libapi VBlank-tier slot `FUN_800605C8`
has no references and passes every static scan and every save-state probe, but the kernel calls
it during boot, and a disc that overwrites it stops at the PS1 logo
([`re-do-not-re-walk.md`](../reference/re-do-not-re-walk.md)). The cold-boot
watcher `autorun_boot_watch.lua` checks this: a custom-items image goes through boot modes `0x10`, `0x11`, `0x16`, `0x17` and `0x1A`
at the same vsyncs as retail. Every cave is a row of
`legaia_disc_patch::space_ledger`, and `audit-code-caves.py` sweeps each for a
reference into it ([address-reference-scan.md](address-reference-scan.md#auditing-the-code-caves)).

**The award ceremony names the reward.** Retail's post-contest narration in
`koin1` reads "That was a good fight. / Well done. / We hope you enter again."
then "Contestant {name} is awarded / {n} tokens!". The Delilas course is not in the table from
which the number of tokens is taken, so without an edit the script would say "0 tokens" and not
mention the items. The edit
(`delilas_challenge::reward_box_lines`, `CONTEST_WON_FLAG`):

- adds four SYSTEM-flag tests where the narration record branches, after its `76 CB` / `75 38`
  tests and *before* the messages. The actor-dialog state machine reads a `[text][24][text][48]`
  flow as one sequence, and control ops inside it end the ceremony early.
- keeps the retail flow when any course-unlock flag is set (`0x536` / `0x537` /
  `0x538`; a retail arm always sets its own, the Delilas arm clears all three).
- otherwise routes on the settlement's contest-won flag (`0x50A`, set only when the course is
  cleared and not used in `koin1`) to separate messages added after the record: a copy of the
  shared "good fight" box (the repeated text compresses well), then "You won 1 Ra-Seru Tear, / 1 Nature's Elixir and /
  1 Fury Bloom!" (or "You won 1 Honey!"), then the same closing ops and a jump to the final
  loop that both retail branches use.
- shows the retail message after a Delilas loss.

Disc oracle: `custom_items_real`.

## Delilas party swap

`--delilas-party gi,lu,che` (any permutation of the three siblings, in Vahn,
Noa, Gala order) exchanges the party with the Delilas siblings in battle. Each character keeps
their own stats, magic and story but gets the sibling's battle model, name, voice and element.
Each sibling's monster block is rebuilt with the character's battle model, so the opponents in
the three Nivora Ravine duels and the Muscle Dome Master legs are Vahn, Noa and Gala. The
option is not part of any preset and does not depend on the seed.

The swap is possible because both pose systems use flat per-part rigid
transforms addressed by **part index**, and both texture systems are 4bpp
indices + 16-colour CLUTs (colour look-up tables). A model with the same number of parts can
therefore use every clip, as with a `monster-model` replacement.

| Pass | What it rewrites | Code | Disc oracle |
|---|---|---|---|
| Battle models, both directions | every equipment-section record of `PLAYER1..3`; monster blocks 162-164 | `legaia_party_swap` (`playerize`, `weapon_fuse`) | `party_swap_real`, `party_swap_variant_object_real`, `delilas_party_real` |
| Field form | PROT 0874 field mesh + atlas window | `party_swap` | `delilas_party_real` |
| Victory poses and battle idle | `readef.DAT` base "ME" archives; inline `record0` idle | `party_swap::winpose` | `party_swap_idle_continuity_real` |
| Voices | battle bank programs 7/8/9, XA banks, `monster.snd` clip bands | `delilas_voice`, `delilas_xa_voice`, `delilas_voice_fx` | `delilas_party_real` |
| Signature art | one 50-AP Hyper per slot: name, combo, stream, hits, effects, camera | `delilas_party::reskin_signature_art`, `delilas_effects` | `delilas_party_real` |
| Element | per-character element table | `delilas_party::retarget_character_elements` | `delilas_party_real` |
| Move set (`--delilas-moves delilas`) | the whole art archive and bank | `delilas_party::apply_delilas_moveset`, `party_swap::moveset` | `delilas_party_real` |
| Retail cast route | cast modules 958 / 959 / 960, queue hook, staged rows | `delilas_cast`, `party_swap::cast_stage` | `delilas_cast_stage_real`, `delilas_cast_remap_real` |
| Enemy side | hero clips in the swapped blocks; signature becomes a physical attack | `enemy_anim_mirror`, `delilas_signature_attack` | `enemy_anim_mirror_real` |
| Story scenes | sibling NPC rigs and head TIMs in four scenes | `nivora_field`, `party_swap::event_field` | `nivora_field_real`, `delilas_event_field_real` |
| Saves and dialog | portrait tiles, new-game names, speaker lines | `delilas_party` | `delilas_party_real` |

**Not possible together with `--delilas-challenge`.** Both features edit the Delilas branch of
the AI picker at `0x801EB7C0..`. The challenge replaces one word of it with a jump. The swap
rewrites the whole branch, and refuses one that is neither the retail version nor its own. The
CLI and the site patcher reject the combination before writing anything.

Menu portraits and battle HUD faces do not change.

<a id="battle-model-permutation-bake-and-relayout"></a>

### Battle model

Mechanics (`legaia_party_swap`):

- **Anatomy permutation.** Players order bones `torso, pelvis, head, arms,
  legs`; every Delilas mesh orders parts `head, torso, pelvis, arms, legs`.
  Noa's extra hair bone merges into the head part.
- **Pivot-anchored rest-pose bake** per part: `v' = R_t^T S(R_align (R_s v))`.
  Each part is placed at its rest **pivot**, the joint around which the engine rotates it. It
  is scaled along its axis to the distance between the target's joints, and across it by the
  height ratio. The joints therefore stay closed in every clip, and the sibling's shapes are
  kept.
- **Texel re-layout**, bit-exact. Texture islands are packed from the monster page into the
  party band's five section tiles. Palettes are kept, and on the player side they are merged into
  the CLUT columns that `record[0]` does not use.
- **Player file.** **Every equipment-section record** of the `PLAYERn` file is rewritten, so
  the swap works with any equipment. The swing action records and the character's `record[0]`
  animations are kept. The
  descriptor chain repacks with sector-aligned slots inside the retail entry
  footprint.
- **Names.** New-game template names follow the mapping ("Gi" / "Lu" / "Che");
  existing saves keep their stored names.

**`R_align` uses the whole rig.** It turns the whole rig to the host's facing (up =
pelvis-to-head, lateral = the two shoulders, which all six rigs have) and then turns each part
by the smallest angle to match its host bone, without twisting it. Using the bend plane of each
joint does not work, because the alignment then depends on the *kind* of reference on each side
(child bone, parent bone or a world axis), and the two sides do not always have the same kind:

- Che is the only rig with a measurable pelvis-to-torso bone, so the bend plane of his torso
  came from his anatomy, while that of every player torso (pelvis pivot on its torso pivot) was
  world Z. Result: a **167.9-degree roll about his
  own spine**, with the shoulder tuck then flattening each upper arm to a
  quarter of its width.
- For Gi and his host both references come from the anatomy, but the elbows of the two rigs
  differ by 122 degrees, so his upper arm rolled 166 degrees about its own axis.

With the whole rig, no part except the terminals has extra roll in any pairing. The terminals
(head, hands, feet) deliberately keep their inherited frame, because the normalisation of the
feet already corrects it. The error does not open gaps at the joints, so a check for gaps does
not find it. It is visible only in an affine fit of each part against the sibling's mesh.

### Welded weapons and the host's weapon

Two sibling "fists" are really **welded weapons** - Che's armB hammer-fist and
Gi's armA blade-fist, each several times the radius of a real hand. In a host clip made for a
normal hand, such a part would pass through the body (Gi's blade in Noa's Spirit charge).

- Each is replaced with the sibling's other fist, mirrored across the source
  body's sagittal plane (`playerize::WELDED_WEAPON_FISTS`).
- The **host's equipped weapon** is put in the hand (`party_swap::weapon_fuse`). For each
  record of a held item, the weapon's prims are separated in the same way as in the equipment
  viewer (`equip_isolate`), without changes to shape, UVs, colour words or ABR bits. They are
  merged into the hand when the record is written, after the hand has been placed, so that the
  weapon does not affect the position of the fist.
- The weapon is separated by **primitive** and not with the viewer's texel skin mask (`equip_skin_mask` repoints a mixed prim's TSB at a copy in the
  viewer's own VRAM, which no disc upload fills). A primitive that is mostly the host's skin
  is therefore removed completely, even if its column or object is kept: Gala's Mace and Ra-Seru
  Club lose the bare-forearm quads of their column-14 gauntlet, so Gala's skin does not appear on
  the sibling's arm.
- The weapon keeps its **texture**. This is possible because of three measured facts: every
  fusable weapon's UVs stay inside its own section's band tile; every weapon
  uses at most two CLUT columns; and a held-section record's pool upload is a
  fixed-size tile whatever it contains. So the band relayout puts none of the sibling's
  islands in the weapon section's tile, each weapon-section record keeps its **retail tile
  pixels**, and the weapon's palettes are in the record's CLUT run at two reserved band columns
  (the highest ones that `record[0]` does not use). Only the prims' CBA column is remapped.
- Ra-Seru records (item ids `0x01..=0x1A`) keep their bare arm.

`--delilas-che-hammer` is a visual comparison option: Che's welded hammer stays
on his mesh and the host's weapon fusion is skipped for his file, so he fights
with the hammer whatever is equipped. The kept hand also uses a different rule for the wrist
(see [hands](#hands-follow-a-wrist-attitude-law)): with the host's wrist angle, a 300-unit
hammer would be 73 degrees off along its long axis, so the kept hand uses the sibling's
converted wrist angle
(`winpose::retarget_clip_wrist`, `party_swap::playerize::kept_welded_hand`),
which with the unmodified mesh bake reproduces Che's model-space attitude
exactly (0.0 degrees). `delilas-verify` detects the state from the disc (a hand channel with a
textured radius much larger than any fist) and skips only the check for a merged weapon; `delilas-audit` reports the welded radius as a FAIL
unless `--allow-kept-hammer` is passed.

<a id="two-runtime-readers-the-layout-must-respect"></a>

### Code that uses the layout during a battle

**The face animator writes to the texture page.** In every battle frame, the facial animator
(`FUN_8004C7B4`) copies the character's eye and mouth frames with MoveImage to fixed rows of
**section 1's** band tile. It copies the neutral face even when no track record is active. The
frame strips are in `RECORD0_TEXTURE_RECTS[0]`'s tile, which the swap does not change. Sibling
texels in the destination would be overwritten with the host's face when a battle starts: a
render from the disc looks correct, but in the game the body part with those UVs has a patch
with the wrong palette. The relayout therefore splits section 1's region around the per-character
eye + mouth destination union (`playerize::FACE_STAMP_WINDOWS`, mirrored from
the static SCUS face-geometry tables, disc-asserted by
`party_swap_face_window_real`), and leaves that window at zero and unused. The
emitted pool still covers the section's full rect.

**The Spirit streamer samples vertex indices.** The Spirit charge's streamer
effect samples authored **vertex indices** of specific assembled objects (the
host's hair part and the `0xFE` weapon extra carry 49 / 56 vertices on Noa's
retail assembly). Some slots have no geometry after the swap: the hair channel if the sibling
has no such part, and the removed weapon extra. For these, the effect would read the bytes
after the empty pool, and for the first ~20 ticks its trail would stretch textured quads from
the actor to a random point. The position, colour and UV are all wrong then, so changing the
animation data does not help. So:

- an object that has geometry in retail is never empty. Such slots get a **stub without
  prims**: the retail number of vertices, all at the origin, so the streamer starts at the part's
  socket and nothing is drawn.
- the first variant-carrying section re-emits one stub `0xFE` extra (tag `100`,
  ordinal 1, inside the two-pair variant snapshot) so tag-100 lookups resolve.
- the charge-loop record `0x11`'s window (`+0x85/+0x86`) is limited to the frame count of the
  **main-archive** stream that its `stream_source` points to at commit. The side-band buffer
  often contains the main archive when the base-archive clip is loaded (in retail too), and the
  memory after the decoded stream is zero.
- `delilas-verify`'s `0xFE` check accepts one tag-100 anchor without prims and fails if
  anything there is drawn.

Che has one correction of his shape. With a low battle camera, the background is visible at
the waist between his round torso and narrow loincloth, so the top ring of his pelvis is
extended up into the torso (`playerize::WAIST_CURTAIN_IDS`).

### Field form

Each character's PROT 0874 field mesh + atlas window rebuilds from the
sibling's **own field NPC mesh** (the nilboa duel-scene pack, PROT 0639, with
rest poses + head TIMs from PROT 0638) - small-scale retail geometry that fits the pack with
full detail.

- Each NPC part bakes into the party field bone's local frame through the same
  pivot-anchored bake as the battle side. The locomotion clips rotate each bone about its
  pivot, so with parts at their pivots and matching lengths, the joints and the neck stay closed
  while walking.
- NPC meshes are made for scenes with a fixed camera and have holes from other angles (because
  of the renderer's winding cull). The rebuilt head and torso have a second copy of each prim
  with reversed winding, reduced step by step until the container fits. Real openings in the head
  (the underside of the hair) are closed with flat fans in the part's fill colour before the
  relayout.
- The head is placed in the character's atlas window. Bodies have flat vertex colours, as in
  retail.
- If the NPC mesh is not available, the converted battle model is used.
- The rebuilt container keeps the entry's first four header words byte-exact
  (see
  [`character-mesh.md`](../formats/character-mesh.md#not-a-dual-consumer---the-battle-vdf-pack-is-a-different-entry)).

### Victory poses

`party_swap::winpose` rebuilds each character's eight win-pose streams (the
base "ME" archive, `readef.DAT` slot `3*char+2`; see
[`battle-data-pack.md`](../formats/battle-data-pack.md#me-stream-archives-readefdat))
from the mapped sibling's own victory clip (monster action tag `0x22`; Che has none, so his
last `0x23` flourish is used).

- **Retarget.** Per-part conjugation onto the player rig. It must be built from
  the **bake's own** frames via `playerize::bake_frames`: the played pose
  cancels the bake's `R_align`, so every change to the mesh orientation must also be made in
  the win pose.
- **Codec.** Re-encoded with the retail channel-delta codec
  (`winpose::encode_channel_delta`), and decoded each time with the retail decoder as a check.
- **A win pose loops.** Each of the 24 retail base records has a loop window: entry `+0x84` seeds the hold counter `actor+0x176`, and `+0x85` /
  `+0x86` bound the frames the tick replays. In `FUN_80047430`, once the 12.4
  cursor reaches `+0x86 << 4` it subtracts `(+0x86 - +0x85) << 4` and
  decrements the counter, so the frames repeat up to 255 times before the results screen
  continues. In retail their end matches their start: in all 24 records the difference is 0.1-1.0
  model units and 0.35-2.01 degrees per part. A movement that plays only once would jump at each
  repeat (by 4.0-164.1 units / 5.4-122.9 degrees).
- **So the lead-in `[0, +0x85)` stays as in retail.** The base streams are also used outside
  victories: anim `0x11` (entry 0) is the Spirit / Super power-up movement that is played after
  every `0x10` charge (actor `+0x1D9` goes `0x10 -> 0x11`). With the sibling's movement in the
  lead-in, limbs would pass through the picture in the battle closeup.
- **Only the loop window `[+0x85, +0x86]` contains the sibling's cycle after a win**,
  converted separately and starting at the phase that best matches the last frame of the retail
  lead-in. Lu contributes her `[16, 24]` sway, Gi his `[30, 30]`
  hold; Che declares no window, so his entries hold on the flourish's last
  frame. The window bytes are never written (`+0x84` is the byte
  `ArtAnimRecord::uses_base_archive` keys on).
- Entries 4/5, the weak-victory actions (`0x15` / `0x16`) the sequencer also
  loops, take the idle as a whole cycle
  ([`audio/loading.md`](../subsystems/audio/loading.md#hero-victory-voices---the-tail-clips-of-monstersnd)
  has the action / tier mechanism).

### Battle idle

Idle frame 0 is each character's combat stance. The siblings' stances fit their own
proportions, so with the host's stance a swapped character looks wrong.

- **Same-size rewrite.** The player idle is raw packed
  (`2 + frames * parts * 9`) **inline in `record0`**, not channel-delta like
  the readef "ME" bodies. It is rewritten at its exact retail length, so every
  later offset stays valid.
- **Consequences of that budget.** The sibling's cycle is resampled from its
  own 13-35 frames to the host's 8-9, and the rate byte is at least `1`, which all three hosts
  already have, so the rebuilt idle plays at 1.3x to 1.9x its original speed.
- **Moved to the host's rest position.** The conversion calculates translations by forward
  kinematics, so its frame 0 is not at the host's position. Every clip that the swap does not
  rebuild (walk, flinch, block, get-up) still starts from the host's rest position.
- **It is moved with one translation for the whole body** (`winpose::idle_anchor`),
  added to every part of every frame. In a battle pose each part has an absolute `R * v + T`
  about the object origin, so moving only the torso channel would separate the torso from the
  body (a gap of 21.6 to 89.8 units at every torso and pelvis joint, compared with 1.8 to 2.4
  units in retail's idles). Oracle: `crates/patcher/tests/party_swap_idle_continuity_real.rs`.
- **x / z from the torso**, the FK root and the part the actor's world position
  and the attack camera frame. With the midpoint of the ankles, the visible body would be
  16-101 units away from its position.
- **y from the floor**: the deepest ankle pivot over the whole cycle on both
  sides, so a lifted foot in frame 0 has no effect. With y from the torso, Lu would float
  46-50 units above the floor on both her hosts, and Che would be 48 units below it on Noa's.
- **One write.** The idle is written to `record0` together with the signature-art edits, so
  the record is compressed only once; the idle is the only edit that makes it larger.
  `patch_player_record0_full` returns `None` both for "nothing changed" and for "did not fit", so
  the write tries `psx_lzs::compress_optimal`, and the caller treats an unexplained `None` as an
  error. Without the error, an art could show its new combo in the menu but still use the old one
  in battle.

The **run-in** stays the host's: it is a separate queue action (constant
`0x19`, `Starter`) shared by every one of that character's arts.

<a id="hands-follow-a-wrist-attitude-law"></a>

### Hand orientation

The conversion handles the absolute orientation of each part separately, so the angle between
hand and forearm changes. In Gi's idle the weapon hand would be 85 degrees off, and the weapon
would point across the torso. `retarget_clip` therefore makes each hand follow its forearm at
the host's wrist angle at rest, like `normalize_battle_rest_feet` for the feet. Hand rotations
do not affect any FK translation, so only the orientation changes, about the wrist pivot. The
movement of the head is kept.

### Voices

| Voice path | Retail source | What the swap does | Code |
|---|---|---|---|
| Reaction grunts | SPU one-shots, battle bank programs 7/8/9 | overwritten in place with the siblings' samples (single-program VABs inside `monster.snd`); cue tracks, routing and loading do not change | `delilas_voice` |
| Arts shouts | `XA2` / `XA4` / `XA6` | per `--delilas-arts-voice` (below) | `delilas_xa_voice` |
| Swing vocalizations | `XA30.XA` channel groups 0-3 / 4-5 / 6-9 (anchored on the traced swing channels 0/4/6) | muted, then re-voiced | `delilas_xa_voice` |
| Victory barks | `XA21.XA` (whole), channel 7 of `XA20.XA` and `XA22.XA` | muted, then re-voiced | `delilas_xa_voice` |
| Staged-event lines | `XA1`+`XA27` (Vahn), `XA3`+`XA28` (Noa), `XA5`+`XA29` (Gala) | muted, then re-voiced; the fanfare beds per `--delilas-arts-voice` | `delilas_xa_voice` |
| Ordinary victory-pose voice | SPU clips in `monster.snd` | overwritten with the siblings' grunt bodies | `delilas_voice` |

How the voices are selected:

- **Bark ids.** `FUN_8004FCC8` decodes a bark id as `a1 = id - 0x100`, channel
  `a1 & 7`, file `a1 >> 3` (slots `1` / `3` / `5` remap to `0x1A` / `0x1B` /
  `0x1C`). So `0x1A0..=0x1A7` are `XA21` channels 0-7, all of them victory barks, with `0x19F` = `XA20` channel 7 and `0x1AF` = `XA22`
  channel 7. The `gp+0x9F4` switch at `0x8004FA24` reaches all ten. That switch is used only
  in special sequences and not for ordinary victories; the
  char-keyed victory ids are resolved by the sound-command dispatch in
  `FUN_8004E568`. The music channels beside the `XA20` / `XA22` reels stay
  byte-identical.
- **`XA12.XA` stays retail**: its only captured battle fire is the non-voice
  jingle path (results music).
- **Staged-event ids.** The voice-id space (`id >= 0x100` through
  `FUN_8004FCC8`, ids picked by the anim materialiser `FUN_8004AD80`'s inline
  char table: Vahn `0x101`, Noa `0x111`, Gala `0x121`) resolves 16 ids per hero
  - item use, Spirit, cut-ins, KO and victory lines. `XA3` / `XA5` carry those
  voice lines, not stereo Miracle fanfares only. See also
  [battle voice cues](../subsystems/battle-action.md).
- **Re-voicing** (`delilas_xa_voice`): each sibling's `monster.snd` SPU samples
  decode to PCM, peak-normalize, resample to the channel's CD-XA rate and
  re-encode through the crate's XA-ADPCM encoder (`psx_xa::encode`, mono and
  dual-mono-stereo 4-bit; the staged-event banks and victory barks ship
  stereo), written at each channel head. Subheaders and routing survive, and
  other speakers' channels stay byte-identical.
- **Victory-pose voice.** It is not XA audio but an SPU sample loaded through `monster.snd`'s
  own sector TOC (`FUN_8003E104`; pose action -> clip byte
  via SCUS `0x800788A0` / `0x80078867`, see
  [`audio/loading.md`](../subsystems/audio/loading.md#hero-victory-voices---the-tail-clips-of-monstersnd)).
  The heroes' clip bands (Vahn `0xB8..=0xBC`, Gala `0xBD..=0xC3`, Noa
  `0xC4..=0xCB`) take verbatim SPU-ADPCM copies of the siblings' grunts out of
  the same file, END-flagged when truncated to the clip span.

**`--delilas-arts-voice MODE`** (browser: the "Arts voices" sub-option) controls two groups of
banks: the per-art **shout** banks (`XA2` / `XA4` / `XA6`) and the
Hyper / Super / Miracle **fanfare** banks (`XA1` / `XA3` / `XA5` plus the
Seru-magic fanfare streams `XA27` / `XA28` / `XA29`). The fanfares are 3-7
second stereo cue beds carrying the hero's voice over a jingle, and a Hyper Art
has **no** shout: the fanfare is its only audio. With a quarter-second grunt, such a cue would
be silent for over 90% of its length, so the option has the same three settings for fanfares as
for shouts.

| Mode | Shout and fanfare banks |
|---|---|
| `original` (default) | no change: the shouts are still those of Vahn / Noa / Gala |
| `adjusted` | the retail shouts are read before muting and changed to sound more like the sibling |
| `removed` | silent; only the replaced SPU grunts are heard when attacking |

`adjusted` runs the tuned pitch / formant map in `delilas_voice_fx`
(`DEFAULT_VOICE_MAP`, tuned by ear per hero-sibling cell). The DSP steps always give the same
result: WSOLA time-stretch (duration preserved), resample, one
cepstral spectral pass doing the formant warp and the timbre transfer toward
the sibling's longest grunt, pitch-contour bend, and an RBJ biquad tone chain.
Each voiced clip is processed separately and written at its original start, so the timing of
the cues does not change. For a fanfare channel only pitch and formant change (`fanfare_fx`),
because the timbre, carrier and attack steps are made for a voice without music. It keeps its
full retail length.

Three points are important when changing the settings:

- **`pitch` and `formant_st` are not independent.** `pitch` is a resample, so it moves the
  whole spectral envelope with F0: the audible formant shift is
  `pitch + formant_st`, and `formant_st: 0` means that the formants move by the full pitch
  (like a slowed tape). To make a female voice male, F0 must be much lower but the vocal tract
  only 10-15% longer, which is a **sum** near -2..-3. Measured on a
  synthetic vowel: `pitch` alone moves the envelope by its full amount
  (-12 -> -11.78 st); `formant_st` alone is accurate (+9 -> +9.00).
- **Envelope resolution limits deep downshifts.** A fixed cepstral lifter of
  `SPEC_L = 48` bins on a 1024-point FFT resolves about 790 Hz at 37.8 kHz. An
  octave down, formants sit 450-570 Hz apart, below that, and the warp has almost no effect
  (changing `formant_st` from 0 to +12 at `pitch: -12` moves the envelope 0.16 st). `formant_pre` (warp before the resample, in the clip's native
  scale) and `env_track` (scale the lifter order by `2^(-pitch/12)`) each
  restore it - measured -2.93 and -2.92 against a -3.00 target.
- **The dashboard and the patcher must use the same order.** The browser tuning
  dashboard applies its spectral pass *before* the `playbackRate` resample
  (i.e. `formant_pre = 1`); if the patcher applied it after the resample, the same values
  would give a different result. [`host-drift.md`](host-drift.md) describes this kind of error.

### The signature art

For each hero, the sibling's **signature special** replaces one Hyper art: Gi's *Blazing
Slash*, Che's *Megaton Press*, Lu's *Plasma Strike*. The names are read from the disc's spell
table (actions `0x79`
/ `0x7A` / `0x7B`).

**The host is that character's 50-AP Hyper**: Vahn's Burning Flare, Noa's
Vulture Blade, Gala's Explosive Fist. No other arts meet all conditions. The new combo must
have the same **length** as the old one, which excludes every 3- and 4-input Hyper. Noa's
Hurricane Kick has its combo on three bank records and shares its stream with a Super Art. The
other candidates share a combo **string** with another character (`0x80014198`
is both Vahn's Tornado Flame and Gala's Thunder Punch, so rewriting one
rewrites the other's menu glyphs). The new combo `L R L R D` is free on all
three.

Edits for each slot (`delilas_party::reskin_signature_art`):

| Edit | Where | Rule |
|---|---|---|
| Name | the arts-table record's own `+0xC` pointer, into its NUL-padded field (`arts_table::name_field`) | never by searching the image for the old text, because some names contain others (`Hurricane` is inside `Hurricane Kick`) |
| Combo | both copies retail keeps in sync - the SCUS display glyphs and the player-file `record0` matcher | after a collision check against every one of that character's arts |
| Animation | the host art's "ME" stream | the sibling's choreography, addressed by monster-archive **entry index** (Gi's and Che's signature clips are both tagged `0x23`, so no tag band reaches them) |
| Hit timing | entry `+0x10..0x13` | moved to the measured frames where the attack hits |
| Effects | the entry's 8-record effect script and `+0x7A` | sibling's burst; host's element cues removed |
| Camera | one branch of the swing-camera dispatcher | thresholds adjusted to the longer clip |

The spell-table rows `0x79..=0x7B` keep their retail names: under the
[retail cast route](#the-retail-cast-route) the player-side cast banner reads
them, and the enemy side no longer casts those ids (see
[the enemy side](#the-enemy-side)).

**Animation: a chain of stages.** The enemy modules play several entries in sequence (Lu's action `0x7B` as `14 -> 12 -> 13`, Che's `0x7A` as
`10 -> 11`, Gi's as `10 -> 11 -> 12`), so the final stage alone would show the strike without
the wind-up. For Gi's chain there is no static evidence; it is inferred from the shape of the
clips and matches three separate movements seen in play.

- Stages are converted one by one and joined: Lu 90 frames, Gi 75,
  Che 100, against host streams of 21 / 58 / 20.
- Stages do not share a rate (Gi's first is authored at 1, the rest at 2) and a
  concatenated stream has one. Each stage is resampled to keep its original duration at the
  chain's fastest rate (`frames_i * R / rate_i`, because a clip lasts `frames * 8 / rate` ticks).
  A slower stage gets more frames, and no stage loses any.
- **Fitting the slot.** When the slot cannot hold the chain, the first step is a coarser keyframe density: halving the rate and every stage's frame count
  together leaves `frames * 8 / rate` unchanged. Only exact divisors are tried,
  so no stage is re-timed relative to its neighbours. Lu's chain needs this step in Noa's slot, because Noa's rig has 16 parts and the others have 15. The next step drops stages from the **front** (a move is still recognisable without its wind-up, but not without its strike). The last step uses the retail frame count with `winpose::retimed_rate`.

**Hit timing: the frame of contact.** The art's hit events are frame indices into the stream,
which has now changed.

- Scaling them in proportion is wrong: the host's hits belong to a single swing, so when they
  are spread over the wind-up and the strike, most of them come during the wind-up. Burning
  Flare's four hits at frames 11-14 of its own 21-frame clip become 42-53 of a
  75-frame chain whose strike begins at frame 52.
- Placing them at the *start* of the final stage is wrong too: the stages before it have
  already struck, and it begins with an approach of its own, so the first hit comes 1.1-3.0 seconds
  after the first contact in all nine pairings.
- `delilas_party::chain_contacts` finds the contact frames of each stage, in the rebuilt
  stream's coordinates. A stage in the damaging tag band (`0x0C..=0x1F`) has contact frames on
  the disc, and these are used (Lu's three strike stages). Gi's and Che's stages have tag `0x23`
  and no contact frames, because their damage comes from the PROT 958 / 959 cast modules. For
  these, the contact is **measured**: it is the frame where the whole body stops most suddenly
  (the largest single-frame fall in mean per-part translation delta). A measured stage with less
  than 40% of the chain's hardest stop is the end of a wind-up and is ignored. Measured frames
  are accurate to about one frame; frames from the disc are exact.
- The hits are placed on these frames. If there are more contacts than hits, the hits are
  spread evenly from the first contact to the last, so that the last (biggest) power byte belongs
  to the final strike. If there are fewer, the extra hits follow on consecutive frames, as in
  retail (Burning Flare is `11 12 13 14` on one swing).
- **The number of hits is always that of the host art.** `entry[+0x00 + i]` (power) and
  `entry[+0x10 + i]` (frame) are parallel arrays read with one cursor (`actor[+0x1F4]`), so
  another number would assign the power bytes to other frames. A zero ends the arrays
  (`0x801EC47C`), so no `0` may be written here.
- **Why editing them is safe.** The damage gate tests
  `0x0C <= entry[+0x00] <= 0x1F` on the host art's power byte 0 (`0x1D` /
  `0x17` / `0x18`, untouched). The mid-clip early-commit at `0x80047918` needs
  `entry[+0x76] == 0` while all three host arts read `1`, so an earlier hit
  cannot truncate the clip.
- **The firing rule** (`FUN_801EC3E4`, `0x801ec440`-`0x801ec480`): a hit fires
  on the first tick where `frame >= hit_frame - 1`, where `frame` is `node[+0x68] >> 4`, the
  integer keyframe index. For damage at the visible contact `C`, the value is `C + 1`. `rate`
  only sets the speed (one keyframe is `8 / rate` ticks).

**Effects.** The host's script is eight `[frame_gate, effect_id, x, y, z]`
records; for Burning Flare all eight spawn flame `0x96`.

- The staged special clips carry no script of their own. As an **enemy**, a
  sibling's signature move draws its visuals from a per-spell code module (PROT
  960 for Lu's) that spawns from module-resident parameter blocks a one-byte
  art id cannot name.
- The spawn therefore comes from the sibling's ordinary casts, whose entries
  carry real scripts in this format (direct-form `0x84`), unless the slot
  claimed the [transplant cave](#effect-transplant).
- If there is no such effect, every frame gate of the host's script is set to `0xFF`. It is
  never reached, so the script does nothing.
- **The gates use the same contact frames**, so the burst, the damage and the movement match.
  The rule for a gate is the same as for a hit (`frame + 1 >= gate`,
  `0x801decb4`), so a gate equal to a hit value fires on the same frame.
- **`+0x7A` is zeroed per slot.** Entry `+0x7A` carries an impact-effect class
  two further renderers read straight off the actor: `FUN_8004998c` streams an
  element spark along the swing path, and `FUN_80049348` draws afterimage
  copies tinted from a per-*character* table. Of the three hosts only Burning
  Flare sets it. Re-pointing it at the sibling's element (class `2` is the
  lightning spark) would trade the host's sparks for the host's ghosts, since
  the afterimages take their colour from the character
  ([art-data.md](../formats/art-data.md#impact-effect-class-entry-0x7a)).

### The swing camera

Only the timing of the camera changes.

- **Dispatch.** `FUN_801D71B8` dispatches per (character, art constant) through
  three per-character jump tables (`0x801CEA88` / `0x801CEAD0` / `0x801CEB20`,
  file `0x0270` / `0x02B8` / `0x0308` of the raw battle overlay), slot =
  `(constant - 0x1A) * 4`. Thirteen distinct arms exist, **no live arm is
  shared across characters**, and 37 dead slots point at a bare return.
- **Who reaches it.** The prologue admits only party seats `0..2` and action
  category 3 (Attack). No enemy cast and no Super-Art expansion reaches a slot:
  every Super finisher constant falls outside its table's bound, so Super Arts
  get no attack camera in retail.
- **Structure of an arm.** A series of `slti` tests on the animation cursor
  `actor[+0x22C][+0x68]` (sixteenths of a keyframe). Gala's Explosive Fist arm
  changes shot at keyframes 4, 7 and 10; Noa's Vulture Blade arm and Vahn's
  Tornado Flame arm at 14. The highest threshold in any arm is keyframe 17, but a signature
  chain has 46 to 100 frames, so the original camera finishes during the wind-up and then stays
  on one shot.
- **The re-time.** `delilas_party::retime_camera_arm` scales all thresholds by one factor so
  that the **last** shot change is on the frame where the final stage begins. The ratio of the
  lengths cannot be used: Lu's stream has 58 frames before and after, so with a ratio of 1 her
  last shot change would be in the wind-up.
- **Finding the immediates.** By shape: a `slti` (the dispatcher's own bounds
  checks are `sltiu`) against a register some `lh` / `lhu` loaded from `+0x68`,
  with a threshold in the keyframe range. Linear liveness analysis gives wrong results here,
  because the path to a later test jumps over the block that reuses the register.
- **Exclusivity is checked.** Editing an arm is only safe while exactly one art
  dispatches to it. Burning Flare's own arm `0x801D7650` reads **no cursor** at
  all (four of the thirteen arms are flat; it is the only flat one a host art
  uses). Its slot is **exchanged** with that of Tornado Flame's `0x801D74A8` (two cursor
  bands, three ramp folds, no side effects). They are exchanged because every arm is in use, and
  otherwise two arts would share one. Noa's and Gala's arms are used only by their host art.
- **Arms of other characters are not suitable.** Both per-character adjustments
  are applied in the dispatch preamble, before the arm runs. Character 3 seeds
  camera `TR.y = 0x600` against `0x400` for characters 1-2, and `ctx+0x26D`
  (the table column) is forced to 0 for character 3 while everyone else gets
  `rand() % 2`. Gala's Lightning Storm arm on Vahn therefore flips columns per
  turn, and Gala's Explosive Fist arm on Vahn sits 512 units low in the two
  bands that do not write `TR.y`.
- **Slow motion needs no change**: retail halves `actor+0x21D` on every party
  Tactical Art strike, and a SpecialStarter adds a freeze-frame plus quarter
  speed, both from `FUN_8004AD80` and both party-only.

<a id="each-slot-fights-in-its-siblings-element"></a>

### Element of each slot

`delilas_party::retarget_character_elements` moves the slot's **element**.

- **The table.** The battle overlay's per-character element table
  (`0x801F5480`, PROT 0898 file `0x26C68`, one byte per 1-based character id)
  is the only per-character element on the disc. Retail seeds Vahn = fire,
  Noa = wind, Gala = thunder.
- **Its readers.** Both affinity readers index it with
  `DAT_8007BD10[actor] - 1` and use the result as a row / column of the matrix
  at `0x801F53E8`: `FUN_801DD864` (`0x801dd8ac`, `0x801dd900`) and the hit
  kernel `FUN_801EC3E4` (`0x801ecf38` attacker, `0x801ecf94` defender). The byte sets the
  element of every attack that the slot makes or receives. Retail has no element per art: a
  Ra-Seru cast and a basic swing use the same byte.
- **The source.** Each sibling's element is on the disc at monster record
  `+0x1D` (the byte `FUN_801EC3E4` reads at `0x801ecf68` for an enemy
  attacker): **Gi = fire, Che = earth, Lu = thunder**. The pass copies it into
  the slot's row, from a copy of the archive made before the models are changed, so that a
  changed block is never used as the source. The affinity matrix and the five
  characters outside the party keep retail values.
- **Not the element:** the art record's effect script (`+0x14`) is cosmetic,
  and `+0x7A` writes the **target's** hit-flash (`FUN_801EC3E4` `0x801ee3d4`
  stores it at `actor[+0x21F]` of `attacker[+0x1DD]`), not the attacker's move
  colour.

<a id="the-bank-the-runtime-walks"></a>

### The art bank at runtime

The art-record edits reach the runtime through one chain:

```text
DAT_801C9360[char]  ->  the decoded record[0] image
record0[+0x58]      ->  art bank (u32 count, then 0xD0-stride records)
bank + 4 + row*0xD0 ->  the bank record
record + 0x24       ->  the action entry
```

`FUN_8004AD80` materialises a staged anim id `q >= 0x10` by writing
`bank + 4 + (q-0x10)*0xD0 + 0x24` into `record0[q*4]` (`0x8004b708` loads
`record0[+0x58]`, `0x8004bc84` stores the entry pointer), and `FUN_80047430`
hands that pointer to `FUN_801DEA50` as `node[+0x4C]` (`0x800478b8`).

Measured against the mednafen `party_battle_gobu_gobu` capture: Vahn's 33-row
and Gala's 32-row live banks are **byte-identical** to this crate's decode of
the disc `record[0]`, and Noa's differs in 4 bytes of 7284, all inside row 0's
entry `+0x04..+0x07`, a field that the tick writes and the patcher does not change. The game
therefore uses a same-size edit inside a bank record.

### Casting a sibling signature attack from a party slot

Pointing a party actor at the unmodified enemy-side module (Lu's Plasma Strike
as PROT 960 drives it) is **possible but unsafe**. The
[retail cast route](#the-retail-cast-route) edits the modules so that it works. This section
describes why the unedited module cannot be used.

The missing monster block is not a problem. A party actor has an equivalent anim table (`DAT_801C9360[slot]` against a monster
seat's `DAT_801C9348[slot-3]+0x4C`, the two arms of `FUN_8004AD80`), the raw
indices the module stages resolve on it, and the module's single monster-block
access is a hardcoded **seat-0** write to one field of one clip.

The problems, the most serious first:

- **Kernel-RAM corruption on every cast.** That seat-0 access reads word 32 of
  monster seat 0's block. The loader fixes up only `magic_count` words at
  `+0x4C`; past that the words are unfixed block-relative offsets. A seat-0
  monster with `magic_count <= 13` (Che Delilas has 12) makes the pointer a plain offset, and
  the next store writes a halfword to PSX kernel RAM. This does not happen in retail, because the
  module is only reached with Lu (16 entries) in seat 0.
- **A softlock with no escape.** Battle state `0x70` re-enters the module every frame and
  continues only when it returns 0; there is no timer. Four phases can wait forever. The last
  needs a clip of at least 23 keyframes, and Gala's party index `0x0D` is shorter with 17 of 19
  equippable section-2 ids.
- **Friendly fire.** The damage call and both HP writes are hardcoded to actor
  slot 0, not the chosen target.
- **The choreography needs extra code.** For a party actor, the indices that the module uses
  are the four basic swings, so using the sibling's clip there needs a detour in the per-actor
  code that runs most often in the battle loop.

Two simpler parts of the module are also used when the signature is rebuilt as an ordinary
art: the [camera](#the-swing-camera) and the effect script.

<a id="effect-transplant"></a>
**Effect transplant** (`delilas_effects`). A cast module's part prototypes are
ordinary move-VM records in the same format the `0x801F6324` prototype table
holds, and they contain **no absolute pointers** (measured over each module's
whole data region). Retail ids 50-60, the Super Arts' own bursts, are the
identical shape (`model_sel = -1`, submode 2, the same opcode set) and are
already reached from a player art's effect script. So copying the record into a
spare prototype slot lets the art's one-byte effect id name it.

- **Which ids are free.** `0x801F6324` is materialised at six `lui` sites, all
  in PROT 0898, and every index is a byte read from data, and none is calculated. All uses can
  therefore be listed:
  1811 monster action entries over 186 blocks, 286 player action entries, all
  44 move-power records, all 13 cue groups. Six ids are unreferenced; only `37`, `38` and `47`
  have a record of their own (the others have a free table slot that points to a record in use).
- **The space is 88 bytes.** Records 37+38 are
  contiguous and bounded by live id 39. Every other inter-record slack in the
  prototype region is 2 bytes, and the 530 bytes that look free after id 44 are
  two burst-arm triggers, their 130-byte stager records and three further live
  records. So exactly one sibling gets the transplant (the first hero slot
  claims it) and the other two keep the borrowed cast projectile.
- **Rejected records.** Those using op `0x20` (an unidentified `gp[0x714]`
  hook) or naming a `DAT_8007C018` mesh, so the worst result is a burst in another colour and
  never a missing resource.
- **Safety.** The id can only draw a different retail effect: nothing else
  reads 37 / 38, and 38 points to id 0's record, so the middle of the cave is never decoded as
  a header. If the cave is overwritten, execution ends at the move VM's
  `>= 0x47` bound check, and the stager takes no pointer out of record data.
- **Sound.** `0x801F6418[37]` is sound cue 208, so the transplant fires that
  cue - a one-byte edit if a different one suits the move.

### The Delilas move set

`--delilas-moves` (browser: the "Move set" dropdown under the party picker)
sets how many of the hero's Tactical Arts use the sibling's motions.

| Mode | Behaviour |
|---|---|
| `hybrid` (default) | every art keeps its retail animation; only the replaced Hyper has a Delilas motion |
| `delilas` | the other arts also use the sibling's swings (`delilas_party::apply_delilas_moveset` + `legaia_party_swap::moveset`) |

**The archive is rebuilt.** A character's art streams are in one
`0x10800`-byte `readef.DAT` slot and retail fills most of it: the three main
slots have 20374 / 2446 / 17361 bytes free, so Noa's cannot take one more
full-length clip. Retail already points several art records at one stream
(Vahn's 25 records resolve to at most 17), so the record's `+0x0A` stream index is an
independent pointer, and the archive can be rebuilt if every record that reads it is changed at
the same time.

- **Contents.** The signature stream carried over byte-identical, the sibling's
  locomotion clip, and one entry per distinct sibling swing, against 17 / 18 /
  19 retail streams. On the default `gi,lu,che` mapping: 5 / 6 / 6 streams in
  16511 / 16133 / 26565 bytes. The counts follow the sibling, not the slot.
- **What a swing is.** An archive entry whose action tag falls in
  `0x0C..=0x1F` and that no stage of the signature chain claims: 3 (Gi) / 4
  (Che) / 4 (Lu), without a per-sibling table. The specials cannot be found by their tags,
  because Lu has an unused `0x23`, so the entries of the chain are excluded.
- **Assignment.** Every record that reads the archive is assigned one of the swings in turn,
  with the clip's rate; the two combo-starter records get the locomotion clip. Each record's frame-indexed fields (the hit
  list at entry `+0x10..0x13` and the eight effect-script gates) are rescaled
  onto the stream it now reads. The host's impact-effect class (`+0x7A`) and
  mid-clip loop hold (`+0x84..0x86`) are cleared, because they belong to the old choreography.
- **The names must change too.** Every record's inline name becomes the label of its new clip.
  A few repeated strings compress much better than 22 different ones, and otherwise the rewritten
  `record[0]` would not fit. Free bytes after all edits, with the default mapping: Vahn 143, Noa 272, Gala 56.
- **Menu names** follow through each arts-table record's own `+0xC` pointer,
  over the retail string plus its measured NUL padding. Labels are capped at
  seven bytes for **every** sibling: the tightest field any retained art
  carries is Vahn's `Cyclone`, the mapping is a free permutation, and a label
  that does not fit is skipped (the apply reports it).

<a id="what-survives-and-why-hiding-the-rest-is-free"></a>

#### Arts with a working combo

An art is only listed once `FUN_801EFBFC` has inserted it at char record
`+0x185` on a successful performance, so an art that can never be performed never appears. An
empty combo cannot be performed because of the `combo_len == 1` check at `0x801EF424`: it ends
at byte 0, so a match can only have length 1, and that length is rejected. Retail does the
same: the Super and Miracle **finisher** rows all have a single-`D` combo. The `token - 0x0B` compare at `0x801EF3EC` is
a second check (`0x0B` is `BlockAnim`, not an input). It has not been proved for every queue
writer, and the conclusion does not depend on it.

Four groups keep a working combo:

- **The signature host**, which carries the sibling's special.
- **Bank row 11, the Miracle Art.** Only its combo can replace the whole queue: `FUN_801EED1C` branches to the replacement table
  at `0x801F64F4` only while its rows-visited counter is still zero
  (`0x801EF4D8`-`0x801EF4E0`), i.e. only on that first row. Row 11 carries
  `RDLULURDL` / `LURDULUDR` / `RRDUDUDLL`, the three combos the SCUS arts table
  flags as Miracle.
- **Every art a Super Art trigger names.** A Super is not entered as a combo.
  `FUN_801EF9E4` walks the *finished* action queue at `actor[+0x1DF]` and
  tail-matches it against the resident trigger table (`find`
  `0x801F6524 + char*0x41 + row*13`, `replace`
  `0x801F65E8 + char*0x50 + row*0x10`), and the only writer of an art constant
  into that queue is the combo matcher. Bank row and queue constant differ by
  `0x10` (`0x801EF63C` writes `row + 0x10`), which turns each trigger's art
  sequence into a row set: 8 rows for Vahn, 10 for Noa, 8 for Gala.
- **Every art at or below the innate cap** at `0x801F686C` (`[3, 5, 3]` on the
  USA disc, each character's Hyper block). `FUN_801EFBFC` only self-teaches ids
  *above* that cap, so those arts arrive through the script grant (the `+0x74E`
  insert at `0x80041FB4` in SCUS `FUN_800402F4`). Blanking one would leave a
  listed art that can never fire, so they are kept and re-animated.

That leaves 12 / 16 / 12 performable arts per character and 3 / 1 / 3 hidden.
The Miracle Art needs no component art kept: its replacement string is written
into the queue verbatim, so the arts it names only have to exist as records.

One case remains open: scripts can also give arts, and their operands have not been listed, so
a scene that gives an id *above* the cap would list an art without a combo. No such case is
known in retail.

### The enemy side

The changed monster blocks already have the hero's model and name. Three more things are
rebuilt.

**Enemy-side clips** (`party_swap::enemy_anim` via
`legaia_delilas_party::enemy_anim_mirror`). Each swapped block's archive entries are
rewritten with the hero's own clips: idle, walk, reactions and swings, the
hero's 50-AP Hyper split wind-up-to-strike across the entries the signature
stages by raw index, and the hero's victory flourish in the tag-`0x22` close.

- Streams are the raw 9-byte packed family and re-encode byte-exactly.
  Frame-indexed head fields rescale; sound cues, AGL, tags and root motion stay
  retail.
- One module needs a minimum number of frames: PROT 0960's damage tick waits for the caster's
  clip cursor to reach keyframe 22, so Lu's final entry has >= 23 frames. All other entries have
  at least 11, the smallest number in retail.
- Blocks with little space can be shortened in steps (half the keyframes, a shorter ending,
  then leaving out groups of clips). All six mapping permutations fit without any of these steps; a block that still did not fit would keep the sibling's clips with a
  note.
- The model bake runs the same whole-rig alignment as the player side.
- Verified by `enemy_anim_mirror_real`, bake-parity affine-fit bounds included.

**The signature becomes a physical attack** (`delilas_signature_attack`). The hero as an enemy
does not use the boss cast.

- **Where retail selects it.** In the AI picker and not in the monster blocks:
  `FUN_801E9FD4`'s `0xA2` / `0xA3` / `0xA4` arms fire on the round counter
  (`% 3 == 2`) and write `actor[+0x1DF] = monster_id - 0x29` (the subtraction
  is the literal `0x2442FFD7` at file `0x1CFFC` of the raw battle overlay), so
  Gi's `162` resolves to spell `0x79`, Che's to `0x7A`, Lu's to `0x7B`. Those are
  capture-class ids, which load PROT 958 / 959 / 960.
- **The edit.** The 24-word case body is rewritten in place - no injection
  arena - with an arm that queues an Attack whose strike bytes are the staged
  chain entry indices (Gi `10,11,12`, Che `10,11`, Lu `14,12,13`), the entries
  the anim mirror filled with the hero's Hyper clips. Cadence becomes
  `round & 3 == 2` (the exact `% 3` form does not fit the 24 words).
- **Hit data.** These entries have empty hit lists and effect scripts on the retail disc (the
  module does the damage), so each gets the data of the block's strongest ordinary attack: hit list, effect
  script and `+0x76` commit flag, frames rescaled to the stage's length.
- The cast modules' own hardcoded `jal` sites (15 in PROT `0958`, 41 in `0959`,
  24 in `0960`) are untouched by this pass; they serve the player-side
  [cast route](#the-retail-cast-route).

**Field forms in `nilboa`.** The Delilas field forms are scene-resident: MAN
placements carry `model = 106/107/108`, pack-member indices into PROT entry
`0639`. The scene mirror (`legaia_party_swap::nivora_field::heroize_nilboa`
via `legaia_delilas_party::nivora_field`) rebuilds those three members as the mapped
heroes' field rigs, pivot-baked onto the siblings' scene-idle rest frames so
the scene's own ANM records pose them, and repaints the three sibling head TIMs
in PROT `0638` with the heroes' faces.

- It fits at full geometric detail: dropping the two unposed equipment-template
  groups per rig and flattening non-head textured prims to the retail field
  flat-shade style brings the three rigs to 29200 bytes against the members'
  30276. Non-face head-texture islands pack at half resolution; face fronts
  stay full.
- The source of the heroes is a copy of PROT 0874 made **before** the field forms are changed,
  because at this point 0874 already contains the siblings.
- Verified by `nivora_field_real`.

**The other three story appearances** mirror through the same bake, driven by a
per-scene coordinate table (`party_swap::event_field::EVENT_SCENES` via
`legaia_delilas_party::nivora_field::apply_event_field`):

| Scene | Bundle | Members | Anchor ANM records |
|---|---|---|---|
| `stone` (map-stone confrontation) | `0175` | 33 / 34 / 35 | 37 / 52 / 62 |
| `taiku2` (Zora's floating castle) | `0426` | 116..127 (four copies per sibling with different shading, one bake) | placement records 14 / 20 / 26 |
| `conc2` (past Conkram) | `0624` | court-outfit meshes 165 / 166 / 167 | 64 / 66 / 68; head TIMs in the sibling `tim_pack` entry `0625` |

Every coordinate is the scene's own MAN actor placement (`model_index` =
TMD-section member, `anim_id - 1` = anchor record). These scenes keep their NPC
meshes inside the bundle's LZS TMD section, so the pack is rebuilt in the decoded section and
recompressed. If the stream fits, it is written in place. Otherwise the sections of the whole
bundle are arranged again within the entry's space. In `taiku2` the siblings kneel, and the
code that identifies the limbs gets them wrong (the torso is taken for a leg bone). Its slots
therefore use the assignment from `stone`, where the rigs are byte-identical and stand
normally. Verified per scene by `delilas_event_field_real`.

### Saves, dialog and the audit tools

**Saves.** The save-select face and the PSX memory-card block icon for the three hero slots
come from the save-slot portrait sheet ([`save-icon.md`](../formats/save-icon.md), tiles 0..2 by party id / card
slot), and the boot load screen keeps standalone copies of those three tiles.
The swap exchanges each hero tile with the mapped sibling's portrait tile (Che
11, Gi 12, Lu 13 in the same sheet), byte-exact, on all surfaces. Saves that are already on a
card keep their icon; `save-tool rename` can change the names on it.

**Dialog.** Every line that names a sibling (speaker prefixes
and self-introductions in the ravine, map-stone, Floating Castle and
past-Conkram events) is rewritten through the translation machinery to name the
hero who took that sibling's place. "Delilas" stays, so "Gi Delilas:" reads
e.g. "Noa Delilas:". Word-boundary matches only. Hero names run longer, so a line can be too
long for its segment. In that case the surname " Delilas" is removed one occurrence at a time
(speaker prefix first), and then "I am " becomes "I'm ". Nothing needs the whole-sector
MAN relayout in either direction of the default mapping.

**`delilas-audit`** compares a patched disc with a retail disc:
`legaia-patcher delilas-audit --input patched.bin --baseline retail.bin`. It checks the three
rebuilt player files without an emulator.

| Check | Passes when |
|---|---|
| Stream census | every base-archive lead-in frame the battle can reach mid-fight is byte-retail (the loop window and ME streams may differ) |
| Pose battery | FK measurements of closed arms and extents, over every battle and art clip, are within the range of the baseline's own numbers |
| Hand radius | no textured hand has more than twice the baseline radius (a hand with a welded weapon does) |
| Equip invariance | every record of an equipment section has the same texture pool as the section's default, so equipping an item changes nothing in VRAM |

The equip-invariance check also flags a half-applied or version-mixed swap: a record with its
retail pool would overwrite the sibling's body texels when the item is equipped. The e2e harness runs the audit as its static stage.
`delilas-verify --input patched.bin` is the faster single-disc check for a
stale patcher build.

> Verified by the `delilas_party_real` disc oracles (apply / re-decode /
> idempotence / determinism / mapping rearrangement, plus a hybrid-mode
> contrast against retail that pins every coordinate the Delilas pass owns) and
> the `party_swap_real` conversion oracles over all nine pairings.

### The retail cast route

In retail a Delilas signature is a capture-class spell. The cast loads a module for the spell
(PROT 958 / 959 / 960) into the battle's side overlay window. The module runs the whole boss
choreography (camera track, summoning pillar, blackout lift, multi-hit damage) from data, and
only the spell id selects it. If the slot's module has passed the check for player casters, the
signature art starts that cast (`delilas_cast` module) instead of the rebuilt art. All three modules are audited and
probe-verified: Blazing Slash (958), Megaton Press (959), Plasma Strike (960).
Module anatomy (image shapes, phase machine, staging ABI, the seat-0 damage
hardcode) is on [cast-module.md](../subsystems/cast-module.md).

```mermaid
flowchart TD
    combo["signature combo entered"] --> match["matcher FUN_801EED1C emits starter + marker"]
    match --> hook["queue hook, HIT block (ARENA1 queue-edit)"]
    hook --> where{"starter at queue base?"}
    where -->|"yes"| now["convert: immediate cast, no approach run"]
    where -->|"no"| defer["leave queue untouched"]
    defer --> play["earlier arts play out"]
    play --> fetch["strike-loop fetch 0x801E374C sees starter + active marker"]
    fetch --> morph["morph: category 2, spell id, ctx[7] = 0x28"]
    now --> cast["state 0x28 -> 0x6E: module 958 / 959 / 960 runs"]
    morph --> cast
```

**Conflicts.** The hook stub and caves use the SCUS injection gap and the
arena pockets, so the route is not installed alongside `--shiny-seru`,
`--show-super-arts`, `--super-arts-pack`, `--arts-ap-grant` / `--arts-ap-cost`
or `--oscillating-ap`. If they conflict, the patcher keeps the signature as an ordinary art
and says so in the summary.

#### Edits to the modules

Each edit changes words in the module, after checking the old values.

| Class | Modules | Defect on a player cast | Fix |
|---|---|---|---|
| Seat-0 damage / HP sites | all | damage and HP writes hardcoded to party seat 0 | changed to the actual victim |
| Branch for a dead victim | all | a boss cast's victim is a hero, so a dead victim meant game over | removed from the player path; its unused code is used for caves |
| Finale teardown | per module (959 and 960 share one pattern) | a model-less effect entity stays in a carrier's draw table; the kill-marked corpse routes the TMD walk's colour read to unmapped memory and hard-freezes on the frame the choreography ends | its stream words are cleared at the end (same `ctx+0x102C` halt-quad pattern in both) |
| Finale reaction wait | 958 | a dead monster never leaves the reaction row, so the battle waits forever after a kill in the finale | waits only if the victim is alive |
| Cast-bed audio | 960 | the cue is dropped when XA is busy, and damage comes too early | a cave that interrupts the other audio, and a tick counter |
| Seat-3 record toggles | 960 | two stores use the `+0x80` word of an unrelated victim's record | replaced by `nop` |

- **958's finale wait.** The finale arm opens with a reaction-row wait
  (`beq playing(+0x1D9), reaction(+0x1F1)`) before the HP fork, where 959 forks
  on HP immediately and 960 waits on a countdown. A hero victim leaves the
  reaction row when the battle state machine stages its KO; a monster corpse is
  re-staged by nothing until the action ends, which that wait gates (pinned
  state: `mph 0x18`, victim parked in row `== +0x1F1`, caster holding a full
  `0xFF` park). The arm's free `nop` loads HP into a dead register, the wait
  branch retargets a 4-word cave in the wipe body (alive -> the retail wait,
  dead -> the phase-advance convergence), and the end-of-action liveness sweep
  (state `0x5A`) runs the real death.
- **Victim register.** 958 keeps the victim in `$s1` only per-arm (its finale
  arms burn `$s1`-`$s4` as GPU-packet constants), so the first damage arm banks
  the victim pointer in a wipe-body cell and the finale pairs reload it. 960's
  `$s3` holds tick-wide and takes plain `move`s.
- **960's cast bed, the start.** Phase 0 starts the 16.9 s cast bed through the jingle wrapper
  `FUN_8004FCC8`, which **drops** a cue whenever the XA system is busy (`jal FUN_8003DE7C(1)`; no deferral queue
  exists). The opener's `jal` is rerouted through a 5-word preempt cave split
  across the SCUS pools that calls the guard-free player `FUN_8003D53C` (slot
  `0x13`, channel `2`, dur `0x3F6`) directly. That routine first stops any active stream, so
  the bed always starts when the module opens.
- **960's cast bed, the timing.** The explosion in the bed is at stream `+14.8 s`, which
  matches the damage stage in retail (`mph0+909` ticks,
  walk end `+1264`) once real CD stream-start latency is added. Retail's mp5 arm
  waits for the previous stage's clip to end (`lbu +0x1D9 == 0xD`, a ~320-tick
  clip boundary) plus a playhead-cursor threshold. With every stage folded onto
  row `0x0A` the played-id half is true the tick mp5 opens and the cursor half
  is nearly met, so the walk reaches damage at `mph0+829`. The cursor half is
  replaced with a deterministic tick counter kept in a dead wipe-body word of
  the module image itself (`0x801F85B0`; re-streamed from disc each cast, so it
  self-resets), the count-store riding the wait branch's delay slot. The
  caster's `+0x176` hold cell cannot be borrowed: it is the clip player's live
  budget. Threshold, probe-calibrated: damage stage `mph0+938`, walk end
  `+1324`.

<a id="the-cast-beds-opening-and-the-fanfare-channels"></a>

#### Cast bed and fanfare channels

The explosion now matches the white flash of the damage, so the start of the music depends
only on the time between the music and the explosion in the stream. The retail bed opens
with ~0.82 s of digital silence and a faint (-30 dB) pre-swell before the first
full-level hit at stream +1.31 s, so with the delay of a real drive the music seems to start
late. The start of the audio is therefore moved forward in place
(`delilas_xa_voice::boost_cast_bed_intro`):

- the first 70 sectors of `XA20.XA` channel 2 are decoded and the stream is
  advanced 1.24 s, so the opening hit lands at +0.07 s (50 ms fade-in);
- the advance is paid back with a 1 s **linear** dissolve into the unshifted
  stream ending at +3.05 s (equal-power on correlated material bumps the middle
  +3 dB);
- the advance and bridge point are the argmax of **local waveform correlation**
  between the shifted and unshifted branches over the blend window (0.883; the
  bed is a ~0.565 s ostinato, so an in-phase lag exists). Spectral similarity is not enough: a
  point with a similar spectrum can have a waveform correlation of -0.15, and the crossfade then
  sounds as if the music starts again;
- every frame past the bridge is bit-identical input, so the true-stereo
  re-encode (`psx_xa::encode::encode_stereo_4bit`) converges back onto the
  retail bytes within the written span (the disc oracle asserts the span's tail
  equals retail) and the blast keeps its authored +14.8 s offset;
- an RMS guard skips an already-shifted stream (retail is silent at
  +0.15..0.6 s).

The signature special's **fanfare** channels - the host art's channel pair plus
the generic Super-chain channel 1 (a chained special fires the generic id
`0x101` / `0x111` / `0x121`, not the pair) - are written to digital silence in
every arts-voice mode, their duration-table rows shrunk to a token 0.1 s. A fanfare with the
start of the bed would play it too early, and the module would then start it again from the
beginning. In retail, the enemy cast has no fanfare before it either.

#### Staged caster rows

The module stages the **caster's** clips by raw index (`actor+0x1DA` = `0x0A`,
then `0x0B` at the lift boundary). On a monster caster those are its archive's
wind-up / smash entries; on a party caster they resolve through the `record[0]`
action table, where retail row `0x0A` is an empty placeholder and row `0x0B` is
the character's Block clip (whose record the stage boundary chokes on).

The swap adds rows (`party_swap::cast_stage`) with the sibling's wind-up and smash, converted
to the host rig in the same way as for the art and stored as raw frames.

- **Placement: inserted below `clut_a_off`.** The decoded `record[0]` grows by
  the rows' length; the two image payloads and the `clut_a_off` / `clut_b_off`
  / `budget` header words (plus the paired `+0x5C` sibling word) shift up; the
  table words `0x0A` / `0x0B` point at the inserted entries. Everything from
  `clut_a_off` on is temporary memory for loading a battle (the member init uploads the CLUT-A/B
  blocks, then LZS-decodes the five equip-section sub-records into the same
  region; see [`battle-data-pack.md`](../formats/battle-data-pack.md)). Rows placed higher are
  still correct in RAM right after loading, but are overwritten before the first turn. The cast
  then freezes the screen while its effect / SFX ticks loop.
- **Block moves.** Its entry moves without changes to placeholder row
  `0x06` in all four player files, and the one party-init literal that seeds
  every actor's Block reaction id (`li 0xB` before the `+0x1F3` store in
  `FUN_80053cb8`, SCUS `0x80054008`) becomes `li 6`. All other code reads this value, and none
  has `0x0B` as a constant.
- **Fallback.** If the rows do not fit, the module uses the empty row for both stages (`addiu v0,v0,1 -> nop` at the staged-index step): the caster
  holds a pose, and the enemy-side cast also loses its smash stage, since the
  module writes the same index for both caster kinds.

**The punch sounds are in the cue tracks.** Every battle sound that is synchronised with a
clip and is not in an effect script is in the action entry's `+0x54` table (8 x
`[u16 frame][u16 cue]`, truncated at the first zero cue). Each frame, `FUN_800508DC` compares
it with the clip cursor and passes each cue that is due to `FUN_8004FE5C`, which maps the ids
as follows:

| Caster | Cue id | Lands as |
|---|---|---|
| party | small (`< 0x48`) | SFX ring `id - 1` (static bank) |
| party | `0xA7..0xC7` | `id + 0x19C` (runtime bank) |
| party | big (`>= 0xC8`, after the track player's own `+0x38` skew) | misroutes into the XA-direct path |
| monster | big | `id + 0x19C` |

Measured in the retail duel (`nivora_duel_pre_plasma_strike`, FE5C-arg capture): each group of
punches in the enemy's Plasma Strike plays three cues. The victim's
reaction track fires `0xAD` (ring `0x249`, runtime bank) and `0xD` (ring `0xC`,
the static thud), and the caster fires `0x172` (a runtime-bank voice line only
the Delilas battle VAB carries). The rows for the player are converted to match
(`cast_stage::author_player_cue_track`): the punch cue `0x4A` becomes the `(0xAD, 0xD)` pair,
which writes the same bytes to the ring as in retail and works in any battle. Small ids
(footsteps `0x11`, impacts `0x16`) do not change, and runtime-bank voice ids are removed. Each authored row carries its source
clip's `+0x54` track with frames rescaled through the loop-window map; in a row without one,
the punches have no sound.

#### Full stage chains

The player's cast uses the full retail chains if they fit in the host file (they do with the
`lu,gi,che` mapping). Otherwise the module uses only two rows.

- **Clips.** The player file contains every clip of the chain below `clut_a_off` (Gi's
  crouch / leap / slash / finale; Lu's raise / charge / channel / strike /
  flourish).
- **Staged ids keep the folded `0x0A` / `0x0B` values**, so 960's paired
  stage / confirm gate (its phase-5 arm re-reads the playing id `lbu +0x1D9`
  against the same literal it stages) stays valid and the enemy-side caster
  still resolves its own archive entries.
- **Stage caves.** Each staging store (`sb id,0x1DA`) becomes a `jal` into a
  small SCUS-resident cave that repoints the head-table word (`0x28` / `0x2C`)
  at the stage's clip, writes the entry's `+0x88` stream pointer
  (`entry+0xAC`), redoes the staging store and returns. The loader writes that
  pointer only for table-bound entries, and a mid-chain entry without it
  commits a NULL stream. `$ra` is dead between calls at every hooked site and
  no hooked word is a branch target.
- **Clips with the original duration.** Clips are never shortened by removing frames: the rate
  byte is already 1, the minimum, so half the frames would take half the time, and the clip would
  end early and start again from frame 0. To save space, each pose is instead held for 2 or 4
  output frames (duplicated 9-byte
  rows LZS-compress to repeat tokens).
- **Loop windows are kept.** Each entry has its source clip's loop window
  (`+0x84..+0x86`, rescaled; reader
  `legaia_actor_formats::monster_archive::animation_loop_windows`). During each stage, the
  retail cast clips stop or repeat within their windows (Gi's crouch repeats `[9,10]` and his
  finale stops on its last frame; Lu's charge stops, and her flourish repeats the sway at its
  end). With a window of zero, the whole clip would repeat.
- **Lu's strike is copied without changes**: 39 frames at rate 2 with the window `[15, 15]`. Module 0960 tests the strike clip's
  cursor against two absolute thresholds - the phase-5 confirm waits for cursor
  `0x90` (frame 9), and the damage tick waits for cursor `0x160` (frame 22) a
  fixed 28 ticks after the module itself releases the park (file `+0x1638`
  clears the caster's `+0x176` / `+0x21B` hold budget). The cursor climbs
  `2 * rate` sixteenths a tick, so at rate 1 it would be half as fast: the confirm would be 36
  ticks late, the clip would start again after the module releases it, and the burst would no
  longer match the release.
- **Under the fold**, where the keyframe-22 gate rides a different clip's
  restages, the bound clip is stretch-floored at 23 keyframes and ships
  windowless, player and mirrored block alike.
- **Where the caves are** - three regions that are free when the route is installed: the
  SCUS injection-gap tail behind the queue hook; shiny Seru's
  read-watch-verified `ARENA2` + `SLOT6` pockets; and PROT 958's own dead
  party-wipe body (three 2-word stubs, the `ori` riding each `j`'s delay slot,
  then the 4-word dead-victim HP gate; the body's last word stays the finale
  victim cell). 960's finale neutralise is hosted in its own dead wipe body.

Oracles: `delilas_cast_stage_real` (rows `0x0A` / `0x0B` decode as real
whole-skeleton streams below `clut_a_off`, Block re-homed on row `0x06`, the
`+0x5C` word tracks, the palette walk still parses) and
`delilas_cast_remap_real` (the 958 / 960 staged-id remaps incl. 960's
stage / confirm gate pair).

#### The queue hook

The conversion is split in two so arts entered **before** the signature combo
still play (see the diagram above). Both routines are in `ARENA1` (`0x8007AE00`), which must
be free or already contain the same code, like the gap.

- **At assemble time** the hook's HIT block hands the matched
  `[0x19|0x1A starter][marker]` pair to the ARENA1 queue-edit. A starter **at
  the queue base** converts to the cast immediately and the approach run never
  fires; a starter **anywhere else** defers with the queue untouched.
- **Why these two cases are enough.** They follow from what the retail matcher writes
  (`FUN_801EED1C`): the Hyper branch (`0x801EF4E8`) removes the matched arrows, so a bare signature input tokenizes to `[1A marker]` at
  the base and a chained one to `[.. 19 art 1A marker]`. There are raw directions before the
  starter only if the matcher dropped the first art of the chain for lack of AP (`0x801EF424`: tiers are charged per completed
  match, later-starting matches first, and an unaffordable match emits
  nothing). Those directions are basic strikes the player entered, and
  deferring plays them out.
- **Admission tier.** The route halves the Hyper admission tier
  (`install_chain_admission_tier`, `li t4,0xA -> 0x5` at `0x801EF32C`) so that an art followed
  by the special is possible with normal AP in a battle: the
  five-arrow signature admits at 25 instead of 50. The walk's deductions are
  refunded at the applier's end (`+0x170 += +0x224`), so this is the cost per command and not
  an additional cost.
- **The deferred half** is a two-word detour at the attack band's strike-loop
  fetch (`FUN_801E295C` state `0x1E`, `lbu v1,0x1df(v0)` at `0x801E374C` ->
  `jal` with the fetch riding the delay slot; no branch targets either word,
  and the displaced `+0x1DC` busy-latch load returns in the morph's exit delay
  slot). When the fetched byte is a starter whose next byte is the **active**
  slot's route marker, the action changes during the chain (category 2, the spell in place of
  the used start of the queue, `ctx[7] = 0x28`), and the capture-class spell goes `0x28 -> 0x6E`
  into the module without reading the queue cursor again.
- **If the change does not happen**, the marker plays as an ordinary art row and the chain
  ends normally (measured on an image without routes).
- **Markers.** The marker of each slot is also the constant of the replaced host art (Vahn /
  Che `0x1C`, Noa `0x1F` = Vulture Blade), so using only that art also starts the cast.

**The banner.** Retail's state-`0x28` body raises the `0x4C` spell-name banner
for **monster** casters only (`lbu v0,0x2(s5); sltiu v0,v0,3` at `0x801E43D0`;
the party side has no banner writer), so a converted signature would keep
whatever the arts chain last wrote. The un-gate
(`delilas_cast::install_cast_label_gate`) is two in-place words,
`lbu v0,0x1DE(s3); sltiu v0,v0,2`, retesting on the action category: the Item
band (the summon items, retail's own skip) still skips, and every Magic cast
runs the retail label block, monster casts bit-identically. The banner therefore also appears
for the player's Seru casts. There is no space for a check by id, because gap 1, `ARENA1` /
`ARENA2` and slot 6 are all used on a Delilas image.
The name it reads is the sibling special's own spell row (`0x79..=0x7B`).

## See also

- [`randomizer.md`](randomizer.md) - the feature and flag reference.
- [`randomizer-internals.md`](randomizer-internals.md) - write path, injection arenas, hook pattern, tests.
- [`crates/party-swap`](../../crates/party-swap/README.md) - the swap kernels (rig permutation, rest-pose bake, movesets).
- [Cast modules](../subsystems/cast-module.md) - the capture-class cast modules the retail cast route drives.
- [Muscle Dome](../subsystems/minigame-muscle-dome.md) - the arena ladder the challenge course joins.
- [Battle data pack](../formats/battle-data-pack.md) and [monster animation](../formats/monster-animation.md) - the model and pose formats the swap rebuilds.
