# Field locomotion: smooth field actors and action movement

Part of [field locomotion](../field-locomotion.md): the two port enhancements to field movement.

## Smooth field actors (enhancement)

Not retail. Retail runs every field script context, every NPC walk leg and the actor pool's anim tick once a game frame, from the actor-list walk (`FUN_8002519C` -> `FUN_8003BC08`), and the frame then waits out its step of `2` to `4` vsyncs (`FUN_80016B6C`). A scripted walker therefore moves a whole step on the vsync a frame opens and stands on the vsyncs between, and its walk clip steps on the same clock.

A PCSX-Redux film of `izumi_hunters_field` (`scripts/pcsx-redux/autorun_field_leg_timing.lua`, frame step `2`) has each hunter advance `4` units on every second vsync, hold on the one between, and turn a quarter turn in one frame. The engine's `izumi` first-visit choreography runs at steps `3` and `4` under the derived frame cost, so its walkers step `12` or `16` units at 15 to 20 updates a second.

`WorldToggles::smooth_actors` (default on, off under `pin_retail` and `--retail`) draws them one game frame behind instead, the trade the smooth battle camera makes for battle bodies ([battle camera](../battle-stage-camera/camera-shake-smooth.md#the-smooth-battle-camera-enhancement)). `World::observe_field_present` runs at the end of every `World::tick` and keeps the bodies the last game frame closed on beside the live ones: each active actor's root and heading (`render_26`) and its `pose_frame`, and each placed NPC's position, render height and heading. The draw accessors step from the one to the other by the share of the current frame's vsyncs already shown:

- `World::field_draw_root` - an actor's drawn position and heading (both hosts' player matrix, the page's dynamic actors);
- `World::field_npc_drawn_pose` - `field_npc_draw_pose` with the drawn position and yaw (both hosts' NPC pass);
- `World::field_draw_pose_frame` - the player's drawn pose, part by part (both hosts' posed player mesh);
- `World::field_drop_shadows` lays each blob under the drawn body.

The field camera's stepped moves draw on the same phase ([cutscene](../cutscene/timeline-model.md#the-smooth-camera-enhancement)), and a follow focus pinned onto the player (`Camera::focus_pinned_live`) takes the drawn player's carry (`DrawLead::actors`), so a player a record walks under the follow camera holds its screen point.

A body draws live, not behind, when it is placed rather than moved (a step of `512` units or more in a frame, a turn of `1536` or more, a body that appears, leaves the off-map hide box or changes scene) and when it moved on a vsync between two game frames - the player under the smooth walk, which already moves every vsync - for that frame and the next. A pose part that jumps `512` units or turns `1024` lands at once. A height step of `256` or more lands at once while the ground position still steps: the opening's (`opdeene`) walkers change floor tier by `443` units in one frame of a `12`-unit walk, and drawn over the frame they rose through the floor.

Precise movement pays whole steps out of a remainder (`precise_move_carry`), so a shallow angle or a slide along a wall skips some vsyncs. The player counts as moving on those too (`FieldLocomotion::precise_walk_at`); read as standing, he drew a frame behind for two vsyncs and then jumped.

A scripted camera glide draws a vsync ahead (the pose the next frame stores) while the bodies draw a frame behind. Over the opening's glide vsyncs `smooth_actor_motion_disc.rs` projects every body through the frame's camera: the change of a body's one-vsync screen step averages `1.69` px stored and under `0.1` px drawn, and the drawn point sits about a pixel off the stored one on average. The two phases do not fight on screen; the largest offsets are a body's own height steps close to the lens.

Presentation-only: the simulation, the frame-cost census, collision, the interact probes and every `rand` draw read the actor records and `World::npcs`. `smooth_actor_motion_disc.rs` runs the `izumi` intro with the toggle on and off on one pad schedule and holds the actors, the NPC positions and headings, the camera globals, the field PC and the random stream equal on every vsync; over its walking body-vsyncs the stored walkers hold on about seven in ten and the drawn ones on almost none, the largest one-vsync drawn step a quarter of the stored one.

Every NPC's clip is drawn behind on the same phase, a walker's and a standing NPC's idle loop alike. Retail's anim tick (`FUN_800204F8`) moves a world-owned clip cursor (`World::npcs.clip_cursors`, the actor's `+0x68`) by the rate times the frame step once a game frame, so at step `4` a template-rate clip jumps two keyframes a frame.

`World::field_npc_drawn_clip_cursor` steps the cursor back toward the frame before the way the clip runs (forward, or back under the reverse bit `0x80`, across the loop's wrap) on the quarter-frame grid (a template-rate clip moves `8` a vsync, a half-rate one `4`), and both hosts pose it through the frame blender at that sub-frame whatever the record's gate (`FieldClipPlayer::drawn_pose`, keyed by `drawn_pose_key`, which keys a whole frame as the playhead does). A held clip, a re-bound one and a step past half the clip draw the playhead.

Each in-between pose is one more posed mesh in the native window's memo. Its key (`field_anim::NpcPoseKey`) holds the slot, the clip (`FieldClipPlayer::clip_id`, a hash of the decoded frames), the pose key and the look bits (`ActorLook::pose_key_bits`) as separate fields. Without the clip in the key a re-target had to drop the slot's memo, since the incoming clip reuses the same low keys, so a town's wanderers, which switch between idle and walk all the time, re-skinned every pose on every visit; with it the memo fills once per clip. `town01` levels off near 2,400 meshes; past 4,096 (`NPC_POSE_CACHE_CAP`) the window drops the clips no slot is showing, then every pose but the ones on screen, so a head a script turns through many look angles cannot grow it without end.

With the clip keyed, the `town01` walk bench (`cost-ratchet.py`) stays within its count with every clip drawn in between. OR-ing the look bits into the pose key also let a held last frame's bit `1 << 20` land on the look's Z-angle field, so two poses could share a mesh; the page already exports the two halves apart. Over the `izumi` intro's walking NPC clip-vsyncs the stored cursor holds on about seven in ten and the drawn one on almost none; over `town01`'s free-roam wanderers on half, and the drawn one on none.

Two draws never carry a body back. A body a script shows and seats in one
frame draws at its seat (`Snap::player_hidden`, and an NPC at render scale `0`):
it stood hidden before, and carried from there it appeared for a frame. And a
clip cursor never draws past the live one: a clip played once rests a sixteenth
short of its length, and rounded up to the length it wrapped to its first pose.

## Action movement (enhancement)

Not retail. `WorldToggles::action_movement` (default off, off under `pin_retail` and `--retail`) swaps the walk controller and its settle for a platformer-style body: momentum, a sprint, a jump with a double jump, a dash, air control, coyote time and jump buffering, with gravity onto the scene's floor levels. It exists for the expansion modes that want a faster, more responsive player (prop hunt, racing, co-op roaming) and as a play enhancement. Off, `World::step_field_locomotion` and `World::step_field_vertical` run exactly the retail-shaped code ([per-frame flow](per-frame-flow.md), [settle and hop](settle-hop.md)); `field_action_movement.rs` pins a digest of the walk over a scripted pad stream, the action buttons included, with and without the vertical settle.

<a id="where-it-takes-over"></a>

### Scope

The switch is read **after** every gate the walk has: an input-owning dialogue, the tile board, a committed battle, a script context engaging the player, the movement-disabled bit `+0x10 & 0x80000` and the kind-0 warp's pad hold. A frame any of them refuses is a frame the action model does not run either. It also stands aside while something scripted owns the player's height (a scripted arc, a ledge hop in flight, the `+0x8E` mirror), off `SceneMode::Field`, and on the kingdom world maps (`_DAT_8007B6A8` set), whose walk is the world-map controller's.

A frame the model drives owns all three coordinates and the facing; the settle that follows runs only its clip tail, so no glide and no ledge hop start. A frame it does not drive sets an airborne body down on the floor under it, so a lock that lands mid-jump leaves no one hanging. The walk's side effects are kept: the direction mask (the stick's world direction, so pushing into a door posts its touch even when the door refuses the step), the step-delta pair, the walk-regen fill on grounded travel, the walk-touch and ambient-touch posts, and a clip base for the settle tail's pick.

### Controls

| Button | Field use without the model | Under the model |
|---|---|---|
| D-pad / left stick | walk | steer, camera-relative at full angular resolution (the stick's own angle and length) |
| Square (`ACTION_JUMP_BUTTON`) | the port's alternate run button | jump; again in the air for the double jump; let go early for a lower jump |
| R2 (`ACTION_DASH_BUTTON`) | nothing | dash along the stick, or the facing with the stick at rest |
| Cross / R1 | run (Cross also talks) | sprint, inverting the Field Move option as the run does; Cross still talks |
| Circle / L2, Triangle | cancel, menu | unchanged |

### The kernel

`legaia_engine_field::action_movement` is `World`-free. `ActionBody::step` takes an `ActionParams`, one frame's `ActionInput` and an `ActionTerrain`, which `engine-core` implements over the same probes the walk uses: one axis of `advance_with_collision` at a one-unit stride (the leading-edge footprint or the centre test, then the prop and NPC body probes, a touched prop latched as it is there) and the `FUN_80019278` floor sample. Positions and velocities are integers in 256ths of a world unit, and directions come off the retail sine table, so one input stream gives one trajectory on every host.

Before it steps, the stick's world direction runs through the walk's wall slide, `World::resolve_field_slide_vector` (`ActionTerrain::slide`): a press within 22.5 degrees of an axis into a wall turns onto the diagonal of the side the retail sweep picks, and the body faces and reports that skid, as the precise free-angle walk does. A press that slides nothing walks as it is.

Travel commits one world unit at a time, Z before X. A wall refuses the step outright, airborne or not. The floor ahead decides the rest (Y grows downward, so a rise is a smaller Y):

| Body | Floor ahead | Outcome |
|---|---|---|
| grounded | rises by up to `step_height` (48) | climbed - a stair or a bilinear slope |
| grounded | rises by more | refused: a ledge, which takes a jump |
| grounded | drops by up to `snap_down` (48) | followed down |
| grounded | drops by more | the body leaves the ground and falls |
| airborne, falling | up to `mantle` (40) above the feet | climbed onto, and landed |
| airborne, rising | up to `mantle` above the feet | the feet ride up over the lip |
| airborne | higher still | refused |

Plain tiles interpolate their tiers across the tile, so most tier changes are slopes the walk climbs. The ledges the jump is for are the ramp / stair tiles' flat-mean steps (the object-grid `0x800` model) where one step is taller than a stair.

### Default tuning

60 Hz frames, world units (a tile is 128; retail walks 8 a frame and runs 12):

| Parameter | Default |
|---|---|
| run / sprint speed | 16 / 24 per frame |
| ground accel / decel / reversal | 3 / 4 / 6 per frame² |
| air accel / decel | 2 / 2 per frame² |
| jump / air-jump speed | 27 / 23 up, one air jump |
| gravity rising (held) / falling | 2.5 / 3.25 per frame², terminal 36 |
| jump cut on release | rise speed halved |
| dash | 36 per frame for 9 frames, 30-frame cooldown, one in the air |
| coyote / jump buffer | 6 / 6 frames |

A held jump rises about 133 units and lands 19 frames later; the double jump adds about 105. The parameters are `World::locomotion.action_params`, which a mode may replace.

### Animation

The model reports `Idle`, `Run`, `Jump`, `Fall`, `Land` or `Dash`. Idle and run go through the walk's clip-base pick (idle `2`, run `3`, the `99` scene sentinel and the non-positive-clip gate as there); jump and fall take the ledge hop's airborne base `6` and landing takes its base `7`, the party bundle's hop clips; a dash plays the run. Take-off and landing push the hop's cues `0x2A` / `0x29` into the SFX ring.

### Switches and coverage

`GameplayTweaks::action_movement` carries it on both play hosts: `play-window --action-movement` (the launcher's *Action movement* row) and the *Action movement* box in the browser play page's *Gameplay tweaks* panel, remembered on both. There is no hotkey: the host hotkeys toggle persisted options, and this is a session switch.

Coverage: the kernel's unit tests (`action_movement::tests`: arc apex and landing, the variable and double jump, walls, a ledge climbed by jumping, an unreachable cliff, stairs and a fall, coyote time, the jump buffer, the dash and its cooldown, the quick turn, and a 600-frame scripted stream replayed bit for bit); `engine-core/tests/field_action_movement.rs` (the off-path digest, a jump on the frame tick, a wall, the stepped block climbed by jumping, the pad locks, a lock mid-jump); disc-gated `engine-scene-host/tests/field_action_movement_disc.rs` (in `town01`: a jump off the real floor, runs at the walls resting on walkable ground, and Mei's door still warping the player inside).

Not modelled: prop tops are not floors (a placed prop blocks as a wall), and nothing stops the head at a ceiling. A ledge taller than both jumps plus the mantle, which retail's hop would climb, stays out of reach.
