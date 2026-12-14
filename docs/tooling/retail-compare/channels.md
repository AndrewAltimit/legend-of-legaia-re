# Channels

Part of the [retail comparison corpus](../retail-compare.md): every scored channel's rule, including the facing and npcs channels.

Each channel scores in `[0, 1]`; a state's score is the mean of its
measured channels.

| Channel | Score |
|---|---|
| `scene` | 1 when the engine landed in retail's scene |
| `mode` | 1 when the engine's mode is `Field` (field class) / `WorldMap` (overworld class) / `Battle` (battle class) |
| `position` | player `(X, Z)` after settling: 1 within 4 units, linear to 0 at 256 |
| `footing` | engine floor sample at retail's `(X, Z)` vs retail's footing: 1 within 2, 0 at 128 (field and overworld classes; not scored while a script holds retail's player height, [a script-held height is not a footing](divergence-field.md#a-script-held-height-is-not-a-footing)) |
| `camera` | mean of eight parts: pitch and yaw (1 within 16, 0 at 256, wrapped), `H` (1 within 4, 0 at 128), each eye word and each focus word (1 within 16, 0 at 1024); against the live pose or, on a field state, the [staging descriptor](divergence-arrival.md#the-staging-descriptor), whichever the engine stands nearer |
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

`party` and `inventory` are seeded straight from the retail window, so on
their own they check the seeding and whatever the settle window changes (an
entry script that grants or takes an item, a heal). `flags` does the same
for the flag bank: its misses are bits the engine's entry scripts wrote
during the settle window, or bits the save round trip does not carry.

## The facing channel

Retail's heading is `+0x26` on every actor node; the engine keeps the
player's as `render_26` and each placement's in `World::npcs.headings`, both
a half-turn from retail's space (`engine = retail + 0x800`; a placement with
no entry is the spawn default, retail `0`). This channel and the
[npcs channel](#the-npcs-channel) read those stored records, never the draw
accessors the smooth field actors interpolate (`World::field_npc_drawn_pose`),
and the seed and the image child both run under `WorldToggles::pin_retail`,
which turns `smooth_actors` off. The player is scored only while retail's
heading still equals the arrival facing `_DAT_80073EFC` the entry script's
`4C 3A` gave it (a card load zeroes it, so every card-boot state is scored);
once the pad has turned the player the heading is walk history, which the
seat replays like the position (as the arrival facing, so an entry script's
`4C 3A` in the settle window hands over the same heading) and the channel does
not score. The image child takes retail's heading whichever way it was turned,
as `LEGAIA_SEAT_HEADING`. A non-zero
arrival facing is a door's, which the card-load seed zeroes, so the seed
seats it before settling. A retail node is matched to its
placement by the flat record index `+0x50` (`N0 + slot`, `FUN_8003A1E4`), and
is scored only when the engine holds that placement within 96 units of
retail's position - a placement in the wrong place is the position's miss,
not the heading's - and not on the off-map park seat, where nothing is drawn.
A placement no script or walk has surfaced a position for stands on its MAN seat
and is not scored, since a story-history park of an undrawn marker or a captured talk
reads as a miss there; `LEGAIA_RC_FACING_DUMP` lists those as `facing-seated` lines, and
across the field corpus only two non-ambient rows there part from retail.
The detail lists every heading more than a sixteenth turn off with both
values, and tags the party-bank placements (`+0x10 & 0x01000000`). Set
`LEGAIA_RC_FACING_DUMP` to print every matched pair.

Read with no tolerance, the dump over every field state parts on two
placements that no ambient stream turns. `geremi_field_door_hop`'s flat `53`
reads `0x1BC` against `0x200`: the system script snaps it onto flat `55`, a
wanderer, every pass ([walk film](../walk-film.md#what-it-has-settled)), and
retail's `55` stood at `(4952, 10816)` a pass before the capture where the
seed's stands at `(4928, 10816)`. `edson`'s flat `8` reads `0x4FD` against
`0x4FC` on both credits states, a face-at that lands on a bind in flight
([menuctrl](../../subsystems/script-vm-menuctrl.md#4c-85--8e--8f-halt-acquire-and-the-player-face-turn)).

A placement the ambient motion VM is turning is not scored either
(`retail_ambient_heading`): its node runs `FUN_80038158` (`+0x10 & 0x80`, no
script or pursue context holding it under `+0x500`), and the stream variant
its PC sits in (`*(+0x80) + *(+0x84)`) carries a heading op - a directional
or home-relative step, a ramp `0x04` / `0x0D`, or the wander `0x18` - before
its loop-back. Its `+0x26` is where the stream stood at the capture instant:
a `0x04` ramp loop's phase is ticks since the entry (`cave01`'s Piura sway
between `0` and `0x800` on a 66-tick cycle, caught `24` ticks into a leg),
and a wanderer's compass point is the `rand()` stream's pick, held through
the next wait. Neither is replayed by the seed, so the heading is walk
history exactly as the player's is. The detail counts them as `ambient`; a
state whose only placements are ambient walkers measures no facing.

The channel measures whichever leg wrote the heading - an entry pose, a
cutscene face-at or rotate, a talk snap - so a remaining miss is a leg the
engine wrote differently or not at all. The phase gate
samples on the first frame the engine's record reaches retail's PC, which is
not always the frame retail is on: a record that sits on an op waiting for a
turn to land compares the engine's turn mid-ramp against retail's landed one.
`new_game_cutscene_intro_a` is held on `opdeene` `P2[18]` `+0x6F6`
(`B3 05 0A`, the wait on flat 5's compass walk `C1 05 00 C4`) behind flat 8's
40-vsync `B8 08 86 28`, and the capture itself says how long retail has sat
there: flat 5's walk cursor `+0x54` reads `54` of its `128`, with the turn
long landed. The gate aligns the two on the shot instead - the record's
4800-vsync camera glide, `939` vsyncs in on both sides - so the channel is
only as good as the record's pace against its own shot. A per-vsync capture of
the record (`scripts/pcsx-redux/autorun_opdeene_pacing.lua`) has retail reach
the walk `888` vsyncs after the glide starts, fifty-one before the capture
instant, so the 40-vsync turn has been landed for about ten.

An engine that credits a `0x4A` wait one unit per vsync reaches the walk at
`925` and is sampled fifteen vsyncs into the turn. Nothing in the record is
missing there: every wait between the glide's start and the walk holds up to
two vsyncs longer than retail's, because retail credits the three-vsync game
frame that reaches the op as well
([cutscene](../../subsystems/cutscene/record-pacing.md)).
With the wait sum moved on the game-frame grid the engine's record stands on
retail's vsync at every wait up to the last vignette (`+0x67A`, `675` vsyncs
into the glide on both sides), reaches the walk at `896`, and the turn has
landed when the gate samples it. The eight vsyncs left are the end-latch spins
on flat 5 (`AD 05 08` after clips `8`, `9` and `8` reversed: `27`, `57` and
`27` vsyncs in retail, `30`, `60` and `29` in the engine), which the actor's
clip tick paces rather than the wait.

## The npcs channel

The facing channel only scores a placement within 96 units of its retail
seat, so a placement standing in the wrong place, or one the engine draws
while retail has it parked on the off-map seat (`16320, 16320`, or half a
tile short of it on an axis, where a spawn section's `41` step after the
park seat leaves it), was scored nowhere. This channel scores where each
placement stands, matched by the same flat index, with ambient walkers left
out for the same reason as there. The detail lists every miss with both
positions and which side parks it.

The park window only classifies a node as parked. A placement both sides park
still scores its exact coordinates: 1 on retail's, 0 anywhere else. A park
seat is a script literal, and the spawn section's `41` step after it is a
whole step, so retail RAM carries no sub-step spread there - across the
field and world-map corpus every parked pair the engine holds sits on
retail's exact coordinates. A one-step miss is therefore a placement
difference (`town01` `P1[36]` without its spawn section's `41 00 01` leg
parks at `(16320, 16320)` against retail's `(16320, 16256)`), which the window
alone would have scored as a match.

Its misses fall into three shapes:

- **A record that ran on other flags.** A placement's record places it at
  scene entry from the story flags of that moment (`town01` `P1[33]`: a
  `4C 51` per flag arm, none for the parked case). The seed enters the scene
  with the capture's flags, which can be later ones. The flags channel reads
  the bitmap now, not at entry, so it cannot see this.
- **A cutscene that ran earlier in the visit and parked its cast.** The
  beat's latch is up in the save, so a card load never runs it again, and
  the cast's own records spawn them over the flags it raised.
  `town01_tetsu_topic_prompt` is caught in Tetsu's talk (`P1[10]`, flat
  `46`), not in the beat: `P2[4]` sets `0x226` as its first op (`+0x12`) and
  ends by parking flats `70` / `69` with `CC 46 51 7F 7F` / `CC 45 51 7F 7F`
  (`+0x6F7` / `+0x6FE`), and with `0x226` up and `0x227` down `P1[33]`'s
  arm at `+0x45` stands them at tile `(98, 13)`. In
  `nivora_cutscene_delilas_intro` (parked in `nilboa` `P2[3]`) Gala (flat
  50, `P1[24]`) holds `+0x94` on `P2[0]` `+0x5D8`, his compass walk in the
  first-visit cutscene `P2[0]` - gated on, and setting, system flag `0x47C` -
  which ends by parking him (`A3 32 7F 7F`, `+0x990`); the seed enters with
  `0x47C` already set, so `P2[0]` never runs and he stands on his header
  tile `(0x50, 0x64)`. The two pushable blocks (flats 39 / 40, `P1[13]` /
  `P1[14]`, model 116) sit on the park seat with `+0x8C` / `+0x8D` at
  `7F 7F` and their records looping at the `0x457` test; with `0x457` set
  their own prologue moves them to the pushed tiles. The record that parks
  both and lays the bridge tiles under them is `P2[26]` (global record
  `0x68`: `A3 27 7F 7F`, `A3 28 7F 7F`, then `4C 83` fills and `4C 70` /
  `4C 71` wall paints), a **walk-on** record: six kind-1 records in
  `nilboa`'s `.PCH` sidecar ([scene-v12-table](../../formats/scene-v12-table.md);
  extraction `0636`, filed under `jou` by the +2 label shift) name `b2 =
  0x1A` on tiles `(46, 63..=65)` and `(54, 62..=64)`, the two ends of the
  pushed-block bridge, which retail's player crossed on the way to Thunder
  Ravine. No op-`0x44` site in `nilboa` names `0x68`. All of these are seated
  ([`scripted_seats`](seeding.md)'s park arm), and both states read
  `npcs` `1.000`. The walk-on's wall paints are not: the seed's grid keeps
  the unbridged walls. Retail's `P1[0]` region bit is `0x52C` (box
  `[26, 0 .. 126, 87]`) although the player stands at tile row `114`, in
  `0x52B`'s box `[16, 88 .. 126, 126]`: retail's last region pass ran before
  the cutscene walked the player in, and the seed's settle ran one after
  ([the band is held](divergence-field.md#the-band-is-held)).
- **A cutscene's closing placement.** A placement can stand 64 units (half
  a tile) off the tile its spawn decodes (`(b & 0x7F) * 0x80 + 0x40`,
  `+ 0x80` instead with bit 7, `0x8003A330..0x8003A384`) for two reasons. Most are
  the spawn section's own `0x41` compass walk, which the engine plays out
  as retail does ([script-vm](../../subsystems/script-vm.md)): `dolk` flats
  47 / 48, `dolk2` flat 56, the ropeway shopkeepers 46 / 50 and `izumi`
  flat 6 all stand on retail's position. The rest are a script's doing.
  `town0c` flat 59 in `rim_elm_queen_bee_battle` is caught mid-way along
  `P1[21]`'s `C1 3B 02 46` leg, which the gate now carries
  ([a capture held behind a walking placement gates on the leg](divergence-arrival.md#a-capture-held-behind-a-walking-placement-gates-on-the-leg)), and
  `dolk2` flat 70 in `dolk2_market_noa` stands where `P2[7]`'s audience beat
  left it (its `+0x94` is that record's `CC 46 85 14 00 F8` face-at), a
  cutscene that ran earlier in the visit. `kor5` flat 14 (Old Deez) is the readable case:
  the cutscene `P2[3]` walks him off and puts him back with `A3 0E 20 5D` (`+0x115E`, tile `(32, 93)` =
  `(4160, 11968)`), not on his spawn byte `0xDC` (`11904`), then latches
  `0x43A` (`+0x14CB`). A later entry, retail's or the engine's, runs no
  `P2[3]` and spawns him on `0xDC`; the two `kor5` states were captured in the
  visit the cutscene ran in. `kor5_field_card_boot`, before it, scores him
  exact. The engine reaches both seats: `engine-scene-host`'s
  `kor5_old_deez_seat_disc` enters `kor5` on `0xDC`, plays `P2[3]` and lands
  him on `(4160, 11968)` with `0x43A` set.
