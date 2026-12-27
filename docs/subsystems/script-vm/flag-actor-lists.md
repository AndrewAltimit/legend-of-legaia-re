# Field script VM: actor-list leaves and per-scene flag bands

Part of [the field script VM](../script-vm.md): the two `+0x0C` actor-list leaves, the scene-transition scratch band and mid-visit re-arrangement beats.

<a id="the-two-actor-list-leaves-the-vm-keys-on-0x0c"></a>

## List helpers keyed on `+0x0C`

Several opcodes reach the actor list not by index but by **per-frame handler
address** - the function pointer at `actor[+0x0C]` that `FUN_80020DE0` stamps
from a spawn descriptor's `+8` word. Two 15-instruction SCUS leaves are the
whole vocabulary, and they differ only in their tail:

| Leaf | Body | What it is |
|---|---|---|
| `FUN_8003CF04` | walk `+0x00`; skip `+0x0C != handler`; skip `+0x10 & 8`; return the first match, or `0` if there is none | **finder**. The kill-bit skip is what stops a find-or-spawn API adopting an actor retired earlier the same frame. |
| `FUN_8003CF40` | walk `+0x00`; `+0x10 \|= 8` on every `+0x0C == handler`; no return value | **retire sweep**. Not a registration of any kind - it writes nothing but the flag word. |

`4C 9F` and `4C 87` are both retire sweeps, not "register callback" ops, and
they sweep different handlers. Each arm is five instructions that load
`_DAT_8007C34C` and one handler VA and jump to the shared exit `0x801E2DC4`
(`jal 0x8003CF40` with `addiu s8,s8,2` in its delay slot), and the VA is where
they differ: `4C 9F` at `0x801E2548` forms `LAB_801DA930`, while `4C 87` at
`0x801E2284` forms `0x801E5154` - the reflection controller's tick, on
descriptor `0x801F2948`
([`script-vm-menuctrl.md`](../script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown)).

