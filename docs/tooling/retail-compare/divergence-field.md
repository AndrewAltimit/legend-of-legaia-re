# Divergence shapes: field scripts, flags and geometry

Part of the [retail comparison corpus](../retail-compare.md): differences on field and battle
states that come from script history, entry flags, and wall or floor geometry. Use this page when
a `flags`, `view_window`, `footing` or `image` score is low and the engine's rule looks right.

A save state has the result of everything that ran before it. The *seed* loads the save and lets
the scene settle, which runs some scripts again and skips others. Where that leaves another value
than retail's, the corpus writes the captured value over the engine's (a *harness seat*), or
leaves the observable unscored.

| Symptom | Cause | Section |
|---|---|---|
| A bystander drawn off its place in the first passes of a melee | The make-way step is still moving | [Bystanders](#bystanders-during-the-make-way-step) |
| Floor height off everywhere on an oscillating floor | Time since the scene was loaded | [Floor ladder](#phase-of-the-floor-ladder) |
| A glide on the right end pose, from another start | Length of the walks before it | [Glide start pose](#glide-start-pose) |
| `camera` at `1`, image shifted | The host drew another shot than the globals | [Scripted shots](#scripted-shots) |
| `footing` far off under a lifted actor | A script holds the height | [Script-held height](#script-held-height) |
| One flag of `0x19B..0x1AA` or `0x528..0x52E`, or the view window | The selector's last pass ran elsewhere | [Region selector](#the-region-selector-band-and-the-entry-order) |
| Flags of a fight, or a lost selector on a battle state | The entry script's return branch ran | [Pre-fight flags](#pre-fight-flags) |
| A battle state seated in the wrong part of a town | No position snapshot in the save | [Position snapshot](#fights-without-a-position-snapshot) |
| A flag or the fog gate up, and down in retail | The entry raises it on every load | [Entry raises](#flags-raised-on-every-load) |
| One wall darker, one object at a constant height offset, translucent surfaces too bright | Lighting, floor follow, or double blending | [Geometry](#dark-cave-wall) |

<a id="bystanders-the-make-way-step-is-still-moving"></a>

## Bystanders during the make-way step

A melee's bystanders step out of the attacker's lane while the countdown `ctx[+0x6D6]` lasts. The
action state machine's shared tail (`0x801E6824..0x801E6934`) moves every pool slot, except the
pass's attacker and its target, along its make-way heading on each pass ([the make-way
step](../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)).

A capture taken in the first passes of a short walk-in holds them while they move, and the frame
on screen drew them two ring slots earlier. Next to the camera that is a visible distance. A
countdown that ran out inside the lag moved them as far, so through the melee states the position
ring is the only record of who moved:

| State | Bystander | Movement |
|---|---|---|
| `battle_rikuroa_party_vahn_chain_open` | second monster, whose ghosted wing panels are the purple band | `(14, -8)` a pass |
| `battle_ropeway_party_noa_sonic_javelin_open` | Gala, whose ghost is the translucent figure across the left of the frame | `(18, 14)` a pass |
| `player_steal_skeleton_pre` | second skeleton, countdown spent | rings `(56, -622)`, `(56, -622)`, `(44, -611)`, and the screen on the last |

The image child puts each bystander whose ring moved on the displayed frame's pair
(`RetailBattle::engine_image_displayed_bystanders`, `LEGAIA_BATTLE_DISPLAYED_BYSTANDERS`), after
every ghost bit is derived. The bits stay those of the RAM's ground, because the pass that drew
the frame on screen derived its bits on poses one pass older still. On the RAM's ground the
engine's test agrees with the RAM's own bits (Noa's capture: Vahn clear, Gala `0x83000000`). 
On the displayed ground it makes Vahn a ghost, and retail draws him solid. A film runs on
from the RAM's
ground, so `cast-sequence.py` drops the seat.

<a id="a-rungs-phase-is-time-since-the-install"></a>

## Phase of the floor ladder

Op `4C 90` starts a rung of the floor ladder oscillating (`FUN_801DA930`), and nothing damps it.
Its position at a capture therefore depends on how long the scene has run. The state's own
oscillators are written over the engine's
([`retail_floor_bobs`](../../../crates/parity/src/retail_compare/seeds.rs),
`World::seed_floor_ladder`) at the headless sample, and on the capture frame taken back by the
display lag (`LEGAIA_SEAT_FLOOR_BOBS`).

Example: `concnow`'s four rungs swing `22` units in antiphase, so the party's floor reads anywhere
from `-213` to `-235` for the same `(X, Z)` and its ground differs at every corner.

The rungs nothing drives are seated too. A map can hold several ladders, installed by the arm of
its system record that owns the player's region (`4C 9E`), and an arm without that op keeps the
ladder of the region before. The state's sixteen live rungs are therefore written over the
engine's (`LEGAIA_SEAT_FLOOR_LADDER`, `World::seed_floor_rungs`). The player moves with them unless
a script holds his height (`+0x8E`).

The visible-tile window follows the same rule. A tile in no camera region keeps the window of the
region the player last walked through, so where no op `0x46` has run since the engine's entry the
state's own window is seated (`LEGAIA_SEAT_VIEW_WINDOW`, `Camera::seat_unset_view_window`). The
region flags stay unseated: a region test the engine fails still shows in the `flags` channel.

The box of the last walk region is latched the same way, and it picks which of a map's decoration
zones draw. The capture frame takes the state's box (`LEGAIA_SEAT_REGION_BOX`,
`World::seat_region_box`). `garmel_zeto_threshold` stands outside every region behind the save
room's: without the box the engine drew the decorations of another zone.

The windowed static objects stand on an older ladder: the sweep `FUN_801D7B50` fixes each one's
height when it spawns it, and a door moves the player before the region's record installs the new
rungs. Each actor's height less its descriptor's own offset names the rung it was spawned on
(`retail_window_actors`, `LEGAIA_SEAT_WINDOW_ACTORS`, `World::seed_window_spawn_ladder`). In
`rikuroa` this moves whole cliffs: one room scores `1.0000` from `.6884`, another `.9988` from
`.6424`. The live game keeps the same two ladders apart (`StaticObjectWindow::spawn_lut`).

The player's height is one pass behind the rungs. His tick `FUN_801D1344` leads actor list
`0`, and the
oscillators `FUN_801DA930` and the ramp pool `FUN_80036D80` follow it on the same list, so
his height follows the floor that the previous pass left. A placed character ticks on list
`2`, after them, and reads the rungs of the same pass. A recorded sidecar of `concnow`
shows both: the player is on `-232` and Noa (flat `50`) on `-233` on the displayed pass,
the player is on `-233` a pass later, and the same one-pass lag occurs on each of its six
passes. The harness therefore puts the player on the rungs one pass (the frame step's units
of the oscillator's step) further back than it writes them
(`World::seed_floor_ladder`). At `concnow`'s close shots a unit of height is about a pixel of the
whole figure: `concnow_field_door_hop_settled` scores `.9982` from `.9508` and
`concnow_field_door_hop_displayed` `.9985` from `.9963`.

<a id="a-glides-start-pose-is-history"></a>

## Glide start pose

A scripted camera glide starts from the live globals, so its start pose depends on how long the
walks before it took. The script gate resumes the record from its start with the player already on
his retail tile; those walks then end at once, and the glide starts from an earlier pose.

The state records the start: the mover's `+0x90` block holds `(start, end)` for each axis.
`RetailScripts::glide_pairs` reads it, and when the gate is met both sides set the mover to
it (`Camera::seat_glide_pairs`, the image child's `LEGAIA_SEAT_GLIDE_PAIRS`) with retail's
progress,
the headless sample on the RAM's and the child on the displayed pass's. The seat applies only when
the block's ends are the engine's own. A wrong endpoint is a wrong shot, and stays visible in the
score.

Example: `concnow_field_door_hop` is caught `9` of `120` frames into the `45 07` glide before
`P2[13]`'s `WaitFrames`. Without the seat the pitch is `169` against `237`.

<a id="a-scripted-shot-draws-the-globals"></a>

## Scripted shots

Both hosts draw a scripted shot from the camera globals (`frame_step::scripted_view`), which are
also what the `camera` channel reads. A host that keeps a glide of its own can draw another pose
than the one the channel scores.

`taiku2_field_door_hop` showed this. It opens on a `45 07` snap and a `600`-frame `45 07` glide in
one slice. The hosts armed a second glide by comparing staged targets when a host first looked,
which saw only the merged end pose, so the shot stood on its end from the first frame: `camera`
read `1` and the frame sat `25` px off. A fit of the state's `POLY_FT4` corners against the sky
mesh (`LEGAIA_DIAG_DRAW_TRIS`) gave the two rotations, `(71, -919)` in retail and `(60, -940)` in
the engine.

The same record walks the sky dome, a placed object, with `C1 14 84 4A`. An object's leg spends
the frame step once a game frame. At step `1` the `64 * s / 128` step truncates to nothing; at
step `2` it moves one unit, which gives the state's `2135` from the `A3 14 10 0F` seat at `1984`.

<a id="a-script-held-height-is-not-a-footing"></a>

## Script-held height

Op `0x4C` nibble-4 sub-2 ramps an actor's `+0x8E` and, while the actor's `+0x10 & 0x20000000` is
up, writes `world_y = -value` whatever the floor says. The `footing` channel measures the floor
model, so the corpus reads the bit and `+0x8E` off the state, leaves `footing` unscored, and gives
the held height in the detail.

Example: `cort_evolved_approach_cutscene` is caught inside `jouind P2[4]` after
`CC F8 42 5D 02 0A 00` lifted Vahn to `Y = -605`, over tiles whose floor is `0` in both games.

## The region selector band and the entry order

### The selector

A field entry script usually keeps a one-hot region selector in the flags `0x19B..0x1AA`, called
the *band* here. Its init clears the band. Each pass of its per-frame body walks op `0x42` mode 0
over the region-type mask `_DAT_8007B8F4`, and on a region whose bit is not the selected one it
clears the band, sets that region's bit, and applies its view window (op `0x46`) and camera region
again.

The bit therefore records the mask that the system loop last read, which is where the player last
landed and not the tile underfoot
([field-locomotion](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)).
The system state machine `FUN_801DA51C` runs no pass while a record holds the player
([script-vm](../../subsystems/script-vm/engagement.md)).

### When each side selects

Retail runs the entry script's install slice in the load frame (`FUN_8003AB2C`, to the first
executed `0x21`), over the arrival seat. The engine's seed enters, hydrates and seats before its
first tick, and the install slice runs at the head of that tick, after the seat
([script-vm](../../subsystems/script-vm/engagement.md)). The engine therefore clears the band and
selects again at the captured position.

Running the slice inside the engine's scene entry does not work either, because it would read the
seat before a host's staging has run. A card load hydrates the save after the landing, which puts
the save's band bits over the slice's clears, and the live loop arms the field mode after it. The
selector arms then never run again, and every state whose view window a selector arm sets loses
it.

The seed instead puts the save's bit back over the band once the settle has run
([below](#the-band-is-held)), with the window of the arm that the bit names. The opening legs are
pre-run and stop where retail's do (`World::pre_run_entry_script`), so the two `opdeene` states
carry retail's selector through the seed.

### The view window

The `view_window` channel follows the bit, because each selector arm ends on its own op `0x46`.
`jouind`'s entry `P1[0]` carries nine arms, among them:

| Region type | Selector | Arm | Window |
|---|---|---|---|
| `2` | `0x19D` | `+0x1C1` | `46 24 F4 FA 06 0A` = `(-12, -6, 6, 10)` |
| `3` | `0x19E` | `+0x214` | `46 24 F6 FA 0A 0D` = `(-10, -6, 10, 13)` |
| `4` | `0x19F` | `+0x267` | `46 24 F9 F9 08 27` = `(-7, -7, 8, 39)` |

`cort_evolved_approach_cutscene` has `0x19F` and `(-7, -7, 8, 39)`, which retail took at the
arrival tile; `jouind P2[4]` has sat the loop out since. Vahn stands on region type 3, so the
settle at the seat takes the `0x19E` arm and writes `(-10, -6, 10, 13)`, all four bytes apart.

### Bands keyed on tile boxes

`nilboa` and `garmel` select a room bit in `0x528..0x52E` by `CD F8` tile boxes, tested in a fixed
order. A record that carries the player out of the box last selected leaves the same difference:

| State | Holds | Player |
|---|---|---|
| `nivora_cutscene_delilas_intro`, `koru_strip_forced` | `0x52C` (box `[26,0..126,87]`) | tile `(112, 114)`, inside the box of `0x52B`, which the seed selects |
| `chapter2_garmel_pre_zeto` | `0x529` and `0x19E` | a tile that no box covers |

<a id="the-band-is-held"></a>

### Holding the band

Neither the walk-on tile nor the state's position snapshot says where that last pass ran. The
cutscene in `nivora` is `P2[3]`, whose `.PCH` walk-on tiles `(103, 112)` and `(117, 115)` both lie
in `0x52B`'s box, and so do the fallback tiles of `P2[20]`, the record ahead of the Koru fight
(`(99, 109)`, `(100, 109)`; its primary tile `(8, 27)` is `0x528`'s). The save window's snapshot
`(6388, 9748)` (tile `(49, 75)`) is in `0x52C`'s box, but it belongs to the last mode hand-over
and not to the last pass.

The seeds therefore hold the band (`hold_selector_bands`):

1. Find the bands in the scene's own bytecode: a run of four or more consecutive system-flag
   clears, followed by the set of one of them.
2. Let the settle run. This is seeding and not game time, as with the battle seed's hold of the
   script counters at `0x801C6460`.
3. Put each band bit back to the save's: at the record's resume tick on a mid-script state, and
   before the forced entry on a battle state.
4. A selector arm still ran during the settling ticks, so its op `0x46` is undone together
with the bit. If the save's bit is a different one, the zone camera takes the long-form
window that this bit's own arm applies after its set (`held_selector_window`, read from
the same bytecode as the bands). A band arm's camera region is not restored.

A band arm's camera region is not held.

| States | Effect |
|---|---|
| `cort_evolved_approach_cutscene` | `view_window` `1.000` (from `0`); no other field state's channels move |
| The eight `nilboa` states | `flags` `1.000` (from `.997`) |
| `nivora_duel_mid_blazing_slash`, `chapter2_garmel_pre_zeto`, `cort_evolved_approach_cutscene` | `flags` `1.000` |

### Flags set by a tile-box test

A flag that the loop's player box test writes is held in the same way (`hold_box_arm_flags`). The
arm is the first `Set` / `Clear` on either side of each `CD F8` test (`box_arm_flags`).

Example: `conc3`'s loop raises `0x6DE` as the outside arm of `CD F8 0A 0E 33 48` at `+0xAC`, and
nothing in the scene lowers it. The settle's passes at the seat raised it under
`conc3_ceremony_lab`, whose cutscene holds the player in the lab at tile `(86, 59)` with retail's
system context waiting on the pass start `+0xAC` and the bit down. With the hold, `flags` scores
`1.000` (from `.999`).

### Clear colour

The same pass picks the frame's clear colour. `town01`'s entry loop sets `4C 13` to the cave brown
`(60, 40, 20)` while the player stands in its tile box `[0, 0 .. 44, 55]`, and black elsewhere
([script-vm-menuctrl](../../subsystems/script-vm-menuctrl.md#0x4c-nibble-1-sub-3---the-field-clear-colour)).

`rim_elm_zoom_intro` holds black with the player at `(3456, 5632)`, inside that box, because the
opening record took the player before the loop ran a pass. A seed that runs the loop at the seat
picks brown, which shows through the semi-transparent sea. The opening states therefore start
their record at the install pass ([records that take the player at the install
pass](mid-script.md#a-record-that-took-the-player-at-the-install-pass)), and the selector bit and
the colour stay down as in retail.

<a id="a-pre-fight-flag-runs-the-entrys-post-battle-branch"></a>

## Pre-fight flags

### The return branch of the entry script

A scripted fight's pending flag is still up in a capture of the fight, and the scene's entry
script tests that flag for the return from the fight. `town01`'s `P1[0]` init at `+0x91` tests
`0x23C`, clears it and runs `B1 2E 08`, which engages Tetsu's placement for the scene after the
fight. `town0b`'s per-frame loop does the same for `0x30C` .. `0x30E` (`B1 2B 08` .. `B1 2D 08` at
`+0x417..+0x43B`).

Retail did not run that branch before the fight, because the talk that staged the fight raised the
flag after the entry had run. A seed that loads the save with the flag up does run it. The branch
clears the flag, and the engaged placement holds the system loop, as retail's does on a real
return ([script-vm](../../subsystems/script-vm.md)). No later pass then selects the region band
that the init cleared (`0x19D` in `town01`, `0x528` in `town0b`), and the field camera, from which
the fight takes its entry yaw, stays where the seat left it. Retail's own return shows the
same: `v0_1_post_battle_tetsu_town` has `0x19D` clear.

### Entry latches

The seed therefore loads the save without the flags that belong to the start of the fight,
its **entry latches**, and sets them after the field has settled, at the point where
retail's record set them (`retail_compare_battle::entry_latches`,
`RetailBattle::entry_latches`). The image child loads the same save and sets them after
its own settling ticks (`LEGAIA_BATTLE_LATCHES`). The comparand keeps them. They are read off the disc by these rules:

| Rule | Example | Effect |
|---|---|---|
| Every system-flag `SET` inside the battle-entry window of the `3E FF <row>` that names the capture's formation row, where the save holds the flag (`man_field_scripts::walk_battle_entry_arms`) | `town01`'s sparring record: `50 19 · 50 00 · 52 3C · 3E FF 04` | The five Tetsu states (`s5_tetsu_battle`, `v0_1_battle_*`) land without `0x23C` and carry both bits through the seed |
| Both forms of the entry op count. The handler uses the same code for `op0 == 0xFF` and `op0 < 100` and reads only the row byte (`FUN_801DE840`, `0x801E06FC..0x801E074C`) | `town0b`'s Gimard fight: the talk records `P1[7]` / `P1[8]` / `P1[9]` read `53 0C` / `53 0D` / `53 0E` then `3E 00 02`; the arrival cutscene `P2[26]` reads `53 0B`, `3E 00 02` | `rim_elm_gimard_seru_capture_*` and `shiny_refactor_gimard_*` carry `0x30C` / `0x30E`, the room bit `0x528` and the selector |
| Each consecutive `SET` after the op, up to the first other instruction (`BattleEntryArm::after_entry`). The op leaves through the plain `PC + 3` exit (`0x801E00B8`), and the record runs on before the fight opens | `garmel`'s Songi beat `P2[11]`: `3E FF 08 · 51 96`, the scene's only SET of `0x196` | `battle_garmel_songi_strike` and `_hyper_wave_mid_cast` read `flags` `1.0` against `.983` |
| A `CLEAR` inside the window is lowered after the settle, where the capture holds it down (`BattleEntryArm::clears`, `RetailBattle::entry_lowers`, `LEGAIA_BATTLE_LOWERS`) | `jouine`'s Cort cutscene `P2[5]` raises `0x645` as it opens and ends on `55 15 · 66 45 · 3E FF 15` | Every evolved-Cort battle state reads `flags` `1.0`; without it, `+sys 0x645` |
| Every flag whose last write ahead of the entry op is a SET, in a record that the scene-entry script does not spawn (`man_field_scripts::walk_battle_record_flag_sets`) | `korb3`'s Gaza record `P2[2]` sets `0x41D` as its first op (`+0x1E`) and enters row `15` at `+0x115E` | The `gaza2` battle captures read `flags` `1.0` against `.995` |

What each return branch does when its flag is not held back:

- **`garmel`.** `P1[0]` tests `0x196`, clears it and spawns `P2[13]`, which re-stages the
  companions and raises `0x10` / `0x11`. The engine lost `0x196` and the room bit `0x52A` and
  gained `0x10` / `0x11`.
- **`jouine`.** With `0x515` held back, the landing's `P1[0]` takes its `0x512` arm and spawns the
  cutscene again, which raises `0x645` before the forced entry.
- **`korb3`.** The entry script reads `0x41D` up with `0x41E` down as the return. It sets `0x41E`
  and spawns `P2[3]`, which sets `0x511` and holds the player, so `0x528` was never selected.

`town0b`'s `0x307` sits in the same position as `korb3`'s `0x41D`, but holding it back replays the
arrival cutscene. The difference is who starts the record: `town0b`'s entry spawns `P2[26]` while
`0x307` is down (`73 07` · `44 79` at `+0x44E`), and nothing in `korb3`'s entry spawns the Gaza
record.

### Fights spawned by the system script

A fight that the system script spawned also stops the settle. `town0b`'s entry body reads
`73 07 05 00 · 44 79 · 21` at `+0x44E`. On the pass that finds `0x307` down it spawns `P2[26]`,
the Gimard raid, and yields. The raid raises `0x307` as its first op and takes the player, so the
system state machine runs no further pass. A battle capture's system node, which the fight has
unlinked from the lists but which is still in the actor pool `0x8007C370`
(`RetailScripts::pooled_system_pc`), sits on `+0x455` through the raid and the fight.

The region selector at `+0x4D3` therefore never ran. The capture has the room bit `0x528`,
selected earlier in that pass, and nothing in `0x19B..0x1AA`. A seed that lands with `0x307` up
skips the spawn, runs the whole pass and raises `0x19D`.

When retail's system PC follows a `[7x <guard> -> pc] [44 <flat>] [21]` whose record enters the
capture's row and raises the guard itself (`retail_compare_battle::SpawnPark`), the guard joins
the latches and the settle ends on the tick where the engine's system script parks on the same PC
(`RetailBattle::entry_park`, `LEGAIA_BATTLE_SETTLE_PARK`). `battle_melee_hit_spark` and both
`battle_gimard_tail_fire_*` states read `flags` `1.0` against `.963`.

### Flags written by the fight's entry

The field entity state machine's entry tail (`FUN_801DA51C`, `0x801DA6C4..0x801DA6EC`) raises
system flags `0` and `3` while flag `0x13` is up, and lowers the victory latch `0x35`
([script-vm](../../subsystems/script-vm/flag-writers.md#the-entity-sms-battle-entry-flags)).

A scene entry reads flag `3` on the return: `cave01`'s install slice spawns Terra's after-battle
record on it (`70 03` at `P1[0]` `+0x77`), and that record clears it. A capture of the fight holds
the flag for that fight, so it is an entry latch like the others. `terra_party_battle` had landed
with it up, run Terra's comment inside the settle window and entered the fight with the system
loop parked behind the box (`0x528` down).

Some fights never ran that tail, and one flag is read later:

| Capture | Rule |
|---|---|
| Battle-id fight: the boss casts captured in `jou` were entered by a development launcher (battle-id word `0x8007B7FC` non-zero) and hold the victory latch of an earlier fight | The seed's forced entry is the field's, so the three flags that the tail wrote go back to the capture's own (`RetailBattle::battle_id`, `BATTLE_ENTRY_TAIL_FLAGS`) |
| Muscle Dome leg: the arena's fight start (`FUN_801D1510`, battle-init map id `0x4C6`) enters it, so a later leg holds the victory latch of the one before | The tail flags go back to the capture's (`RetailBattle::dome_leg`) |
| Muscle Dome leg, latches: it has no formation row to key arms on | The latches are the flags that the reception's course pick raises on its way through the dome door (`man_field_scripts::walk_minigame_door_flag_sets`) |
| `noa_levelup_banner`: the results sequencer raises `0x35` on the results frame (`FUN_8004E568`, `0x8004EECC`) | Flags are otherwise read at the first prompt, before the drive. On a drive that reached its phase this bit is read there, as a victim's HP is |

For the dome, `koin1`'s `P1[9]` arms each read `55 09`, a course flag, then `3E 69`. The entry
script reads `0x509` as the return from the dome (`75 09` · `65 09` at `+0x181`), so
loading with it set ran the return and cleared it. The leg captures read `flags` `1.0`
against `.996`.

### Limits of a latch

A latch cannot hold back a loop that the fight's record parked. The three captures of the arrival
fight (`battle_gimard_tail_fire_a` / `_b`, `battle_melee_hit_spark`) hold no selector bit at all:
`town0b`'s first pass set `0x528`, reached `44 79` at `+0x452`, spawned `P2[26]` and yielded, and
the record held the player from there to its `3E 00 02`. Holding `0x307` back on its own would
replay the whole cutscene inside the settle window, which is why the settle stops on the parked
PC.

If a capture's formation cell matches no registered row, there is no row by which the
latches could be found.

<a id="a-fight-entered-without-a-position-snapshot"></a>

## Fights without a position snapshot

The mode-change prologue `FUN_80016230` writes the save window's position snapshot (`0x80084568` /
`0x8008456C`) only when the field run is the mode that gives over (`lh v1,0x494(gp)`, `bne v1,v0`
against `3` at `0x800163E0..0x800163E8`). The boss states made from a debug start (`cort_*`,
`zora_glare_petrify_*`: eleven system flags set, in `town01`) hold `(0, 0)` there. A card load
then seats `town01`'s default arrival, whose region the entry loop reads as `0x19D`. The captures
have `0x19F`, the loop's type-4 arm (`42 00 04` at `+0x15E`, set at `+0x1F6`).

The position cannot be recovered, but the region can. The region-type mask `_DAT_8007B8F4` is
rebuilt only where the player lands
([field-locomotion](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)),
and a fight leaves it as the field left it. On every battle capture that does hold a snapshot, the
scene's `.MAP` region table rebuilds the captured mask at the snapshot's tile.

The seven states without a snapshot read `0x11`, a type-0 box inside the type-4 east half of the
village, while their entry operand `(3776, 11712)` is a tile of mask `0x09`. The player last
landed in the east half before the fight. The seed stands it on the tile nearest the entry operand
whose regions rebuild the captured mask (`RetailObs::seat_battle_on_region`; the report's
`seat` detail shows the tile). This gives the right region but not the exact position. The
state does not contain the position, and no battle channel depends on it.

<a id="a-flag-the-entry-raises-on-every-load"></a>

## Flags raised on every load

### Raises that a later beat undoes

Some entry scripts raise a flag on every load, and a beat of the same visit lowers it. A card load
runs the entry script again, so the seed raises it where the state holds it down. The save does
not carry that history.

The seed lowers such a raise once its settle has run (`hold_undone_entry_raises` in
[`save_flags.rs`](../../../crates/parity/src/retail_compare/save_flags.rs)), as it holds the
region selector. It reads the entry record from its first opcode to its first branch, wait
or halt, and notes which system flags this part sets and whether it has a `4C 30`. It
clears a flag only if it is clear in retail's bitmap and the scene's bytecode clears it
outside that part, and the gate only if retail's word is `0` and the scene has a `4C 31`. A raise that nothing
in the scene undoes stays up, so an engine that fails to lower a flag which retail's script
lowered still loses the score.

Example, `rikuroa_post_genesis_tree`:

- `rikuroa`'s entry script raises the fog gate and sets flag `0x01F` on every load (`4C 30`,
  `50 1F` at `P1[0]` `+0x47`), ahead of its first branch.
- The Genesis Tree beat `P2[54]` lowers both (`4C 31`, `60 1F` at `+0x1FC`). It is the scene's
  only other `4C 30` / `4C 31` and its only flag-`0x1F` writer. The state was taken after it, so
  retail holds both down with no record running.
- The Genesis Tree scene has the only other `4C 30` / `4C 31` and is the only other writer
  of flag `0x1F`. `P1[0]` spawns it (`44 60` at `+0xF7`) only while system flag `0x2C9` is
  set, and its first op clears that flag. The gate word `0x8007B854` sits outside the save window at
  `0x80084140`. A load of the save therefore has `0x2C9` down, skips the beat and keeps the raise.

### Withered Genesis tree

`rikuroa_post_caruban` is the same history from the other side. The tree's three objects
(`P0[2..4]`) start their withered vertex morph in the bind prologue only while flag `0x142`
is clear. Retail ran those prologues on the scene's re-entry after the Caruban fight,
before the
re-entry's `P2[50]` set the flag, so the state has every lane at `0x1000` with `0x142` set.
A card load of that save binds the objects with the flag already set, and the engine draws
the full
tree.

<a id="a-view-window-zone-flag-the-battle-seat-raises"></a>

## View-window zone flags

The flags `0x19B..0x1AA` select a view window and are not story state. `town0b`'s system script
`P1[0]` lowers the whole band on entry (`+0x18..`). Each pass of its zone loop then tests the
player's tile box and, on a zone change, lowers the band again, raises the zone's flag (`51 9D` at
`+0x553`, `51 9E` at `+0x580`, `51 9F` at `+0x5AD`) and installs that zone's tile window (op
`0x46`). The same writes open the system script of nearly every town (`--system-flag-census` lists
436 sites for `0x19D`).

A single `+sys 0x19D` on a battle state therefore points at the path into the fight and not at the
battle. `battle_gimard_tail_fire_a` / `_b` and `battle_melee_hit_spark` read `flags` `.963` on
that bit: they hold the band all clear, because the fight began before the loop ran a pass, while
the image child resumes the save in `town0b`, whose loop raises the zone of the seat before
`--battle` enters the fight. `rim_elm_gimard_victory`, a later visit, holds `0x19D` up on both
sides.

<a id="a-dark-wall-is-a-lit-row-not-a-missing-one"></a>

## Dark cave wall

A wall that looks shorter in retail can be a wall that is darker. The right-hand cave wall of
`cave01_attached_light` reads, side by side, as if it started about 60 px further left. Measured
from the retail panel's own origin, both walls start at the same column and every wall cell is
drawn in both games.

The cave's rock columns (packs 29 and 37) are light-source rows (group flags `0x11`, dispatch kind
8, `NCCS`), so retail shades each face through the GTE light against its normal. Under the
scene-load light (back colour `0x202020`) the right wall, whose faces turn from the light, falls
to an eighth of its texel, and the left wall rises past neutral. Drawing the lit rows at the
neutral `0x80` paints both walls at their raw texel
([`renderer.md`](../../subsystems/renderer/lighting.md#the-light-source-rows)).

<a id="a-floor-follower-stands-on-the-floor-where-it-stands"></a>

## Floor-following objects

A placed object whose bind raised the floor-follow class bit (`31 11`) takes its height from the
floor under its actor on every tick in which it is in view
([renderer](../../subsystems/renderer/vram.md#field-static-object-placement-town01)). A script
that walks the actor off its `.MAP` seat carries it onto the floor at its new place. The
displacement of such an object is the floor's rise between the seat and where it stands
(`World::object_draw_displacements`).

In the per-draw comparison ([comparing a frame draw by
draw](image.md#comparing-a-frame-draw-by-draw)) the sign is one draw whose corners sit a constant
view-space height off retail's packets, while every other draw of the same texture family matches.

Example: `town01`'s record 8, the cliff-top sky strip (pack 25), is seated at `(3648, 32)`, where
the floor reads `16`, and stands at `(5312, 4032)` in `rim_elm_zoom_intro`, where retail holds it
at `-256`. On the seat's floor plus the script's displacement the strip sat about `270` units low,
and the sky behind the cliff rim looked like a scripted camera caught in motion. The frame scores
`1.000`.

<a id="a-translucent-wall-drawn-from-both-sides"></a>

## Translucent walls blended twice

If a frame's translucent surfaces are all brighter than retail by the same margin, a
semi-transparent primitive is being blended twice, as the flesh walls of `cort_evolved_pre_battle`
were.

Retail's primitive leaves apply `NCLIP` to a semi-transparent primitive as to an opaque one, so
its packets for the strand overlays all carry one winding. The field pass culls back faces by a
fragment test (`set_backface_cull`), and the textured and untextured semi-transparency passes
re-draw those primitives through their own fragment entries. Both blend entries discard the same
winding as the opaque entry. The browser page runs one fragment program for both passes.

When comparing such a family draw by draw, check the packet length. The strand mesh has two
groups (32 `FT3`, flags `0x0020`; 100 `FT4`, flags `0x0022`), and a `POLY_FT3` packet has seven
payload words: the colour, then three `xy` / `uv` pairs (the field leaf `FUN_80044C14` tags it
`0x07`). A display-list walker that expects six drops every `FT3` in the list, and this
state's own list has 172. With seven words the family matches triangle for triangle: retail
`55`, the port
`54` front-facing of `128`.

## Stacked shells the coplanar pass lifts

The port's cross-draw coplanar pass (`legaia_engine_scene::coplanar_draws`) moves a mesh along the
normal of each facet family that it shares with another, and sums the moves. On two concentric
closed shells the sum separates nothing. Each lift points up (`lift_dir`), so around a closed ring
the horizontal parts cancel and the vertical ones add, and the image moves.

In `cort_evolved_pre_battle` the strand shell is drawn about seven pixels above retail's.
`jouine`'s room consists of five placed objects with one origin: records `0`, `2`, `3`
(twice) and `14` are all at `(3136, 0, 3136)` with `+0x16 = 0`, and in the RAM they share
one view translation
(`+0x2C..+0x34`), so retail draws every shell from the same point. The pass finds the strand shell
(record `14`, model `1`) coplanar with the wall shells on every facet family and lifts it by
`(-2.0, -15.9, -1.9)` world units in sum.

With the lifts off this frame scores `0.909` against `0.905`. The rest of the difference is
sampling: the wall vertices match retail's packets to about a pixel. Separating stacked
shells by depth and not by moving them would need changes in both renderers. The pass is
unchanged.
