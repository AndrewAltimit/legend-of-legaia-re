//! Field-VM execution state beyond the main context: per-record channels, helper contexts, spawn requests, the op-0x49 submode block / screen, eased moves and the entry / free-roam latches.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// The producer queues of an install slice that ran inside a held load,
/// parked until the first field frame: retail's field init is one blocking
/// call, so nothing drains the cue ring, applies a camera word or starts a
/// voice line until mode `3` runs a frame.
#[derive(Debug, Default)]
pub(crate) struct LoadSliceQueues {
    /// Every field event but the BGM words, which the init's own poller loop
    /// answers inside the load.
    pub events: Vec<legaia_engine_field::field_events::FieldEvent>,
    /// The cue ring's producer calls.
    pub ring_ops: Vec<crate::world::SfxRingOp>,
    /// CD-XA one-shots.
    pub xa_cues: Vec<legaia_engine_system::sound_state::XaVoiceClip>,
    /// Camera-zone requests.
    pub zone_requests: Vec<legaia_engine_field::camera::CameraZoneRequest>,
}

/// Field-VM execution state beyond the main context: per-record channels, helper contexts, spawn requests, the op-0x49 submode block / screen, eased moves and the entry / free-roam latches.
#[derive(Debug)]
pub struct FieldVmState {
    /// `_DAT_8007B868` - the dev/retail branch discriminator. **Retail is
    /// zero**; a non-zero value is the dev build's "not an ordinary field
    /// frame" state. Read by [`crate::world::World::man_load_actor_reset`] through
    /// [`legaia_engine_field::field_submode::scene_actor_initial_state`], which forces the
    /// spawned scene actor's state word to `1` when it is set. Mirrors of the
    /// same word live on [`legaia_engine_scene::cd_dma`] and [`legaia_engine_scene::overlay_loader`]; this
    /// is the field-side copy.
    pub(crate) mode_flags: u32,
    /// The op-`0x49` submode context block (`0x801F2734..`), in the order
    /// [`legaia_engine_field::field_submode::SUBMODE_CONTEXT_SEEDS`] lists its words -
    /// that const carries the offsets. Reseeded on every MAN load by
    /// [`crate::world::World::man_load_actor_reset`]; word `0` is the submode state
    /// ([`legaia_engine_field::field_submode::SUBMODE_STATE_OPEN`] once opened).
    pub(crate) submode_context: [u32; legaia_engine_field::field_submode::SUBMODE_CONTEXT_WORDS],
    /// `true` only while [`crate::world::World::pre_run_field_channel_prologues`] is
    /// executing the scene-entry spawn-prologue slices. The field-VM host
    /// reads it to give the prologue's `4C 51` NPC-run ops their load-time
    /// semantics (an initial SEAT written through the channel ctx) without
    /// touching the live free-roam / cutscene behaviour of the same op.
    pub(crate) entry_prerun: bool,
    /// `true` while [`crate::world::World::seed_object_channels`] runs the
    /// object binds' prologue slices (retail `FUN_8003A55C`, called inside
    /// `FUN_8003AEB0`'s spawn bracket). With [`Self::entry_prerun`] it makes
    /// up the scene word `*(_DAT_801C6EA4) + 8` the dispatcher's
    /// halted-target early-out reads
    /// ([`legaia_engine_vm::field::FieldHaltHost::spawn_bracket`]).
    pub(crate) object_prerun: bool,
    /// The placement slot whose scene-entry pre-run slice is executing: the
    /// spawn loop's list tail, the point a `0x23` / `4C 51` relink lands
    /// when nodes past it are not yet spawned
    /// ([`crate::world::World::relink_placement_for_seat`]). `None` outside
    /// the entry pre-run.
    pub prerun_running_slot: Option<u8>,
    /// `true` while an op-`4C C3` re-seat is re-running its target's spawn
    /// section (retail `FUN_8003CF7C` inside the `*(_DAT_801C6EA4) + 8 = 1`
    /// bracket at `0x801E2810..0x801E282C`). Guards a section that re-seats
    /// itself from recursing.
    pub(crate) respawn_rerun: bool,
    /// Live eased-move records (field-VM op `0x43` sub-9 with a non-zero
    /// tick count, retail template `0x801F2840` / tick `FUN_801DD4C4`), each
    /// paired with the actor whose position triple it writes.
    pub(crate) eased_moves: Vec<crate::world::FieldEasedMove>,
    /// The op-`0x49` sub-screen the submode driver actor is running, if any.
    /// See [`crate::field_submode_screen`]; ticked by
    /// [`crate::world::World::tick_handler_actors`].
    pub submode_screen: crate::field_submode_screen::SubmodeScreen,
    /// Concurrent spawned-record contexts: partition-2 records spawned
    /// mid-play (field-VM op-`0x44` outside the opening chain) that execute
    /// as independent field-VM contexts, mirroring retail's per-record spawn
    /// (`FUN_8003BDE0` installs `ctx[+0x90]`/`ctx[+0x9E]` and lets the
    /// per-frame context sweep run it as a sibling). Unlike
    /// [`crate::world::CutsceneState::timeline`] these never seize the camera or lock
    /// player locomotion ([`crate::world::World::cutscene_timeline_active`] does not cover
    /// them); only cutscene-class records - the opening chain and gated
    /// walk-on beat records - install as the modal timeline. Installed by
    /// [`crate::world::World::install_spawned_helper_record`], stepped per frame by
    /// [`crate::world::World::step_helper_contexts`], bounded by
    /// [`crate::world::SPAWNED_CONTEXT_SLOTS`] (retail's context table is a small fixed
    /// actor-slot pool). A completed context is dropped the frame it ends.
    pub helper_contexts: Vec<legaia_engine_field::cutscene_timeline::CutsceneTimeline>,
    /// Set by [`crate::world::World::seed_free_roam_story_baseline`] for scene-picker /
    /// `--scene` entries: the world was staged for a free-roam visit with no
    /// story behind it, so the BGM host arm drops entry-window pauses (their
    /// authored repair - the opening records' sub-9 restarts - never runs
    /// here). The new-game / opening chain leaves this `false`.
    pub free_roam_staging: bool,
    /// [`legaia_engine_vm::frame_clock::FrameClock::display_frames`] at the most recent free-roam staging / scene
    /// entry - the base of the entry window the pause-drop measures against.
    pub free_roam_entry_frame: u64,
    /// Story flags a **scene-selector** entry raised for the beat it seats
    /// the party on ([`crate::world::World::seed_picker_beat_flags`]): the
    /// flags the arriving door's record sets before its `0x3F`, and the
    /// beat record's C2 flags. Only the ones that were clear are listed, and
    /// the next picker staging clears them again, so one pick's beat never
    /// leaks into the next.
    pub picker_beat_flags: Vec<u16>,
    /// The track a **scene-picker** entry inherits in place of a park start
    /// ([`crate::world::BGM_PARK_SENTINEL`]): the entry script of the scene
    /// whose door the picker seated the party at. Retail never cold-enters a
    /// scene, so a park start always keeps the music the arrival brought;
    /// a picked scene arrives from nothing, and the park left it silent (or
    /// still playing the previously picked scene's track). Armed by the
    /// scene host's picker seat, consumed by the first park start inside the
    /// free-roam entry window, and dropped by any real start before it.
    pub picker_bgm_inherit: Option<u16>,
    /// A picker entry whose own start dropped [`Self::picker_bgm_inherit`]:
    /// a park behind that start in the same install slice keeps the start
    /// sounding (the picked scene plays its own track) rather than taking it
    /// back as the field init does behind a door. Cleared with the inherit
    /// at each entry.
    pub picker_start_kept: bool,
    /// Per-actor field-VM channels: one spawned context per MAN partition-1
    /// placement record, mirroring the retail per-record spawn
    /// (`FUN_8003A1E4`). Spawned alongside a cutscene timeline
    /// ([`crate::world::World::install_cutscene_timeline_record`]) so the timeline's
    /// cross-context pokes (flag writes, animate cues, moves) land on real
    /// per-actor contexts - the opening prologue's vignette mechanism.
    /// Their own scripts run only in the load-frame spawn pre-run
    /// ([`crate::world::World::pre_run_field_channel_prologues`]); a touch
    /// resumes one as the interaction timeline.
    pub channels: Vec<legaia_engine_field::field_channels::FieldChannel>,
    /// A copy of [`Self::channels`] taken when a stepping pass moves the live
    /// vector out (`std::mem::take` in the channel and spawned-record
    /// steppers), so a host hook that resolves a cross-context id while a
    /// channel is executing - `FUN_8003C83C`'s actor-list walk, which in
    /// retail always sees every actor - still finds the other channels.
    /// Empty outside a stepping pass. Read it through
    /// [`crate::world::World::channel_view`], never directly.
    pub stepping_view: Vec<legaia_engine_field::field_channels::FieldChannel>,
    /// The MAN payload the channels' bytecode slices from (each channel's
    /// buffer base is its `record_offset` into this).
    pub channels_man: Option<std::sync::Arc<Vec<u8>>>,
    /// Placement index of the channel context currently executing (its own
    /// spawn pre-run slice, or the target of a
    /// cross-context poke from the cutscene timeline), so field-VM host hooks
    /// (animate, move) can attribute the side-effect to that placement's NPC.
    /// `None` outside a channel-targeted step.
    pub executing_channel: Option<u8>,
    /// The key ([`legaia_engine_field::field_channels::object_channel_keys`])
    /// of the `.MAP` object-bind context currently executing (its bind-time
    /// prologue, or the target of a cross-context poke) - the object twin of
    /// [`Self::executing_channel`], which never names an object bind. The
    /// flat record for the first object a record binds, a per-object key for
    /// the rest. `None` outside such a step.
    pub(crate) executing_object: Option<u16>,
    /// The routing census ([`crate::world::route_census`]): when `Some`,
    /// every op a script runner steps on its fall-through path is noted
    /// here. `None` (the default) outside a disc sweep.
    pub route_census: Option<Vec<crate::world::route_census::RouteCensusHit>>,
    /// Placement indices whose context a cross-context `CFLAG_SET` bit 8
    /// (`B1 <id> 08`, `+0x10 |= 0x100`) engaged: retail's per-actor tick
    /// `FUN_8003BC08` runs an engaged context through `FUN_80039B7C` from
    /// its own parked PC on the next frame (`0x8003BD10..0x8003BD38`). The
    /// engine plays that interaction as the touch-resumed timeline
    /// ([`crate::world::World::drain_placement_engagements`]).
    pub(crate) pending_engagements: Vec<usize>,
    /// Placement indices whose context retired this scene visit (a `31 03` /
    /// `B1 <id> 03` kill, swept by `World::sweep_field_channel_lifetimes`).
    /// Their channels are gone; the set is what tells `4C D2` to re-seat them
    /// and keeps the rest of the placement surfaces from reviving them.
    pub(crate) retired_placements: std::collections::BTreeSet<usize>,
    /// `4C D2` channel ids waiting for the sweep: the VM runs a slice with
    /// the channel set moved out, so the seat happens at the sweep.
    pub(crate) pending_placement_respawns: Vec<u8>,
    /// `B1 <id> 03` from a runner whose context stands in for the target (a
    /// talk, a prop run): the kill lands on `<id>` at the sweep, not on the
    /// stand-in.
    pub(crate) pending_retire_ids: Vec<u8>,
    /// `FUN_8001EBEC` is owed: a scene entry or a `4C 3F` asked for it, and the
    /// next frame runs it over the roster as it then stands.
    pub(crate) party_mesh_swap_pending: bool,
    /// `true` while [`crate::world::World::run_spawned_record_slice`] is stepping a spawned
    /// partition-2 record context (the modal cutscene timeline or a
    /// concurrent helper context). Host hooks use it to distinguish a
    /// spawned record's cross-context channel poke (seat the target exactly -
    /// the retail run settles on the op target) from the live channel
    /// stepper's own-script op (glide).
    pub in_spawned_record_slice: bool,
    /// The script-side glide count reached zero on this frame's own credit
    /// ([`crate::world::World::step_spawned_record_contexts`]): the mover
    /// took its last step this frame. A record context walked ahead of the
    /// mover (list `0`'s records, the mover at its tail) tested it before
    /// that step and still found it live.
    pub glide_landed_on_frame: bool,
    /// Record slices (one a game frame) that still find a dead camera mover
    /// linked behind them on list `0`. A mover marked dead (its last step,
    /// or a snap's kill) stays linked through the next frame's walk before
    /// it is freed, so a fresh mover a record arms meanwhile goes in behind
    /// a live link, the walk reaches it, and it steps on the arming frame
    /// ([`crate::world::World::glide_armed_after_walk`]).
    pub dead_mover_slices: u8,
    /// Record slices that still find a landed arc's helper / watcher pair
    /// linked behind them on list `0`: both mark themselves dead (`+0x10 |=
    /// 8`) on the landing frame, the next walk marks them freed
    /// (`0x2000000`) and the one after unlinks them (`FUN_8002519C`,
    /// `0x800251E8..0x800252A8`), so the walk still goes on past the records
    /// to a node a record allocates on those two frames.
    pub dead_arc_slices: u8,
    /// Record slices that still find a retired pool actor a record spawned
    /// (a colour tween, [`crate::world::Actor::spawned_after_records`])
    /// linked behind them on list `0`: the node marks itself dead
    /// (`+0x10 |= 8`) on its last tick and the walk frees it over the next
    /// two (`FUN_8002519C`, `0x800251E8..0x800252A8`), as
    /// [`Self::dead_arc_slices`] counts for a landed arc's pair.
    pub dead_pool_slices: u8,
    /// The live glide's mover took no step on the frame that armed it (a
    /// fresh mover with none linked behind the records,
    /// [`crate::world::World::armed_glide_frames`] keeping the whole count).
    /// The count then spends each frame's step a vsync at a time from the
    /// vsync after the mover's walk, so it agrees with the mover on each
    /// frame's opening vsync and runs out on a later one of the frame
    /// before the mover's last step: that step is the next walk's.
    pub glide_count_trails_mover: bool,
    /// A count that trails the mover ran out after its frame's opening
    /// vsync: the mover's last step is the next frame's walk, which the
    /// records ahead of it still find live.
    pub glide_lands_next_walk: bool,
    /// The credited frames (`FrameClock::credited_frames`) when the live
    /// glide was armed, and its `apply`: the mover's own progress, which
    /// the count can trail ([`crate::world::World::step_spawned_record_contexts`]).
    pub glide_arm_credited: u64,
    /// The world tick ([`crate::world::World::frame`]) a fresh camera
    /// mover node was linked on (`FUN_801DD310` allocating, not re-arming).
    /// A mover linked in the arming slice itself is past the walk's end with
    /// anything else that slice links.
    pub mover_linked_tick: u64,
    pub glide_apply: u32,
    /// The held pad a record's first slice reads
    /// ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::touch_pad`]),
    /// in place of the tick's.
    pub slice_pad: Option<u16>,
    /// Actors another spawned-record context holds in an in-place park
    /// while the one being stepped runs: a walk-to-tile, rotate or player
    /// glide leg (`None` = the player, `Some(slot)` = an NPC placement).
    /// Retail's park leaves the target's halt bit `0x400` set until the walk
    /// kernel lands it, and the dispatcher refuses every cross-context op
    /// aimed at a halted target (`0x801DE90C..0x801DE944`), so the second
    /// context waits at its op. Written by
    /// [`crate::world::World::step_cutscene_timeline`] and
    /// [`crate::world::World::step_helper_contexts`] before each slice.
    pub(crate) halted_elsewhere: Vec<Option<u8>>,
    /// Claim counter for the one shared script dialog box: each spawned
    /// record context that reaches a text segment stamps the next value into
    /// its [`legaia_engine_field::cutscene_timeline::CutsceneTimeline::dialog_claim`], and
    /// the lowest stamp among the helper contexts holding text owns the box
    /// (retail's runner claims it first come, first served).
    pub(crate) dialog_claims: u64,
    /// The scene's `.MAP` object script binds, one per bound object (retail
    /// `FUN_8003A55C`), stored at scene entry so a cutscene-timeline install
    /// that has to respawn the channel set can re-append the object-bind
    /// channels ([`legaia_engine_field::field_channels::spawn_object_channels`]).
    pub(crate) object_channel_binds: Vec<legaia_engine_field::man_field_scripts::ObjectScriptBind>,
    /// [`Self::object_channel_binds`] by channel key
    /// ([`legaia_engine_field::field_channels::object_channel_keys`]).
    pub(crate) object_binds_by_key:
        std::collections::HashMap<usize, legaia_engine_field::man_field_scripts::ObjectScriptBind>,
    /// Keys of the object-bind contexts a `31 03` / `B1 <id> 03` retired:
    /// `FUN_8002519C` unlinks the actor, so `FUN_8003C83C` stops answering
    /// it and it stops drawing. The channel leaves the set; the key stays
    /// here for the draw.
    pub(crate) retired_objects: std::collections::HashSet<usize>,
    /// Bind-time rotation of each object-bind context, by channel key
    /// ([`legaia_engine_field::man_field_scripts::ObjectScriptBind::rot`]): the `.MAP`
    /// angles `FUN_8003A55C` seeds the actor's `+0x24 / +0x26 / +0x28` with.
    /// [`crate::world::World::object_draw_turns`] measures a script's turn
    /// against it.
    pub(crate) object_channel_rots: std::collections::HashMap<usize, [u16; 3]>,
    /// Bind-time Y of each object-bind context, by channel key
    /// ([`legaia_engine_field::man_field_scripts::ObjectScriptBind::seat_y`]):
    /// the `ladder[nibble] + y_off` `FUN_8003A55C` seats the actor's `+0x16`
    /// at. [`crate::world::World::object_draw_displacements`] measures a
    /// script's height write against it.
    pub(crate) object_channel_heights: std::collections::HashMap<usize, i16>,
    /// Live op-`4C 42` `+0x8E` ramps on object-bind actors
    /// ([`legaia_engine_field::object_tint::ObjectSlotRamp`]), stepped by the per-actor tick.
    pub object_slot_ramps: Vec<legaia_engine_field::object_tint::ObjectSlotRamp>,
    /// In-flight compass walks (`37` / `41`) on object-bind actors, by the
    /// context's script id: the leg a bind-time prologue parks on its own
    /// actor, stepped by the per-actor tick
    /// ([`crate::world::World::tick_object_actor_heights`]) until it lands.
    // REF: FUN_8003BC08, FUN_8003774C (the 0x37 / 0x41 arm)
    pub(crate) object_glide_legs:
        std::collections::BTreeMap<u16, legaia_engine_field::object_tint::ObjectGlideLeg>,
    /// Object keys whose `+0x74` word an op-`4C 81` has stored: the `sw` of a
    /// 24-bit colour drops the flag bits the spawner put in the top byte, also
    /// when the colour is black at blend `0` and the word reads as untouched
    /// ([`crate::world::World::object_colour_word_cleared`]). Scene-scoped.
    pub(crate) object_colour_written: std::collections::HashSet<usize>,
    /// Op-`4C 81` draw tints on the player and field NPCs
    /// ([`legaia_engine_field::object_tint::ActorTint`]), stepped by the per-actor
    /// tick. Scene-scoped: retail re-spawns every actor on a scene load. A
    /// placed object's pair is on its channel's context; it stands here only
    /// while the object has no channel.
    pub actor_tints: std::collections::HashMap<
        legaia_engine_field::object_tint::ActorTintKey,
        legaia_engine_field::object_tint::ActorTint,
    >,
    /// Pending field-VM op-`0x44` SPAWN_RECORD requests: the GLOBAL record
    /// indices whose partition-2 records should spawn as new contexts.
    /// Recorded by the host hook (the VM borrow precludes resolving the MAN
    /// there); drained FIFO by `SceneHost::tick`, which re-bases each into
    /// partition 2 (`global - N0 - N1`, retail `FUN_8003BDE0`) and installs
    /// the record - as the modal cutscene timeline during the opening chain,
    /// as a concurrent [`crate::world::FieldVmState::helper_contexts`] entry otherwise - when its
    /// C1/C2 story-flag gates pass. A queue (bounded by
    /// [`crate::world::SPAWNED_CONTEXT_SLOTS`]) so a second spawn issued while another
    /// record executes is not dropped.
    pub pending_record_spawns: Vec<u8>,
    /// The global indices among [`Self::pending_record_spawns`] whose
    /// spawner stood last on the actor list: the record waits for the next
    /// frame's walk ([`crate::world::World::record_spawn_waits_a_walk`]).
    pub late_record_spawns: Vec<u8>,
    /// The pending named scene change was sent by a context the frame's walk
    /// of actor list `0` ends on, or has already passed: the streaming actor
    /// it links first ticks on the next frame's walk
    /// ([`crate::world::World::take_scene_packet_waits_a_walk`]).
    pub scene_packet_waits_a_walk: bool,
    /// The global indices among [`Self::pending_record_spawns`] the scene's
    /// cold load spawned, ahead of the ambient emitter
    /// ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::ahead_of_emitter`]).
    pub load_record_spawns: Vec<u8>,
    /// The scene's ambient emitter is linked on list `0`. A cold load links
    /// it behind the entry script's install slice (`0x801D6FD8`); a battle's
    /// return keeps the one it had (`0x801D6FB0`).
    pub ambient_emitter_linked: bool,
    /// The record executing now stands ahead of the emitter.
    pub emitter_behind_stepping: bool,
    /// The record executing now runs its first slice: its node was linked at
    /// the tail of list `0` on this walk, behind everything linked earlier.
    pub first_slice_stepping: bool,
    /// The world tick a record's narration roller was linked on
    /// (`FUN_80037174`, on list `0`'s tail), while it is up.
    pub roller_linked_tick: Option<u64>,
    /// The world tick the last screen-effect widget was linked on list `0`'s
    /// tail (a mask, sprite, panel or letterbox, `FUN_80020DE0(..,
    /// _DAT_8007C34C)` at `0x801F891C` and its three siblings), while one is
    /// up. `u64::MAX` for one a captured state holds.
    pub widget_linked_tick: Option<u64>,
    /// The tick the widget before that one was linked on.
    pub widget_linked_before: Option<u64>,
    /// A widget linked on an earlier frame stands behind the record executing
    /// now.
    pub widget_behind_stepping: bool,
    /// Another record context is linked behind the one executing now.
    pub record_behind_stepping: bool,
    /// The player's engaged bit as the system node reads it: before this
    /// frame's records ran. The node stands ahead of them on list `0`, so a
    /// record that closes (`FUN_80039B7C`'s clear at `0x80039EE8`) opens the
    /// system script's next pass on the frame after, not on its own.
    pub engaged_ahead_of_records: bool,
    /// A record spawned this pass took its first slice since the text
    /// balloon's handler last read the player's engaged bit. The spawn holds
    /// one share of the runner's depth (`FUN_8003BDE0`,
    /// `0x8003C0C0..0x8003C0CC`), so the system node's closing `0x21` leaves
    /// the bit up (`0x80039EF0`) and every handler between the system node and
    /// the new record reads it raised, even when the record's one slice ends
    /// it. A place whose arrival tile runs such a record shows no name plate
    /// (`stone` `P2[0]`, a bare `21`).
    pub spawn_held_player: bool,
    /// The entry script's install slice is executing
    /// ([`crate::world::World::run_entry_script_install_slice`]).
    pub in_install_slice: bool,
    /// The last field clone's serial ([`crate::world::ClonePose::serial`]).
    pub clone_serial: u32,
    /// A clone was spawned and the pool has not been found empty of them
    /// since ([`crate::world::World::field_clones`]).
    pub clones_seen: bool,
    /// The field-VM ops the system script's last game frame ran, and those
    /// of them addressed to another actor: what the frame-cost model prices
    /// its actor's tick by.
    pub system_slice_ops: (u32, u32),
    /// `true` while the scene system script (ctx `0xFB`) is inside a pass:
    /// set when a slice starts, cleared when a slice ends on an executed
    /// `0x21`. A fresh install starts open (`FUN_8003AB2C` runs the first
    /// pass in the load frame). The entity tick that drives the system
    /// script, `FUN_801DA51C`, continues an open pass unconditionally
    /// (`0x801DA78C`) but starts a new one only while the player's
    /// `+0x10 & 0x80000` is down (`0x801DA794..0x801DA7AC`) - see
    /// [`crate::world::World::step_field_frame_slice`].
    // REF: FUN_801DA51C
    pub system_pass_open: bool,
    /// The system script's install slice is still owed: retail's install
    /// (`FUN_8003AB2C`) runs the freshly loaded script's first pass inside
    /// the load, whatever the frame, so the first slice after a
    /// `load_field_script` runs on the tick that comes, game frame or not
    /// (`World::step_field_frame_slice`). Ended by that slice or by the
    /// scene entry's own pre-run.
    pub system_install_pass: bool,
    /// What an install slice run inside a held load queued for the first
    /// field frame, and the mark that it ran
    /// ([`crate::world::World::run_install_slice_in_load`]). `None` outside
    /// such a load.
    pub(crate) load_slice_queues: Option<Box<LoadSliceQueues>>,
    /// The cues the scene's bound objects and placements queued as they were
    /// installed under a held load
    /// ([`crate::world::World::park_load_install_cues`]), ahead of the entry
    /// slice's own.
    pub(crate) load_install_cues: Vec<crate::world::SfxRingOp>,
    /// The script-counter **slot table** at `0x801C6460` (signed halfwords).
    ///
    /// Written by field-VM `4C CA` (set), `4C CB` (add) and `4C CC`
    /// (subtract), the last two substituting the frame tick `_DAT_1F800393`
    /// for a `0xFFFF` literal (`0x801E2930..0x801E29DC`); read by op `0x4E`
    /// sub-ops `5..=8` (`0x801E0B0C`, slots `0..=3`) and by the dialog
    /// renderer's number escape (`0x80036A7C`). Scripts build timers and
    /// counters out of it - `tunnelc`'s hammer tremor cycles slot `1`.
    ///
    /// Indexed by the op's raw slot byte, so it spans all 256 values; the
    /// shipped scripts use the low few. Nothing in retail clears it: a
    /// reference sweep finds only the VM arms above, the number escape, a
    /// debug print in the field overlay and the dance overlay's results
    /// copy. It therefore survives scene loads, and the engine keeps it on
    /// the world for the session.
    pub slot_table: [i16; 256],
    /// The player object's `+0x42` (the object-effect gate), which
    /// `CC F8 C2 <b>` writes through [`super::vm_hosts`]' player routing -
    /// the player is no placement channel, so it needs its own home.
    /// Cleared on scene entry with the actor tints.
    pub player_field_42: u16,
}

