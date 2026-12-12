# The seeding model

Part of the [retail comparison corpus](../retail-compare.md): how a field, overworld or menu state is put back into the engine before anything is scored.

**State channels** are measured headlessly. The engine is opened on the
state's scene and seeded through its own card-load path,
`BootSession::resume_save` over the lifted save (seed the story flags;
enter the scene; hydrate party, flags, bag, gold over whatever the entry
reset). Seeding the flags first is retail's order - the card load copies the save block over
the live game-state window before the field init runs - and it is what lets
an entry script or a bind-time prologue read the saved story: `rikuroa`'s
Genesis-tree objects arm their withered morph only while flag `0x142` is
clear. The player is then seated on retail's
`(X, Z)` with the floor-sampled `Y` (`SceneHost::debug_seat_standing` over
`World::debug_seat_player`, the kernel behind `LEGAIA_SEAT`; on a field scene
it is a warp landing and re-centres the region box and the windowed
static-object list on the seat), the zone camera's arrival snap is re-armed,
and the session ticks a fixed settle window with no input.

A state saved while the pad walked the player (`+0x14/+0x18` against the
previous-pass pair `+0x1C/+0x20`, the follow ease's own stationary test)
shows a frame two passes older than its RAM, drawn under a follow camera two
ease steps short of the RAM's. The image child stands one walk step behind
the previous-pass pair and lands the camera taken back two steps of
`FUN_801DB510`'s ease (`walk_rewind`): against the staging target for the
newest step, and against the target recomposed at the previous pass's player
for the older one when recomposing the newest pass reproduces the staging
pose. A mode-4 block aims from the walk-region box centre, so its yaw target
turns as the player walks. The constant walk step and the floor under the
player being its footing are inference; the headless `camera` channel keeps
scoring the compose against the RAM.

The walk is rewound whether or not the camera is still easing. A follow
camera already on its staging pose keeps its live angles and eye, but its
focus is the player, so the frame on screen still stands two walk steps
behind the RAM. `dohaty_field_card_walk` (`-24` X a pass, the camera on its
yaw-`0` target) shows the scene `13` px left of a frame seated on the RAM's
player; the state's two framebuffers and its newest ordering table, rasterised
with `ot-raster.py`, stand `0`, `6` and `13` px apart, one pass each. Seated
two steps back it reads `.994` (from `.725`), and `jou_field_card_walk` `.993`
(from `.894`). A capture whose player stood still on its last pass
(`+0x14/+0x18` equal to `+0x1C/+0x20`) is not rewound even with the pad held,
since nothing in the RAM says how far the pass before it walked, with one
exception. A state saved inside the actor pass has the pair re-latched and the
player's tick still to run, so it reads still over a walking pad.
`tower_field_walk` holds `-X +Z` on the walk clip with the step deltas
`_DAT_8007BDE0` / `E4` up, and its two framebuffers stand `(5, 3)` px apart; a
wall press (`noaru_field_card_walk`) holds the same pad with the deltas down and
both framebuffers on one pose. That state's step comes from the controller's
speed law (`mid_pass_walk_step`). Its camera is not rewound: the player's
tick runs the follow ease at its head and builds the view at its tail, and
neither has run on that pass, so the RAM's eye draws the displayed frame
(`.9656` of the pixels exact on eye Y `609`, `.7800` one ease step back,
`.6057` two).

The snap composes from the state's own camera parameter block
(`0x8007B607..0x8007B627`, `ZoneFollow::arm_arrival_over`; `play-window`
takes it as `LEGAIA_SEAT_CAMERA_BLOCK`) rather than from a tile re-query.
The block holds whichever camera-region record a script or a walk-on loader
last installed, and that is walk history: `kor5`'s `P2[0]` / `P2[1]` are
one-op loaders on the walk-on band at tile X `28` / `26`, and the room's
camera (pitch `700`, `H` `400` against the re-query's `340` / `448`) is the
one the player last crossed into. The composer, the edge clamp and the ease
stay the engine's. The block is taken only when retail's camera has composed
from it - a staging descriptor (`0x801F3580`, the follow ease's, or
`0x801C6EA8`, op `0x45` APPLY's) carries its `H` - because a loader that runs
after the last compose leaves the live camera on the previous block until
the player moves: `kor5_field_card_boot` arrives on `P2[0]`'s tile, so its
block already reads `700` while the camera still shows the `340` shot the
re-query reproduces.

The seat is a player **standing** on the tile, not one crossing onto it: the
walk-on dispatcher's last-tile pair (`FUN_801D1EC4`) is stamped with the seat
tile, because a retail capture of a player stood on a trigger tile holds that
tile in the pair already. Seating without the stamp fired the tile's walk-on
record on the first tick - `kor5_post_43a_checkpoint` stands on `P2[4]`, whose
record walked the player out of the temple. The overworld's portals are
entity auto-engages rather than walk-on records, so on a world map the seat
also holds its tile against them until the player steps off
(`WorldMapState::seat_hold_tile`): a pending-door capture stands on the
portal that already fired, and re-engaging it crossed the door a second time
inside the settle window. BGM starts are recorded by a director on the scene
host's event route.

The seed also hands over the **frame step** retail was running at
(`RetailObs::frame_step`, rebuilt from the frame-time ring at `0x80084098` as
the display lag is; `World::seed_frame_step`, `LEGAIA_SEAT_FRAME_STEP` for the
image child). The step is measured, not installed: `FUN_80016B6C` takes the
longest of its last sixteen frame times and only raises it to the floor
`0x8007B9D8`, so a scene on a floor of `2` runs at `3` wherever a frame costs
more than two fields. Many of the field captures do - `koin1`,
`koin3`, `kor5`, `teien`, `jouine`, the overworld - and the engine, whose tick
is scheduled rather than measured, keeps the floor. That is load history like
the camera block, and it decides which sums a script's `0x4A` wait can hold
([cutscene](../../subsystems/cutscene.md#record-pacing---the-60-hz-sub-clock)): a
gate on a wait of `15` is never met on a step of `2`. The seeded step never
goes under the engine's own floor.

The ring stores a frame of `0x2D0` hsyncs or more as the clamp `0x2BC`
(`0x800170A8`), but the step is taken off the raw time there
(`0x800170F8..0x80017104`), so a newest entry reading the clamp is a step-`4`
pass whatever the longest entry says. A scene whose every frame runs long
fills the ring with clamps, which the longest-entry rule alone reads as `3`:
`credits_edstati3_fullscreen_pcsx` and `map01_tree_revival_cutscene` hold
sixteen clamps under scratchpad step bytes `4` / `4`, and a PCSX-Redux film
from the first steps its camera mover `4` a pass. Of the library states whose
newest entry is the clamp, all but one hold step byte `4`. Field and
world-map states take the newest-entry rule (`frame_step`), and every rewind
the step scales moves with it: the tree revival's rings and mist `.926` to
`.961`, the Karisto vignette's walking cranes onto their displayed seat. A
battle state keeps the longest entry, its lag confirmed against the older
ordering table's floor or the pacer's step bytes
([a drive's frame is the one the display showed](../retail-compare.md#a-drives-frame-is-the-one-the-display-showed)).

On a field or overworld state that holds the scratchpad, the newest-entry
rule is only the fallback: the seed takes the pacer's step byte `0x1F800393`
itself (`RetailObs::seat_step`), for the headless run and for
`LEGAIA_SEAT_FRAME_STEP`, which settles the one clamped state the ring
cannot (`field_walled_collision_pin`, step byte `3`). A battle state keeps
the history's step on both sides. `conc3_ceremony_plaza`, forty-odd actors
at the Conkram ceremony, is one of the clamped rings: seated at `3`, the
ceremony record's walks and flat `35`'s `B8 23 84 0A` turn drifted apart,
and the gate stood the turn nine budget units in where retail's `+0x54`
reads four (`facing` `.962` to `1`).

**The image channel** comes from `play-window`, the real renderer, run as a
child process from a scratch directory under the report, and seeded the same
way: the lifted save is written as a scratch LGSF file whose resume point is
the state's scene, and `play-window --resume-save` lands it through the same
`BootSession::resume_save` the headless side calls. `LEGAIA_SEAT=X,Z` then
seats the player on retail's position, and `--screenshot` captures at a
fixed world tick. Live NPCs are on in both the child and the headless
session: a placement's script runs only while its actor carries the engaged
bit (`+0x10 & 0x100`, raised by a touch), so an idle resume holds the seat
instead of letting a talk body walk the player off it.

A `--scene` door entry is **not** an equivalent seed. It stages the scene
for the free-roam picker (story-twin event flags, the entry BGM pause
dropped) and runs its arrival from the picker's seat, so an entry script
moves the player or points a dialogue shot before the seat applies - a
frame whose headless camera channel is exact would score the arrival
instead of the scene.

What the seeding does **not** carry - each is an instrument limit, not an
engine verdict:

- **Script progress outside a running record.** A state inside a running
  field record is run to that record's phase
  ([mid-script states](../retail-compare.md#mid-script-states)). What the phase gate does not reach - a
  record the engine never gets to, or progress held only in actor state
  (a camera aimed by a script that has since returned) - is the entry
  prologue's, not the retail script's.
- **Actor state.** NPC positions, animation phases, open doors and live
  effects are whatever the engine's own entry produces. One exception is
  seated: a placement retail holds exactly on the decoded target of a
  partition-2 beat's cross-context `MOVE_TO` (`A3 <flat> xb zb`) aimed at
  it. A walk-on beat runs once, and a card load spawns the placement from
  its record head instead, so that tile is the beat's history
  (`retail_compare::scripted_seats`, `World::seed_placement_seat`, the image
  child's `LEGAIA_SEAT_PLACEMENTS`; position only, the heading stays the
  engine's). `kor5_post_43a_checkpoint` was played through `kor5` `P2[3]`,
  whose last `A3 0E 20 5D` stands Old Deez at `(4160, 11968)` where his head
  bytes `20 DC` spawn him at `(4160, 11904)` (`npcs` `.977` to `1`, `image`
  `.986` to `1.000`). A cross-context run-to-tile (`CC <flat> 51 xb zb`) is
  the same teleport onto the same tile decode, so its target is a beat
  literal too: `town0d` `P2[32]`, the Rim Elm revisit arrival, closes with
  `CC 36 51 60 0F 07 42`, Mei on `(12352, 1984)` facing index `7`, where her
  record `P1[21]` seats her on `(12288, 1984)` facing `0`; the heading seat
  below then turns her (`town0d_house_interior` / `town0d_house_free`:
  `npcs` `.983` to `1`, `facing` `.963` to `1`, `image` `.977` to `.993`). The
  engine reaches the seat itself (`engine-scene-host`'s
  `town0d_mei_arrival_seat_disc`). The off-map park literal is seated the same way: a
  placement retail holds on the park seat, whose flat a partition-2 beat
  parks (`A3 <flat> 7F 7F`, or the run-to-tile `CC <flat> 51 7F 7F`), is
  stood on retail's park coordinates with retail's heading, which the beat's
  last walk turned and nothing draws there
  ([the npcs channel](../retail-compare.md#the-npcs-channel)). The heading is seated also where
  the card load already parks the placement: `garmel` `P2[10]` parks Noa and
  Gala with `CC 1B 51 7F 7F 84 09` / `CC 1C 51 7F 7F 84 10` (compass index
  `4`, `0x800`), and a load past it hides them facing their spawn's `0`
  (`chapter2_garmel_pre_songi`'s flats `27` / `28`). Every later un-park in
  `garmel` is a `4C 51` seat, which writes its own heading.
  A beat's last turn is seated where the card load already stands the
  placement on retail's seat: a heading retail holds that is a compass
  literal a partition-2 beat turns that flat to (a targeted `0x38` CAM_CFG's
  `op0 & 0xF`, or a `4C 51` seat's `depth & 0xF`, through the SCUS
  `0x80073F04` table) is taken over the record's facing
  (`retail_compare::scripted_heading_seats`, `World::seed_placement_heading`,
  the image child's `LEGAIA_SEAT_HEADINGS`). `son` `P2[5]` turns Luctes
  (flat `10`) onto index `3`, `0x600`, with `B8 0A 83 12`, on the tile his
  record `P1[4]` seats him on facing index `7` (`4C 51 92 BD 07 ..`), so a
  state past the beat otherwise scores his record's `0xE00`.
  A placement standing exactly on a tile a beat walks it onto
  (`C7 <flat> xb zb mode`) takes retail's heading the same way: the walk
  turned it along the leg. `kor5` `P2[4]` walks flat `9` onto `(0x99, 0xA8)`
  and `P2[5]` re-seats it there with `A3 09 99 A8`, which does not turn it,
  so `kor5_p2_5_pre_raise` holds the walk's `0x400` where a resume of
  `P2[5]` kept the record's `0xC00` (`facing` `.947` to `1`).
  A compass leg from a beat's seat lands on a literal as well: a beat that
  seats a flat and walks it on with `B7` / `C1 <flat> b0 b1` (ops `0x37` /
  `0x41`) moves it `rate * (b1 & 0x3F)` units (`0x80` / `0x40`) along the
  axes compass index `b0 & 7` names, whatever the speed divisor
  (`retail_compare::compass_leg_delta`). `koin3` `P2[5]` seats Noa (flat
  `75`) with `CC 4B 51 30 66 ..` on `(6208, 13120)` and walks her one tile
  west with `C1 4B 02 42`; the dance lesson runs over the suspended hall, so
  `koin3_disco_king_points_box` holds her on `(6080, 13120)`, where a fresh
  entry parks her off-map. Only a placement whose record head spawns it
  parked takes a leg's landing: one the entry stands on the map walks there
  on its own (`bylon` `P2[14]`, `geremi` `P2[1]`), and a seat would cut that
  walk short. A heading that is the bearing a beat's face-at
  leg (`CC <flat> 85|8E|8F lo hi <target>`) snaps onto between the two
  standing actors is seated too (`retail_compare::face_at_heading`; the walk
  kernel calls `FUN_80019B28` at `0x80037EB4`): the same beat turns the Disco
  King toward Noa and her toward him, `0x12E` and `0x92E` (`npcs` `.917` to
  `1`, `facing` `.938` to `1`, `image` `.696` to `.821`).
  A spawn under flags a probe has since lowered is the last of these. A
  capture made by loading a state inside a scene and clearing story flags
  there keeps every placement where its spawn section stood it under the
  flags as they were, since the spawn ran once at the scene entry. The
  scenario names those flags (`spawned_under_flags`), the corpus spawns the
  scene once with them raised and once as the save holds them, and a
  placement retail holds exactly on the first run's seat and off the
  second's is stood there (`retail_compare::spawn_history_seats`, the same
  `LEGAIA_SEAT_PLACEMENTS`). `bylon_mist_gala_goes_ahead` and
  `bylon_mist_noa_vahn` were made from `bylon_field_door_hop` with `0x2A2` /
  `0x2A6` / `0x2A7` lowered: flat `65` (`P1[30]`) stands on `(15232, 13376)`,
  the `23 76 68` / `41 06 01` arm its record takes with `0x2A7` up, and a
  load with the flag down leaves it on its MAN seat `(14784, 12864)` (`npcs`
  `.975` to `1` on both).
  An entry run under a flag it lowered itself is its sibling. The seed's card
  load replays the scene's entry on the flags the state holds, after the
  entry retail ran had already changed them, so an entry that tests a flag
  and clears it takes the other arm. The scenario names those flags
  (`entered_under_flags`) and the seed's save raises them
  (`RetailObs::seed_save`). `doman`'s `P1[0]` clears `0x57F`, then raises it
  again and clears `0x58C` while the cook's dream marker `0x58C` is up
  ([inn](../../subsystems/inn.md#the-dream-hand-off)); `doman_inn_wake_hud`,
  saved after the dream returned, holds `0x57F` up and `0x58C` down, and the
  replay on those flags lowered `0x57F` (`flags` `.998` to `1`).
  A walk-on beat's draw flags are seated too: an object actor whose `+0x74`
  word carries the semi-transparency bit (field-VM `4C D6`) hands its flag
  byte to the image child (`retail_object_draw_flags`,
  `LEGAIA_SEAT_OBJECT_FLAGS`, `World::seed_object_draw_flags`).
  `chitei2_corridor_pillars_lit` stands inside the corridor `P2[0]` brackets,
  its pillars blending ABR 3 (`image` `.815` to `1.000`); its twin
  `chitei2_corridor_pillars_before` stands at the corridor's door, the pillars
  opaque.
  A placement's pitch and roll are seated the same way. The X / Z Euler
  angles `+0x24` / `+0x28` that `FUN_8001ADA4` composes with the heading are
  tweened by the placement's own motion stream (ops `0x15` / `0x16`) and by
  the field VM (`4C 43` / `4C 44`), on clocks that run through the scene's
  text boxes, which the replay pages at its own pace. The seed reads both
  words (`retail_object_tilts`), takes a word that a live ramp-pool slot
  drives back the display lag on the slot's own lerp, and the image child
  stands every placement on them over both writers' copies (`LEGAIA_SEAT_TILTS`,
  `World::seed_placement_tilt`). The party in `juui1` sways on looping
  streams that the gate meets out of phase: the replay drew Vahn rolled
  `-137` and Noa `-251` where retail held them upright, and Gala upright where
  retail's `16 00 00 3C 00` had just begun his `-20` to `0` ramp. With the
  angles seated, `juui1_vortex_tunnel` goes from `image` `.958` to `1.000`
  and `juui1_vortex_entry` from `.970` to `.981`.
  The field menu lock is the same kind of history. A record raises it with
  `2E 1B` into the scratchpad story word `_DAT_1F800394` (`0x0800_0000`),
  which the save does not hold, and the field party HUD `FUN_801D0D38` bails
  while it is up (`0x801D0D98..0x801D0DAC`). `town0e` `P2[5]`, the ending's
  epilogue, raises it at `+0x18` and never lowers it, so
  `town0e_epilogue_vahn_alone`, taken after the record retired, shows no
  readout where a card load past it does. The seed raises the bit when the
  state's word holds it (`RetailObs::menu_lock`, the image child's
  `LEGAIA_SEAT_MENU_LOCK`; `image` `.965` to `1.000`). A state whose word
  lacks it, `keikoku_chest_open` among them, keeps the engine's own HUD.
  A cutscene the scene's system loop spawned is history of the same kind.
  `town0e` `P1[0]` starts the ending's epilogue from its per-frame body:
  `75 F1 07 00` (test the one-shot latch `0x5F1`), `55 F1`, `44 2E`
  (spawn `P2[5]`) and the `21` that ends the pass, at `+0xA1..+0xA9`. The
  record holds the player (`+0x10 & 0x80000`), and the system tick
  `FUN_801DA51C` opens no new pass while it does (`0x801DA794..0x801DA7AC`),
  so retail's system context stands on `+0xAA` for the whole epilogue with
  its loop body never run. A card load over the latched `0x5F1` jumped
  straight into that body and ran it once: its face-at `CC 1E 85 00 00 F8`
  turned flat `30` to `0x87E`, and its ambient-tree arms raised
  `0x6A9..0x6AC`. When retail's system PC sits straight after such an arm
  (`5x <lo> 44 <record> 21`, `retail_compare_script::system_spawn_arm`)
  and the record it spawns is the gate's, the arm's latch is held back with
  the record's own ([`seed_latches`](#)), so the seed's
  system script spawns the record and parks where retail's does (`facing`
  `.958`..`.992` to `1` and `flags` `.997` to `1` on four epilogue
  captures). A run latch the state does not hold is dropped from that list:
  the straight-line walk passes sets on arms the record jumped over
  (`P2[5]` reaches `+0x8B` past `55 F5` at `+0x89`, the target of the
  Triangle test `42 01 0B` at `+0x81`, by `26 04 00` at `+0x86`).
  rects (`x = 576`), and that CLUT cell has no live cycler on either side.
- **Timing.** Retail's frame is one instant; the engine's is a fixed tick
  after entry. The clocks the seed holds through the warm-up, and the phases
  it takes back to the displayed frame, are on
  [timing and phase alignment](seeding-timing.md).

`--flags-first` is a diagnostic arm for the headless side: hydrate, enter
through `enter_scene_live` directly (no resume landing, no saved seat),
hydrate again. Comparing its report with the default isolates what the
landing itself contributes.

## Both halves run retail-faithful

The image child is `play-window --retail`, whose session switches end in
`WorldToggles::pin_retail` (`SessionSwitches::apply`). The headless seeds
(`run_engine_battle`, the field and menu `run_engine_with`, and the sessions
that only land the save to read the scene's arms or region table) put their
world on the same pin (`retail_compare::pin_seed_retail`) before the save is
landed. Left on the engine defaults, a seed would keep the port's tweaks and
guards on - the shiny roll's battle-entry `rand()` draw, the HP-readout and
hop-landing guards, the Fortress encounter fix, the entry pulse and the flash
slew - and on a retail state the two halves would replay different fights off
one stream: the scored channels from one realisation and the frame from
another. A resident patch keeps what its build implies
([the ratchet](../retail-compare.md#the-ratchet)): the shiny-Seru build's entry draw.
