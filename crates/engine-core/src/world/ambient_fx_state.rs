//! Field ambient animation state: the CLUT-walk / CLUT-cell cyclers, VDF pulse, script VRAM moves and their vsync accumulators.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// One captured VRAM rect `(x, y, w, h)` and its `w * h` texels
/// ([`AmbientFxState::vram_rect_seed`]).
pub type SeededVramRect = ((u16, u16, u16, u16), Vec<u16>);

/// What [`AmbientFxState::venue_restore`] keeps of the walked-in scene.
#[derive(Debug)]
pub struct VenueAmbientRestore {
    pub ambient: AmbientFxState,
    pub stagers: Vec<legaia_overlay_images::summon_overlay::SummonPart>,
    pub stager_bytes: Vec<u8>,
    /// Where the scripted-scene part records sit in `stager_bytes`
    /// ([`crate::world::FieldPropState::program_part_base`]).
    pub program_part_base: Option<usize>,
    /// The walked-in scene's frame step (`DAT_1F800393`).
    pub frame_step: u8,
}

/// Field ambient animation state: the CLUT-walk / CLUT-cell cyclers, VDF pulse, script VRAM moves and their vsync accumulators.
#[derive(Debug)]
pub struct AmbientFxState {
    /// The `MoveImage` calls (move-VM op `0x40`) every part has made, for
    /// [`crate::world::ambient::AmbientPart::last_image_moves`].
    pub image_moves: u32,
    /// The field's ambient seat (state, stager table and bundle) while the
    /// dance hall's own tree runs in this one
    /// ([`crate::world::World::stage_dance_ambient`]): retail's dance replaces
    /// the field overlay, the port keeps the walked-in scene underneath.
    pub venue_restore: Option<Box<VenueAmbientRestore>>,
    /// Live **ambient** move-VM effect parts - the scene-entry effect tree
    /// the MAN partition-1 effect-actor scripts install (jou's pulsating
    /// flesh / lightning director). Unlike [`crate::world::FieldPropState::active_fx`] these
    /// parts read + self-modify the shared prescript bundle in place
    /// (retail `_DAT_8007B8D0`) and spawn op-`0x25` children. Spawned by
    /// [`crate::world::World::spawn_ambient_record`] at scene entry, ticked on the retail
    /// game-tick clock by [`crate::world::World::step_ambient_fx`].
    pub fx: Vec<crate::world::ambient::AmbientPart>,
    /// Retail game ticks banked for the ambient effect parts, one per pass
    /// of the actor walk they belong to (`World::tick` banks it where the
    /// actor pool fires).
    pub pending_game_ticks: u32,
    /// A pass of the field's list walk that banked no part tick because the
    /// part list was empty when the actor pool fired. Retail walks list `1`
    /// whatever it holds, behind the list-`0` script contexts, so a part a
    /// record context seats on this pass still takes its walk tick on it
    /// ([`crate::world::World::bank_part_walk_for_new_parts`]).
    pub walk_pass_unbanked: bool,
    /// The script context running is one of list `2`'s - a placement's or a
    /// placed object's own record. Retail walks list `2` behind the parts'
    /// list `1`, so a part such a record seats waits for the next pass
    /// ([`crate::world::World::with_list_two_context`]).
    pub list_two_runs: bool,
    /// Banked ticks the world tick already ran ahead of the placements
    /// ([`crate::world::World::run_banked_ambient_part_ticks`]) whose VRAM
    /// half - the mode-4 rotates and the cycler captures - the host's
    /// [`crate::world::World::step_ambient_fx`] still owes.
    pub ticked_ahead: u32,
    /// Per-rect VRAM capture cache for the ambient CLUT-cell cyclers: the
    /// texels op `0x2C` stored (`FUN_8005842C` StoreImage) keyed by the
    /// captured rect. Filled lazily by [`crate::world::World::step_ambient_fx`] from the
    /// host's VRAM the first time a cell fires; cleared on scene entry.
    pub cell_captures: std::collections::HashMap<(u16, u16, u16, u16), Vec<u16>>,
    /// The captures (with their rects) a live ambient part's move-VM op
    /// `0x30` handed back since
    /// the last VRAM-bearing step - the field side of
    /// `BattleState::cell_restores`: the capture is written back over the
    /// recolour and the part stops cycling (`+0x9C = 0`).
    pub cell_restores: Vec<legaia_engine_battle_loop::battle_state::CellRestore>,
    /// The photosensitivity guard's softened light per rect
    /// ([`legaia_engine_field::clut_cell_fx::SoftenedCell`]), keyed like
    /// [`crate::world::AmbientFxState::cell_captures`] and cleared with it on scene entry.
    pub flash_applied: std::collections::HashMap<
        (u16, u16, u16, u16),
        legaia_engine_field::clut_cell_fx::SoftenedCell,
    >,
    /// Scene-entry **VDF pulse** (enhancement): a rolling ramp envelope over
    /// the scene's populated VDF pack for scenes whose entry-ambient tree
    /// arms no morph lanes of its own (jou). Installed by
    /// [`crate::world::World::install_entry_vdf_pulse`], ticked with the ambient bank,
    /// surfaced through [`crate::world::World::current_morph_deltas`]. `None` = retail
    /// behaviour (see `docs/subsystems/field-ambient-fx.md`).
    pub entry_vdf_pulse: Option<legaia_engine_field::vdf_pulse::EntryVdfPulse>,
    /// `(pack_slot, group)` pairs whose morph deltas changed during the last
    /// ambient drain - the renderer-facing dirty set
    /// ([`crate::world::World::take_morph_dirty_slots`]).
    pub(crate) morph_dirty_slots: std::collections::BTreeSet<(usize, u32)>,
    /// Vsyncs accumulated toward the next retail *game tick* (a game tick
    /// spans [`legaia_engine_vm::frame_clock::FrameClock::frame_step`] vsyncs). Advanced by [`crate::world::World::tick`] on the
    /// sim ticks that map to a retail vsync ([`legaia_engine_vm::frame_clock::FrameClock::display_frame_step`]).
    pub clut_vsync_accum: u8,
    /// Retail game ticks elapsed since the host last drained the scripted
    /// CLUT effects ([`crate::world::World::step_clut_fx`] consumes these). Only
    /// accumulates while [`crate::world::AmbientFxState::clut_fx`] is non-empty, and saturates at a
    /// small cap so a host that never drains can't wind up an unbounded
    /// backlog.
    pub clut_pending_game_ticks: u32,
    /// Live scripted CLUT-cell effects (field-VM `0x4C` n6 sub-`0x61`):
    /// pending one-shot cell writes and in-flight cross-fades. Spawned by
    /// [`crate::world::World::spawn_clut_cell_fx`] (the `spawn_clut_cell_fx` host
    /// hook), stepped + applied against the host's software VRAM by
    /// [`crate::world::World::step_clut_fx`], cleared on scene entry.
    pub clut_fx: Vec<crate::world::ClutCellFx>,
    /// Live field-VM `4C DB` single-source CLUT blend fades, spawned by
    /// [`crate::world::World::spawn_clut_blend_fx`] and stepped by
    /// [`crate::world::World::step_clut_fx`] on the same game-tick bank;
    /// cleared on scene entry.
    pub clut_blend_fx: Vec<crate::world::ClutBlendFx>,
    /// Queued field-VM `4C 60` literal-operand VRAM `MoveImage` stamps (the
    /// sibling of [`crate::world::AmbientFxState::clut_fx`] - retail's one-shot face-frame stamps
    /// onto the player texture atlas). Queued by
    /// [`crate::world::World::queue_script_vram_move`] (the `vram_move_image` host
    /// hook), drained against the host's software VRAM by
    /// [`crate::world::World::apply_script_vram_moves`], cleared on scene entry.
    pub script_vram_moves: Vec<legaia_engine_field::script_vram_move::ScriptVramMove>,
    /// Queued field-VM `4C D4` / `4C D5` STP edits, `(x, y, set)`: each a
    /// 16x1 VRAM run read back, its mask bit set on every non-zero word
    /// (`D4`) or cleared on every word but `0x8000` (`D5`), and written
    /// again. Drained after [`Self::script_vram_moves`] by
    /// [`crate::world::World::apply_script_vram_moves`], cleared on scene
    /// entry with it.
    pub script_vram_stp: Vec<(u16, u16, bool)>,
    /// The scene's own TIM rects with the texels its load put there
    /// (`SceneResources::scene_tim_rects`), seated at the field entry: what
    /// a battle's return reloads. The return's field init walks the
    /// scene's entries again (`FUN_80020224` at `0x801D6B0C`, unconditional
    /// on the re-entry word), which uploads every TIM back over whatever a
    /// palette cycler or a stamp had made of it, while the ambient parts
    /// come back from the battle's stash mid-program
    /// ([`crate::world::World::reload_field_tims`]).
    pub tim_reload: Vec<SeededVramRect>,
    /// A battle's return is owed [`Self::tim_reload`] on the next field VRAM
    /// pass.
    pub tim_reload_due: bool,
    /// Queued field-VM op-`0x43` sub-`0x12` VRAM rectangle copies, in the
    /// emission order the arm resolved them (one call, or two for a copy
    /// wider than a VRAM page). Queued by
    /// [`crate::world::World::queue_vram_rect_copies`] (the
    /// `FieldScreenHost::queue_vram_rect_copies` host hook), drained against the
    /// host's software VRAM by
    /// [`crate::world::World::apply_vram_rect_copies`].
    pub vram_rect_copies: Vec<legaia_engine_vm::vram_rect_copy::RectCopyCall>,
    /// Parts the last walk freed, for the frame's price.
    pub(crate) torn_down: u32,
    /// The latest ambient tick's move-VM framebuffer grabs (render mode 7,
    /// `legaia_engine_vm::vram_grab`), waiting for a host to project them
    /// through its frame's camera ([`crate::world::World::queue_vram_grabs`]).
    pub(crate) vram_grabs: Vec<legaia_engine_vm::vram_grab::GrabRequest>,
    /// The grabs the ticks run ahead of the placements made, held until the
    /// host's frame tail has queued the previous tick's: a grab copies the
    /// frame drawn after the tick that made it, as it did when the parts
    /// ticked in the tail.
    pub(crate) grabs_ahead: Vec<legaia_engine_vm::vram_grab::GrabRequest>,
    /// The frame-grab handshake for a rect copy that reads the display
    /// framebuffer - see [`crate::world::World::framebuffer_grab_pending`].
    pub frame_grab: FrameGrab,
    /// Capture alignment for the retail comparison's frame: a retail state's
    /// live mode-3 cycler snapshots (adds, mode and white amount per captured
    /// rect), written over the matching parts' own values when
    /// [`crate::world::World::step_ambient_fx`] rewrites the cells. A
    /// cycler's phase is time since the scene entry, which a card-load seed
    /// cannot reproduce; `jouine`'s flesh walls hue-cycle through green, so
    /// the same frame scored by luck of the phase. Empty everywhere but the
    /// comparison's `play-window` child (`LEGAIA_SEAT_CLUT_FX`).
    pub cell_fx_seed: Vec<legaia_engine_field::clut_cell_fx::ClutCellFx>,
    /// Capture alignment, the scroller sibling of [`Self::cell_fx_seed`]: a
    /// retail state's mode-4 scroller rects `(x, y, w, h)` with the texels
    /// its VRAM held there, written over the engine's after every field
    /// VRAM pass ([`crate::world::World::step_field_vram_effects`]) and
    /// after every battle one ([`crate::world::World::apply_battle_vram_moves`]). A
    /// scroller's rotation count is time since the entry, and `jouine`'s
    /// flesh columns, `keikoku`'s waterfall and `korout`'s cloud sea are
    /// these rects. Empty everywhere but the comparison's `play-window`
    /// child (`LEGAIA_SEAT_VRAM_RECTS`).
    pub vram_rect_seed: Vec<SeededVramRect>,
    /// A film's scrolled strips for the dance hall, landed once, ahead of the
    /// last tick the hall is owed at its staging
    /// ([`crate::world::World::step_dance_ambient`]). A state's RAM stands a
    /// part tick behind the pass its film opens on: at banner counter `72` the
    /// cyclers' gate reads `25` where that pass's palettes are gate `26`'s.
    ///
    /// A walk film's land on its first field pass
    /// ([`crate::world::World::step_field_vram_effects`]).
    pub strip_seed: Vec<SeededVramRect>,
    /// The battle VRAM pass drops [`Self::vram_rect_seed`] on the first pass
    /// an action runs (`ctx[7]` past `0x0A` and the intro timer `0x0B`): a capture taken ahead of a cast
    /// holds the scroller rects where the state stood, and from the cast on
    /// the rects roll on their own clock as retail's do. The cast-sequence
    /// child's form of the seed (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`).
    pub vram_rect_seed_until_action: bool,
    /// The action state `ctx[7]` the seed's snapshot was taken in
    /// (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`): the seed holds through the
    /// intro and lands once, **ahead** of the rolls of the first battle pass
    /// the engine runs in that state, and the rects roll on from there. A
    /// cast film's retail recording opens on the state's own instant, and
    /// every pass retail ran from it rolled the rects: released on the first
    /// action pass instead, the seed overwrote the inject state's pass and
    /// the next one, and Cort's shield page opened Evil Seru Magic two passes
    /// (eight rows) behind. Takes precedence over
    /// [`Self::vram_rect_seed_until_action`].
    pub vram_rect_seed_until_state: Option<u8>,
    /// The vsyncs from the state's instant, where the seeded rects were
    /// taken, to the recording's first row, where they land
    /// (`LEGAIA_SEAT_VRAM_RECTS_LEAD`): the probe injects the cast that many
    /// vsyncs into the state, and every one of them rolled retail's
    /// scrollers. The landing rolls each seeded rect a live every-pass
    /// scroller animates on by them. `0` everywhere but a cast film's child.
    pub vram_rect_seed_lead: u32,
    /// The shortest pass inside [`Self::vram_rect_seed_lead`]
    /// (`LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP`): a scroller whose period is under it
    /// fired on every one of those passes. `0` reads as `2`, the shortest
    /// battle step. The Mystic Shield's scroller has period `2`, so its rect
    /// takes the lead only when every pass ran step `3` or `4`.
    pub vram_rect_seed_lead_step: u8,
    /// The seed lands on the recording's opening frame, not on the first
    /// pass in [`Self::vram_rect_seed_until_state`] (the cast-sequence child,
    /// `LEGAIA_SEAT_VRAM_RECTS_ON_OPENING`): the frame its film pairs with the
    /// recording's first row, which a state saved partway into its action
    /// state stands on many passes after the engine's first pass in it. The
    /// seed holds over every pass up to the opening (written after the
    /// engine's own rolls), and the host lands it there
    /// ([`crate::world::World::land_vram_rect_seed_at_opening`]).
    pub vram_rect_seed_on_opening: bool,
    /// Capture alignment for a dance hall frame: the palettes retail's hall
    /// cyclers captured (`+0xA8` / `+0xAC`), by rect. They are the walked-in
    /// scene's last paint ([`crate::world::World::carry_walked_in_cells`]), a
    /// strobe phase a card-load seed does not stand on. Empty everywhere but
    /// the comparison's `play-window` child (`LEGAIA_SEAT_CELL_SOURCES`).
    pub cell_source_seed: Vec<SeededVramRect>,
}

