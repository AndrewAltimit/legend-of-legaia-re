# The seeding model

Part of the [retail comparison corpus](../retail-compare.md): how a field, overworld or menu state
is put back into the engine before anything is scored.

Each state is compared in two halves. The **headless half** runs the engine without a
window and scores the state channels. The **image child** is a `play-window` process
that draws the frame for the image channel. Both start from the state's save and then
copy values that are not in the save from the state's RAM. Each copied value is called a
*seat* on these pages. Seats exist only in the harness, and play never sets one.

## Loading the save

The headless half opens the engine on the state's scene and loads the lifted save through its own
card-load path, `BootSession::resume_save`:

1. Seed the story flags. Retail's card load copies the save block over the live game-state window
   before the field init runs, so an entry script or a bind-time prologue reads the saved story.
   For example, `rikuroa`'s Genesis-tree objects start their withered morph only while flag
   `0x142` is clear.
2. Enter the scene.
3. Write party, flags, bag and gold over whatever the entry reset.
4. Put the player on retail's `(X, Z)` with the `Y` sampled from the floor
   (`SceneHost::debug_seat_standing` over `World::debug_seat_player`, the kernel behind
   `LEGAIA_SEAT`). On a field scene this is treated as an arrival by warp, so the region
   box and the windowed static-object list are centred on the new position, and the zone
   camera's arrival snap is set to run again.
5. Tick for a fixed number of ticks with no input (the *settle window*).

The image child is `play-window`, the real renderer, run from a scratch directory under the
report. The lifted save is written as a scratch LGSF file whose resume point is the state's scene,
and `play-window --resume-save` loads it through the same `BootSession::resume_save`.
`LEGAIA_SEAT=X,Z` then places the player, and `--screenshot` captures at a fixed world tick.

Live NPCs are on in both halves. A placement's script runs only while its actor has the
engaged bit (`+0x10 & 0x100`, raised by a touch), so an idle resume keeps the player's position
and no talk body walks the player away.

A `--scene` door entry is not an equivalent start. It prepares the scene for the
free-roam picker (it sets the story-dependent event flags and drops the entry BGM pause)
and runs the scene's arrival from the picker's position. An entry script then moves the
player or points a dialogue shot before the seat applies, and the frame would score the
arrival instead of the scene.

`--flags-first` is a diagnostic option for the headless half. It loads the save, enters
through `enter_scene_live` directly (without the resume step's setup or the saved
position) and loads the save again. Comparing its report with the default shows what the
resume step contributes.

### Trigger tiles

The player is placed as standing on the tile, not as crossing onto it. The walk-on
dispatcher's last-tile pair (`FUN_801D1EC4`) is set to the seat tile, because a retail
capture of a player standing on a trigger tile already has that tile in the pair.
Otherwise the tile's walk-on record would run on the first tick. In
`kor5_post_43a_checkpoint` the player stands on `P2[4]`, and its record walked the
player out of the temple.

The overworld's portals are entities and are not triggered by a walk-on record. On a
world map the seat therefore also blocks its tile until the player steps off it
(`WorldMapState::seat_hold_tile`). In a capture of a pending door the player is on a
portal that has already been triggered. Triggering it again took the player through the
door a second time during the settle window.

BGM starts are recorded by a director on the scene host's event route.

<a id="both-halves-run-retail-faithful"></a>

### Retail-faithful mode

Both halves run with the port's own changes switched off. The image child is
`play-window --retail`, whose session switches end in `WorldToggles::pin_retail`
(`SessionSwitches::apply`). The headless seeds apply the same pin
(`retail_compare::pin_seed_retail`) before the save is loaded. They are
`run_engine_battle`, the field and menu `run_engine_with`, and the sessions that load
the save only to read which script branches the scene takes, or its region table.

