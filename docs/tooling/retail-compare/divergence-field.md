# Divergence shapes: field scripts, flags and geometry

Part of the [retail comparison corpus](../retail-compare.md): field divergences from script history, entry flags and wall / floor geometry.

<a id="bystanders-the-make-way-step-is-still-moving"></a>

## Bystanders during the make-way step

A melee's bystanders step out of the attacker's lane for as long as the countdown
`ctx[+0x6D6]` lasts: the action SM's shared tail (`0x801E6824..0x801E6934`) moves every
pool slot but the pass's attacker and its target along its make-way heading each pass
([the make-way step](../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)).
A capture taken in the first passes of a short walk-in holds them still on the move, and
the frame on screen drew them two ring slots back. Beside the camera that is a long way:
`battle_rikuroa_party_vahn_chain_open`'s second monster, whose ghosted wing panels are the
purple band, steps `(14, -8)` a pass, and `battle_ropeway_party_noa_sonic_javelin_open`'s
Gala `(18, 14)`, his ghost the translucent figure across the left of the frame.

A countdown spent inside the lag moved them as far (`player_steal_skeleton_pre`'s second
skeleton: rings `(56, -622)`, `(56, -622)`, `(44, -611)`, and the screen on the last), so
through the melee states the ring alone says who moved. The image child stands each
bystander whose ring moved on the displayed frame's pair (`RetailBattle::engine_image_displayed_bystanders`,
`LEGAIA_BATTLE_DISPLAYED_BYSTANDERS`), after every ghost bit is derived. The bits stay the
RAM ground's: the pass that drew the frame on screen derived its bits on poses a pass older
still, and on the RAM's ground the engine's test agrees with the RAM's own bits (Noa's
capture: Vahn clear, Gala `0x83000000`), where on the displayed ground it ghosts Vahn,
whom retail draws solid. A film runs on
from the RAM's ground, so `cast-sequence.py` drops the seat. A harness seat.

<a id="a-rungs-phase-is-time-since-the-install"></a>

## Phase of the floor ladder

Op `4C 90` sets a rung of the floor ladder swinging (`FUN_801DA930`), and nothing
damps it, so where it stands at a capture is how long the scene has run. `concnow`'s
four rungs swing `22` units in antiphase: the party's floor reads anywhere from
`-213` to `-235` for the same `(X, Z)`, and its ground differs at every corner. The
state's own oscillators are written over the engine's
([`retail_floor_bobs`](../../../crates/parity/src/retail_compare/seeds.rs),
`World::seed_floor_ladder`) at the headless sample, and on the capture frame taken
back by the display lag (`LEGAIA_SEAT_FLOOR_BOBS`).

<a id="a-glides-start-pose-is-history"></a>

## Glide start pose

`concnow_field_door_hop` is caught `9` of `120` frames into the `45 07` glide before
`P2[13]`'s `WaitFrames`, and that glide sets out from the live globals, so its start
pose is how long the walks before it took. The script gate resumes the record from its
start with the player already on his retail tile, so those walks end at once and the
ease set out from an earlier pose (`pitch` `169` against `237`).

