# Channels

Part of the [retail comparison corpus](../retail-compare.md): every scored channel's rule, including the facing and npcs channels.

Each channel scores in `[0, 1]`, and a state's score is the mean of its measured
channels. A distance scores 1 inside a tolerance and falls linearly to 0 at a cut-off.

| Channel | Score |
|---|---|
| `scene` | 1 when the engine landed in retail's scene |
| `mode` | 1 when the engine's mode is `Field` (field class) / `WorldMap` (overworld class) / `Battle` (battle class) |
| `position` | player `(X, Z)` after settling: 1 within 4 units, linear to 0 at 256 |
| `footing` | engine floor sample at retail's `(X, Z)` vs retail's footing: 1 within 2, 0 at 128 (field and overworld classes; not scored while a script holds retail's player height, [script-held height](divergence-field.md#a-script-held-height-is-not-a-footing)) |
| `camera` | mean of eight parts: pitch and yaw (1 within 16, 0 at 256, wrapped), `H` (1 within 4, 0 at 128), each eye word and each focus word (1 within 16, 0 at 1024); against the live pose or, on a field state, the [staging descriptor](divergence-arrival.md#the-staging-descriptor), whichever the engine is nearer to |
| `facing` | field class only: mean over the player and every placement standing on its retail seat, each heading 1 within 32, 0 at 512, wrapped ([below](#the-facing-channel)) |
| `npcs` | field class only: mean over every placement retail draws or parks that no ambient stream walks: 0 when one side parks it on the off-map seat and the other draws it, exact coordinates when both park it, else its `(X, Z)` distance, 1 within 8, 0 at 128 ([below](#the-npcs-channel)) |
| `bgm` | 1 when the engine's track-select word (`SceneHost::bgm_track_word`, the park sentinel `0x1000` included) equals retail's; the detail marks a held track on either side ([a held track](divergence-arrival.md#a-held-track)) |
| `fog_gate` | 1 when the engine's fog-pool gate equals retail's |
| `view_window` | field class only: fraction of the four visible-tile window bytes equal to the zone camera's, or to the form the decoration pass clips them to at the engine's focus - a capture can land inside the pass ([encounter](../../formats/encounter.md#the-window-is-not-cleared-with-the-scene)) |
| `party` | fraction of equal fields over retail's roster: HP / MP current and max, level, the eight equipment bytes |
| `flags` | 1 - differing bits / bits set on either side, over the whole story-flag bitmap |
| `inventory` | fraction of non-empty bag slots equal, slot for slot, plus gold |
| `enemies` / `enemy_hp` / `battle_party` / `phase` | battle states only ([battle states](battle-seeding.md)) |
| `menu` | menu states only: 1 when the engine's pause menu holds retail's sub-screen ([menu states](other-states.md#menu-states)) |
| `minigame` | minigame states only: fraction of the session's words equal - the slot machine's state word and balance, the coin bank, and on a fishing exchange screen its screen, cursor, quantity and confirm row ([minigame states](other-states.md#minigame-states)) |
| `card_panel` | card-screen states only: fraction of the info panel's pixels within tolerance ([card screens](other-states.md#card-screens)) |
| `image` | fraction of `8 x 8` blocks within tolerance ([the image channel](image.md)) |

`party` and `inventory` are seeded directly from the retail window, so they check only the
seeding and what the settle window changes (an entry script that grants or takes an item, a
heal). `flags` does the same for the flag bank. A miss there is a bit that the engine's
entry scripts wrote during the settle window, or a bit that is lost when the save is
written and read back.

## The camera channel

The channel compares the headless probe's own camera, as its drive left it, with the camera words in the state's RAM. It does not describe the picture: the picture child is seated on the sidecar's recorded camera, so a still can score `1.0` in pixels with a `camera` below `1`. A low value says that the probe stopped at another point of a camera move than the state did. The usual cases are:

- an approach shot, where the angles and the projection agree and only the focus point is some units off, because the bodies it follows are a pass or two behind;
- an approach whose orbit counter the probe has not reached. The alignment leaves the yaw and the focus unaligned there, and the shot still aims at the default yaw;
- a state on an action's setup, which still holds the previous action's closing shot;
- a camera ease in flight on the field.

To decide whether the engine's camera is at fault, film the same state: `film-strict.py` compares every following frame against the recording.

## The facing channel

The channel compares headings: the player's, and each placement's. A heading that
depends on the player's earlier input or on a random pick says nothing about the port,
so several kinds are left out.

### Source of the two headings

Retail's heading is `+0x26` on every actor node. The engine keeps the player's as
`render_26` and each placement's in `World::npcs.headings`, both a half-turn from
retail's space (`engine = retail + 0x800`; a placement with no entry has the spawn
default, retail `0`). This channel and the [npcs channel](#the-npcs-channel) 
read those stored records. They do not read the interpolated poses that the
smooth field actors draw with (`World::field_npc_drawn_pose`). The seed and the
image child both run under
`WorldToggles::pin_retail`, which turns `smooth_actors` off.

### The player

The player is scored only while retail's heading still equals the arrival facing
`_DAT_80073EFC` that the entry script's `4C 3A` gave it. A card load zeroes that word,
so every card-boot state is scored. Once the pad has turned the player, the heading
depends on earlier input and is not scored. The seed copies it as the arrival facing,
so that an entry script's `4C 3A` in the settle window gives over the same heading. The
image child takes retail's heading in every case, as `LEGAIA_SEAT_HEADING`. A non-zero
arrival facing is a door's. The card-load seed zeroes it, so it is set before settling.

### Placements

A retail node is matched to its placement by the flat record index `+0x50`
(`N0 + slot`, `FUN_8003A1E4`). It is scored only when the engine holds that placement
within 96 units of retail's position, and it is not parked off the map, where
nothing is drawn. A placement further away is a miss of the [npcs
channel](#the-npcs-channel).

A placement whose position no script or walk has set stands on its MAN seat and is not
scored, because an undrawn marker parked earlier in the story, or a captured talk, would
read as a miss there. `LEGAIA_RC_FACING_DUMP` lists those as `facing-seated` lines, and
across the field corpus only two non-ambient rows there differ from retail.

The detail lists every heading more than a sixteenth turn off with both values, and
tags the party-bank placements (`+0x10 & 0x01000000`). Set `LEGAIA_RC_FACING_DUMP` to
print every matched pair.

### Placements that are turning

A placement that the ambient motion VM is turning is not scored
(`retail_ambient_heading`). It is recognised by two conditions:

- its node runs `FUN_80038158` (`+0x10 & 0x80`, with no script or pursue context
  holding it under `+0x500`)
- the stream variant its PC is in (`*(+0x80) + *(+0x84)`) has a heading op before its
  loop-back: a directional or home-relative step, a ramp `0x04` / `0x0D`, or the wander
  `0x18`

Its `+0x26` depends on when the capture was taken. A `0x04` ramp loop's phase is ticks
since the entry: `cave01`'s Piura sways between `0` and `0x800` on a 66-tick cycle 
and was captured `24` ticks into one turn. A wanderer's compass point is a
`rand()` pick, held
through the next wait. The seed replays neither. The detail counts them as `ambient`,
and a state whose placements are all ambient walkers has no facing score.

### Remaining misses

A heading is written by an entry pose, a cutscene's face-at or rotate, or a talk. A
remaining miss is a write that the engine made differently or not at all, or one that
the gate sampled too early. The phase gate samples on the first frame where the
engine's record reaches retail's PC, and retail can be further along on the same op. If
the record is waiting for a turn to finish, the engine's turn is then compared half-way
with retail's finished one ([the opening
cutscene](#facing-the-opening-cutscene)).

## The npcs channel

This channel scores where each placement stands, including one that the engine draws
while retail has it parked off the map. Placements are matched by the flat index, and
ambient walkers are left out, as on the facing channel. The detail lists every miss with
both positions and which side parks it.

The off-map parking position is `16320, 16320`, or half a tile short of it on
one axis if the spawn section has a `41` step after the parking op. A placement
that both
sides park scores 1 on retail's exact coordinates and 0 anywhere else. The comparison
can be exact because a parking position is a script literal and the `41` step
after it is a whole step. Across the field and world-map corpus, every parked
placement in the engine is on retail's exact coordinates. A miss of one step is
therefore a real
difference in placement. For example, `town01` `P1[36]` without its spawn section's
`41 00 01` step parks at `(16320, 16320)` against retail's `(16320, 16256)`.

A miss has one of three causes:

1. The record ran on other flags. A placement's record places it at scene entry from
   the story flags of that moment (`town01` `P1[33]` has one `4C 51` per flag branch and
   none for the parked case). The seed enters the scene with the capture's flags, which can
   be
   later ones. The flags channel compares the bitmap at the capture, so it does not
   show this.
2. A cutscene earlier in the visit parked its cast. The save already holds the flag that
   marks the cutscene as played, so a card load does not run it again, and the cast's own
   records spawn them according to the flags that the cutscene set.
3. A cutscene left the placement somewhere other than its spawn tile. A later entry
   spawns it on the tile again.

## Case notes

### Facing: exact comparison

Without a tolerance, the dump over every field state differs on two placements that no
ambient stream turns:

| Placement | Engine, retail | Cause |
|---|---|---|
| `geremi_field_door_hop`, flat `53` | `0x1BC`, `0x200` | The system script snaps it onto flat `55`, a wanderer, every pass ([walk film](../walk-film.md#what-it-has-settled)). Retail's `55` stood at `(4952, 10816)` a pass before the capture, and the seed's stands at `(4928, 10816)` |
| `edson`, flat `8`, both credits states | `0x4FD`, `0x4FC` | A face-at that lands on a bind in flight ([menuctrl](../../subsystems/script-vm-menuctrl.md#4c-85--8e--8f-halt-acquire-and-the-player-face-turn)) |

### Facing: the opening cutscene

In `new_game_cutscene_intro_a` the score depends on how the engine times the record's
waits. In the capture the script is waiting at `opdeene` `P2[18]` `+0x6F6` (`B3 05 0A`, the
wait on flat
5's compass walk `C1 05 00 C4`) behind flat 8's 40-vsync `B8 08 86 28`. Flat 5's walk
cursor `+0x54` reads `54` of its `128`, so retail had finished the turn well before the
capture.

The gate aligns the two sides on the record's 4800-vsync camera glide, `939` vsyncs in
on both sides. The heading matches only if the record runs at retail's pace against that
glide. A per-vsync capture of the record
(`scripts/pcsx-redux/autorun_opdeene_pacing.lua`) shows retail reaching the walk `888`
vsyncs after the glide starts. That is fifty-one vsyncs before the capture, so the 40-vsync
turn had been finished for about ten.

| How the engine counts a `0x4A` wait | Reaches the walk at | Result |
|---|---|---|
| One unit per vsync | `925` | Sampled fifteen vsyncs into the turn. Every wait from the glide's start to the walk is up to two vsyncs longer than retail's, because retail also counts the three-vsync game frame that reaches the op ([cutscene](../../subsystems/cutscene/record-pacing.md)) |
| On the game-frame grid (the method in use) | `896` | The turn is finished when the gate samples it. The record is on retail's vsync at every wait up to the last vignette (`+0x67A`, `675` vsyncs into the glide on both sides) |

The remaining eight vsyncs are the end-latch waits on flat 5 (`AD 05 08` after clips
`8`, `9` and `8` reversed): `27`, `57` and `27` vsyncs in retail, `30`, `60` and `29` in
the engine. Their length depends on the actor's clip tick.

### npcs: a cast parked by an earlier cutscene

`town01_tetsu_topic_prompt` was captured during Tetsu's talk (`P1[10]`, flat `46`),
after the cutscene `P2[4]`. That record sets `0x226` as its first op (`+0x12`) and ends
by parking flats `70` / `69` with `CC 46 51 7F 7F` / `CC 45 51 7F 7F` (`+0x6F7` /
`+0x6FE`). With `0x226` set and `0x227` clear, the branch at `+0x45` of `P1[33]` places
them at tile `(98, 13)`.

`nivora_cutscene_delilas_intro` (waiting in `nilboa` `P2[3]`) shows two cases:

- Gala (flat 50, `P1[24]`) has `+0x94` at `P2[0]` `+0x5D8`, his compass walk in the
  first-visit cutscene `P2[0]`. That cutscene runs only while system flag `0x47C` is clear,
  sets the flag, and ends by parking him (`A3 32 7F 7F`, `+0x990`). The seed enters with
  `0x47C` already set, so `P2[0]` never runs and he stands on his header tile
  `(0x50, 0x64)`.
- The two pushable blocks (flats 39 / 40, `P1[13]` / `P1[14]`, model 116) are at
  the off-map parking position, with `+0x8C` / `+0x8D` at `7F 7F`, and their
  records loop at the `0x457`
  test. With `0x457` set, their own prologue moves them to the pushed tiles.

The record that parks both blocks and lays the bridge tiles under them is `P2[26]`
(global record `0x68`: `A3 27 7F 7F`, `A3 28 7F 7F`, then `4C 83` fills and `4C 70` /
`4C 71` wall paints). It is a walk-on record: six kind-1 records in `nilboa`'s `.PCH`
sidecar ([scene-v12-table](../../formats/scene-v12-table.md); extraction `0636`, filed
under `jou` by the +2 label shift) name `b2 = 0x1A` on tiles `(46, 63..=65)` and
`(54, 62..=64)`. These are the two ends of the pushed-block bridge. Retail's player crossed
that bridge on the way to Thunder Ravine. No op-`0x44` site in `nilboa` names `0x68`.

All of these are copied from the capture ([`scripted_seats`](seeding.md)'s
parking branch), and both states score `1.000` on `npcs`. The walk-on's wall
paints are not copied, so the seed's
grid keeps the walls without the bridge.

The same state also shows an older value of the region selector. Retail's `P1[0]` region
bit is `0x52C` (box `[26, 0 .. 126, 87]`) although the player is at tile row `114`, in
`0x52B`'s box `[16, 88 .. 126, 126]`. Retail's last region pass ran before the cutscene
walked the player in, while the seed's settle window runs one afterwards ([the harness
keeps the captured value](divergence-field.md#the-band-is-held)).

### npcs: placements half a tile off their spawn tile

A placement can stand 64 units (half a tile) off the tile that its spawn bytes decode to
(`(b & 0x7F) * 0x80 + 0x40`, `+ 0x80` instead with bit 7, `0x8003A330..0x8003A384`).
Most are moved by the spawn section's own `0x41` compass walk, which the engine plays as
retail does ([script-vm](../../subsystems/script-vm.md)): `dolk` flats 47 / 48, `dolk2`
flat 56, the ropeway shopkeepers 46 / 50 and `izumi` flat 6 all stand on retail's
position. The rest were moved by a script:

- `town0c` flat 59 in `rim_elm_queen_bee_battle` was captured part of the way along
  `P1[21]`'s walk `C1 3B 02 46`. The gate includes the progress of that walk
  ([captures waiting on a walking
  placement](divergence-arrival.md#a-capture-held-behind-a-walking-placement-gates-on-the-leg)).
- `dolk2` flat 70 in `dolk2_market_noa` stands where `P2[7]`'s audience cutscene left it
  earlier in the visit. Its `+0x94` is that record's `CC 46 85 14 00 F8` face-at.
- `kor5` flat 14 (Old Deez) is the clearest case. The cutscene `P2[3]` walks him off and
  puts him back with `A3 0E 20 5D` (`+0x115E`, tile `(32, 93)` = `(4160, 11968)`), and not
  on his spawn byte `0xDC` (`11904`), then latches `0x43A` (`+0x14CB`). A later entry, in
  retail or the engine, does not run `P2[3]` and spawns him on `0xDC`.

The two `kor5` states were captured in the visit in which the cutscene ran.
`kor5_field_card_boot`, before it, scores him exact. The engine reproduces both
positions: the `engine-scene-host` test `kor5_old_deez_seat_disc` enters `kor5`
with him on `0xDC`, plays `P2[3]`, and finds him at `(4160, 11968)` with `0x43A`
set.