impl AmbientFxState {
    pub fn new() -> Self {
        Self {
            venue_restore: None,
            fx: Vec::new(),
            pending_game_ticks: 0,
            walk_pass_unbanked: false,
            list_two_runs: false,
            ticked_ahead: 0,
            cell_captures: std::collections::HashMap::new(),
            cell_restores: Vec::new(),
            flash_applied: std::collections::HashMap::new(),
            entry_vdf_pulse: None,
            morph_dirty_slots: std::collections::BTreeSet::new(),
            clut_vsync_accum: 0,
            clut_pending_game_ticks: 0,
            clut_fx: Vec::new(),
            clut_blend_fx: Vec::new(),
            image_moves: 0,
            script_vram_moves: Vec::new(),
            script_vram_stp: Vec::new(),
            tim_reload: Vec::new(),
            tim_reload_due: false,
            vram_rect_copies: Vec::new(),
            vram_grabs: Vec::new(),
            torn_down: 0,
            grabs_ahead: Vec::new(),
            frame_grab: FrameGrab::default(),
            cell_fx_seed: Vec::new(),
            vram_rect_seed: Vec::new(),
            strip_seed: Vec::new(),
            vram_rect_seed_until_action: false,
            vram_rect_seed_until_state: None,
            vram_rect_seed_lead: 0,
            vram_rect_seed_lead_step: 0,
            vram_rect_seed_on_opening: false,
            cell_source_seed: Vec::new(),
        }
    }
}

impl Default for AmbientFxState {
    fn default() -> Self {
        Self::new()
    }
}

/// The frame-grab handshake behind an op-`0x43` sub-`0x12` copy whose
/// source is the display framebuffer.
///
/// On the console the framebuffer is VRAM, so `43 12 00 00 00 00 40 01 E0 00
/// 00 02 00 00` - every ending vignette's (`edteien`, `edbylon`, ... `P2`) -
/// copies the frame the GPU just drew (`(0, 0)`, `320 x 224`) to `(512, 0)`,
/// and the image panel `43 13` spawns over that rect shows it as the
/// vignette's photo. The port draws into a GPU attachment the software VRAM
/// never sees, so a host that can read its frame back opts in with
/// [`Self::enabled`]: a framebuffer-reading copy then waits in the queue
/// until the host has landed a frame in the display rect and called
/// [`crate::world::World::land_framebuffer`]. A host that cannot (the
/// headless session) leaves it off and the copy runs at once, as before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameGrab {
    /// The host lands its frame into VRAM on request.
    pub enabled: bool,
    /// A frame has been landed since the last framebuffer copy ran.
    pub landed: bool,
}