The state records the start: the mover's `+0x90` block holds `(start, end)` per axis.
`RetailScripts::glide_pairs` carries it, and on a met gate both sides stand the mover on
it (`Camera::seat_glide_pairs`, the image child's `LEGAIA_SEAT_GLIDE_PAIRS`) with
retail's progress, the headless sample on the RAM's and the child on the displayed
pass's. It takes only when the block's ends are the engine's own: a wrong endpoint is a
wrong shot and goes on reading as one.

<a id="a-scripted-shot-draws-the-globals"></a>

## Scripted shots

`taiku2_field_door_hop` opens on a `45 07` snap and a `600`-frame `45 07` glide in one
slice. The `camera` channel read `1` while the frame sat `25` px off, because the
channel reads the globals and the hosts drew through a second glide of their own, armed
by comparing staged targets when a host first looked. That glide saw only the merged
end pose, and the shot stood on it from its first frame. A fit of the state's
`POLY_FT4` corners against the sky mesh (`LEGAIA_DIAG_DRAW_TRIS`) named the two
rotations: `(71, -919)` in retail, `(60, -940)` in the engine. Both hosts now draw the
globals (`frame_step::scripted_view`).

The same record walks the sky dome, a placed object, with `C1 14 84 4A`. That arm is
now live on an object target, and an object's leg spends the frame step once a game
frame: at step `1` the `64 * s / 128` step truncates to nothing, at step `2` it moves
one unit, which is `2135` in the state from the `A3 14 10 0F` seat at `1984`.

<a id="a-script-held-height-is-not-a-footing"></a>

## Script-held height

Op `0x4C` nibble-4 sub-2 ramps an actor's `+0x8E` and, while the actor's
`+0x10 & 0x20000000` is up, writes `world_y = -value` over whatever the floor
says. `cort_evolved_approach_cutscene` is caught inside `jouind P2[4]` after
`CC F8 42 5D 02 0A 00` lifted Vahn to `Y = -605`, on tiles whose floor tier is
`0` - the floor under him is `0` in both games. The corpus reads the bit and
`+0x8E` off the state and leaves `footing` unscored for such a state, with
the held height in the detail, because the channel measures the floor model
and retail's `Y` there is not a floor reading.

## The region selector band and the entry order

A field entry script typically carries a one-hot region selector in
`0x19B..0x1AA`: its init clears the band, and each pass of its per-frame body
walks op `0x42` mode 0 over the region-type mask `_DAT_8007B8F4` and, on a
region whose bit is not yet the selected one, clears the band, sets that
region's bit and re-applies its view window (op `0x46`) and camera region. The
bit therefore records the mask the system loop last read - a latch of where the
player last landed, not of the tile underfoot
([field-locomotion](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch))
- and the system SM `FUN_801DA51C` runs no pass while a record holds the player
([script-vm](../../subsystems/script-vm/engagement.md)).

`cort_evolved_approach_cutscene` holds `0x19F` while `jouind P2[4]` has Vahn
on region type 3, where the body would select `0x19E`: retail chose `0x19F` at
the arrival tile and has sat out every pass since. The engine's seed enters,
hydrates and seats before its first tick, and the entry script's install
slice runs at the head of that tick
([script-vm](../../subsystems/script-vm/engagement.md)) -
after the seat - so the band is cleared and re-selected at the seat. Retail
runs the install slice in the load frame (`FUN_8003AB2C`, to the first
executed `0x21`), over the arrival seat. Running it inside the engine's scene
entry instead reads the seat before a host's staging has run: a card load
hydrates the save after the landing and lands the save's band bits over the
slice's clears, and the live loop arms the field mode after it, so the
selector arms never re-ran: every state whose view window a selector arm
owns lost it. The
seed lands the save's bit back over the band once the settle has run
([below](#the-band-is-held)), with the window of the arm that bit names. The opening legs are pre-run already, and there the run
stops where retail's does (`World::pre_run_entry_script`), so the two
`opdeene` states carry retail's selector through the seed.

The `view_window` channel follows the bit, because each selector arm ends on
its own op `0x46`. `jouind`'s entry `P1[0]` carries nine of them:

| Region type | Selector | Arm | Window |
|---|---|---|---|
| `2` | `0x19D` | `+0x1C1` | `46 24 F4 FA 06 0A` = `(-12, -6, 6, 10)` |
| `3` | `0x19E` | `+0x214` | `46 24 F6 FA 0A 0D` = `(-10, -6, 10, 13)` |
| `4` | `0x19F` | `+0x267` | `46 24 F9 F9 08 27` = `(-7, -7, 8, 39)` |

`cort_evolved_approach_cutscene` holds `(-7, -7, 8, 39)`, the window of the
`0x19F` arm retail took at the arrival tile, where the settle's `0x19E` arm at
the seat writes `(-10, -6, 10, 13)`, all four bytes apart. It is the same one
pass as the bit, so the hold lands the window with it
([below](#the-band-is-held)).

The band need not be keyed on the region type. `nilboa` and `garmel` select
a room bit in `0x528..0x52E` by `CD F8` tile boxes instead, tested in a fixed
order, and a record that carries the player out of the box the loop last
selected leaves the same residue: `nivora_cutscene_delilas_intro` and
`koru_strip_forced` hold `0x52C` (box `[26,0..126,87]`) with the player at
tile `(112, 114)`, inside the box of `0x52B` the seed selects there, and
`chapter2_garmel_pre_zeto` holds `0x529` and `0x19E` with the player on a
tile no box covers.

<a id="the-band-is-held"></a>

Neither the walk-on tile nor the state's position snapshot recovers that
pass. The cutscene `nivora` stands in is `P2[3]`, whose `.PCH` walk-on tiles
`(103, 112)` and `(117, 115)` both lie in `0x52B`'s box, and so do the
fallback tiles of `P2[20]`, the record ahead of the Koru fight (`(99, 109)`,
`(100, 109)`; its primary tile `(8, 27)` is `0x528`'s). The save window's
snapshot `(6388, 9748)` (tile `(49, 75)`) is in `0x52C`'s box, but it is the
last mode hand-over's, not the last pass's. So the seeds hold the band
instead (`hold_selector_bands`): the bands are read off the scene's own
bytecode, any run of four or more consecutive system-flag clears followed by
the set of one of them, and once the settle has run - at the record's
resume tick on a mid-script state, before the forced entry on a battle
state - each band bit is landed back on the save's. The settle is seeding,
not game time, as the battle seed's hold of the script counters at
`0x801C6460` already says. The selector arm the settle took still ran. Its op `0x46` is undone with
the bit: where the save's bit is one the settle did not raise, the zone
camera takes the long-form window that bit's own arm applies after its set
(`held_selector_window`, read off the same bytecode as the bands), so
`cort_evolved_approach_cutscene` reads `view_window` `1.000` (from `0`). No
other field state's channels move. A band arm's camera region is not held.
The eight `nilboa` states read `flags` `1.000` (from `.997`), and so do
`nivora_duel_mid_blazing_slash`, `chapter2_garmel_pre_zeto` and
`cort_evolved_approach_cutscene`.

A flag the loop's player box test writes as its arm is the same seat
artefact (`hold_box_arm_flags`). `conc3`'s loop raises `0x6DE` as the
outside arm of `CD F8 0A 0E 33 48` at `+0xAC` and nothing in the scene lowers
it, so the settle's passes at the seat raised it under
`conc3_ceremony_lab`, whose cutscene holds the player in the lab at tile
`(86, 59)` with retail's system context waiting on the pass start `+0xAC`
and the bit down. The arm is the first `Set` / `Clear` on either side of
each `CD F8` test (`box_arm_flags`), landed back on the save's with the
bands; `conc3_ceremony_lab` reads `flags` `1.000` (from `.999`).

The same pass picks the frame's clear colour. `town01`'s entry loop sets
`4C 13` to the cave brown `(60, 40, 20)` while the player stands in its
tile box `[0, 0 .. 44, 55]` and black elsewhere
([script-vm-menuctrl](../../subsystems/script-vm-menuctrl.md#0x4c-nibble-1-sub-3---the-field-clear-colour)).
`rim_elm_zoom_intro` holds black with the player at `(3456, 5632)`, inside
that box, because the opening record took the player before the loop ran a
pass at all. A seed that runs the loop at the seat picks brown, which shows
through the semi-transparent sea, so the opening states start their record
at the install pass
([a record that took the player at the install pass](mid-script.md#a-record-that-took-the-player-at-the-install-pass)), and the
selector bit and the colour stay down as retail's do.

<a id="a-pre-fight-flag-runs-the-entrys-post-battle-branch"></a>

## Pre-fight flags

A scripted fight's pending flag is still up in a capture of the fight. In
`town01` and `town0b` that flag is what the entry script tests for the
*return* from the fight: `town01`'s `P1[0]` init at `+0x91` tests `0x23C`,
clears it and runs `B1 2E 08`, engaging Tetsu's placement for the post-fight
scene; `town0b`'s per-frame loop does the same for `0x30C` .. `0x30E`
(`B1 2B 08` .. `B1 2D 08` at `+0x417..+0x43B`). Retail never ran that branch
before the fight - it raised the flag in the talk that staged it, after the
entry had run. A seed that lands the save with the flag up runs the branch:
it clears the flag, and the engaged placement holds the system loop as
retail's does on a real return
([script-vm](../../subsystems/script-vm.md)), so no later pass re-selects the
region band the init cleared (`0x19D` in `town01`, `0x528` in `town0b`), and
the field camera the fight inherits its entry yaw from stays where the seat
left it. Retail's own return agrees: `v0_1_post_battle_tetsu_town` holds
`0x19D` down.

The seed therefore holds the fight's entry latches back from the
landing and raises them once the field has settled, where retail's record
raised them (`retail_compare_battle::entry_latches`,
`RetailBattle::entry_latches`; the image child lands the same save and
raises them after its own settle, `LEGAIA_BATTLE_LATCHES`). The latches are
read off the disc, not chosen: every system-flag `SET` inside the
battle-entry window of the `3E FF <row>` that names the capture's formation
row (`man_field_scripts::walk_battle_entry_arms`), where the capture's save
holds the flag. `town01`'s sparring record reads `50 19 · 50 00 · 52 3C ·
3E FF 04`, so the five Tetsu states (`s5_tetsu_battle`, `v0_1_battle_*`)
land without `0x23C` and carry both bits through the seed. The comparand
keeps the latches.

Both battle forms of the entry op are arms. The handler sends `op0 == 0xFF`
and `op0 < 100` down one arm and reads only the row byte (`FUN_801DE840`,
`0x801E06FC..0x801E074C`), and `town0b`'s Gimard fight is entered in the second
form: the three talk records `P1[7]` / `P1[8]` / `P1[9]` read `53 0C` /
`53 0D` / `53 0E` then `3E 00 02`, and the arrival cutscene `P2[26]` reads
`53 0B`, `3E 00 02`. Held back, the pending flag no longer engages the
post-fight placement at the landing, the loop runs its pass, and
`rim_elm_gimard_seru_capture_*` and `shiny_refactor_gimard_*` carry `0x30C` /
`0x30E`, the room bit `0x528` and the selector through the seed.

A SET straight after the entry op is an arm as well. The op leaves through the
plain `PC + 3` exit (`0x801E00B8`), and the record runs on into its next
instructions before the fight opens: `garmel`'s Songi beat `P2[11]` reads
`3E FF 08 · 51 96`, the scene's only SET of `0x196`, and both captures of the
fight hold `0x196`. That flag is the entry script's return arm (`P1[0]` tests
it, clears it and spawns `P2[13]`, which re-stages the companions and raises
`0x10` / `0x11`), so a landing with it up ran the return: the engine lost
`0x196` and the room bit `0x52A` and gained `0x10` / `0x11`. The walk takes each
consecutive SET after the op, up to the first instruction of another kind
(`BattleEntryArm::after_entry`), and `battle_garmel_songi_strike` and
`_hyper_wave_mid_cast` read `flags` `1.0` against `.983`.

A CLEAR inside the window is the lowering half (`BattleEntryArm::clears`). The
seed lowers each such flag after the settle where the capture holds it down
(`RetailBattle::entry_lowers`; the image child reads `LEGAIA_BATTLE_LOWERS`).
`jouine`'s Cort cutscene `P2[5]` raises `0x645` as it opens and reads
`55 15 · 66 45 · 3E FF 15` at its end. With `0x515` held back, the landing's
`P1[0]` takes its `0x512` arm and spawns the cutscene again, which raises
`0x645` before the forced entry. With the seed's lowering every evolved-Cort battle state reads
`flags` `1.0`; without it, `+sys 0x645`.

A fight the system script spawned also stops the settle. `town0b`'s entry
body reads `73 07 05 00 · 44 79 · 21` at `+0x44E`: on the pass that finds
`0x307` down it spawns `P2[26]`, the Gimard raid, and yields. The raid raises
`0x307` as its first op and takes the player, so the system SM runs no
further pass, and a battle capture's system node - off the lists the fight
unlinked, but still in the actor pool `0x8007C370`
(`RetailScripts::pooled_system_pc`) - sits on `+0x455` for the whole raid
and fight. The region selector at `+0x4D3` never ran: the capture holds the
room bit `0x528` (selected earlier in that pass) and nothing in
`0x19B..0x1AA`. A seed that lands with `0x307` up skips the spawn, runs the
whole pass and raises `0x19D` there. When retail's system PC follows a
`[7x <guard> -> pc] [44 <flat>] [21]` whose record enters the capture's row
and raises the guard itself (`retail_compare_battle::SpawnPark`), the guard
joins the latches and the settle ends on the tick the engine's system
script parks on the same PC (`RetailBattle::entry_park`; the image child
reads `LEGAIA_BATTLE_SETTLE_PARK`). `battle_melee_hit_spark` and both
`battle_gimard_tail_fire_*` states read `flags` `1.0` against `.963`.

The fight's entry writes flags of its own. The field entity SM's entry tail
(`FUN_801DA51C`, `0x801DA6C4..0x801DA6EC`) raises system flags `0` and `3`
while flag `0x13` is up and lowers the victory latch `0x35`
([script-vm](../../subsystems/script-vm/flag-writers.md#the-entity-sms-battle-entry-flags)). Flag `3` is what
a scene entry reads on the return: `cave01`'s install slice spawns Terra's
after-battle record on it (`70 03` at `P1[0]` `+0x77`), and that record clears
it. A capture of the fight holds it for *this* fight, so it is an entry latch
like the others - `terra_party_battle` landed with it up, ran Terra's comment
inside the settle window and entered the fight with the system loop parked
behind the box (`0x528` down). Two more rules follow from the same tail:

- A battle-id fight never ran it. The boss casts captured in `jou` were
  entered by a development launcher (battle-id word `0x8007B7FC` non-zero), not
  by the field entity, and hold the victory latch of an earlier fight right
  through theirs. The seed's forced entry is the field's, so on such a capture
  the three flags the tail wrote go back to the capture's own
  (`RetailBattle::battle_id`, `BATTLE_ENTRY_TAIL_FLAGS`).
- Nor did a Muscle Dome leg. The arena's fight start (`FUN_801D1510`,
  battle-init map id `0x4C6`) enters the leg, so a later leg's capture holds
  the victory latch the leg before it raised, and the tail flags go back to
  the capture's here as well (`RetailBattle::dome_leg`). The leg has no
  formation row to key arms on; its latches are the flags the reception's
  course pick raises on its way through the dome door instead
  (`man_field_scripts::walk_minigame_door_flag_sets`). `koin1`'s `P1[9]` arms
  each read `55 09`, a course flag, then `3E 69`, and the entry script reads
  `0x509` as the return from the dome (`75 09` · `65 09` at `+0x181`), so a
  landing with it up ran the return and cleared it. The leg captures read
  `flags` `1.0` against `.996`.
- The victory latch is read at the phase. The results sequencer raises
  `0x35` on the results frame (`FUN_8004E568`, `0x8004EECC`). Flags are
  otherwise read at the first prompt, before the drive; on a drive that
  reached its phase this one bit is read there, as a victim's HP is
  (`noa_levelup_banner`).

What a latch cannot hold back is a loop the fight's record parked. The three
captures of the arrival fight (`battle_gimard_tail_fire_a` / `_b`,
`battle_melee_hit_spark`) hold no selector bit at all: `town0b`'s first pass
set `0x528`, reached `44 79` at `+0x452` (flag `0x307` still down), spawned
`P2[26]` and yielded, and the record held the player from there to its
`3E 00 02` - the pass never reached the selector at `+0x4D3`. The seed lands
with `0x307` up, so its pass skips the spawn, runs on and selects `0x19D`.
Holding `0x307` back would replay the whole cutscene inside the settle window.
A capture whose formation cell matches no registered row has no row to key
the arms on.

A flag the record raised long before its entry op is a latch as well, read
outside the window. `korb3`'s Gaza record `P2[2]` sets `0x41D` as its first op
(`+0x1E`) and enters row `15` at `+0x115E`, a whole cutscene later, and the
entry script reads `0x41D` up with `0x41E` down as the return: it sets `0x41E`
and spawns `P2[3]`, which sets `0x511` and holds the player, so a landing with
`0x41D` up never selected `0x528`. What separates it from `town0b`'s `0x307`,
which sits in the same position and whose absence replays the arrival cutscene,
is who starts the record: `town0b`'s entry spawns `P2[26]` while `0x307` is
down (`73 07` · `44 79` at `+0x44E`), and nothing in `korb3`'s entry spawns
the Gaza record. So every flag whose last write ahead of the entry op is a
SET, in a record the scene-entry script does not spawn, is held back with the
window arms (`man_field_scripts::walk_battle_record_flag_sets`), and the
`gaza2` battle captures read `flags` `1.0` against `.995`.

<a id="a-fight-entered-without-a-position-snapshot"></a>

## Fights without a position snapshot

The save window's position snapshot (`0x80084568` / `0x8008456C`) is written
by the mode-change prologue `FUN_80016230` only when the field run is the mode
handing over (`lh v1,0x494(gp)`, `bne v1,v0` against `3` at
`0x800163E0..0x800163E8`). The boss states made from a debug start (`cort_*`,
`zora_glare_petrify_*`: eleven system flags set, in `town01`) hold `(0, 0)`
there, so a card load of the window seats `town01`'s default arrival, whose
region the entry loop reads as `0x19D`. The captures hold `0x19F`, the loop's
type-4 arm (`42 00 04` at `+0x15E`, set at `+0x1F6`).

The region is recoverable where the spot is not. The region-type mask
`_DAT_8007B8F4` is a latch - rebuilt where the player last landed, not on each
tile crossing ([field-locomotion](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)) -
and a fight leaves it as the field left it: on every battle capture that does hold a snapshot,
the scene's `.MAP` region table rebuilds the captured mask at the snapshot's
tile. The
seven snapshot-less states read `0x11` - a type-0 box inside the type-4 east
half of the village - while their entry operand `(3776, 11712)` is a tile of
mask `0x09`. So the player last landed in the east half before the fight, and the seed stands
it on the tile nearest the entry operand whose regions rebuild the captured
mask (`RetailObs::seat_battle_on_region`; the report's `seat` detail names the
tile). That is the region the player last landed in, not the position: nothing in
the state records the latter, and nothing a battle channel reads depends on
it.

<a id="a-flag-the-entry-raises-on-every-load"></a>

## Flags raised on every load

`rikuroa`'s entry script raises the fog gate and sets flag `0x01F` on every
load (`4C 30`, `50 1F` at `P1[0]` `+0x47`); the Genesis Tree beat `P2[54]`
lowers both (`4C 31`, `60 1F` at `+0x1FC`). `rikuroa_post_genesis_tree` was
taken after that beat in the same visit, so retail holds both down, and no
record is running. A card load of that save runs the entry script again and
raises both, which is what the engine's seed does: the divergence is history
the save does not carry. Nothing in the save can derive it. The raise stands
on the entry record's straight-line head, ahead of its first branch; the
beat is the scene's only other `4C 30` / `4C 31` and its only flag-`0x1F` writer,
and `P1[0]` spawns it (`44 60` at `+0xF7`) only while system flag `0x2C9` is
up, which the beat clears as its first op. The gate word `0x8007B854` sits
outside the save window at `0x80084140`, so a load of the post-beat save has
the flag down, skips the beat and keeps the raise.

The seed lowers that raise again once its settle has run
(`hold_undone_entry_raises` in
[`save_flags.rs`](../../../crates/parity/src/retail_compare/save_flags.rs)), as
it holds the region-selector band ([above](#the-band-is-held)). It walks the
entry record from its first opcode to its first branch, wait or halt, takes
the system flags that head sets and whether it issues `4C 30`, and lowers a
flag only where retail's bitmap holds it down and the scene's bytecode clears
it outside the head, and the gate only where retail's word is `0` and the
scene carries a `4C 31`. A raise nothing in the scene undoes stays up, so an
engine that never lowered a flag retail's script did still scores the miss.

The Genesis tree in `rikuroa_post_caruban` is the same history from the other
side. The tree's three objects (`P0[2..4]`) arm their withered vertex morph
in the bind prologue only while flag `0x142` is clear, and retail ran those
prologues on the scene's re-entry after the Caruban fight, before the
re-entry's `P2[50]` set the flag: the state holds every lane at `0x1000` with `0x142` up.
A card load of that save seats the objects with the flag already set, so the
engine draws the full tree where retail's frame shows the withered one.

<a id="a-view-window-zone-flag-the-battle-seat-raises"></a>

## View-window zone flags

`battle_gimard_tail_fire_a` / `_b` and `battle_melee_hit_spark` read `flags`
`.963` on one bit, `+sys 0x19D`. It is not story state. Flags `0x19B..0x1AA`
are a one-hot view-window selector: `town0b`'s system script `P1[0]` lowers the
whole band on entry (`+0x18..`), then each pass of its zone loop tests the
player's tile box and, on a zone change, lowers the band again, raises the
zone's flag (`51 9D` at `+0x553`, `51 9E` at `+0x580`, `51 9F` at `+0x5AD`) and
installs that zone's tile window (op `0x46`). The same toggles open the system
script of nearly every town (`--system-flag-census` lists 436 sites for
`0x19D`). The three captures hold the band all clear: the fight began before
the loop ran a pass. The image child resumes the save in `town0b`, whose loop
raises the zone the seat stands in before `--battle` enters the fight.
`rim_elm_gimard_victory`, a later visit, holds `0x19D` up on both sides. The
divergence is the path into the fight, not a battle defect.

<a id="a-dark-wall-is-a-lit-row-not-a-missing-one"></a>

## Dark cave wall

`cave01_attached_light`'s right-hand cave wall is darker in retail, which in a
side-by-side reads as the wall starting about 60 px further left. It does not:
read against the retail panel's own origin, both walls start at the same column
and every wall cell is drawn in both games. The difference is brightness.

The cave's rock columns (packs 29 and 37) are light-source rows - group
flags `0x11`, dispatch kind 8, `NCCS` - so retail shades each face through the
GTE light against its normal. Under the scene-load light (back colour
`0x202020`) the right wall, whose faces turn from the light, falls to an eighth
of its texel and the left wall rises past neutral. Drawing the lit rows at the
neutral `0x80` paints both walls at their raw texel
([`renderer.md`](../../subsystems/renderer/lighting.md#the-light-source-rows)).

<a id="a-floor-follower-stands-on-the-floor-where-it-stands"></a>

## Floor-following objects

A placed object whose bind raised the floor-follow class bit (`31 11`) takes
its height from the floor under its actor on every tick it is in view
([renderer](../../subsystems/renderer/vram.md#field-static-object-placement-town01)),
and a script that walks the actor off its `.MAP` seat carries it onto the
floor at its new place. `town01`'s record 8, the cliff-top sky strip
(pack 25), is seated at `(3648, 32)`, where the floor reads `16`, and stands
at `(5312, 4032)` in `rim_elm_zoom_intro`, where retail holds it at `-256`.
Drawn on the seat's floor plus the script's displacement, the strip sat
about `270` units low, and the sky behind the cliff rim read as a scripted
camera caught mid-move. The displacement of a floor follower is the floor's
rise between seat and stand (`World::object_draw_displacements`); the frame scores `1.000`.

The tell is in the per-draw comparison
([comparing a frame draw by draw](image.md#comparing-a-frame-draw-by-draw)): one draw's corners sit a constant
view-space height off retail's packets while every other draw of the same
texture family lands exactly.

<a id="a-translucent-wall-drawn-from-both-sides"></a>

## Translucent walls blended twice

A frame whose translucent surfaces read uniformly brighter than retail, every
band by the same margin, is a semi-transparent prim blended twice
(`cort_evolved_pre_battle`'s flesh walls). Retail's prim leaves apply `NCLIP` to
a semi prim exactly as to an opaque one, so its packets for the strand overlays
all carry one winding. The field pass culls back faces by a fragment test
(`set_backface_cull`), and the textured and untextured semi-transparency passes
re-draw the semi prims through their own fragment entries; both blend entries
discard the same winding the opaque entry does. The browser page runs one
fragment program for both passes.

When comparing such a family draw by draw, mind the packet length. The strand
mesh carries two groups (32 `FT3`, flags `0x0020`; 100 `FT4`, flags `0x0022`),
and a `POLY_FT3` packet has seven payload words (colour, then three `xy` /
`uv` pairs; the field leaf `FUN_80044C14` tags it `0x07`). A display-list walker
that accepts it at six drops every `FT3` in the list - this state's own list
holds 172. Decoded at seven the family matches triangle for triangle: retail
`55`, the port `54` front-facing of `128`.

## Stacked shells the coplanar pass lifts

The same state's strand shell also draws about seven pixels above retail's.
`jouine`'s room is five placed objects on one origin: records `0`, `2`, `3`
(twice) and `14` all stand at `(3136, 0, 3136)` with `+0x16 = 0`, and in the RAM they
share one view translation (`+0x2C..+0x34`), so retail draws every shell from
the same point. The port's cross-draw coplanar pass
(`legaia_engine_scene::coplanar_draws`) finds the strand shell (record `14`,
model `1`) coplanar with the wall shells on every facet family, lifts it a
rank along each family's normal, and sums the lifts: each lift points up
(`lift_dir`), so around a closed ring the horizontal parts cancel and the
vertical ones add, to `(-2.0, -15.9, -1.9)` world units. A translation cannot
separate two concentric shells on every facet at once, so the sum only moves
the image. With the lifts off this frame reads `0.909` against `0.905`, the
rest of the residual being sampling: the wall vertices match retail's packets
to about a pixel. Separating stacked shells by depth rather than by moving
them is renderer work on both hosts, and the pass is unchanged.