impl FieldVmState {
    /// A screen-effect widget was linked on list `0`'s tail on tick `now`.
    pub(crate) fn link_widget(&mut self, now: u64) {
        if self.widget_linked_tick != Some(now) {
            self.widget_linked_before = self.widget_linked_tick;
        }
        self.widget_linked_tick = Some(now);
    }

    /// Whether a widget linked before tick `now` stands behind a record
    /// linked on tick `installed`.
    pub(crate) fn widget_behind(&self, installed: u64, now: u64) -> bool {
        [self.widget_linked_tick, self.widget_linked_before]
            .into_iter()
            .flatten()
            .any(|t| t != now && t >= installed)
    }

    pub fn new() -> Self {
        Self {
            mode_flags: 0,
            submode_context: [0; legaia_engine_field::field_submode::SUBMODE_CONTEXT_WORDS],
            entry_prerun: false,
            object_prerun: false,
            prerun_running_slot: None,
            respawn_rerun: false,
            eased_moves: Vec::new(),
            submode_screen: crate::field_submode_screen::SubmodeScreen::default(),
            helper_contexts: Vec::new(),
            free_roam_staging: false,
            free_roam_entry_frame: 0,
            picker_beat_flags: Vec::new(),
            picker_bgm_inherit: None,
            picker_start_kept: false,
            channels: Vec::new(),
            stepping_view: Vec::new(),
            channels_man: None,
            executing_channel: None,
            executing_object: None,
            route_census: None,
            pending_engagements: Vec::new(),
            retired_placements: Default::default(),
            pending_placement_respawns: Vec::new(),
            pending_retire_ids: Vec::new(),
            party_mesh_swap_pending: false,
            in_spawned_record_slice: false,
            glide_landed_on_frame: false,
            dead_mover_slices: 0,
            dead_arc_slices: 0,
            dead_pool_slices: 0,
            glide_count_trails_mover: false,
            glide_arm_credited: 0,
            mover_linked_tick: u64::MAX,
            glide_apply: 0,
            glide_lands_next_walk: false,
            slice_pad: None,
            halted_elsewhere: Vec::new(),
            dialog_claims: 0,
            object_channel_binds: Vec::new(),
            object_binds_by_key: Default::default(),
            retired_objects: Default::default(),
            object_channel_rots: Default::default(),
            object_channel_heights: Default::default(),
            object_slot_ramps: Vec::new(),
            object_glide_legs: Default::default(),
            object_colour_written: std::collections::HashSet::new(),
            actor_tints: std::collections::HashMap::new(),
            pending_record_spawns: Vec::new(),
            late_record_spawns: Vec::new(),
            scene_packet_waits_a_walk: false,
            load_record_spawns: Vec::new(),
            ambient_emitter_linked: true,
            emitter_behind_stepping: false,
            first_slice_stepping: false,
            roller_linked_tick: None,
            widget_linked_tick: None,
            widget_linked_before: None,
            widget_behind_stepping: false,
            record_behind_stepping: false,
            engaged_ahead_of_records: false,
            spawn_held_player: false,
            in_install_slice: false,
            clone_serial: 0,
            clones_seen: false,
            system_slice_ops: (0, 0),
            system_pass_open: true,
            system_install_pass: false,
            load_slice_queues: None,
            load_install_cues: Vec::new(),
            slot_table: [0; 256],
            player_field_42: 0,
        }
    }
}

impl Default for FieldVmState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod widget_link_tests {
    use super::*;

    /// A widget stands behind the records linked before it, from the frame
    /// after its own link; one ahead of a later record does not count for it.
    #[test]
    fn a_widget_stands_behind_the_records_linked_before_it() {
        let mut f = FieldVmState::default();
        assert!(!f.widget_behind(0, 9));
        f.link_widget(5);
        assert!(!f.widget_behind(3, 5), "linked this frame");
        assert!(f.widget_behind(3, 6));
        assert!(!f.widget_behind(6, 7), "a record linked after it");
        f.link_widget(9);
        assert!(f.widget_behind(3, 9), "the one before still stands");
    }
}