With the engine defaults a seed would keep the shiny roll's battle-entry `rand()` draw,
the HP-readout and hop-landing guards, the Fortress encounter fix, the entry pulse and
the flash slew. The two halves would then play different fights from one random stream,
and the scored channels and the frame would not show the same fight. A state made on a
patched build keeps what that build implies
([the ratchet](../retail-compare.md#the-ratchet)), for example the shiny-Seru build's
entry draw.

## A walking player

A state's frame is two passes older than its RAM. The player was walking when the state
was saved if `+0x14/+0x18` differs from the previous-pass pair `+0x1C/+0x20`; the follow
camera's ease uses the same test for a stationary player. In that case the frame shows
the player two steps back, under a follow camera that is two ease steps back. The image
child rewinds both (`walk_rewind`):

- The player is placed one walk step behind the previous-pass pair.
- The camera is taken back two steps of `FUN_801DB510`'s ease. The newest step goes
  against the staging target. The older one goes against the target computed at the
  previous pass's player position, if the same computation for the newest pass
  reproduces the staging pose. A mode-4 block aims from the walk-region box centre, so
  its yaw target turns as the player walks.

The constant walk step, and the use of the floor under the player as its footing, are
inferred and not measured. The headless `camera` channel still scores the computed pose
against the RAM.

The rewind also applies when the camera has stopped easing: its angles and eye are then
constant, but its focus is the player. `dohaty_field_card_walk` is an example (`-24` X a
pass, the camera on its yaw-`0` target). With the player placed where the RAM has it,
the scene is `13` px left of retail's. The state's two framebuffers and its newest
ordering table, rasterised with `ot-raster.py`, are `0`, `6` and `13` px apart, one pass
each. Taken two steps back, the state scores `.994` (from `.725`), and
`jou_field_card_walk` scores `.993` (from `.894`).

A player who stood still on the last pass (`+0x14/+0x18` equal to `+0x1C/+0x20`) is not
rewound even with the pad held, because the RAM does not say how far the pass before it
walked. There is one exception. A state saved inside the actor pass has already copied
the pair and has not yet run the player's tick, so a walking player also reads as still:

- `tower_field_walk` has `-X +Z` on the walk clip with the step deltas `_DAT_8007BDE0` /
  `E4` set, and its two framebuffers are `(5, 3)` px apart. When the player presses against
  a wall (`noaru_field_card_walk`), the pad is the same, but the deltas are zero and both
  framebuffers show one pose.
- The step of such a state comes from the controller's speed law (`mid_pass_walk_step`).
- Its camera is not rewound. The player's tick runs the follow ease first and builds the view
  last, and neither has run on that pass, so the RAM's eye draws the displayed frame (`.9656` of
  the pixels exact on eye Y `609`, `.7800` one ease step back, `.6057` two).

<a id="the-displayed-frames-sidecar"></a>

## The displayed frame's sidecar

The sections above compute the displayed frame from the RAM. Some of the words that
frame was drawn with are no longer in the RAM: the shake's jitter pair, the follow
ease's camera words, the fog walk's eased offset `_DAT_8007BCAC` and the pad
controller's stored heading. The passes between the displayed table and the save
overwrite them. A capture can record them as the passes
run and write them beside the state as `<state>.displayed.csv`. If a state has that file,
the image child uses its words. For a state without one, the values are computed back from
the RAM as described above.

The recorder is [`lib/probe/displayed.lua`](../../../scripts/pcsx-redux/lib/probe/displayed.lua),
and `LEGAIA_DISPLAYED_SIDECAR=1` turns it on for any capture script. It sets
breakpoints, so it needs PCSX-Redux's interpreter. It breaks at seven addresses in
`SCUS_942.54`:

| Event | Address | What the row holds |
|---|---|---|
| `build` | `FUN_800172C0` entry, the view build | the words it is about to read, and its caller (`0x801D185C` the player tick's build, `0x80016678` the frame driver's) |
| `build` (battle) | `FUN_80026F50` entry, the battle's view build (mode `0x15`, called from `FUN_80026CE4`, caller `0x80026DE8`) | the camera words its view matrix is built from (`0x80026F60..0x8002707C`) |
| `cell` | `LoadImage` `FUN_800583C8` called from `FUN_80019D50` (caller `0x8001A038`) | a cycled CLUT cell's upload: its rect and texels (`0x8001A004..0x8001A030`) |
| `pool` | `FUN_8003F348` entry, the pool walk | one `fogrec` row per live record of the pool `*(0x8007B7E0)`: the records from `+0xA4` at a stride of `0x18`, of the first `+2` slots, whose alive byte `+5` is up (the walk's own test, `0x8003F3A4..0x8003F3D4`) |
| `fog` | `FUN_8003F3FC` entry, the sheet step (the first record of a pass) | the offset it subtracts (`lw v0,0x994(gp)` at `0x8003F448`) |
| `flip` | `0x80017254`, the pacer's `PutDrawEnv` call (`jal 0x80058778`), just after its `PutDispEnv` at `0x80017230` (`jal 0x800589D0`) | the display moving onto the page the previous pass drew |
| `draw` | `0x80017288`, the pacer's `DrawOTag` | the pass's table is complete; this row closes the pass |
| `tint` (battle) | at the same `DrawOTag`, in mode `0x14` / `0x15` | one row a seated actor: its lanes `+0x04`, mode word `+0x08`, blend `+0x0C` and arm `+0x21C`, and its render node's colour `+0x74` and weight `+0x78` |
| `body` (battle) | beside each `tint` row | the seat's live pair `+0x34` / `+0x38`, heading `+0x46`, clip `+0x1D9` and its node's cursor `+0x68` |

Every row has pitch / yaw / roll, `H`, the eye and focus trios, the shake amplitude
`_DAT_8007B630` and pair (`*(0x801C6EA4)` `+0x18` / `+0x1C`, `FUN_801D9D30`), the eased offset,
and the player node's position, heading `+0x26` (stored by `FUN_801D01B0` at
`0x801D04C4..0x801D0548`) and clip words (`+0x5C`, `+0x62`, `+0x68`, `+0x6A`). At the frame
driver's view build the recorder also writes a `part` row for each draw-kind-4 part on the actor
lists (tick `FUN_80021DF4`, `+0x56 == 4`, not halted): its node, record `+0x48`, position, banks
`+0x24..+0x28`, scale `+0x72`, colour word `+0x74`, level `+0x78`, the shape words
`+0xB4 / +0xB6 / +0xB8 / +0xBA / +0xC8` (a ring's radii, heights and length; a sheet's size)
and mode word `+0x9E`, and for a mode-`6` part (`+0x5A == 6`) a `ppose` row with its packed
pose (the block `*(+0x4C)`, entries from `+8`). A draw-kind-5 part (`+0x56 == 5`, a
mesh named by the stager record) has an `mpart` row with the `part` row's first twelve
columns. At the same point it writes an `actor` row for
each field actor (tick `FUN_8003BC08`: the placements and the placed objects): its node, flat
index `+0x50`, flag word `+0x10`, position, angles `+0x24` / `+0x26` / `+0x28` and clip words,
as the update sweeps left them, after the walk kernel's legs, the motion streams and
the anim tick. The recorder keeps the last six passes, and a `save` row closes the
file.

The displayed pass is the one before the pass that holds the last `flip`. The frame driver
`FUN_80016444` runs the update sweeps, then its view build (`0x80016670`), then the actor draw
passes `FUN_8001D140` and the pacer, so a pass draws with the words in its `draw` row,
and its fog sheets use the offset in its `fog` row. In a capture saved while the pacer
waits on its vsync, the newest pass has run its update but not its flip. The displayed
pass is therefore two behind the RAM's, the same display lag that the RAM-based values
assume.

The displayed pass gives these seats (`RetailObs::seat_displayed_sidecar`,
`retail_compare::displayed_sidecar`):

| Seat | Replaces |
|---|---|
| `LEGAIA_SEAT=X,Z`, the player clip (`LEGAIA_SEAT_PLAYER_CLIP`, no cursor rewind, a walk clip too) | the walk rewind's step back, or the RAM's position |
| `LEGAIA_SEAT_EYE`, `LEGAIA_SEAT_ANGLES` | the walk rewind's two ease steps, or the RAM's words if the player was still on the newest pass while the camera continued to ease |
| `LEGAIA_SEAT_HEADING` | the RAM's heading |
| `LEGAIA_SEAT_FOG_OFFSET` | the RAM's offset |
| `LEGAIA_SEAT_FOG`, the pool as it was when the displayed pass's walk started (empty when there was no live record) | the RAM's records rolled back ([the fog pool](seeding-timing.md#the-fog-pool)) |
| `LEGAIA_SEAT_SPRITE_ARMS`, the parts the displayed pass drew, on its position, banks, scale, colour and level (in an older sidecar, pose entries and shape from the RAM's node) | the RAM's parts taken back the lag a vsync at a time |
| The parts' shape words and packed poses, where recorded | the RAM's words taken back along their rates, and its pose cursor rewound |
| `LEGAIA_SEAT_MESH_PARTS`, the mesh parts that the displayed pass drew (`mpart` rows), including a part halted inside the lag | the RAM's live parts taken back along their rates |
| `LEGAIA_SEAT_VRAM_RECTS`: each CLUT cell's last upload at or before the displayed pass (`LoadImage` queues behind the table drawn before it) | the RAM's reconstruction of the same rect |
| `LEGAIA_SEAT_SHOT_EYE=X,Y` (a field state with the shake live on the displayed pass) | nothing: a scripted shot draws from this eye X / Y, which includes the jitter pair |
| `LEGAIA_SEAT_WALKERS`, `LEGAIA_SEAT_PLACEMENTS`, `LEGAIA_SEAT_HEADINGS` and `LEGAIA_SEAT_OBJECT_CLIPS` from the `actor` rows of the flats that they name | the walker rewind ([ambient walkers](seeding-timing.md#ambient-walkers)), the movers' step back, the heading at the end of a scripted turn, and the clip cursor taken back by the lag |

The headless half keeps the RAM's values, so its channels still score the state as before.

Two field recaptures have the part and cell rows. `koin3_disco_king_points_box_displayed`
replays its recipe to the original's frame counter and camera, but the hall's lights
are at another phase. It scores `.9491`, and the original `.9111`. The score is the
same without its `cell` rows, so the cells computed from the RAM were already right.
Two thirds of the remaining difference is the box, which was captured in the middle of
a scroll.
`map01_tree_revival_cutscene_displayed` (`.9645`, the original `.9664`) has the
original's frame counter and camera. Its rings are at another phase, most of them at
level `0`. The score is the same without its shape and pose rows.

An `actor` row also gives the right clip when the gate's record bound a new one inside
the display lag. The RAM and a replay stopped at the gate both have the newer clip. The
clip seat does not change a clip that the engine chose, so the displayed pass's cursor
could not be applied. The flats whose displayed clip differs from the RAM's are passed
to the child as `LEGAIA_SEAT_SIDECAR_CLIPS`, and the child binds the displayed clip for
them before the cursor is
placed (`World::seed_displayed_placement_clip`, bound out of the slot's bank as a cue's re-target
is). `concnow_noa_calls_displayed` (the `concnow` party's still, one line of dialogue
later) has Noa (flat `50`) on clip `21` cursor `120` on its displayed pass and on clip
`20` a pass later. It scores `.8677` with the newer clip, `.9907` with the displayed
clip and `.8913` without the sidecar.

If a script has given the player a scene model (op `4C 50`), the seat uses that body
(`retail_player_rig`, `LEGAIA_SEAT_PLAYER_RIG`): the model from its node's `+0x64`, the
party-bank bit, and the clip override `_DAT_8007B6AC` (op `4C CE`), which makes a
party-flagged clip refer to a scene record. `urudre1` makes Vahn a child that way
(model `0x5D`, override `0x12`), and `urudre1_house_free` was saved in free roam after
the record that ran the ops. Without the seat it drew the adult body and scored
`.9941`; with it the score is `.9996`.

### Run-on recaptures

A run-on recapture continues a state without input and saves it again with its sidecar
(`autorun_field_walk_film.lua` under an empty pad schedule, `LEGAIA_SAVE_AT`). It gives
a second frame of the same scene and does not replace the original still. The pair
separates two causes: a difference that appears in both frames comes from a rule of the
engine or of the seat, and one that appears in only one belongs to that capture.
`LEGAIA_DIAG_NO_SIDECAR=1` scores a state without reading its sidecar (the "without" column).

| Recapture (60 vsyncs on) | The still it ran on from | With the sidecar | Without |
|---|---|---|---|
| `field_kor_incense_notice_retail_displayed` | `.9429` | `.9999` | `.9239` |
| `field_walled_collision_pin_displayed` | `.9725` | `.9963` | `.8771` |
| `vell_fog_field_displayed` | `.9681` | `.9997` | `.9835` |
| `koin1_field_route_walk_displayed` | `.9880` | `.9999` | `.9975` |
| `garmel_zeto_appears_taunt_displayed` | `.9802` | `.9998` | `.9998` |
| `juui1_vortex_entry_displayed` | `.9757` | `1.000` | `1.000` |
| `juui1_vortex_party_flying_displayed` | `.9810` | `.9999` | `.9999` |
| `juui1_vortex_noa_close_displayed` | `.9668` | `.9995` | `.9949` |
| `concnow_field_door_hop_settled_displayed` | `.9982` | `.9996` | `.9996` |
| `minigame_dance_retail_dancing_displayed` | `.9796` | `.9972` | `.9972` |
| `map01_field_door_hop_displayed` | `.9854` | `.9852` | `.9852` |
| `credits_rimelm_walkaway_pcsx_displayed` | `.9887` | `.9977` | `.9977` |
| `conc3_mist_night_free_displayed` | `.9893` | `.9997` | `.9997` |
| `garmel_zeto_appears_rising_displayed` | `.9804` | `1.000` | `.8753` |

The Sol Tower notice and the overworld mist match with the part and fog rows of their
sidecars, as the register's row for the notice expected. The `vell` forest matches with
its pool rows. In the taunt's still the box shows one line less than the page in the
RAM. In the run-on frame the page is complete and waiting, and that difference is gone.
The vortex frames take their mesh parts from the `mpart` rows, including a shard halted
inside the lag, and each shard is drawn on the GTE's own corners
(`FxPartModel::gte`). The dance, credits and `conc3` frames score the same with and
without their sidecars, so the differences in their stills came from how the scene is
drawn and not from the moment of the capture: the hall's
[link
runs](../../subsystems/renderer-port/link-order.md#the-minigame-venues-draw-by-run),
the golden bridge, the swapped objects. `map01`'s recapture has the same difference as
its still.

A placement that the gate's own record moved off the map inside the lag is still visible on
the screen. The replay runs the same record, so the image child puts it back on the tile,
and at the heading, that it had before (`capture seat: placement .. parked inside the
lag`): `kor5_post_436_organic`
draws Gala beside Vahn and scores `1.000` from `.992`. A player moved by a script is
taken back together with his clip (`retail_carried_player_seat`, `player_clip_seed`):
`rugi_p2_72_flyin_crossing` `.995`
from `.992`.

`tower_field_walk` (`.986`) has three mist records inside the player's box. Their ages
come out right if the box's D-pad boost (`0x8003F6D0`) is counted on two of the three
passes walked back, but the RAM keeps the held word only for the newest pass and the
one before it. With that assumption, used as a diagnostic, the still scores `.999`. The
seat keeps to the RAM's word, and the difference is recorded as
`mist-boost-held-pad-older-than-ram` in the [list of pixel reasons](../pixel-reasons.md).

<a id="a-voice-line-the-replay-outruns"></a>

#### A voice line the replay outruns

`garmel_zeto_appears_rising_displayed` needs one more seat, for the length of a voice
line. Its record starts a voice line
(`36 16 02 39 00` at `+0x43F`), waits `270` frames, and then waits on `36 FF FF 00 00`
(`+0x54D`) until the drive word `0x8007BC20` is clear, before it types its box. In
retail the line has ended by then: the box types four vsyncs after the op before it,
while the teleport column's rings are still fading behind the text. The image child
replays the record without frame costs (`LEGAIA_FIELD_FRAME_COST=0`), so it reaches
`+0x54D` only `426` vsyncs after the line started. Retail's heavier frames took longer.
The child then waits some `150` vsyncs more for the line to end, and the rings are gone
by then.

A scripted still whose state has the drive word clear passes that op
(`LEGAIA_SEAT_XA_SPENT`, `AudioState::replay_xa_spent`). The value comes from the state's own word.

A battle state takes its camera from the sidecar: the one that the displayed pass's
battle view build read (`DisplayedFrame::battle_pose`). It is passed to the image child
as `LEGAIA_SEAT_BATTLE_DRAWN_CAM` and applied at the capture, after every other seat.
If a camera word reached its tween endpoint inside the lag, the methods that compute
the displayed pose from the RAM ([the displayed frame](displayed-frame.md)) leave a few
values possible. The sidecar has the one on screen. The capture scripts that write a
battle state with its sidecar
are `autorun_cast_sequence.lua` (the inject state and every `LEGAIA_RAM_AT` state),
`autorun_battle_harvest.lua` and `autorun_battle_flow_capture.lua` (a prompt or first-menu frame
of a state run on with no input).

If a round prompt is captured while its far framing is still moving, its frame is taken
on the settle tick and not at a gate. The seat then uses the sidecar's pose together
with the menu glide's own (`LEGAIA_SEAT_MENU_GLIDE_POSE`). From the RAM only the
translation and focus of the glide can be recovered; the pitch and yaw are left to the
engine's arm. `gaza2_card_first_menu_displayed` replays the original's recipe to the
original's own frame. It has pitch `15` and yaw `4090` on its displayed
pass (the table steps them `9` and `-6` a frame) and scores `1.0000`. The original, and
the recapture without the seat, score `.9734`.

Some states are good starting points for a film but poor stills. The attack-approach
states are saved one or two
passes into the action, so the screen shows the frame before it, and the harness applies neither the
sidecar's near-camera ghost words nor that frame's camera. A few of the party's swings
have the same problem: they are saved a pass into the strike, with a ghost or a pose
one pass ahead in RAM. Such a scenario has
`film_only` with the reason: `--check-split` keeps it out of the baseline, and it runs as a still
only under an exact filter.

| Still | Without the sidecar | `_displayed` |
|---|---|---|
| `gaza2_card_pre_neo_star_slash` | `.7983` | `1.0000` |
| `cort_evolved_card_pre_doomsday` | `.9398` | `1.0000` |

Both recaptures replay the original's recipe to the same frame counter and camera words. On
`gaza2_card_pre_neo_star_slash_displayed` the displayed pass's focus z is `437`, the
value that the diagnostic sweep had found. The value computed from the RAM was a step
short. The recapture scores `.8029` without the seat. The Doomsday recapture's screen
is identical to the original's.

The evolved Cort's first prompt was one red step too low along the backdrop's streaks,
on both the original and the recapture. The camera was not the cause. When the prompt
opens, the arrival's backdrop weight is still falling: the depth-cue pass takes `step
<< 6` off the pair's `+0x78` on every pass while the latch is clear
(`0x800506C4..0x80050714`). The frame on screen therefore drew the weight of two passes
earlier, `3648`, and the RAM has `3264`. The replay's gate on the arrival column had
`3456`.
The falling weight is now copied for a round prompt as it is for an action
(`RetailBattle::displayed_backdrop_cue`), and both stills score `1.0000` (the original
from
`.9946`). Grade `disassembly` + `capture`.

A still of a PCSX-Redux state is drawn with that core's share of a frame for clip polls
(`LEGAIA_SEAT_RECOMPILER`). A film names its core from its own log.

A harvest recipe does not replay to its original's frame. The run walks, fights and
picks on the emulator's own timing, and the recorder needs the interpreter, whose
pacing differs from the recompiler that the harvests ran on. The recaptures are
therefore frames of the same shots from other fights, and they are kept beside the
originals. On most of them the camera computed from the RAM is already right. The
Kabuki Rat's TR z is `4912`, three short of the endpoint in the RAM. This cannot be
found from the RAM, and only the sidecar gives it:

| Recapture | With the seat | Without |
|---|---|---|
| `battle_retona_hells_rat_strike_displayed` | `.9998` | `.9998` |
| `battle_map02_high_gomboo_strike_displayed` | `.9998` | `.9998` |
| `battle_jou_mad_golem_forced_earthcrush_mid_cast_displayed` | `1.0000` | `1.0000` |
| `battle_geremi_kabuki_rat_strike_displayed` | `.9997` | `.9314` |
| `cort_evolved_ultra_charge_displayed` | `.9999` | `.9999` |

A battle state saved a pass or two into an approach shows the frame before it: the camera has
stepped, the near-camera ghost bits have been derived again and the attacker has moved, turned and
often changed clip. The RAM's position rings do not show which of those the screen
drew. The sidecar does. Three seats read it on the image child's frame, after every
seat taken from RAM:
the camera (`LEGAIA_SEAT_BATTLE_DRAWN_CAM`), the bodies' positions, headings, clips and cursors
(`LEGAIA_SEAT_BATTLE_DRAWN_BODIES`, `body` rows) and the ghosted seats
(`LEGAIA_SEAT_BATTLE_DRAWN_GHOSTS`, the `tint` rows whose mode word has `0x83000000`). A
sidecar without `body` rows keeps the RAM's walk-back for the bodies.
If the replay's lead-in killed a monster that is alive in the state, the body seat first revives it.

A battle sidecar also has each seat's tint words for every pass (`tint` rows). The tint pass
`FUN_8004A908` gives a non-zero blend `+0x0C` to the node's weight in place of the distance fade
(`0x8004AA04`), and the decay arm of `FUN_80050120` drains the blend `0x20` a vsync, so
the RAM does not show a flash that ended inside the display lag: the frame on screen
drew the body with the last of the blend, and the state has `0`. For a seat in the
decay arm the image child's
blend seat takes the displayed pass's row in place of the RAM's reading (`LEGAIA_SEAT_TINT_BLENDS`,
[where the combatants stand](battle-standing.md#where-the-combatants-stand)).
`battle_stone_gizam_v2_strike_displayed` is the original's strike replayed from the state before
it in the same harvest, to the same vsync: Gizam's blend reads `352`, `256`, `160`, `64` on its
last passes and `0` from the RAM's pass on. The displayed pass drew `64`. The recapture
scores `.9999` with the rows and `.9272` with every blend set to `0`; the original has
no rows and stays at `.9651`. Grade `disassembly` + `capture`.
`battle_deroa_spoon_v2_strike_displayed`, the Spoon's
strike replayed from the Hyper Heal state before it, has `320`, `224`, `128`, `32` and
then `0`. It scores `.9998` with the rows and `.9797` with the blends set to `0`, the
same as its original.

Three more strikes recaptured the same way score `.9999` with the seat:
`battle_map02_death_wings_strike_displayed` (TR z `4889` on its displayed pass, mid-walk),
`battle_retona_songi_strike_displayed` and `battle_garmel_vera_v2_strike_displayed`.

Two party strikes were recaptured from the party-arts harvest. The original runs' art lists are
not in their scenarios, but each state has them: a seat's queue `+0x1DF` keeps its arrows
(`0x0C` Left, `0x0D` Right, `0x0E` Down, `0x0F` Up) until the art starts; the last
arrow is then replaced by the starter (`0x19`, or `0x1A` for a Hyper Art) and the art's
id. Read this way, the lists are `124,221;434,221;341,221` for the Lizard Tail run and
`124;232;221` for the Thunder
Punch run, and each replay enters the same queues. `battle_garmel_party_noa_lizard_tail_mid_displayed`
scores `.9996` (the original `.9795`) and `battle_garmel_party_gala_thunder_punch_open_displayed`
`.9992` (the original `.9617`), with or without the camera seat. On these frames the
camera computed from the RAM is already right. The originals score lower because of the
eye word, which their own captures do not have.

The Ultra Charge recapture's green backdrop band is `POLY_GT4`s (`0x3C`) on CLUT `0x77C2`, the
cell `(32, 479, 16, 1)` the evolved Cort's cycler rewrites every pass (`FUN_80019D50`).
Its sidecar's `cell` row for the displayed pass is identical to the row that the image
child's cycler writes at hue and value adds `132`, the cycler's adds taken back two
passes at step `4` ([the CLUT-cell cyclers](seeding-timing.md#clut-cell-cyclers)).
Taken back at step `3` (`140`), the band draws a
red step darker and a green step brighter on about ten thousand pixels (`.8923`).

A capture replayed from the same recipe can end on the same pass as the original state.
Its sidecar then has the values that the diagnostic sweeps had found as the best fit.
The
`concnow` door hop's displayed fog walk read `157`, the sweep's peak, where the RAM has `163`;
the `urudre2` floor's displayed eye is `(-1258, 3522)` with pair `(5, -9)`, the sweep's
peak. Each such recapture has the label of the still that it repeats plus `_displayed`,
and replaces it in the stills. The original's scenario names its recapture in
`superseded_by`: it stays in the manifest as
a staging source and a film's start, leaves the baseline (`retail-compare.py --check-split` holds
both halves), and runs only when a filter names it exactly (`--filter =label`).

| Still | Without the sidecar | `_displayed` |
|---|---|---|
| `kor3_field_route_walk` | `.8490` | `.9994` |
| `kor_field_route_walk` | `.8651` | `.9999` |
| `concnow_field_door_hop` | `.7968` | `.9963` |
| `urudre2_dark_floor` | `.4237` | `.9998` |
| `conc3_ceremony_mist_pillar` | `.5070` | `.9422` |
| `conc3_ceremony_mist_monsters` | `.3508` | `.8815` |
| `credits_eddoman_fullscreen_pcsx` | `.9581` | `.9841` |

The `kor`, `kor3` and `conc3` replays are the same walks and shots at other passes,
because a route walk plans its path again and the ceremony replay runs on its own
clock. The `urudre2` figure
also takes the [empty pool's seat](seeding-timing.md#the-fog-pool), whose gate is up over no live
record. The `eddoman` credits replay from the first credits shot ends at the original's
own moment: every actor node's id, position, clip and cursor match. Its tube part
pulses its level
`+0x78` every pass (`4096`, `2048`, `0`, `1364`, `2728` in the sidecar's last part
rows), so with the RAM's `0` it was drawn at full strength, while the displayed pass
drew `2728`.

The parts account for most of the remaining difference. With the displayed pass's parts,
the `kor` walk's Sol Tower mist goes from `.9618` to `.9999` and the Conkram pillar's
steam from `.7514` to `.9422`. The value computed from the RAM moves a part back a vsync
at a time, but the part moves a pass at a time. The fog pool needed no correction: on
`conc3_ceremony_mist_monsters_displayed` the displayed pass's walk started from the same
records that are rebuilt from the RAM, and the still scores `.8815` either way. The
camera comes from the frame's own view build. With the player tick's build (the pair
before the mover's draw) the score is `.2608`.

The rest of the difference in the two `conc3` stills came from three placements that the
sidecar did not record:

- The Mist rings over the plaza basin are placed objects whose motion streams turn them
  with op `0x04`. The engine left a placed object's heading at its bind angle, and the
  walker seat used the RAM's newest heading. Two changes corrected this: the ring now
  turns
  ([motion VM](../../subsystems/motion-vm.md#placed-objects-turn-on-their-streams)), and
  its seat is replayed back to the displayed pass
  ([ambient walkers](seeding-timing.md#ambient-walkers)). The monsters still goes from
  `.8815` to `.9054` and the pillar from `.9422` to `.9617`.
- The soldier in front of the monsters camera (flat `61`) finishes a face-at turn of the
  gate's own record during the display lag. His final heading is newer than the frame,
  so the image child draws the replay's own turn
  ([mid-script states](mid-script.md#walks-and-turns)), which takes the still from
  `.9054` to `.9263`. The still was then recaptured from the same recipe with `actor`
  rows, and its scenario now names the new state. The recapture shows the same moment:
  its VRAM is byte-identical to the earlier state's, as are the camera words and every
  actor node; the RAM differs in the sound driver's voice state, the stack and a few
  ordering-table links. The rows give the soldier `2289` and clip cursor `192` on the
  displayed pass, where the RAM has `2350` and `24` (the clip restarted on the pass
  after). The still then scores `.9622`, and `18` of the pixels that still differ are on
  the soldier. The rows also have the Mist ring at `2388`, the value that the walker
  rewind gives.

  `conc3_ceremony_mist_pillar_displayed` was recaptured the same way and also shows the
  same moment. VRAM is byte-identical, and the camera words and actor nodes are
  identical; the RAM differs in the sound driver's state, a few ordering-table links and
  the frame-time words `0x8007B6C0` / `0x8007B6C4`, `745` hblanks against `744`. Its
  scenario names the new state; it scores `.9860` either way.
- The figure in the pillar's basin (flat `64`) fades out of a white cue on a `4C 81`
  tween. With the tween's displayed level
  ([placement tints](seeding-timing.md#placement-tints)), the pillar goes from `.9617`
  to `.9860`.

## Camera block

The arrival snap computes the camera from the state's own camera parameter block
(`0x8007B607..0x8007B627`, `ZoneFollow::arm_arrival_over`; `play-window` takes it as
`LEGAIA_SEAT_CAMERA_BLOCK`) and does not look the tile up again. The block contains the
camera-region record that a script or a walk-on loader last installed, which depends on
where the player has walked. The computation, the edge clamp and the ease are the
engine's.

For example, `kor5`'s `P2[0]` / `P2[1]` are one-op loaders on the walk-on band at tile X
`28` / `26`. The room's camera (pitch `700`, `H` `400` against the lookup's `340` /
`448`) comes from the band that the player last crossed.

The block is used for the snap only if retail's camera pose was computed from it. That
is true if a staging descriptor (`0x801F3580`, the follow ease's, or `0x801C6EA8`, op
`0x45` APPLY's) has the block's `H`. A loader that runs after the last camera update
leaves the live camera on the previous block until the player moves. In that case the
snap computes the pose from the tile lookup and leaves the state's block loaded for the
next update (`ZoneFollow::seat_block_after_snap`), as in retail.

`kor5_field_card_boot` is such a case. It arrives on `P2[0]`'s tile, so its block
already reads `700` while the camera still shows the `340` shot. There `kor5` `P2[3]`
returns the camera to the field with `45 C0 50 00` at `+0x13DB`, and its glide runs to
the band's `700` / `0` / `400` pose and not back to the `340` shot.

## Frame step

The seed also takes the frame step that retail was running at (`RetailObs::frame_step`,
rebuilt from the frame-time ring at `0x80084098`, as the display lag is;
`World::seed_frame_step`, `LEGAIA_SEAT_FRAME_STEP` for the image child). Retail measures
its step. `FUN_80016B6C` takes the longest of its last sixteen frame times and raises it
to the floor `0x8007B9D8`, so a scene with a floor of `2` runs at `3` wherever a frame
costs more than two fields. This happens in many field captures (`koin1`, `koin3`,
`kor5`, `teien`, `jouine`, the overworld). The engine runs on a fixed tick and would
stay at the floor.

The step decides which sums a script's `0x4A` wait can have
([cutscene](../../subsystems/cutscene/record-pacing.md)). With a step of `2`, a wait can
never sum to exactly `15`, so a phase gate on that value is never met. The seeded step
is never below the engine's own floor.

### Which value is used

| State | Step |
|---|---|
| Field or overworld state that includes the scratchpad | the pacer's step byte `0x1F800393` (`RetailObs::seat_step`), for both halves |
| Field or overworld state without it | the ring's newest entry (`frame_step`) |
| Battle | the ring's longest entry, its lag confirmed against the older ordering table's floor or the pacer's step bytes ([a drive's frame](displayed-frame.md)) |

The newest entry needs a rule for long frames. The ring stores a frame of `0x2D0` hsyncs
or more as the clamp `0x2BC` (`0x800170A8`), but the step is taken from the raw time
(`0x800170F8..0x80017104`). If the newest entry is the clamp, the pass therefore ran at
step `4`, regardless of the longest entry. The longest-entry rule alone would give `3`
for a ring full of clamps.

- `credits_edstati3_fullscreen_pcsx` and `map01_tree_revival_cutscene` have sixteen
  clamps and scratchpad step bytes `4` / `4`, and a PCSX-Redux film from the first steps
  its camera mover `4` a pass. Every value that is taken back by the step uses this. The
  tree revival's rings and mist, and the Karisto vignette's walking cranes, then match
  the displayed frame.
- Of the library states whose newest entry is the clamp, all but one have step byte `4`.
  The exception is `field_walled_collision_pin` (step byte `3`), for which only the step
  byte gives the right value.
- `conc3_ceremony_plaza`, with forty-odd actors at the Conkram ceremony, has one of the
  clamped rings. When it was seeded at `3`, the ceremony record's walks and flat `35`'s
  `B8 23 84 0A` turn drifted apart, and at the gate the turn was nine budget units in,
  where retail's `+0x54` reads four.

<a id="actor-state"></a>

## State from earlier play

The save does not record what has happened since the player entered the scene. NPC
positions, animation phases, open doors and live effects come from the engine's own
entry. A difference there is a limit of the comparison and says nothing about the
engine. Three kinds of state are handled:

- **A running field record.** The state is run to that record's phase
  ([mid-script states](mid-script.md)). The phase gate does not cover a record that the
  engine never reaches, or progress that is only in actor state, such as a camera aimed
  by a script that has since returned.
- **Clocks and phases.** See [timing and phase alignment](seeding-timing.md).
- **Results of a script that ran once**, described below. Each is copied only if the state
  and the value in the script agree.

### Placement positions

A walk-on cutscene (a partition-2 record that the player starts by stepping on a tile)
runs once, but a card load spawns its placements from their record heads. If a placement
in retail is exactly at a target that the cutscene writes, it is therefore put there
(`retail_compare::scripted_seats`, `World::seed_placement_seat`, the image child's
`LEGAIA_SEAT_PLACEMENTS`).

| Op in the cutscene | What is copied | Example |
|---|---|---|
| `A3 <flat> xb zb` (cross-context `MOVE_TO`) | position; the heading stays the engine's | `kor5_post_43a_checkpoint` was played through `kor5` `P2[3]`, whose last `A3 0E 20 5D` puts Old Deez at `(4160, 11968)`; his head bytes `20 DC` spawn him at `(4160, 11904)` |
| `CC <flat> 51 xb zb` (run-to-tile) | position, same tile decode | `town0d` `P2[32]`, the Rim Elm revisit arrival, closes with `CC 36 51 60 0F 07 42`: Mei on `(12352, 1984)` facing index `7`, where her record `P1[21]` puts her on `(12288, 1984)` facing `0` |
| `A3 <flat> 7F 7F` or `CC <flat> 51 7F 7F` (off-map park) | park coordinates and heading; the cutscene's last walk turned it, and nothing is drawn there ([the npcs channel](channels.md#the-npcs-channel)) | `garmel` `P2[10]` parks Noa and Gala with `CC 1B 51 7F 7F 84 09` / `CC 1C 51 7F 7F 84 10` (compass index `4`, `0x800`) |
| a seat, then `B7` / `C1 <flat> b0 b1` (ops `0x37` / `0x41`, a compass leg) | the end point: `rate * (b1 & 0x3F)` units (`0x80` / `0x40`) along the axes of compass index `b0 & 7`, independent of the speed divisor (`retail_compare::compass_leg_delta`) | `koin3` `P2[5]` puts Noa (flat `75`) on `(6208, 13120)` with `CC 4B 51 30 66 ..` and walks her one tile west with `C1 4B 02 42`; `koin3_disco_king_points_box` has her at `(6080, 13120)`, and a fresh entry parks her off-map |

Notes:

- With Mei's position and heading, `town0d_house_interior` / `town0d_house_free` read `1.000` on
  `npcs`, `facing` and `image`. The engine also reaches that position itself
  (`engine-scene-host`'s `town0d_mei_arrival_seat_disc`).
- A load past `garmel`'s cutscene hides the two party members but leaves them facing
  their spawn's `0` (`chapter2_garmel_pre_songi`'s flats `27` / `28`). Every later op in
  `garmel` that brings them back onto the map is a `4C 51` seat, which writes its own
  heading.
- A parked placement whose own record puts it nowhere has no position in the port. The
  seat then copies its heading alone, and cancels the turn that its record started on
  the load. `urudre1`'s elder (flat `35`) leaves `P2[0]` on `C7 23 61 0A 33` facing
  `1024` and is parked there, while a load past that point ends his record's `38 84 05`
  on `2048`. With the seat, `urudre1_p2_1`'s cast is off retail's heading on `2` rows,
  where it was off on `6`.
- The dance lesson runs while the hall is suspended, so Noa stays where the leg ended.
  The end point of a leg is copied only for a placement that its record head spawns off
  the map. One that the entry puts on the map walks there on its own (`bylon` `P2[14]`,
  `geremi` `P2[1]`), and copying the position would cut that walk short.

### Placement headings

The last turn of such a cutscene is copied if the card load already puts the placement
on retail's position (`retail_compare::scripted_heading_seats`,
`World::seed_placement_heading`, the image child's `LEGAIA_SEAT_HEADINGS`):

- **A compass literal**, which replaces the record's facing: a targeted `0x38` CAM_CFG's
  `op0 & 0xF`, or a `4C 51` seat's `depth & 0xF`, through the SCUS `0x80073F04` table.
  `son` `P2[5]` turns Luctes (flat `10`) onto index `3`, `0x600`, with `B8 0A 83 12`. On
  the same tile his record `P1[4]` puts him facing index `7` (`4C 51 92 BD 07 ..`), so
  without the copy a state past the cutscene would be scored with his record's `0xE00`.
- **A walk onto a tile** (`C7 <flat> xb zb mode`), which turns the placement along the
  leg. `kor5` `P2[4]` walks flat `9` onto `(0x99, 0xA8)`, and `P2[5]` puts it there
  again with `A3 09 99 A8`, which does not turn it. `kor5_p2_5_pre_raise` therefore has
  the walk's `0x400`, where a resume of `P2[5]` kept the record's `0xC00`.
- **A face-at leg** (`CC <flat> 85|8E|8F lo hi <target>`), which turns the placement at
  once to the bearing between two standing actors (`retail_compare::face_at_heading`;
  the walk kernel calls `FUN_80019B28` at `0x80037EB4`). `koin3` `P2[5]` turns the Disco
  King toward Noa and her toward him, `0x12E` and `0x92E`.

When a script gate replays a record, the replay performs that record's own face-at legs.
If the gate is taken back by the display lag, the child does not seat such a turn
([mid-script states](mid-script.md#walks-and-turns)).

### Placements under changed flags

Two scenario fields describe a scene entry that ran with other story flags than those in
the save:

- **`spawned_under_flags`**: a capture made by loading a state inside a scene and
  clearing story flags there. Every placement stays where it spawned under the old
  flags, because the spawn ran once at the scene entry. The corpus spawns the scene once
  with these flags set and once with the save's flags. A placement that is exactly at
  the first run's position in retail, and not at the second's, is put there
  (`retail_compare::spawn_history_seats`, the same `LEGAIA_SEAT_PLACEMENTS`).
  `bylon_mist_gala_goes_ahead` and `bylon_mist_noa_vahn` were made from
  `bylon_field_door_hop` with `0x2A2` / `0x2A6` / `0x2A7` lowered. Flat `65` (`P1[30]`)
  is on `(15232, 13376)`, from the `23 76 68` / `41 06 01` branch that its record takes
  with `0x2A7` set; a load with the flag clear leaves it on its MAN position
  `(14784, 12864)`.
- **`entered_under_flags`**: an entry that tests a flag and clears it. The card load
  replays the entry on the changed flags, so it takes the other branch. The seed's save
  raises these flags (`RetailObs::seed_save`). `doman`'s `P1[0]` clears `0x57F`; then,
  while the cook's dream marker `0x58C` is set, it raises `0x57F` again and clears
  `0x58C` ([inn](../../subsystems/inn.md#the-dream-hand-off)). `doman_inn_wake_hud`,
  saved after the dream returned, has `0x57F` set and `0x58C` clear, and the replay on
  those flags lowered `0x57F`.

### Tilts and draw flags

- **Draw flags.** An object actor whose `+0x74` word has the semi-transparency bit
  (field-VM `4C D6`) passes its flag byte to the image child
  (`retail_object_draw_flags`, `LEGAIA_SEAT_OBJECT_FLAGS`,
  `World::seed_object_draw_flags`). `chitei2_corridor_pillars_lit` was saved inside the
  stretch of corridor that `P2[0]` covers, with its pillars blending ABR 3;
  `chitei2_corridor_pillars_before` was saved at the corridor's door, with opaque
  pillars.
- **Pitch and roll.** The X / Z Euler angles `+0x24` / `+0x28`, which `FUN_8001ADA4`
  composes with the heading, are tweened by the placement's own motion stream (ops
  `0x15` / `0x16`) and by the field VM (`4C 43` / `4C 44`). They keep running during the
  scene's text boxes, which the replay pages at another speed. The seed reads both words
  (`retail_object_tilts`). A word that is controlled by a live ramp-pool slot is taken
  back by the display lag along the slot's own lerp. The image child writes the words
  over both writers' copies (`LEGAIA_SEAT_TILTS`, `World::seed_placement_tilt`). The
  party in `juui1` sways on looping streams, whose phase at the gate differs from
  retail's. The replay drew Vahn rolled `-137` and Noa `-251` where they are upright in
  retail, and Gala upright where retail's `16 00 00 3C 00` had just begun his `-20` to
  `0` ramp.

### Field menu lock

A record sets the lock with `2E 1B` in the scratchpad story word `_DAT_1F800394`
(`0x0800_0000`), which is not in the save. The field party HUD `FUN_801D0D38` draws
nothing while it is set (`0x801D0D98..0x801D0DAC`). `town0e` `P2[5]`, the ending's
epilogue, sets it at `+0x18` and never clears it. `town0e_epilogue_vahn_alone`, taken
after the record ended, therefore shows no readout, while a card load past it does. The
seed sets the bit if it is set in the state's word (`RetailObs::menu_lock`, the image
child's `LEGAIA_SEAT_MENU_LOCK`). A state whose word lacks it, such as
`keikoku_chest_open`, keeps the engine's own HUD.

### Readout and banner at the display's age

The frame on screen is older than RAM, so a panel that appears or disappears between the
two is set to its state on the displayed frame. The field readout's idle countdown can
read `0` while the frame shown has no readout yet. In that case the table that the CPU
is building contains the readout's `LV` chip and the table before it does not
(`readout_rose_since_display`, `town0b_room_32_83`). A text banner's timer can be past
its length while the banner is still shown, so the seed keeps the banner if the timer
taken back by the display lag is inside the length (`kor3_room_107_9`'s `Elevator 4F`,
at `121` of `120`).

### Cutscenes spawned by the system loop

A cutscene that the scene's system loop spawned can stop the system script. `town0e`
`P1[0]` starts the epilogue from its per-frame body, at `+0xA1..+0xA9`: `75 F1 07 00`
(test the one-shot latch `0x5F1`), `55 F1`, `44 2E` (spawn `P2[5]`) and the `21` that
ends the pass. The record controls the player (`+0x10 & 0x80000`), and the system tick
`FUN_801DA51C` opens no new pass while it does (`0x801DA794..0x801DA7AC`). Retail's
system context therefore stays on `+0xAA` for the whole epilogue, and its loop body
never runs.

A card load with `0x5F1` already set jumped straight into that body and ran it once: its
face-at `CC 1E 85 00 00 F8` turned flat `30` to `0x87E`, and its ambient-tree branches
raised `0x6A9..0x6AC`. The seed avoids this as follows. Retail's system PC may be
straight after such a spawn branch (`5x <lo> 44 <record> 21`,
`retail_compare_script::system_spawn_arm`), and the record that the branch spawns may be
the gate's. If both hold, the branch's latch is left out of the loaded save together
with the record's own (`seed_latches`). The seed's system script then spawns the record
and waits where retail's does. This raised `facing` from `.958`..`.992` to `1` and
`flags` from `.997` to `1` on four epilogue captures.

A latch that is not set in the state is removed from the list, because the straight-line
walk also passes sets on branches that the record jumped over. For example, the
Triangle test `42 01 0B 05 00` at `P2[5]` `+0x81` branches to `+0x89`, where `55 F5` sets a
latch. A record whose test fails runs on to `26 04 00` at `+0x86`, which jumps to `+0x8B`,
past that set.