`LAB_801DA930` is the handler on spawn descriptor `0x801F27EC`, the one
`FUN_801DDE34` allocates from, so `4C 9F` **retires every live
floor-height-ladder oscillator** - see
[`runtime-libs.md`](../../reference/functions/runtime-libs.md#three-timer-driven-templates-0x801f27ec--0x801f2840--0x801f2858)
for what that tick drives (it is not a fade: it animates one rung of the
scene's 16-entry elevation LUT at `0x1F80035C`, the array that `4C 9E` installs).
Nothing is registered and nothing waits: with no rung running the sweep is
entirely inert, which is exactly what a live opening-chain probe measured
(zero hits on the "callback"). Nor does either op park - the advance runs in
the call's delay slot, before `FUN_8003CF40` is even entered.
The scene MAN loader `FUN_8003AEB0` inlines the
same sweep twice at `0x8003B3C8` and `0x8003B414`, against `LAB_801DA930` and
`FUN_80037018`, immediately before it opens the submode - so a driver actor
either sweep marked is invisible to the open's find.

Ports: `engine-core::World::{find_actor_by_handler, retire_actors_by_handler}`,
over the handler identity `engine-field::actor_handler::ActorHandler`.

<a id="ascii-text-aliases-survive-the-clean-tag---outside-a-framed-segment"></a>

### ASCII text aliases

A
`0x1F <text> 0x00` dialogue line is one decoded stride to the walk
([text segments and pickers](man-format.md#text-segments-and-pickers-are-strides-of-the-stream)), so its
letters mint nothing. The problem is text the walk *lands in*: unframed prose,
a data table, a record entered mid-op. The US build's text is plain ASCII and the wide flag ops have the same byte values as letters - `Set` leads
`0x53..0x57` = `S..W`, `Clear` leads `0x61..0x67` = `a..g`, `Test` leads
`0x71..0x77` = `q..w`, each followed by one operand byte. Common English letter pairs therefore decode as flag ops (`ta` = `Test 0x461`, `s,` = `Test 0x32C`,
`Sp` = `Set 0x370`), and because every such pair *decodes* without error a run
of prose keeps the walker's error counter at zero: the sites carry
`clean=true`. `DESYNCED?` catches text only when a non-decodable byte happens
to precede the site within the resync window. Triage rules:

- A flag whose **operand byte is outside printable ASCII** (`< 0x20` or
  `> 0x7E`) cannot come from dialogue - its census rows are trustworthy as
  sites (e.g. `0x382`, `0x3EF`, `0x304`, `0x5DC`).
- A flag whose operand byte is a letter / punctuation needs the site's
  *context window* checked in the record disasm (`--disasm-record`): trust
  sites embedded in choreography ops (`Camera`, `WaitFrames`, `SceneFade`,
  `4C`-family, `ExecMove`, emitter runs, or the boundary of a `JmpRel` branch);
  reject sites whose neighbours decode as further letter-pair flag ops or
  `.byte` errors.
- Mirrored runs are self-proving: a `Set` run over a flag band whose exact
  mirror `Clear` run appears in the same record (the rikuroa
  `0x281..0x287`+`0x142` pairs) is real even when the census tags it
  `DESYNCED?` - the clean tag is conservative in both directions.

Worked cases for these rules:

- The "chapter-wide readers" the census reports for `0x32C` (~50 scenes) and
  `0x461` (~30 scenes) are the letter pairs `s,` / `ta` in NPC dialogue. Both flags
  are real but scene-local (see
  [re-settled-threads](../../reference/re-settled-threads/field/story-flags.md#region-story-flag-gate-families)).
- The Nivora successor gate `0x370` shows the context-window rule cutting
  **both ways inside one record** (`doman` variant `P1[15]`). Three `Sp` =
  `53 70` sites are the "Time**Sp**ace Bomb" dialogue (rejected). The fourth,
  at MAN offset `0x06397` (`+0x3018`), is in a choreography run
  (`WaitFrames` / `MoveTo` / `Effect` / `4C CD`) with a loop-back `JmpRel` to
  the record's gate-test head, and the head's own `Test 0x370 -> +0x301E` jump target is the next op after that `JmpRel`, so both sites agree on the instruction boundaries. That one is the **genuine writer**: the Dr. Usha briefing self-latch, tested by
  `man_variant_carrier_census_disc.rs::flag_0x370_writer_is_the_doman_p1_15_usha_latch`.
- `vozz P1[7]` carries no `Clear 0x400`: with the correct nibble-8 sub-1 width, those bytes are the op's own operand tail and its `35` BGM follower.

<a id="the-census-marks-the-prose-aliases-itself"></a>

### The `TEXT-ALIAS?` mark

Every site also has a field `GFlagSite::text_alias` (CLI marker `TEXT-ALIAS?`, on both the census and
`--gflag-partition` rows), `true` when all three hold:

- the site's raw operand byte is printable ASCII;
- the surrounding `TEXT_ALIAS_WINDOW` (16 bytes each side) contains a
  consecutive printable-ASCII run of at least `TEXT_ALIAS_MIN_RUN` (10) bytes;
- the window puts two lowercase letters side by side - which prose always contains and bytecode does not.

Each condition carries weight. The town01 `P2[3]` `52 25` self-latch and the
rikuroa `51 42`/`61 42` ladders render as printable byte-streams themselves
(`R.R.R.QB`) but break the run every 1-5 bytes on a non-printable operand (run
length beats printable *density*). The `0x527..0x52E` one-hot selector clears
(`65 27 65 28 ..`) sustain a 16-byte printable run but alternate op / operand,
so they never form an adjacent lowercase pair.

Like `clean`, the marker means that the row needs a check of the record's disassembly, not that it can be discarded. On a mixed flag it splits row by row -
`0x527`'s census population is real one-hot ladder sites (unmarked, clean)
plus the `e'` prose bigram (marked). It also fires on real sites: two
**runtime-pinned** `0x142` sites (the dolk `P1[26]` Clear and the dolk2
variant-carrier `P1[1]` Set) are in bytecode next to dialogue and have the marker.

## The `0x527..0x531` scene-transition scratch band

A story-numbered flag band that is **engine scratch, not story state** - the census surfaces it as SETs in
nearly every scene once the full-nibble widths decode, which is exactly the signature of a shared idiom
rather than a beat. Every field scene's `P1[0]` entry script (and the exit branches of many `P0`/`P2` records) repeats two patterns, with almost the same bytes in every scene (hand-verified in `deene P1[0]`
at body `+0x5B`/`+0x15D`/`+0x8F9` and its siblings):

- **One-hot selector `0x527..0x52E`**: clear all eight (`65 27` .. `65 2E`), then SET exactly one. Each
  block precedes a `SceneFade` (`36 xx`) / `4C 12` fade sequence, so the selected slot rides a scene
  transition - a departure-choice latch the arrival script can branch on.
- **Fade handshake `0x52F`/`0x530`/`0x531`**: `Set 0x52F` → `Test 0x52F` → `Clear 0x52F` sequence around `4C CA`/`4C CB` (screen-widget open/close) and `4C 12` fade ops, with `0x530`/`0x531` as the
  busy/latch pair. Same shape every time; never read outside the idiom.

The conc-family entry scripts keep an adjacent private slot in the same style (`0x522`: set at entry,
conditionally cleared on `0x3E5`/`0x4EE`). Treat any census row in `0x522..0x531` as this band's
mechanism traffic - like the [`0x00F` door busy-mutex](flag-writers.md#the-0x00f-door-lock), it lives in the story-numbered space without
being story progress.

<a id="drake-castle-interior-beat-band-jouinb-0x44e0x450--the-0x461-record-state-flag"></a>

## Drake Castle interior flags (`0x44E..0x450`, `0x461`)

`jouinb`'s records `P2[6..8]` are the castle's **rapids**: "Do you wish to dive into the rapids
before you?", Yes / No, then a ride. The ride is a lap of walk-to-tile yields on the player
(`C7 F8 <x> <z> <mode>`, each followed by `B3 F8 0A`, the wait on the player's walk bit) that a
backward `26` closes (`P2[6]` `+0x3F0` back to `+0x1AB`). At each landing the lap checks the held buttons. A `42 01 00..08` chain (any direction, or Circle) leaves the ride there; no other input does. The two landings put the rider on opposite banks, so `0x44E` records which side the party is on and is not a one-shot latch: `P2[6]` SETs it on one exit (`+0x4A3`) and CLEARs it on the other
(`+0x559`), and the entry arm reads it (`Test 0x44E` at `+0xB8`) to start the lap from the bank
the party dives in from. `P2[7]` / `P2[8]` use `0x44F` / `0x450` the same way. If the player presses nothing, the ride continues lap after lap. The runner steps the ride every frame, so the player's engaged bit stays set and no encounter is rolled (see [encounter.md](../../formats/encounter.md#steps-that-do-not-roll)).

`P2[8]` additionally runs an in-body state machine on `0x461`: `Test 0x461` at `+0xBC` (skip to the already-done branch at `+0x1BC`, which starts with `Clear 0x461`), a second `Test` at `+0x70C`, and
`Set 0x461` at `+0xBC2` inside the closing camera choreography. All four flags are jouinb-local; the
census's wide `0x461` reader list across other scenes is the `ta` bigram (see the alias rules above).

### Port

The engine's anti-hang frame cap on a script context (`CUTSCENE_TIMELINE_MAX_FRAMES`)
counts frames on one PC and restarts when the PC moves, so a ride in progress is never ended by it. When the cap counted the whole ride, a ride without input ended after about 75000 frames in the middle of a lap, and the player was left at the lap's `MoveTo` position with random encounters active again. Disc test
`full_game_ladder::jouinb_rapids_ride_until_the_player_jumps_off`.

<a id="mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging"></a>

## Scenes rearranged during a visit

A scene's NPC arrangement can change **mid-visit** without a scene reload. The mechanism is always a
partition-2 beat record re-seating the partition-1 placement actors through three cross-context
primitives (all in `overlay_0897_801de840.txt`; channel id = partition-0 count + placement index,
per [cutscene.md § per-actor channels](../cutscene/vignette-actors.md)):

- **Position-copy teleport `CC <dst> E3 <src>`** (op `0x4C` nE sub-3, asm `0x801E3108`): copies the
  resolved `src` actor's `+0x14/+0x16/+0x18` position and `+0x26` facing into the `dst` context -
  "stand exactly where that actor stands". See
  [script-vm-menuctrl § nE sub-3](../script-vm-menuctrl.md#0x4c-nibble-0xe00xef---misc-scene-writes--emitter-helpers).
- **Player-coord copy `CC <id> 37`** (op `0x4C` n3 sub-7, asm `0x801E0FB0..0x801E1044`): copies the
  **player's** position + facing into the target context - the "materialize a parked companion at
  the player" primitive that precedes a walk-out choreography. A target carrying the height law
  `0x20000000` also takes `+0x8E = -player.y`, so it stays at the player's height; the op advances
  on both paths (`j 0x801DF098`).
- **Off-map park**: `A3 <id> 7F 7F` (cross-context MoveTo) or `CC <id> 51 7F 7F ..` (n5 sub-1
  run-to-tile) sends an actor to tile `(127,127)` = world `(16320,16320)`, the off-map corner where every placement that starts hidden is also placed. These actors stay loaded and their contexts keep running; they are only out of view.

Two spawn paths deliver the beat, and both leave the re-arrangement persistent for the rest of the
visit (nothing re-seats a placement until the next scene load):

<a id="dolk2-market-swap---walk-on-trigger"></a>

### `dolk2` market swap

The `.MAP` fallback trigger table (`+0x12000` block) rows
`(69..71, 94) → record 11 gate 1` spawn `P2[11]` when the player crosses the market threshold, header-gated
C2=[`0x142`] (the post-Caruban story flag) + C1=[`0x27C`] (its own one-shot latch, SET at body `+0x14`
together with the post-swap state flag `0x27D`). The record then runs eight position-copy/park pairs -
`CC 52 E3 2C / A3 2C 7F 7F` through `CC 59 E3 23 / A3 23 7F 7F` - seating the crowd cohort `P1[53..60]`
(channels `0x52..0x59`, bare idle-loop prologues parked by header) on the day cohort's market tiles and
parking the day cohort (channels `0x20..0x24`, `0x26`, `0x27`, `0x2C` = `P1[3..7]`, `P1[9]`, `P1[10]`,
`P1[15]`) at `(127,127)`, then materializes Noa (`CC 1F 37`, channel `0x1F` = `P1[2]`) and walks her and
the player to the market (`C7 1F 46 5B 32` / `C7 F8 46 5D 33`). The `dolk2_market_noa` capture
(`scripts/scenarios.toml`) confirms every piece: `0x142/0x27C/0x27D` set, daytime group at `(127,127)`, crowd
at market tiles, Noa at tile `(70,91)` and the player at `(70,93)` - the two walk targets. `P1[2]`'s own
`44 72`/`44 73`/`44 74` SpawnRecord ladder (latches `0x2FE`/`0x2FF`, both still clear in that capture) is
a separate, later follow-up chain spawning `P2[12..14]`, **not** the swap path; `0x27D` is what the
post-swap state reads (`P1[2]`'s position selection at `+0x18`, the exit door `P2[0]`'s divert-to-`P2[16]` arm).

<a id="garmel-boss-staging---entry-script-flag-consume-arms"></a>

### `garmel` boss staging

The entry system script `P1[0]` ends in three one-shot branches that test and clear a story flag and spawn a record that rearranges the scene: `Test 0x196 → Clear + 44 40`
(`P2[13]`), `Test 0x199 → Clear + 44 41` (`P2[14]`), `Test 0x2C5 → Clear + 44 42` (`P2[15]`), at body
`+0x5E4`/`+0x5F9`/`+0x60B`. The setters are the boss stagers themselves: the Songi beat `P2[11]` SETs
`0x196` and the Zeto beat `P2[12]` SETs `0x199` immediately after their `3E FF 08`/`3E FF 09`
scripted-battle entries ([battle.md § scripted-battle entry](../battle.md#scripted-battle-entry-3e-ff-row)),
so the companions are placed in the room again when the scene is re-entered after the battle; `P2[14]` SETs `0x2C5` to chain
`P2[15]` on the following entry. The companion actors are `P1[3]`/`P1[4]` (channels `0x1B`/`0x1C`),
placed at `(127,127)` by their headers on first entry: the Zeto stager `P2[12]` (walk-on trigger `(23,42)`, C1
latch `0x198`) runs the player onto the trigger tile (`CC F8 51 17 2A 84 02`), makes both appear with
`CC 1B 37` / `CC 1C 37`, and moves them to positions on either side; `P2[13]` re-stages the trio at the
Songi site (`(23,104)/(23,105)/(22,106)`) and ends with the **dismissal idiom** - `C7` walk both onto
the player's tile, then run-to-`(127,127)` - so a later walk through the dungeon shows no companions
until the next beat re-materializes them. Capture brackets: `chapter2_garmel_pre_songi` (`0x195` set,
`0x1B/0x1C` still at `(127,127)`) and `chapter2_garmel_pre_zeto` (`0x198` set, `0x199` clear, pair
flanking the player at `(23,43)`/`(22,42)` around tile `(23,42)`).
