//! Name entry, cutscene narration, prologue handoff, cutscene timelines, field channels, and inline-dialogue driving.

use super::*;
use legaia_engine_field::inline_dialogue::HeldBox;
use legaia_engine_mode::mode::SceneMode;

mod dialogue_drive;

/// The system flag the MAN installer raises on every scene load
/// ([`World::man_load_entry_flags`]): byte `0x80085758`, bit `0x01`.
pub const MAN_LOAD_FLAG: u16 = 7;

/// The system flag the MAN installer writes next ([`World::man_load_entry_flags`]):
/// byte `0x8008575A`, bit `0x02`, up only on the first scene load since boot.
pub const MAN_LOAD_FIRST_SCENE_FLAG: u16 = 0x16;

/// One frame's grade staging ([`World::frame_grade`]): what each play host
/// hands its renderer's colour-grade, palette-grade and depth-cue setters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameGrade {
    /// Colour-grade multiply tint (`set_color_grade`'s first argument).
    pub gold: [f32; 3],
    /// Colour-grade strength; `0.0` is the identity.
    pub strength: f32,
    /// The palette-collapse mode (`set_palette_grade(_, on)`; the multiply
    /// is always the identity).
    pub palette_collapse: bool,
    /// The view-depth DPCS ramp, `None` to clear it.
    pub depth_cue: Option<legaia_engine_system::fade::DepthCueRamp>,
}

/// What plays a scene onward without the player: its cutscene, and a scene
/// change it has queued ([`World::take_running_script`]).
#[derive(Debug)]
pub struct RunningScript {
    narration: Option<legaia_engine_field::cutscene_narration::CutsceneNarration>,
    card: Option<Vec<String>>,
    timeline: Option<legaia_engine_field::cutscene_timeline::CutsceneTimeline>,
    transition: Option<(String, u8, u8, u8)>,
    hold: Option<legaia_engine_field::scene_transition_actor::SceneTransitionHold>,
    opening_chain_active: bool,
    entering_town01_opening: bool,
    prologue_skip_fade: Option<u16>,
}

mod field_channels;
pub use field_channels::draws_near_buckets;
mod record_install;
mod spawned_slice;

impl World {
    /// Record the active scene label. Engines call this from the scene-load
    /// path (typically right before `install_encounter_for_scene`) so
    /// downstream consumers (HUD, diagnostics, save snapshots) can surface
    /// the current scene without re-walking the [`legaia_engine_scene_host::scene_host::SceneHost`].
    pub fn set_active_scene_label(&mut self, label: impl Into<String>) {
        self.active_scene_label = label.into();
        // An ironman run's autosave falls due at each scene entry.
        self.run_rules_scene_entered();
        // An active expansion pack's enter-scene objectives.
        if self.expansion.is_active() {
            let scene = self.active_scene_label.clone();
            self.expansion_notify(legaia_engine_expansion::quest::QuestEvent::SceneEntered(
                scene,
            ));
        }
    }

    /// Display name for a party slot - the name-entry result if one was
    /// committed, otherwise the template default seeded at
    /// [`Self::seed_starting_party`]. Empty string when the slot is unknown.
    pub fn party_name(&self, slot: usize) -> &str {
        self.party
            .party_names
            .get(slot)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Open the name-entry overlay for `slot`, seeded with the slot's current
    /// display name (e.g. the template `Vahn`). Mirrors the opening `town01`
    /// script's lead-character naming prompt. The host drives it each frame
    /// with [`Self::step_name_entry`] and renders from [`legaia_engine_menus::party_state::PartyState::name_entry`].
    ///
    /// The screen also holds the frame-step floor at `1` while it is open and
    /// hands the scene's floor back on close
    /// ([`legaia_engine_menus::name_entry::NameEntry::saved_frame_step_floor`]).
    /// The floor falls in the screen's own second frame, not in the script
    /// op ([`Self::lower_name_entry_floor`]).
    pub fn open_name_entry(&mut self, slot: usize) {
        let initial = self.party_name(slot).to_string();
        // The disc's advance table rides in so the append arm applies
        // retail's 57 px width cap as well as its nine-glyph bound.
        // A PAL disc seats its own letter grid and measures by its menu
        // face's table (`DiscTables::name_entry_grid`, `menu_glyph_widths`).
        let mut entry = legaia_engine_menus::name_entry::NameEntry::new(slot, &initial)
            .with_scus_widths(self.tables.scus.as_deref())
            .with_widths(self.tables.menu_glyph_widths);
        if let Some(grid) = self.tables.name_entry_grid.clone() {
            entry = entry.with_grid(grid);
        }
        entry.saved_frame_step_floor = Some(self.clock.frame_step_floor);
        entry.open_window(self.clock.frame_step);
        entry.frames_to_floor = 2;
        self.field_vm.submode_screen.repeat = Default::default();
        self.party.name_entry = Some(entry);
    }

    /// A game frame opens under the naming screen: count its state machine's
    /// frames to the one that lowers the step floor.
    ///
    /// The script op spawns the screen's actor, which first ticks on the next
    /// frame. That frame runs state `0`, which saves the floor
    /// (`0x801F0468`); the frame after runs state `1`, which stores `1`
    /// (`0x801F0488`). The pacer reads the floor at that frame's end, so the
    /// scene's own step still times both frames.
    ///
    /// REF: FUN_801F03F0, FUN_80016B6C
    pub(in crate::world) fn lower_name_entry_floor(&mut self) {
        if let Some(entry) = self.party.name_entry.as_mut()
            && entry.frames_to_floor > 0
        {
            entry.frames_to_floor -= 1;
            if entry.frames_to_floor == 0 {
                self.install_frame_step_floor(1);
            }
        }
    }

    /// `true` while the name-entry overlay is active.
    pub fn name_entry_active(&self) -> bool {
        self.party.name_entry.is_some()
    }

    /// Advance the active name-entry overlay by one input frame. On commit
    /// (the player confirms "Is this name okay?") the entered name is written
    /// into [`legaia_engine_menus::party_state::PartyState::party_names`] for the entry's slot, the session is closed,
    /// and `true` is returned so the host can resume the field script.
    /// Returns `false` while the overlay stays open (or when none is active).
    pub fn step_name_entry(
        &mut self,
        input: legaia_engine_menus::name_entry::NameEntryInput,
    ) -> bool {
        let Some(entry) = self.party.name_entry.as_mut() else {
            return false;
        };
        let cue = entry.step(input);
        match cue {
            Some(cue) if cue.pushes() => self.push_sfx_cue(cue.id()),
            Some(cue) => self.replace_last_sfx_cue(cue.id()),
            None => {}
        }
        let Some(entry) = self.party.name_entry.as_mut() else {
            return false;
        };
        if entry.state == legaia_engine_menus::name_entry::NameEntryState::Done {
            self.commit_name_entry();
            self.close_name_entry();
            true
        } else {
            false
        }
    }

    /// Write the entered name to the party's names and to the record, so the
    /// committed name survives a save/load round trip - retail's carrier is
    /// the record's `+0x2A7`, not a side table.
    fn commit_name_entry(&mut self) {
        let Some(entry) = self.party.name_entry.as_ref() else {
            return;
        };
        let slot = entry.char_index;
        let name = entry.committed_name();
        if self.party.party_names.len() <= slot {
            self.party.party_names.resize(slot + 1, String::new());
        }
        self.party.party_names[slot] = name.clone();
        if let Some(rec) = self.party.roster.members.get_mut(slot) {
            rec.set_name(&name);
        }
    }

    /// Take the screen down and hand the scene its frame-step floor back.
    pub fn close_name_entry(&mut self) {
        if let Some(entry) = self.party.name_entry.take()
            && let Some(floor) = entry.saved_frame_step_floor
        {
            self.install_frame_step_floor(floor);
        }
    }

    /// Run the prompt, pad up, until its window stands still or has left:
    /// what a test or a probe waits out before it presses.
    pub fn settle_name_entry_slide(&mut self) {
        while self.party.name_entry.as_ref().is_some_and(|e| {
            !e.takes_input() || e.state == legaia_engine_menus::name_entry::NameEntryState::Done
        }) {
            self.input.pump_held(0);
            self.step_name_entry_pad(0);
        }
    }

    /// One vsync of the naming prompt. `true` on the vsync the name commits;
    /// the window then slides out and the prompt closes behind it. Every
    /// host's naming input comes through here.
    ///
    /// By default the prompt runs a frame a vsync on the host's just-pressed
    /// word `edge` with the window kernel's cursor auto-repeat this pump
    /// raised folded into the d-pad. In the retail-faithful mode it runs
    /// retail's frames: one vsync while the grid is up, the scene's own step
    /// under the confirm, each reading the pad the frame before sampled at
    /// its end and the cursor word its window walk left (`_DAT_8007BB84`,
    /// repeating after `0x14` vsyncs and every three).
    ///
    /// REF: FUN_801F03F0, FUN_80031D00, FUN_8001822C
    pub fn step_name_entry_pad(&mut self, edge: u16) -> bool {
        use legaia_engine_menus::name_entry::NameEntryInput;
        use legaia_engine_system::pad::retail_packed;
        let immediate = self.toggles.immediate_pad || self.input.screen_immediate();
        let repeat = self.input.take_menu_repeat();
        let Some(entry) = self.party.name_entry.as_mut() else {
            return false;
        };
        let (input, vsyncs) = if immediate {
            (NameEntryInput::from_pad_words(edge, edge | repeat), 1)
        } else {
            if entry.frame.wait > 0 {
                entry.frame.wait -= 1;
                return false;
            }
            let last = entry.frame.last;
            let held = self.input.screen_held_back(usize::from(last) + 1);
            let edge = held & !std::mem::replace(&mut entry.frame.held, held);
            let cursor = self.field_vm.submode_screen.repeat.pass(
                retail_packed(edge).into(),
                retail_packed(held).into(),
                last,
                true,
            );
            let input = NameEntryInput::from_pad_words(edge, retail_packed(cursor as u16));
            (input, last)
        };
        let step = entry.step_frame(input, vsyncs);
        if !immediate {
            let scene = entry.saved_frame_step_floor.unwrap_or(1).max(1);
            entry.frame.last = if entry.frame.scene_step { scene } else { 1 };
            entry.frame.wait = entry.frame.last - 1;
        }
        match step.cue {
            Some(cue) if cue.pushes() => self.push_sfx_cue(cue.id()),
            Some(cue) => self.replace_last_sfx_cue(cue.id()),
            None => {}
        }
        if step.committed {
            self.commit_name_entry();
        }
        if step.closed {
            self.close_name_entry();
        }
        step.committed
    }

    /// A narration page's text with its name escapes resolved: the
    /// dialog renderer's `0xC1..=0xC7` pairs read the same live tables a
    /// box does ([`Self::dialog_substitutions`]), so Ozma's `vozz` crawl
    /// greets the player's own name for Gala (`C1 02`).
    pub fn narration_page_text(&self, raw: &[u8]) -> String {
        let subs = self.dialog_substitutions(raw);
        let mut out = String::new();
        let mut i = 0;
        while i < raw.len() {
            let b = raw[i];
            if (0xC1..=0xC7).contains(&b) && i + 1 < raw.len() {
                let key = match b {
                    0xC2 | 0xC4 => 2,
                    k => k - 0xC0,
                };
                if let Some(name) = subs.as_ref().and_then(|m| m.get(&(key, raw[i + 1]))) {
                    // Glyph bytes, each kept as the `char` of its value.
                    out.extend(name.iter().map(|&b| b as char));
                }
                i += 2;
                continue;
            }
            out.push(b as char);
            i += 1;
        }
        out
    }

    /// Install the opening-cutscene narration presenter with `pages` (the
    /// inline subtitle pages decoded from the scene MAN's cutscene-timeline
    /// script; see [`legaia_engine_field::man_field_scripts::collect_partition_narration`]).
    /// A presenter with no pages installs nothing - a scene that carries no
    /// inline narration simply never shows one. The host renders the active
    /// page from [`crate::world::CutsceneState::narration`]; [`Self::tick`] advances its
    /// per-page timer.
    pub fn open_cutscene_narration(&mut self, pages: Vec<String>) {
        self.open_crawl(pages, None);
    }

    /// Open a crawl the op aimed at `target` (its target byte, or
    /// [`legaia_scene_formats::cutscene_text::OWN_CONTEXT_CRAWL`] for the
    /// own-context form): the arm halt-acquires that context
    /// (`ori v0,v0,0x400` at `0x801E1F24`) and links the roller to it
    /// (`sw s5,0x94(v0)` at `0x801E1F80`), which the roller frees as it
    /// retires its last page (`0x800376F4..0x80037710`). A target that names
    /// a channel has its `0x400` raised here; the player and the opener's
    /// own context keep no word for it in the port, and their waits read the
    /// roller ([`Self::cutscene_narration_active`]).
    ///
    /// REF: FUN_801DE840 (0x801E1F18..0x801E1F84), FUN_80037174
    pub fn open_cutscene_narration_on(&mut self, pages: Vec<String>, target: u8) {
        if pages.is_empty() {
            return;
        }
        self.open_crawl(pages, Some(target));
        if let Some(ci) = Self::crawl_parent_channel(&self.field_vm.channels, target) {
            self.field_vm.channels[ci].ctx.flags |= 0x400;
        }
    }

    /// The channel a crawl op's target byte names, whose `0x400` stands for
    /// the roller's parent: `None` for the player, the system context and
    /// the own-context form, whose opener keeps its own word.
    pub(crate) fn crawl_parent_channel(
        channels: &[legaia_engine_field::field_channels::FieldChannel],
        target: u8,
    ) -> Option<usize> {
        if target == legaia_scene_formats::cutscene_text::OWN_CONTEXT_CRAWL {
            return None;
        }
        legaia_engine_field::field_channels::resolve_target(channels, target)
    }

    /// Clear the halt bit of every crawl parent a retirement or a kill
    /// released ([`crate::world::CutsceneState::crawl_released`]) on the
    /// channel set `channels`: the roller's `and v0,v0,-0x401` on its
    /// `+0x94` (`0x80037704..0x80037710`), the kill's on the same word
    /// (`0x801E345C..0x801E3468`).
    ///
    /// PORT: FUN_80037174 (0x800376F4..0x80037710)
    pub(crate) fn release_crawl_parents(
        released: &mut Vec<u8>,
        channels: &mut [legaia_engine_field::field_channels::FieldChannel],
    ) {
        for target in released.drain(..) {
            if let Some(ci) = Self::crawl_parent_channel(channels, target) {
                channels[ci].ctx.flags &= !0x400;
            }
        }
    }

    fn open_crawl(&mut self, pages: Vec<String>, parent: Option<u8>) {
        if pages.is_empty() {
            return;
        }
        // The crawl geometry is the config block the scene's seed op left
        // (`CutsceneState::narration_seed`), at the world's own game-tick
        // cadence: the opening scenes' prescripts raise the frame-step floor
        // `DAT_8007B9D8` to 3 through move-VM ext sub-op `0x2F` (opdeene's
        // record 16), which is what the capture reads - so no per-roller
        // override is needed.
        let roller = legaia_engine_field::cutscene_narration::CutsceneNarration::with_seed(
            pages,
            self.cutscene.narration_seed,
            u16::from(self.clock.frame_step),
        );
        self.cutscene.narration = Some(match parent {
            Some(p) => roller.with_parent(p),
            None => roller,
        });
        self.field_vm.roller_linked_tick = Some(self.frame);
        // Monotonic "which crawl block is showing" counter. Because a
        // non-blocking crawl lets the next block open the very tick the prior
        // one scrolls out (continuous crawl, no blank frame), a rising-edge
        // `active && !was_active` observer can miss a block; observers count
        // this instead. Never reset within a scene's opening.
        self.cutscene.narration_seq = self.cutscene.narration_seq.wrapping_add(1);
    }

    /// `true` while the opening-cutscene narration is on screen (not yet
    /// stepped past its last page). Hosts gate the prologue hand-off on this:
    /// the narration plays first, the Rim Elm hand-off follows.
    pub fn cutscene_narration_active(&self) -> bool {
        self.cutscene
            .narration
            .as_ref()
            .is_some_and(|n| !n.is_complete())
    }

    /// The full-scene colour grade the current scene renders through, or
    /// `None` for the natural-colour default. The opening prologue cutscene
    /// scenes (`opdeene` / `opstati` / `opurud`) return
    /// [`legaia_engine_system::fade::ColorGrade::PROLOGUE_SEPIA`] so the whole 3D scene draws
    /// through the warm gold multiply tint while the narration text stays
    /// white - the
    /// retail cold-boot capture shows the grade persisting across all three
    /// legs and dropping for the full-colour `map01` fly-in + `town01`. Hosts
    /// stage this into the renderer each frame (e.g. `set_color_grade`).
    ///
    /// This mirrors retail keying the dim-ambient + gold far-colour grade on
    /// the cutscene scenes and clearing it for the interactive field - see
    /// [`legaia_engine_system::fade::ColorGrade`] for the traced GTE mechanism.
    pub fn scene_color_grade(&self) -> Option<legaia_engine_system::fade::ColorGrade> {
        if matches!(
            self.active_scene_label.as_str(),
            "opdeene" | "opstati" | "opurud"
        ) {
            Some(legaia_engine_system::fade::ColorGrade::PROLOGUE_SEPIA)
        } else {
            None
        }
    }

    /// The per-render-node depth-cue pull the current scene renders through,
    /// or `None` for the identity default. Keyed on the same prologue scene
    /// gate as [`Self::scene_color_grade`]: retail stages a gold DPCS far
    /// colour + depth-graded `IR0` per render node across the opening's
    /// narration beats (crushing far scenery toward gold) and neutral values
    /// on the interactive field, where the cue is the identity. Hosts stage
    /// this each frame (`set_depth_cue_ramp` / `clear_depth_cue_ramp`) - see
    /// [`legaia_engine_system::fade::DepthCueRamp`] for the traced mechanism.
    pub fn scene_depth_cue(&self) -> Option<legaia_engine_system::fade::DepthCueRamp> {
        self.scene_color_grade()
            .map(|_| legaia_engine_system::fade::DepthCueRamp::PROLOGUE_GOLD)
    }

    /// This frame's whole grade staging, the three renderer arms both play
    /// hosts set every frame: the colour grade, the palette-collapse mode and
    /// the depth-cue ramp.
    ///
    /// A prologue grade is staged as the palette-collapse mode - the retail
    /// mechanism's true altitude: the two `4C E6` HSV ops rewrite the scene's
    /// uploaded CLUTs and resident TMD colour words to the gold law, which the
    /// shaders apply per texel / packet colour - with the depth-cue ramp
    /// beside it; every other frame stages the identity on all three. The
    /// native window and the play page each spelled this mapping out.
    pub fn frame_grade(&self) -> FrameGrade {
        match self.scene_color_grade() {
            Some(g) => FrameGrade {
                gold: g.gold,
                strength: g.strength,
                palette_collapse: true,
                depth_cue: self.scene_depth_cue(),
            },
            None => FrameGrade {
                gold: [1.0; 3],
                strength: 0.0,
                palette_collapse: false,
                depth_cue: None,
            },
        }
    }

    /// The op `0x4C 0x12` global tint currently in force
    /// (`DAT_8007BCB8/B9/BA`, normalized; `None` = neutral).
    ///
    /// It is **not** a frame multiply. A disc-wide reference scan finds one
    /// reader, the fog particle update `FUN_8003F3FC` (`0x8003F558` /
    /// `0x8003F588` / `0x8003F5B8`); every other site is the op's own ramp or
    /// a reset. `retona_field_card_boot` holds the word at `27` mid-arrival
    /// over a full-brightness frame. So the hosts stage it into no colour
    /// grade: it reaches the fog sheets (`World::fog_render_step`) and the
    /// non-retail volumetric fog, which follows it so the two fade together.
    ///
    /// The op `0x34` sub-0 screen effect is deliberately NOT composed in:
    /// the retail cold-boot capture holds the lit villager tableau across
    /// the whole span where the opening timeline's
    /// `34 01 00 00 00 28 00` → `34 05 FF FF FF 5A 00` pair would black a
    /// full-screen fade, which falsifies the "op 0x34 = screen fade"
    /// reading. That op spawns a colour tween whose per-frame
    /// `FUN_80024EE4` push is its own layer - read it off
    /// [`crate::world::World::screen_tint_pushes`].
    pub fn scene_screen_tint(&self) -> Option<[f32; 3]> {
        self.presentation.tint.as_ref().map(|t| t.factor())
    }

    /// Arm the prologue cutscene -> Rim Elm handoff.
    ///
    /// In retail the opening cutscene scene `opdeene` runs a scripted
    /// timeline (a field-VM record in the MAN's third record partition)
    /// that ends with `GFLAG_SET 26` - field-VM op `0x2E` with operand
    /// `0x1A`, which sets bit 26 (`0x0400_0000`) of the scratchpad flag
    /// word `_DAT_1F800394` (the engine's [`legaia_engine_system::story_flag_state::StoryFlagState::story_flags`]) right
    /// after staging the closing camera + actor moves. Once that bit is
    /// set, the per-frame field controller `FUN_801D1344` waits for the
    /// player's confirm press and then issues a name-based scene-change
    /// packet to `town01` (see [`Self::take_prologue_handoff`]).
    ///
    /// The engine doesn't yet replay that cutscene timeline (only record
    /// 0 of the scene runs), so callers arm the bit explicitly when they
    /// enter `opdeene` live. This sets exactly the flag the retail
    /// `GFLAG_SET 26` would, so the downstream gate stays faithful.
    // REF: FUN_801D1344
    pub fn arm_prologue_handoff(&mut self) {
        self.flags.story_flags |= PROLOGUE_HANDOFF_FLAG;
    }

    /// Arm the prologue -> Rim Elm hand-off **only when** the scene's MAN
    /// cutscene timeline actually issues the `GFLAG_SET 26` write the retail
    /// hand-off gate waits on.
    ///
    /// This is the data-driven companion to [`Self::arm_prologue_handoff`]:
    /// instead of blindly raising the bit on scene entry, the engine walks
    /// the scene MAN's partition-2 records (the cutscene timelines) for a
    /// `GFLAG_SET` of [`PROLOGUE_HANDOFF_BIT`] via
    /// [`legaia_engine_field::man_field_scripts::walk_partition_gflag_sites`] and arms only
    /// when it is present - so a cutscene scene that never issues that write
    /// can never produce a false hand-off. Returns `true` when it armed.
    ///
    /// The engine doesn't yet tick `opdeene`'s partition-2 cutscene records
    /// frame-by-frame (the camera + actor `MoveTo`s that precede the flag
    /// write), so this confirms the arming op exists in the real disc
    /// bytecode and sets exactly the bit the executed `GFLAG_SET` would.
    /// Pairs with [`Self::take_prologue_handoff`] for the confirm-press gate.
    // REF: FUN_801D1344
    pub fn arm_prologue_handoff_from_man(
        &mut self,
        man_file: &legaia_scene_formats::man_section::ManFile,
        man: &[u8],
    ) -> bool {
        let armed =
            legaia_engine_field::man_field_scripts::walk_partition_gflag_sites(man_file, man, 2)
                .iter()
                .any(|s| s.set && s.bit as u32 == PROLOGUE_HANDOFF_BIT);
        if armed {
            self.arm_prologue_handoff();
        }
        armed
    }

    /// Poll the prologue cutscene -> Rim Elm handoff gate.
    ///
    /// Faithful port of the one-shot block in `FUN_801D1344`:
    ///
    /// ```c
    /// if (_DAT_8007b868 == 0 && (_DAT_1f800394 & 0x4000000) && (_DAT_8007b850 & 0x100)) {
    ///     ... fade; town01 entry coords (0xec0, 0x2dc0); ...
    ///     _DAT_1f800394 &= 0xfbffffff;            // fire-once: clear bit 26
    ///     func_0x8001fd44(s_town01_801ce82c, 3);  // name-based scene change
    /// }
    /// ```
    ///
    /// Returns the skip target scene ([`legaia_game_tables::new_game::OPENING_SCENE`]
    /// = `town01`) once - when the opening cutscene chain is playing
    /// ([`crate::world::CutsceneState::opening_chain_active`], set at the `opdeene` entry and carried
    /// through its `opstati` / `opurud` legs), the trigger bit is set
    /// ([`Self::arm_prologue_handoff`] - `opdeene`'s timeline raises it near
    /// its top, so the skip is available almost immediately), and the caller
    /// reports the skip press this frame - a held Select
    /// ([`crate::world::prologue_skip_held`]). This is the retail
    /// intro-SKIP: the packet fires mid-narration too (the roller is
    /// timer-driven, not confirm-paced). Clears the bit so it fires once,
    /// exactly as retail clears `0x4000000`, and tears down the playing
    /// narration / timeline. Returns `None` otherwise. The host issues the
    /// actual scene change (the engine's equivalent of the scene-change
    /// packet) on a `Some`.
    /// Abandon the opening cutscene chain wholesale, without arming the
    /// `town01` opening the intro-skip arms: the narration roller, the title
    /// card, the running timeline, any scene change it had queued, and the
    /// chain flag itself. Returns whether a chain was live.
    ///
    /// What a **user-initiated** direct scene entry owes - the browser play
    /// page's scene picker - as distinct from the chain's own hand-offs: a
    /// picked scene must be that scene's free-roam, not the next leg of an
    /// opening the picker interrupted. With the flag still set, the picked
    /// scene's arrival tile spawned its trigger record as a chain leg
    /// (`spawn_arrival_trigger_record`) and `town01` installed its opening
    /// sweep, so the "interrupted" cutscene simply continued elsewhere.
    /// Entering `opdeene` re-arms the chain as ever.
    pub fn abandon_opening_chain(&mut self) -> bool {
        let was_live = self.cutscene.opening_chain_active
            || self.cutscene_timeline_active()
            || self.cutscene.narration.is_some();
        self.cutscene.narration = None;
        self.cutscene.card = None;
        self.cutscene.timeline = None;
        self.pending_named_scene_transition = None;
        self.scene_transition_hold = None;
        self.cutscene.opening_chain_active = false;
        self.cutscene.entering_town01_opening = false;
        self.cutscene.prologue_skip_fade = None;
        was_live
    }

    /// Take out everything [`Self::abandon_opening_chain`] would drop, for a
    /// host whose next start may come to nothing
    /// ([`Self::put_back_running_script`]).
    pub fn take_running_script(&mut self) -> RunningScript {
        let c = &mut self.cutscene;
        RunningScript {
            narration: c.narration.take(),
            card: c.card.take(),
            timeline: c.timeline.take(),
            transition: self.pending_named_scene_transition.take(),
            hold: self.scene_transition_hold.take(),
            opening_chain_active: std::mem::take(&mut c.opening_chain_active),
            entering_town01_opening: std::mem::take(&mut c.entering_town01_opening),
            prologue_skip_fade: c.prologue_skip_fade.take(),
        }
    }

    /// The start that interrupted the scene came to nothing and the scene
    /// goes on: its script does too. A door whose fade had already covered
    /// the screen would otherwise stay black, with nothing left to load.
    pub fn put_back_running_script(&mut self, script: RunningScript) {
        let c = &mut self.cutscene;
        c.narration = script.narration;
        c.card = script.card;
        c.timeline = script.timeline;
        c.opening_chain_active = script.opening_chain_active;
        c.entering_town01_opening = script.entering_town01_opening;
        c.prologue_skip_fade = script.prologue_skip_fade;
        self.pending_named_scene_transition = script.transition;
        self.scene_transition_hold = script.hold;
    }

    /// Whether a held Select would skip the opening on this frame
    /// ([`Self::step_prologue_skip`]'s press arm): the opening chain is
    /// playing, its trigger bit is up and no skip fade is already running.
    /// A read-only query for the hosts' "hold Select to skip" hint, so the
    /// hint shows exactly while the press works.
    pub fn prologue_skip_ready(&self) -> bool {
        self.cutscene.opening_chain_active
            && self.cutscene.prologue_skip_fade.is_none()
            && self.flags.story_flags & PROLOGUE_HANDOFF_FLAG != 0
    }

    /// One tick of the intro skip as the play hosts run it: the press
    /// ([`crate::world::prologue_skip_held`]) does what `FUN_801D1344` does on
    /// its frame - a `0x3C`-frame fade to black (`FUN_801D58F0(2, 0,
    /// 0xFFFFFF, 0, 0x3C, -1)`, held), the player's movement lock
    /// (`+0x10 |= 0x80000` at `0x801D1590..0x801D159C`) and the one-shot
    /// clear of bit 26 - and the hand-off to `town01` follows once the fade
    /// has run. Retail posts its scene packet on the press frame too, but the
    /// load behind it keeps the screen black for some 380 vsyncs before
    /// `town01` fades in (a PCSX-Redux film of the `s1_newgame_field` state
    /// with Select held: black by about 50 vsyncs after the press); the port
    /// enters the scene once the fade lands, its load holds being the host's.
    ///
    /// Returns the scene to enter on the tick the hand-off is due.
    // REF: FUN_801D1344, FUN_801D58F0
    pub fn step_prologue_skip(&mut self, held_select: bool) -> Option<&'static str> {
        if let Some(left) = self.cutscene.prologue_skip_fade {
            let left = left.saturating_sub(1);
            if left > 0 {
                self.cutscene.prologue_skip_fade = Some(left);
                return None;
            }
            self.cutscene.prologue_skip_fade = None;
            // The held fade has done its work; the scene behind it brings
            // its own entry.
            self.presentation.fade = None;
            return Some(self.finish_prologue_handoff());
        }
        if held_select
            && self.flags.story_flags & PROLOGUE_HANDOFF_FLAG != 0
            && self.cutscene.opening_chain_active
        {
            self.flags.story_flags &= !PROLOGUE_HANDOFF_FLAG;
            legaia_engine_system::fade::spawn_fade(
                &mut self.presentation.fade,
                &PROLOGUE_SKIP_FADE,
                0,
            );
            if let Some(slot) = self.player_actor_slot
                && let Some(actor) = self.actors.get_mut(slot as usize)
            {
                actor.move_state.flags |= legaia_engine_field::field_warp_tile::MOVEMENT_LOCK;
            }
            self.cutscene.prologue_skip_fade = Some(PROLOGUE_SKIP_FADE.duration as u16);
        }
        None
    }

    /// The skip's tail: tear the opening down and name `town01`.
    fn finish_prologue_handoff(&mut self) -> &'static str {
        // Tear down whatever leg of the opening is mid-flight - the skip
        // abandons the remaining narration + choreography wholesale.
        self.abandon_opening_chain();
        // Mark the upcoming `town01` entry as the new-game opening so it
        // installs the opening cutscene timeline (which opens name entry at
        // its pinned op-`0x49`); a normal `town01` visit never sets this.
        self.cutscene.entering_town01_opening = true;
        legaia_game_tables::new_game::OPENING_SCENE
    }

    // REF: FUN_801D1344
    // REF: FUN_8001FD44
    pub fn take_prologue_handoff(&mut self, confirm: bool) -> Option<&'static str> {
        if confirm
            && self.flags.story_flags & PROLOGUE_HANDOFF_FLAG != 0
            && self.cutscene.opening_chain_active
        {
            self.flags.story_flags &= !PROLOGUE_HANDOFF_FLAG;
            Some(self.finish_prologue_handoff())
        } else {
            None
        }
    }

    /// Load the opening-cutscene timeline record from the scene MAN as a
    /// spawned field-VM context, so its camera path + actor moves play and the
    /// closing `GFLAG_SET 26` fires by execution.
    ///
    /// Finds the partition-2 (cutscene-timeline) record that issues the
    /// [`PROLOGUE_HANDOFF_BIT`] `GFLAG_SET` via
    /// [`legaia_engine_field::man_field_scripts::walk_partition_gflag_sites`], resolves its
    /// named-record span with
    /// [`legaia_engine_field::man_field_scripts::partition_record_span`] (the partition-2
    /// header decode), and slices the record body from its `script_start` so
    /// relative jumps wrap against the record base (retail
    /// `buffer_base = script_start`). The spawned context begins at the
    /// record's first-opcode offset (`pc0`).
    ///
    /// Returns `true` when a timeline was installed. Returns `false` (no
    /// matching record, or span resolution failed) so the caller can fall back
    /// to the static hand-off arm ([`Self::arm_prologue_handoff_from_man`]).
    // REF: FUN_8003BDE0
    // REF: FUN_801D1344
    pub fn load_cutscene_timeline_from_man(
        &mut self,
        man_file: &legaia_scene_formats::man_section::ManFile,
        man: &[u8],
    ) -> bool {
        let Some(record_idx) =
            legaia_engine_field::man_field_scripts::walk_partition_gflag_sites(man_file, man, 2)
                .into_iter()
                .find(|s| s.set && s.bit as u32 == PROLOGUE_HANDOFF_BIT)
                .map(|s| s.record)
        else {
            return false;
        };
        if !self.install_cutscene_timeline_record(man_file, man, 2, record_idx, false) {
            return false;
        }
        // opdeene's terminal `GFLAG_SET 26` arms the `town01` hand-off; mark the
        // timeline so its completion / frame-cap safety net does so.
        if let Some(tl) = self.cutscene.timeline.take() {
            self.cutscene.timeline = Some(tl.arming_prologue_handoff());
        }
        true
    }

    /// `true` when story flag `flag` is set in the partition-2 gate bitmap
    /// (retail `DAT_80085758`). That base is the **system-flag bank** the
    /// field VM's `0x50`/`0x60`/`0x70` SET/CLEAR/TEST opcodes operate on
    /// ([`legaia_engine_system::story_flag_state::StoryFlagState::system_flags`], same `byte = flag >> 3`,
    /// `bit = 0x80 >> (flag & 7)` addressing - `FUN_8003BDE0`'s test), so the
    /// gate check and the VM writes share one store. It also sits at offset
    /// `0x158` of the `0x80085600..0x80085800` save-bitmap window
    /// ([`legaia_engine_system::story_flag_state::StoryFlagState::story_flag_bits`]); the save/load paths sync that overlap so
    /// gate state persists (see `WorldSaveState::save_full` (`legaia-engine-save-state`) / `WorldSaveState::load_full` (`legaia-engine-save-state`)).
    // REF: FUN_8003BDE0
    pub fn p2_gate_flag_set(&self, flag: u16) -> bool {
        self.system_flag_test(flag)
    }

    /// The system-flag write that opens every scene load: the MAN installer
    /// raises flag [`MAN_LOAD_FLAG`] before it reads a byte of the MAN
    /// (`lbu v0,0x1618(v1)` / `ori v0,v0,0x1` / `sb v0,0x1618(v1)` at
    /// `0x8003AEEC..0x8003AEF8`, `v1 = 0x80084140`, so byte `0x80085758`
    /// bit `0x01` - flag `7` under the `0x80 >> (idx & 7)` law). No shipped
    /// script clears it, so from the first scene of a New Game on it is
    /// always up.
    ///
    /// What it gates is the developer leftovers: partition-2 records whose
    /// C1 list names flag `7` ([`Self::p2_record_gates_pass`]), which retail
    /// therefore never spawns - `town01` / `town0c`'s `サウンド外` /
    /// `サウンド内` walk-on records (a bare "Greetings." box) among them.
    ///
    /// The loader's next write is to flag `0x16`: cleared
    /// (`andi a0,v0,0xfd` on byte `0x8008575A`, `0x8003AEFC..0x8003AF0C`), or
    /// under the boot latch `DAT_8007B71C` raised, with the latch cleared and
    /// `0x80` added to the entry X word `0x80073EF4`
    /// (`0x8003AF10..0x8003AF28`). So the flag reads "this is the first scene
    /// since boot": a cold-booted New Game holds it in `opdeene` and a card
    /// load in the save's scene (the free-running comparison counts it in
    /// both starts). The port seats the latch where a run leaves the title
    /// ([`World::man_load_boot_latch`]). No scene script on the disc tests or
    /// writes flag `0x16`, and the entry X word is not carried.
    ///
    /// The MAN loader's equipment re-bake: `FUN_8003AEB0` calls the stat and
    /// ability rebuild `FUN_80042558` as it walks the scene's MAN
    /// (`jal 0x80042558` at `0x8003B2B8`), so every field / world-map scene
    /// entry re-derives the party's ability words from the eight equipment
    /// slots. It is what ends a stale passive left by the `4C 52` take-item
    /// fallback (`FUN_800430AC` strips a worn accessory with no rebuild), so
    /// a field reader such as the encounter-rate modifiers sees the item gone
    /// from the next scene on.
    ///
    /// PORT: FUN_8003AEB0 (`0x8003B2B8`)
    pub fn man_load_equipment_rebake(&mut self) {
        self.refresh_party_ability_bits();
    }

    /// PORT: FUN_8003AEB0 (`0x8003AEEC..0x8003AEF8`)
    pub fn man_load_entry_flags(&mut self) {
        self.system_flag_set(MAN_LOAD_FLAG);
        // PORT: FUN_8003AEB0 (`0x8003AEFC..0x8003AF28`)
        self.man_load_first_scene = std::mem::take(&mut self.man_load_boot_latch);
        self.reapply_man_load_entry_flags();
    }

    /// The flags [`Self::man_load_entry_flags`] wrote, again: a card load
    /// re-applies the save's bank over the scene it landed in, where retail
    /// restores the bank first and runs the loader over it.
    pub fn reapply_man_load_entry_flags(&mut self) {
        self.system_flag_set(MAN_LOAD_FLAG);
        if self.man_load_first_scene {
            self.system_flag_set(MAN_LOAD_FIRST_SCENE_FLAG);
        } else {
            self.system_flag_clear(MAN_LOAD_FIRST_SCENE_FLAG);
        }
    }

    /// Evaluate a partition-2 record's C1 / C2 story-flag gates: C1 blocks
    /// the spawn if ANY listed flag is set (the one-shot mechanism); C2
    /// requires ALL listed flags set. Empty lists pass.
    // REF: FUN_8003BDE0
    pub fn p2_record_gates_pass(&self, c1: &[u16], c2: &[u16]) -> bool {
        !c1.iter().any(|&f| self.p2_gate_flag_set(f))
            && c2.iter().all(|&f| self.p2_gate_flag_set(f))
    }

    /// `true` while the opening-cutscene timeline is still executing (installed
    /// and not yet complete). Diagnostics / tests read this; the hand-off gate
    /// itself keys off the scratchpad flag the timeline sets, not this.
    pub fn cutscene_timeline_active(&self) -> bool {
        self.cutscene
            .timeline
            .as_ref()
            .is_some_and(|t| !t.is_done())
    }

    /// `true` while a modal timeline that has taken a slice owns the camera.
    ///
    /// A walk-on record the tile dispatch spawns this frame has not run yet
    /// when the camera steps, and retail's field tick eases the camera on
    /// that frame all the same: the ease's gate is the engaged bit as the
    /// tick read it ahead of the pad controller (`s3`, `0x801D1694..
    /// 0x801D16C0`), and the spawn comes after the walk. Rim Elm's
    /// stand-and-press beats (`town01` P2[12..14] and their `town0b..0e`
    /// twins) re-run on every frame the player stands or walks on their
    /// tiles (`2E 13`) and end in the same slice unless the button is down,
    /// so the port saw a fresh, unstepped timeline at every camera step:
    /// the follow camera froze while the player walked along the band and
    /// jumped the distance it had fallen behind when he left it.
    ///
    /// REF: FUN_801D1344, FUN_801D1EC4, FUN_8003BDE0
    pub fn cutscene_timeline_holds_camera(&self) -> bool {
        self.cutscene
            .timeline
            .as_ref()
            .is_some_and(|t| !t.is_done() && t.stepped)
    }

    /// `true` while a spawned field-VM context holds the player - the
    /// engine's reading of retail's engaged bit `+0x10 & 0x80000` as the
    /// script runner raises it.
    ///
    /// Retail has one rule for every script context, modal or not. A record
    /// `FUN_8003BDE0` spawns gets `+0x10 |= 0x100` and a script pointer
    /// (`0x8003C088..0x8003C0AC`), so the per-actor tick `FUN_8003BC08` steps
    /// it through `FUN_80039B7C` every frame (`jal` at `0x8003BD34`). That
    /// runner counts the frame into `*(0x801C6EA4)+0xA` and raises the
    /// player's `0x80000` on **every** frame it steps a context
    /// (`0x80039DB8..0x80039DD4`), and clears it only when the count drains
    /// on the context's closing raw `0x21` (`0x80039EE8..0x80039F14`, which
    /// also drops the context's `0x100`). The field tick `FUN_801D1344` skips
    /// the pad controller `FUN_801D01B0` while the bit is up (`0x801D1694`).
    /// So a concurrent helper record refuses the pad - walking, talking and
    /// the menu button - from its first slice to its end, exactly like the
    /// modal timeline; "modal" only decides the camera and the chain's beat
    /// sequencing. A helper counts from its first slice: one installed this
    /// tick has raised nothing yet, and one that runs to its end inside a
    /// slice is dropped before the next pad read, as retail's same-frame
    /// raise-and-clear leaves the bit down. A helper a running script
    /// spawned counts from its install: the spawner's slices raised the bit,
    /// and the spawn's share of the depth keeps it up past the spawner's
    /// end ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::held_from_install`]).
    ///
    /// REF: FUN_80039B7C (the raise and the clear), FUN_8003BC08 (`0x8003BD34`),
    /// FUN_8003BDE0 (the `0x100` install), FUN_801D1344 (`0x801D1694`)
    pub fn script_context_engages_player(&self) -> bool {
        // A parked scene change holds the player too: the door record that
        // issued it is parked (`26 FF FF` / `21`) for the whole countdown and
        // keeps raising the engaged bit. So does one requested but not yet
        // held: the port drops a record that ran its `0x3F` before the host
        // drains the request into the hold, and in that gap the pad must not
        // open a talk with whoever stands by (`taiku` P2[15] ends beside the
        // NPC whose talk then rode the scene change into `map03`).
        // An expansion-pack cutscene holds the player the same way, from
        // its first frame to its last (`CutsceneRuntime::locks_player`;
        // never with no pack).
        // A Door item's session keeps the bit its menu raised: the handler
        // chain drops it once the control block's `+0x3E` is clear
        // (`0x801F1648..0x801F16A4`), which the plain close's phase 5 does
        // (`0x801ED520`) and the two travel arts' phases never do.
        // REF: FUN_801F159C, FUN_801ED308 (`0x801ED530..0x801ED578`)
        // The naming prompt parks the record that opened it, engaged bit up.
        self.name_entry_active()
            || self.expansion.cutscene.locks_player()
            || self.pause_session_active()
            || self.scene_transition_hold.is_some()
            || self.pending_named_scene_transition.is_some()
            || self.pending_scene_transition.is_some()
            || self.cutscene_timeline_active()
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.holds_player())
    }

    /// [`Self::script_context_engages_player`] as the system SM reads the
    /// engaged bit `+0x10 & 0x80000` before it opens a new pass
    /// (`0x801DA794..0x801DA7AC`): the modal timeline counts only once it
    /// has taken a slice, as a helper does. The bit is the runner's raise
    /// (`0x80039DB8..0x80039DD4`), and a walk-on record the tile dispatch
    /// spawned has raised nothing before its first frame runs, so the
    /// system node's pass on that frame still opens. `town0e`'s system
    /// script (`P1[0]`) turns the Village Elder (`CC 1E 85 00 00 F8`,
    /// `0x80037EF8..0x80037F04`) onto the player every pass; filmed
    /// (`town0e_p2_6`), its last pass is the frame `P2[6]` first runs, and
    /// the Elder faces the tile the beat stood the player on.
    ///
    /// REF: FUN_801DA51C (`0x801DA794`), FUN_80039B7C (`0x80039DB8`)
    pub fn engaged_bit_holds_system_pass(&self) -> bool {
        self.expansion.cutscene.locks_player()
            || self.pause_session_active()
            || self.scene_transition_hold.is_some()
            || self.pending_named_scene_transition.is_some()
            || self.pending_scene_transition.is_some()
            || self
                .cutscene
                .timeline
                .as_ref()
                .is_some_and(|t| t.holds_player() || self.cutscene.record_deferred && !t.is_done())
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.holds_player())
    }

    /// The player's engaged bit (`+0x10 & 0x80000`) as an actor-list handler
    /// reads it: a talk or open box, a script record that holds the player, or
    /// a fight on its way.
    pub fn player_engaged_bit(&self) -> bool {
        self.dialogue_owns_input()
            || self.engaged_bit_holds_system_pass()
            || self.encounter_owns_player()
    }

    /// `true` while a script context that has taken a slice holds the player
    /// and so owns the frame's camera: the engaged bit `+0x10 & 0x80000` as
    /// the field tick reads it ahead of the pad controller, plus a talk's
    /// own staged shot.
    ///
    /// Retail's field tick `FUN_801D1344` tests the player's engaged bit
    /// (`lw +0x10` / `and 0x80000` at `0x801D1694..0x801D169C`) before the
    /// pad controller `FUN_801D01B0`: only with it down does the free-roam
    /// branch run, latching `s3 = 1` (`0x801D16C0`), and the follow tail
    /// behind `beq s3,zero` (`0x801D17DC`) is skipped otherwise. While it is
    /// up the pad does not walk the player and the camera is whatever the
    /// record's op-`0x45` beats and mover glides leave in the globals, so the
    /// framing is authored for the whole span - the settled gaps between
    /// beats and an APPLY's ease back included. The runner
    /// `FUN_80039B7C` raises it on every frame it steps a context
    /// (`0x80039DB8..0x80039DD4`) and clears it on the closing `0x21`
    /// (`0x80039EE8..0x80039F14`).
    ///
    /// Unlike [`Self::script_context_engages_player`] (the pad refusal) this
    /// counts the modal timeline only once it has taken a slice
    /// ([`Self::cutscene_timeline_holds_camera`]), as retail's camera ease
    /// does, so a stand-and-press walk-on beat that re-spawns and ends inside
    /// one slice on every frame of its band holds nothing, and it leaves out
    /// the parked door countdown, which keeps the follow framing. A plain
    /// talk holds the pad through the dialogue channel, not here, unless it
    /// stages a shot of its own ([`Self::scripted_shot_holds_camera`]).
    ///
    /// The camera-occlusion fade (`engine-screens::field_occlusion`) stands
    /// down under it: a scripted shot frames what the script means to show.
    ///
    /// REF: FUN_801D1344 (`0x801D1694`), FUN_80039B7C
    pub fn script_holds_camera(&self) -> bool {
        self.expansion.cutscene.locks_player()
            || self.cutscene_timeline_holds_camera()
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.stepped && !tl.is_done())
            || self.scripted_shot_holds_camera()
    }

    /// `true` while a script record that holds the player has an op-`0x45`
    /// shot staged in the camera globals.
    ///
    /// The modal timeline's shots reach the hosts through the cutscene arm
    /// ([`Self::cutscene_timeline_active`]); a concurrent helper record's do
    /// not - retail has one set of globals, and the port renders a helper's
    /// beats through the follow arm, which reads those globals. The ending
    /// vignettes (`edteien` .. `edlast`, each one long `0x44`-spawned record)
    /// and `jouine`'s evolved-Cort arrival frame every shot that way. The
    /// staged set is the port's mirror of retail's staging block: op `0x45`
    /// configure merges into it and APPLY, which composes the follow pose
    /// back over it, empties it.
    ///
    /// The user's follow knobs (the distance preset, orbit, tilt and zoom)
    /// read this to stay out of a scripted shot: a shot is a framing the
    /// script authored, and scaling its eye depth by the `Far` preset showed
    /// the whole of the Sky Gardens island where retail frames the hedge maze.
    ///
    /// A talk that stages its own shot holds the camera the same way: the
    /// conversation runner raises the engaged bit for the talker's record
    /// (`FUN_80039B7C`). `town0c` P1[24], where Mei meets Noa, frames the
    /// room from beside the bed; scaled by the `Far` preset its eye stood
    /// behind the house wall, which then filled the frame, and the widened
    /// tile window drew the wall retail's crops away. `suimon`'s Water Gate
    /// Controller (`P1[4]`) stages two (`45 07 7B ..` at `+0x1E5` and
    /// `+0x214`, `H` 744 and 872) after the Yes; read as a follow frame they
    /// took the `Far` preset's depth and pulled back past the scene's edge,
    /// where retail frames the gate towers edge to edge.
    pub fn scripted_shot_holds_camera(&self) -> bool {
        !self.camera.state.params.is_empty()
            && (self.script_context_engages_player()
                || self.dialog.inline.as_ref().is_some_and(|id| id.staged_shot))
    }

    /// `true` while a dialogue engagement owns the pad and the player.
    ///
    /// The engine has **two** dialogue channels and either one can be live on
    /// its own. [`legaia_engine_field::dialog_state::DialogState::current`] is the simplified request the probe /
    /// world map open; [`legaia_engine_field::dialog_state::DialogState::inline`] is the faithful field-VM
    /// runner ([`legaia_engine_field::inline_dialogue`]), which the ordinary NPC-talk path
    /// runs and which can hold a box open with no `current_dialog` at all -
    /// an interaction record whose prologue selects its segment never sets
    /// one. Testing only the first therefore leaves the pad live under the
    /// commonest conversation in the game.
    ///
    /// This is the engine's stand-in for retail's single answer to the same
    /// question: the player actor's engaged bit `+0x10 & 0x80000`, raised by
    /// the touch post `FUN_801D5B5C` and cleared by the dialog SM's teardown.
    /// `FUN_801D01B0` branches on it at its very first test (`0x801D01F0`),
    /// past the action-button accept, past the menu-open accept and past every
    /// movement leg - so while it is set retail neither walks the player nor
    /// opens the pause menu.
    ///
    /// Call this rather than testing either field directly: a site that tests
    /// one and not the other is the exact asymmetry this predicate exists to
    /// make unrepresentable.
    ///
    /// REF: FUN_801D01B0 (`0x801D01F0`, the engaged-bit branch), FUN_801D5B5C
    pub fn dialogue_owns_input(&self) -> bool {
        self.dialog.current.is_some()
            || self.dialog.inline.is_some()
            // A modal cutscene record parked on its text segment shows the
            // same box, and the stepper pages it on the pad (town0e
            // `P2[6]`'s ending line at `+0x61`).
            || self
                .cutscene
                .timeline
                .as_ref()
                .is_some_and(|tl| tl.dialog.is_some())
            // A spawned helper record parked on its text segment shows the
            // one shared box ([`Self::script_dialog_panel`]).
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.dialog.is_some())
    }

    /// The box of a context parked on a title card (`CC F8 89 lo hi` and its
    /// lines): the pager's own box, typing the lines under its automatic
    /// press. Hosts draw it as they draw any reading box, in the frame and at
    /// the origin the scene block's register holds
    /// ([`legaia_engine_field::dialog_state::DialogBoxRegister`]) - the
    /// opening's cards are frameless at `(0x38, 0x5A)` because their records
    /// run `4F 01 38 5A`, and `dream`'s, which run no `4F`, wear the frame at
    /// the top of the stage. `None` while a battle runs, as for
    /// [`Self::script_dialog_panel`].
    // REF: FUN_801D84D0, FUN_80039B7C
    pub fn card_pager_panel(&self) -> Option<&legaia_engine_dialog::dialog::OwnedDialogPanel> {
        if self.mode == SceneMode::Battle {
            return None;
        }
        self.cutscene
            .timeline
            .iter()
            .chain(self.field_vm.helper_contexts.iter().filter(|tl| !tl.done))
            .find_map(|tl| tl.card_pager.as_ref().map(|c| &c.0))
    }

    /// The rows a card's press left in the pager (a `0x24` continuation):
    /// drawn until the next line loads into them and scrolls them out.
    // REF: FUN_801D84D0
    pub fn card_held_panel(&self) -> Option<&legaia_engine_dialog::dialog::OwnedDialogPanel> {
        if self.mode == SceneMode::Battle {
            return None;
        }
        self.cutscene
            .timeline
            .iter()
            .chain(self.field_vm.helper_contexts.iter().filter(|tl| !tl.done))
            .find_map(|tl| tl.card_held_box.as_ref().map(|h| &h.panel))
    }

    /// Whether the pager frames a reading box this frame: a card's, a script
    /// context's or the inline talk's, with rows up or collapsing. It is the
    /// box the hosts draw (`legaia_engine_screens::dialog_screens::dialog_snapshot`).
    // REF: FUN_801D84D0
    fn reading_box_up(&self) -> bool {
        let up = |p: &legaia_engine_dialog::dialog::OwnedDialogPanel| {
            !p.page_bytes().is_empty() || p.box_collapsing()
        };
        self.card_pager_panel().is_some_and(up)
            || self.script_dialog_panel().is_some_and(up)
            || self.card_held_panel().is_some_and(up)
            || (self.mode != SceneMode::Battle
                && self.dialog.inline.as_ref().is_some_and(|i| {
                    i.panel
                        .as_ref()
                        .or(i.held_box.as_ref().map(|h| &h.panel))
                        .is_some_and(up)
                }))
    }

    /// The pager's store behind its frame draw: a one-shot frame style
    /// (`2`) is spent once a box has been framed in it. Runs at the pager's
    /// call ahead of the frame's scripts, so the frame a host drew after the
    /// last tick is the one that spends it.
    ///
    /// PORT: FUN_801D84D0 (0x801D99E8..0x801D9A00, live wiring; kernel =
    /// `DialogBoxRegister::frame_drawn`)
    pub(crate) fn spend_one_shot_box_frame(&mut self) {
        if self.dialog.box_register.style == 2 && self.reading_box_up() {
            self.dialog.box_register.frame_drawn();
        }
    }

    /// The page mark `panel` draws this frame: its strip frame, or `None`
    /// when the pager draws none ([`legaia_engine_dialog::dialog::OwnedDialogPanel::advance_icon`]).
    /// A seated frame ([`Self::seat_page_mark_frame`]) replaces the panel's
    /// own while the mark is up.
    pub fn page_mark_frame(
        &self,
        panel: &legaia_engine_dialog::dialog::OwnedDialogPanel,
    ) -> Option<u8> {
        panel
            .advance_icon()
            .map(|f| self.dialog.page_mark_seat.unwrap_or(f))
    }

    /// Seat the page mark's strip frame for the frames that follow - the
    /// retail comparison's phase alignment: which of the two frames is up is
    /// vsyncs since the box first waited, which a seed does not replay.
    pub fn seat_page_mark_frame(&mut self, frame: u8) {
        self.dialog.page_mark_seat = Some(frame & 1);
    }

    /// The dialog box a script context is showing: the modal timeline's when
    /// it has one, else the first concurrent helper's. Retail has one shared
    /// box, so hosts draw exactly this one
    /// ([`Self::drive_script_dialog`] routes the pad the same way).
    ///
    /// `None` while a battle runs. The box is drawn by the field overlay's
    /// pager (`FUN_801D84D0`, PROT 0897 at slot A `0x801CE818`), and the
    /// battle overlay (PROT 0898) is loaded over the same slot, so a context
    /// still parked on a text page when its fight starts keeps its park - the
    /// field contexts are frozen, not torn down - but nothing draws its box
    /// on the battle frame.
    // REF: FUN_801D84D0
    pub fn script_dialog_panel(&self) -> Option<&legaia_engine_dialog::dialog::OwnedDialogPanel> {
        if self.mode == SceneMode::Battle {
            return None;
        }
        self.cutscene
            .timeline
            .as_ref()
            .and_then(|tl| tl.dialog.as_ref())
            .or_else(|| {
                // The helper that claimed the box first; the others wait.
                self.field_vm
                    .helper_contexts
                    .iter()
                    .filter(|tl| !tl.done)
                    .filter_map(|tl| tl.dialog.as_ref().map(|d| (tl.dialog_claim, d)))
                    .min_by_key(|(claim, _)| *claim)
                    .map(|(_, d)| d)
            })
            .or_else(|| {
                // No box is being typed: the pager goes on drawing the one
                // its last press dispatched (`HeldBox`).
                self.cutscene
                    .timeline
                    .iter()
                    .chain(self.field_vm.helper_contexts.iter().filter(|tl| !tl.done))
                    .find_map(|tl| tl.held_box.as_ref().map(|h| &h.panel))
            })
    }

    /// Retire every box the pager drew on its press's frame only
    /// ([`HeldBox::until_next_line`] clear) for a frame on which the field
    /// does not run, so no pager call clears it.
    ///
    /// Each context drops that box at the top of its own next step, which
    /// covers every frame the field ticks. A menu-overlay session (a shop,
    /// the prize counter) suspends the field instead: the press that ran a
    /// merchant's talk into op `0x49` left its box held, and with no talk
    /// step until the screen closed the box stayed drawn over the whole shop.
    /// In retail the overlay swap replaces the pager outright, so nothing
    /// draws it once the press's frame is over. A `0x24` continuation's box
    /// is left alone: the op-`0x49` installer takes that one down
    /// ([`Self::run_submode_installer`]).
    pub fn drop_press_frame_held_boxes(&mut self) {
        self.dialog.closing_box = None;
        if let Some(id) = self.dialog.inline.as_mut() {
            drop_one_frame_held_box(&mut id.held_box);
        }
        if let Some(tl) = self.cutscene.timeline.as_mut() {
            drop_one_frame_held_box(&mut tl.held_box);
        }
        for tl in &mut self.field_vm.helper_contexts {
            drop_one_frame_held_box(&mut tl.held_box);
        }
    }

    /// Step the opening-cutscene timeline one frame.
    ///
    /// Runs the spawned cutscene context ([`legaia_engine_field::cutscene_timeline`]) through
    /// the field VM until it yields, waits, or completes - mirroring retail's
    /// run-until-`YIELD`-per-frame dispatch. Camera Configure (`0x45`) and
    /// actor MoveTo (`0x23`) ops emit the same [`legaia_engine_field::field_events::FieldEvent`]s
    /// the runtime camera folds in; the closing `GFLAG_SET 26` writes the
    /// hand-off bit through the same host path the main field VM uses, so the
    /// `town01` hand-off arms by execution.
    ///
    /// Bounded two ways so real disc bytecode can never hang the tick or stall
    /// the prologue:
    /// - a per-frame step budget caps a non-yielding loop;
    /// - a frame cap forces completion if the timeline never reaches its
    ///   closing op (e.g. it hits an op this port cannot advance past); for the
    ///   `opdeene` prologue ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::arms_prologue_handoff`])
    ///   the hand-off is then armed statically as a safety net.
    ///
    /// The `town01` opening timeline parks on op-`0x49` STATE_RESUME to open the
    /// name-entry overlay (via the op-49 host hooks); while that overlay is up
    /// the timeline is frozen (no step, no frame-cap progress) so the cutscene
    /// stays suspended exactly as retail's STATE_RESUME does.
    ///
    /// No-op when no timeline is installed or it has already completed.
    /// Step the modal cutscene timeline and every concurrent helper context
    /// **once per retail display frame**.
    ///
    /// Retail's script contexts live on actors that the per-frame actor-list
    /// walk (`FUN_8002519C`) dispatches every frame - every context gets one
    /// run-until-yield slice per frame, with no budget and no round-robin.
    /// The rate that matters is therefore the display-frame rate, and every
    /// duration a cutscene record can express is counted in display frames:
    /// op-`0x4A` `WaitFrames` accumulates `DAT_1F800393` (the frame-skip
    /// factor = the logic tick's `dt` in display frames) into `ctx[+0x54]`
    /// per visit, and the camera mover accumulates the same `dt` into its
    /// progress - so a logic tick running once per `dt` display frames credits
    /// one display frame of wait per display frame on average.
    ///
    /// The contexts are stepped on every vsync, and the wait op's credit
    /// follows retail's game frame rather than the step: the field host's
    /// frame delta is the frame's length on the vsyncs that are game frames
    /// and zero between them
    /// ([`legaia_engine_vm::frame_clock::FrameClock::script_frame_delta`]), so
    /// a wait holds for retail's `s * (ceil(N / s) - 1)` vsyncs. The
    /// narration roller counts the same display frames.
    // REF: FUN_8002519C
    // REF: FUN_801DC0BC
    pub fn step_spawned_record_contexts(&mut self) {
        if self.clock.display_frame_step != 1 {
            return;
        }
        // A last step owed since an earlier vsync is this frame's walk's; one
        // the count below defers waits for the next.
        let owed = self.field_vm.glide_lands_next_walk;
        // The mover's clock: a frame that runs past its step credits only
        // the step (`FrameClock::frame_credited`).
        if self.clock.frame_credited {
            let glide = &mut self.camera.state.glide_frames;
            let was = *glide;
            *glide = (*glide - 1).max(0);
            let due = self.clock.script_slice_due();
            // Only a landing on the frame's opening vsync is the mover's
            // step of a frame whose records already ran: retail credits the
            // whole step at once, after them in the walk. A re-armed mover
            // stepped on its arming walk, so its count runs a vsync behind
            // the mover and a count that runs out on a later vsync of the
            // frame stands for a step the same walk took: the next frame's
            // records find the mover dead. A fresh mover's count trails it
            // the other way (`FieldVmState::glide_count_trails_mover`): run
            // out on a later vsync, the mover still owes its last step to
            // the next walk, whose records find it live (`nilboa` `P2[85]`'s
            // `55`-frame third glide: the count runs out on vsync `828`, the
            // camera's last step and the record's release are the passes at
            // `829` and `831`).
            // The mover banks each frame's whole step on its opening vsync
            // and the count spends it a vsync at a time, so the two agree on
            // an opening vsync only while the frame's step is the arming
            // frame's. Armed on a step-`2` frame and run on at `4`, the
            // count trails the mover by the difference and runs out after
            // the mover's last step: `town01` `P2[3]`'s `460`-frame glide
            // takes its last step on vsync `753` with two of its count left,
            // and retail's record moves on at `757`, its next mover stepping
            // there behind the dead one. The mover has its last step behind
            // it once its credited frames since the arm reach the glide.
            //
            // The other way round, armed on a step-`4` frame and run on at
            // `3`, the count leads the mover and can run out on an opening
            // vsync with a step still owed: `map03` `P2[13]`'s `418`-frame
            // glide has banked `417` there, and retail's camera takes one
            // more step before the record's next shot starts from it.
            let mover_arrived = self
                .clock
                .credited_frames
                .saturating_sub(self.field_vm.glide_arm_credited)
                >= u64::from(self.field_vm.glide_apply);
            if was > 0 && *glide == 0 {
                if self.field_vm.glide_count_trails_mover && !mover_arrived {
                    self.field_vm.glide_lands_next_walk = true;
                } else {
                    self.field_vm.glide_landed_on_frame = due;
                    self.field_vm.dead_mover_slices = if due { 2 } else { 1 };
                }
            }
        }
        if owed && self.clock.script_slice_due() {
            self.field_vm.glide_lands_next_walk = false;
            self.field_vm.glide_landed_on_frame = true;
            self.field_vm.dead_mover_slices = 2;
        }
        self.field_vm.engaged_ahead_of_records = self.engaged_bit_holds_system_pass();
        // A boss stager's record runs on its own placement's node.
        let owner = self
            .cutscene
            .timeline
            .as_ref()
            .filter(|tl| !tl.done)
            .and_then(|tl| tl.interaction_slot);
        self.noting_flags_ahead_of(owner, Self::step_cutscene_timeline);
        self.step_helper_contexts();
        // The records have had this frame's slice: the mover's last step is
        // behind them from the next frame on.
        if self.clock.script_slice_due() {
            self.field_vm.glide_landed_on_frame = false;
            self.field_vm.dead_mover_slices = self.field_vm.dead_mover_slices.saturating_sub(1);
            self.field_vm.dead_arc_slices = self.field_vm.dead_arc_slices.saturating_sub(1);
            self.field_vm.dead_pool_slices = self.field_vm.dead_pool_slices.saturating_sub(1);
            // A roller that retired its last page lingers as a pool actor does.
            if self.field_vm.roller_linked_tick.is_some() && !self.cutscene_narration_active() {
                self.field_vm.roller_linked_tick = None;
                self.field_vm.dead_pool_slices = 2;
            }
            if self
                .field_vm
                .widget_linked_tick
                .is_some_and(|t| t != u64::MAX)
                && !self.presentation.fx.is_active()
            {
                self.field_vm.widget_linked_tick = None;
                self.field_vm.widget_linked_before = None;
                self.field_vm.dead_pool_slices = 2;
            }
        }
        self.field_vm.slice_pad = None;
    }

    /// Run the system script's owed install slice ahead of the spawned record
    /// contexts. Returns whether the arm's own system slice is already spent
    /// on this tick.
    ///
    /// Retail runs the install slice inside the MAN load: `FUN_8003AEB0`
    /// calls `FUN_8003AB2C` (`jal` at `0x8003BAD8`), which drives the
    /// dispatcher `FUN_801DE840` itself (`jal` at `0x8003AD4C`), before any
    /// actor-list pass and so before the player tick whose stale last-tile
    /// compare spawns an arrival record. The engine's first tick stands for
    /// the load's tail and the first frame together, so it opens with the
    /// slice ([`Self::run_entry_script_install_slice`]) and then runs the
    /// frame's own system pass, the script's second, where the arm always
    /// runs it.
    ///
    /// Stepping a record installed at scene entry first let the entry
    /// script's ops land over the record's. In `town01` the opening record
    /// `P2[3]` sets the visible tile window `46 24 EF F3 0A 1F`
    /// (`(-17, -13, 10, 31)`, the window `rim_elm_zoom_intro` holds) and
    /// `P1[0]`'s `46 24 F6 FA 08 0E` then replaced it with the walking window
    /// `(-10, -6, 8, 14)`, so the crop and the actor cull hid most of Rim Elm
    /// through the establishing pan.
    ///
    /// A script that opens on no `0x24` / `0x25` gets no install slice; its
    /// first pass still goes ahead of a record installed at entry, and is the
    /// tick's system slice.
    // REF: FUN_8003AB2C, FUN_8003AEB0
    pub fn step_install_slice_ahead_of_records(&mut self) -> bool {
        if self.run_entry_script_install_slice() {
            return false;
        }
        // A walk-on record the tile dispatch installed behind the last
        // frame's player tick, on a vsync with no game frame, takes its
        // first slice on this frame's walk, behind the system node, whose
        // pass opens under the engaged bit still down
        // ([`Self::engaged_bit_holds_system_pass`]). Only the tile
        // dispatch's spawn sits there
        // ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::tile_dispatch_spawn`]):
        // a record the retail-compare resume installs is one retail has been
        // running, and an extra pass ahead of it re-ran `urudre1`'s
        // region-selector arm at the seat (window `(-8, -6, 8, 9)` and
        // `0x19F` where retail holds `(-10, -6, 8, 14)`).
        if self.cutscene.timeline.as_ref().is_some_and(|t| {
            t.tile_dispatch_spawn && !t.is_done() && !t.stepped && !t.held_from_install
        }) && !self.engaged_bit_holds_system_pass()
        {
            self.step_field_frame_slice();
            return true;
        }
        if !self.field_vm.system_install_pass
            || !(self.cutscene_timeline_active() || !self.field_vm.helper_contexts.is_empty())
        {
            return false;
        }
        self.step_field_frame_slice();
        true
    }

    /// Record a context the anti-hang cap ended
    /// ([`crate::world::CutsceneState::capped`]).
    fn note_capped_timeline(
        &mut self,
        tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline,
        modal: bool,
    ) {
        let cap = crate::world::CappedTimeline {
            scene: self.active_scene_label.clone(),
            modal,
            len: tl.bytecode.len(),
            pc: tl.pc,
            op: tl.bytecode.get(tl.pc).copied().unwrap_or(0),
        };
        log::warn!("timeline cap ended a record: {cap:?}");
        if cap.op == 0x49 {
            self.drop_capped_op49_screen(if modal {
                crate::field_submode_screen::Op49ParkOwner::CutsceneTimeline
            } else {
                crate::field_submode_screen::Op49ParkOwner::HelperContext
            });
        }
        self.cutscene.capped.push(cap);
    }

    /// Seat the player on the walk-leg target (the walk kernel's end state).
    pub(super) fn seat_player_on_walk_leg_target(&mut self, target: (i16, i16)) {
        if let Some(p) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(p as usize)
        {
            actor.move_state.world_x = target.0;
            actor.move_state.world_z = target.1;
        }
        self.snap_player_y_unless_settling();
    }

    /// A record that ended behind a `C7 F8` leg still in flight keeps its
    /// slot until the player lands: retail's walk kernel finishes the leg
    /// on its own (`FUN_8003BC08`), and the port's leg lives on the record.
    fn hold_finished_record_for_walk(
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        if tl.done && tl.walk_wait.is_some() {
            tl.done = false;
            tl.finish_after_walk = true;
        }
    }

    /// A record that ends with a `C7 F8` leg still in flight: retail's walk
    /// kernel lands the player on its own after the record is gone
    /// (`FUN_8003BC08`). The port's leg lives on the record, so a record the
    /// anti-hang cap or a scene change ends seats the player on the target
    /// here rather than leave them mid-walk.
    fn land_player_walk_past_record(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        if let Some(walk) = tl.walk_wait.take() {
            self.seat_player_on_walk_leg_target(walk.target);
        }
    }

    /// A record that ends with an NPC leg still in flight - a compass walk
    /// (`C1 <id> b0 b1`), a turn (`B8 <id> op0 op1`) or a face-at (`CC <id>
    /// 85 ..`): the leg is the target's, not the record's. The arm seats the
    /// op on the target's `+0x94` and raises its `0x400`, and the walk kernel
    /// steps it from the target's own tick until it lands, whatever the
    /// record that armed it does next. The port's leg lives on the record,
    /// so a record that ends here (a door record's `3F` and its `26 FF FF`
    /// park, a frame cap) hands its legs to the placement legs the field
    /// tick steps ([`Self::tick_field_npc_face_legs`]). `juui1`'s vortex exit
    /// (`P2[0]`) glides flats `9..=11` on toward the player under its closing
    /// flash and `3F` to `rugi`: dropped with the record, the three stood
    /// still four passes short of retail's. `conc`'s night guard (flat `45`)
    /// is told `B8 2D 84 0A` by the last op ahead of its record's `21`, and
    /// turns for five passes after the record is gone.
    ///
    /// The player's own turn has no placement to take it and lands here.
    ///
    /// REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003BC08, FUN_8003774C (cases 0x37 / 0x41, 0x38, 0x4C)
    pub(crate) fn hand_npc_legs_to_kernel(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        for glide in std::mem::take(&mut tl.npc_glides) {
            self.npcs.legs_handed.insert(glide.slot);
            self.npcs.glide_legs.insert(glide.slot, glide);
        }
        for face in std::mem::take(&mut tl.npc_faces) {
            self.npcs.legs_handed.insert(face.slot);
            self.npcs.face_legs.insert(face.slot, face.ramp);
        }
        for turn in std::mem::take(&mut tl.npc_facings) {
            if let Some(slot) = turn.slot {
                self.npcs.legs_handed.insert(slot);
                self.npcs.rotate_legs.insert(slot, turn);
            } else if let Some(h) =
                legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                    turn.program[1] & 0xF,
                )
            {
                self.set_timeline_facing(None, h);
            }
        }
    }

    /// A walk-on record's first slice, run behind the world tick on the game
    /// frame the tile dispatch spawned it.
    ///
    /// Retail runs that slice from the record's context node, which the
    /// allocator links into list `_DAT_8007C34C`, ahead of the placements'
    /// list `_DAT_8007C354` in the walk (`FUN_8002519C`), so every placement
    /// the slice pokes takes the frame's anim tick (`FUN_800204F8` from
    /// `FUN_8003BC08`) after the poke. The port's dispatch comes after that
    /// tick, so a clip the slice binds (`A2 <id> <clip>`) takes the frame's
    /// step behind the slice, under the control word the slice left, as
    /// well as the bind's own. `uru` `P2[30..34]` open on `A2 2A
    /// 2D` and spin on its end latch: the retail film reads flat 42's cursor
    /// at `64` on the poke frame (rate `32`, the bind's step and the tick's),
    /// and passes the latch a frame before a port that took only the bind's.
    /// A placed object the slice releases or binds owes the frame's tick the
    /// same way ([`Self::tick_late_started_props`]): the scene init links the
    /// objects behind the placements (`0x8003B908`).
    ///
    /// REF: FUN_8002519C, FUN_800204F8, FUN_8003BDE0
    pub fn step_walk_on_first_slice(&mut self) {
        let placement = self.timeline_is_a_placements();
        self.with_slice_behind_the_tick(!placement, Self::step_cutscene_timeline);
    }

    /// Run a record's `slice` behind the world tick, then give every
    /// placement clip it bound, every object it started and every effect part
    /// it seated the frame's own tick, which retail's walk reaches after the record.
    ///
    /// `list_zero` is whether the record stands on list `0`, ahead of the
    /// parts; a placement's own stands behind them.
    ///
    /// REF: FUN_8002519C, FUN_800204F8
    fn with_slice_behind_the_tick(&mut self, list_zero: bool, slice: impl FnOnce(&mut Self)) {
        self.npcs.owed_frame_ticks = Some(Default::default());
        self.props.late_slice = true;
        let morphs = self.morph_words();
        let parts = self.ambient.fx.len();
        slice(self);
        self.props.late_slice = false;
        self.tick_late_started_props();
        let owed = self.npcs.owed_frame_ticks.take().unwrap_or_default();
        let grid = self.clock.script_frame_delta();
        if grid > 0 {
            self.step_morphs_behind_slice(&morphs, grid.min(u16::from(u8::MAX)) as u8);
            if list_zero {
                self.walk_parts_seated_behind_tick(parts);
            }
        }
        if grid > 0 && self.field_npc_clips_advance() {
            for slot in owed {
                self.tick_npc_clip_slot(slot, grid);
            }
        }
        // A move the slice made is this pass's own: the offset ease copies
        // the footing at the head of the next, so it reads him settled.
        self.keep_ease_footing();
    }

    /// Whether the timeline is a placement's own record, on list `2`.
    fn timeline_is_a_placements(&self) -> bool {
        (self.cutscene.timeline.as_ref()).is_some_and(|tl| tl.interaction_slot.is_some())
    }

    /// One slice of the cutscene timeline: a record context's, or a
    /// placement's own record where it runs as the interaction timeline.
    pub fn step_cutscene_timeline(&mut self) {
        if self.timeline_is_a_placements() {
            self.with_list_two_context(Self::run_cutscene_timeline_slice);
        } else {
            self.run_cutscene_timeline_slice();
        }
    }

    // REF: FUN_8003BDE0
    fn run_cutscene_timeline_slice(&mut self) {
        let Some(mut tl) = self.cutscene.timeline.take() else {
            return;
        };
        if tl.done {
            self.cutscene.timeline = Some(tl);
            return;
        }
        // The first field frames whose system passes come ahead of the
        // spawning one run without the record (`pre_run_entry_script`).
        if self.cutscene.record_frames_owed > 0 {
            if !self.clock.game_tick_live {
                self.cutscene.record_frames_owed = 0;
                self.cutscene.record_deferred = false;
            } else {
                if self.clock.game_tick_fired {
                    self.cutscene.record_frames_owed -= 1;
                    // The record is on the list the next frame walks, not
                    // the next vsync: `opurud`'s asks for its track on the
                    // field's second frame, behind that frame's battle-file
                    // read, which its walk then waits out.
                    tl.waits_next_walk = true;
                }
                self.cutscene.timeline = Some(tl);
                return;
            }
        }
        // A record that waits for a walk takes its first slice on a game
        // frame, as a helper's does (`Self::step_helper_contexts`).
        if tl.waits_next_walk {
            if !self.clock.script_slice_due() {
                self.cutscene.timeline = Some(tl);
                return;
            }
            tl.waits_next_walk = false;
        }
        self.cutscene.record_deferred = false;
        // Freeze the timeline while the name-entry overlay it spawned is open:
        // its op-`0x49` STATE_RESUME is suspended until the player commits a
        // name, so neither the VM nor the frame cap advances meanwhile.
        if self.name_entry_active() {
            self.cutscene.timeline = Some(tl);
            return;
        }
        // Parked at an inline dialog box (a `0x1F` glyph segment the record's
        // own flow reached - e.g. the Mei walk-on beat's conversation). Tick
        // the typewriter and route pad input exactly as the inline-script
        // runner does ([`Self::step_inline_dialogue`]): Up/Down move a picker
        // cursor, confirm commits a choice (applying its relative jump) or
        // dismisses a finished box, resuming the timeline past the segment.
        // The park freezes the frame cap - a dialog waits on the player.
        if pager_draws_anew(&self.clock) {
            drop_one_frame_held_box(&mut tl.held_box);
        }
        if tl.dialog.is_some() {
            self.drive_script_dialog(&mut tl, true);
            if tl.dialog.is_some() && !tl.done {
                self.step_legs_under_box(&mut tl);
                self.cutscene.timeline = Some(tl);
                return;
            }
            if tl.done {
                let restore = tl.restore_hidden_on_complete;
                self.release_interaction_context(&tl);
                self.restore_owed_player_scale(&tl.bytecode, tl.pc, &tl.visited);
                self.cutscene.timeline = None;
                if restore {
                    self.restore_hidden_field_npcs();
                }
                return;
            }
        }
        // Parked on a title card's page: the pager types it and presses for
        // itself; the record resumes past the card once the page turns.
        if tl.card_pager.is_some() {
            self.drive_card_pager(&mut tl);
            if tl.card_pager.is_some() {
                self.step_legs_under_box(&mut tl);
                self.cutscene.timeline = Some(tl);
                return;
            }
        }
        // Held AT an inline narration block's op because a PRIOR roller is
        // still scrolling (`narration_pending_open`) - two rollers never
        // stack. Wait for the active roller to drain; retail's `FUN_80037174`
        // clears the parent's halt bit when every page has scrolled off.
        if tl.narration_pc.is_some() {
            if self.cutscene_narration_active() {
                self.cutscene.timeline = Some(tl);
                return;
            }
            // The prior roller drained: clear the hold and leave the PC AT
            // the block op so the loop below re-enters and opens it now that
            // nothing stacks.
            tl.narration_pc = None;
            tl.narration_pending_open = false;
        }
        self.field_vm.halted_elsewhere = self
            .field_vm
            .helper_contexts
            .iter()
            .flat_map(|h| h.halted_targets())
            .collect();
        self.field_vm.record_behind_stepping = !self.field_vm.helper_contexts.is_empty();
        if self.run_spawned_record_slice(&mut tl, true) {
            self.finish_cutscene_timeline_frame(tl);
        } else {
            // Still parked on the channel-completion handshake: keep the
            // timeline installed and re-test next tick.
            self.cutscene.timeline = Some(tl);
        }
    }

    /// The legs a record armed before its text lead go on under the box: the
    /// walk kernel runs from the actor tick (`FUN_8003BC08`) whether or not
    /// the record sits on a line. A landing holds its actor for the script as
    /// in the slice, and a landing on the player clears the caller's halt and
    /// `+0x54`. The motion VM steps the walks of `npc_walks`; a walk it has
    /// landed leaves the list here, or its actor would still read as held on
    /// the slice after the box.
    ///
    /// REF: FUN_8003BC08, FUN_8003774C
    fn step_legs_under_box(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        let grid = self.clock.script_frame_delta();
        if grid == 0 {
            return;
        }
        // A leg that landed on an earlier game frame has let its actor go,
        // box or no box: `town0b` `P2[7]` walks flat `0x4B` up under Val's
        // lines and moves him (`CC 4B 51`) in the slice that follows the box.
        // REF: FUN_8003BC08
        tl.player_landed_hold = false;
        tl.npc_landed_hold.clear();
        for slot in std::mem::take(&mut tl.npc_walks) {
            if self.npcs.motions.contains_key(&slot) {
                tl.npc_walks.push(slot);
            } else {
                tl.npc_landed_hold.push(slot);
            }
        }
        if let Some((mut ramp, frames)) = tl.player_face.take() {
            if self.step_player_face_leg_by(&mut ramp, grid) {
                tl.player_landed_hold = true;
                tl.ctx.flags &= !0x400;
                tl.ctx.wait_accum = 0;
            } else {
                tl.player_face = Some((ramp, frames + 1));
            }
        }
        for mut face in std::mem::take(&mut tl.npc_faces) {
            if self.step_npc_face_leg_by(face.slot, &mut face.ramp, grid) {
                tl.npc_landed_hold.push(face.slot);
            } else {
                tl.npc_faces.push(face);
            }
        }
        for mut fw in std::mem::take(&mut tl.npc_facings) {
            if self.step_timeline_facing(&mut fw, grid) {
                tl.npc_facings.push(fw);
            } else if let Some(slot) = fw.slot {
                tl.npc_landed_hold.push(slot);
            } else {
                tl.player_landed_hold = true;
                tl.ctx.flags &= !0x400;
                tl.ctx.wait_accum = 0;
            }
        }
        if let Some(mut glide) = tl.player_glide.take() {
            glide.state.speed = grid;
            if self.step_player_glide(&mut glide) {
                tl.player_glide = Some(glide);
            } else {
                tl.player_landed_hold = true;
                tl.ctx.flags &= !0x400;
                tl.ctx.wait_accum = 0;
            }
        }
        for mut glide in std::mem::take(&mut tl.npc_glides) {
            glide.state.speed = grid;
            if self.step_npc_glide(&mut glide) {
                tl.npc_glides.push(glide);
            } else {
                tl.npc_landed_hold.push(glide.slot);
            }
        }
        if let Some(mut walk) = tl.walk_wait.take() {
            walk.frames += 1;
            if self.step_player_walk_leg(walk.target, walk.speed, grid, walk.approach) {
                tl.player_landed_hold = true;
                tl.ctx.flags &= !0x400;
                tl.ctx.wait_accum = 0;
            } else if walk.frames < WALK_PARK_TIMEOUT {
                tl.walk_wait = Some(walk);
            } else {
                self.seat_player_on_walk_leg_target(walk.target);
                tl.player_landed_hold = true;
                tl.ctx.flags &= !0x400;
                tl.ctx.wait_accum = 0;
            }
        }
    }

    /// One game frame of a rotate leg (`B8 <id> ..`): the `0x38` kernel over
    /// `grid` vsyncs, its yaw written back raw. `false` once the ramp snaps
    /// or the leg times out.
    ///
    /// REF: FUN_8003774C (case 0x38)
    pub(super) fn step_timeline_facing(
        &mut self,
        fw: &mut legaia_engine_field::cutscene_timeline::TimelineFacing,
        grid: u16,
    ) -> bool {
        use legaia_engine_motion_vm::motion_vm::{MotionTarget, StepResult, step};
        fw.state.speed = grid;
        fw.frames += 1;
        let r = step(&mut fw.state, MotionTarget::default(), &fw.program);
        if fw.state.yaw_written {
            self.set_timeline_facing(fw.slot, fw.state.yaw as i16);
        }
        r != StepResult::Done && fw.frames < WALK_PARK_TIMEOUT
    }

    /// Tick a script context's owned dialog panel one frame and, when
    /// `routed`, hand it the pad: Up/Down move a picker cursor, confirm
    /// commits a choice (applying its relative jump), turns a page or
    /// dismisses a finished box, resuming the context past the segment.
    /// Shared by the modal timeline and the concurrent helper contexts:
    /// retail's runner `FUN_80039B7C` hands any engaged context's text
    /// segment to the one shared dialog box and parks the context on it
    /// (its `+0x9C == 2` arm) until the box closes.
    // REF: FUN_80039B7C
    fn drive_card_pager(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        let Some((mut panel, mut auto, end)) = tl.card_pager.take() else {
            return;
        };
        let confirm = self.input.confirm_pressed() || self.input.cancel_pressed();
        // The pager runs once a game frame: a frame that outlasts its step
        // credits no pager call on the vsyncs past it, so a title card typed
        // over long frames takes as many frames as retail's
        // (`opurud`'s card: thirteen, `autorun_audio_timeline.lua` pager state
        // `0x801F2734` off `s1_newgame_field`).
        // REF: FUN_801D84D0
        let live = legaia_engine_dialog::dialog::pager_reads_pad(auto);
        // The pager reads the frame's pressed bits in the call itself: a
        // press over a typing page is this call's (`OwnedDialogPanel::confirm_while_typing`).
        // On retail's pad pipeline the press is the frame's edge word,
        // which the pager reads inside its call; the immediate pad keeps
        // the press for the call after, the frame the pipeline costs.
        let frame_pad = !self.toggles.immediate_pad && self.clock.game_tick_live;
        // A call the pager's rest returns on reads no press.
        let confirm = confirm && !self.dialog.pager_rest_blocks;
        let typed = confirm && live && frame_pad && panel.confirm_while_typing();
        // The pager is a list-0 actor: its call is the game frame's
        // (`pager_call_on_game_frame`).
        crate::world::narration::pager_call_on_game_frame(&self.toggles, &self.clock, &mut panel);
        if self.clock.frame_credited && !self.dialog.pager_rest_blocks {
            panel.tick_at_auto(self.clock.frame_step, &mut auto);
        }
        // A press on the call that stored the wait was the typing arm's.
        let entered = panel.take_wait_entered() && frame_pad;
        let pressed = panel.take_auto_press() || (confirm && live && !typed && !entered);
        // State `0x19` holds every page end, the last one included: a typed
        // card waits there for the press that dispatches its closing byte,
        // and the automatic press is what lands it (`uru` `P2[36]`'s cards
        // set 180 frames; `map01`'s, 1).
        let mut closed = false;
        if pressed {
            if panel.is_done() {
                closed = true;
            } else if panel.is_waiting_for_input() {
                if frame_pad {
                    panel.advance_page_in_call(self.clock.frame_step);
                } else {
                    panel.advance_page();
                }
                // The turn walks the talker's cursor past the page it leaves, as
                // the last page's press does, so it restarts the hold too. The
                // press that opens a picker leaves the cursor where it is.
                // REF: FUN_80039B7C (0x80039C78..0x80039C88)
                if !panel.menu_active() {
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                }
                closed = panel.is_done();
            } else if !panel.opening_call_now() {
                panel.confirm_while_typing();
            }
        }
        if closed {
            let held = HeldBox::after_press(&panel, post_page_byte(&panel));
            self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
            self.dialog.close_box(&held);
            // The card is the pager's box: a `0x24` continuation keeps its
            // rows up for the next line (`map01`'s card, which a blank card
            // then scrolls out), and any other byte closes it on the press.
            // A card left drawn past its box holds the field's pad neutral
            // (`BootSession::claim_tick`), so the next box the player turns
            // could never be turned: `uru` `P2[36]`'s last card over Gala's
            // waking line.
            if !held.until_next_line {
                self.cutscene.card = None;
            }
            tl.card_held_box = held.until_next_line.then_some(held);
            tl.pc = end;
        } else {
            tl.card_pager = Some((panel, auto, end));
        }
    }

    fn drive_script_dialog(
        &mut self,
        tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
        routed: bool,
    ) {
        let Some(panel) = tl.dialog.as_mut() else {
            return;
        };
        let pressed =
            |w: &Self, b: legaia_engine_system::input::PadButton| routed && w.input.just_pressed(b);
        let confirm = routed && (self.input.confirm_pressed() || self.input.cancel_pressed());
        // One Cross / Circle edge per tick feeds one reader: this box took it,
        // so the talk probe later in the frame does not. A press that closed
        // the last box of an engaged context otherwise re-opened the talk
        // with whoever the player faces - `uru`'s sleepers, whose every talk
        // engages the spirit `P1[25]`, then looped on each press.
        if confirm {
            self.dialog.input_consumed = true;
        }
        // The player's pad, unless the automatic press is counting.
        let live = legaia_engine_dialog::dialog::pager_reads_pad(self.dialog.auto_press);
        if panel.menu_active() && live {
            let up = pressed(self, legaia_engine_system::input::PadButton::Up);
            let down = pressed(self, legaia_engine_system::input::PadButton::Down);
            if panel.step_picker_cursor(up, down) {
                self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_MOVE_CUE);
            }
        }
        // One-frame rule (see `step_inline_dialogue`): a menu that opened
        // on this tick is shown before any confirm can commit it.
        let menu_was_open = panel.menu_active();
        // The pager runs once a game frame: a frame that outlasts its step
        // credits no pager call on the vsyncs past it (`FrameClock::frame_credited`).
        // A press over a typing page is this call's own
        // (`OwnedDialogPanel::confirm_while_typing`).
        // On retail's pad pipeline the press is the frame's edge word,
        // which the pager reads inside its call; the immediate pad keeps
        // the press for the call after, the frame the pipeline costs.
        let frame_pad = !self.toggles.immediate_pad && self.clock.game_tick_live;
        // A call the pager's rest returns on reads no press.
        let confirm = confirm && !self.dialog.pager_rest_blocks;
        let typed = confirm && live && frame_pad && panel.confirm_while_typing();
        // The pager is a list-0 actor: its call is the game frame's
        // (`pager_call_on_game_frame`).
        crate::world::narration::pager_call_on_game_frame(&self.toggles, &self.clock, panel);
        if self.clock.frame_credited && !self.dialog.pager_rest_blocks {
            panel.tick_at_auto_drawn(
                self.clock.frame_step,
                &mut self.dialog.auto_press,
                &mut self.dialog.cursor_sprites,
                confirm && live && !typed,
                !frame_pad,
            );
        }
        // The pager's automatic press (`_DAT_80073F00`, op `4C 89`) is a
        // confirm the player did not make.
        // A press on the call that stored the wait was the typing arm's
        // (`OwnedDialogPanel::take_wait_entered`).
        let entered = panel.take_wait_entered() && frame_pad;
        let confirm = (confirm && live && !typed && !entered) || panel.take_auto_press();
        if confirm {
            if panel.menu_active() && (!menu_was_open || !panel.picker_takes_input()) {
                // Opened this frame, or still sliding in (the pager reads the
                // choice only once the slide rests): nothing to commit yet.
            } else if panel.menu_active() {
                // NB: unlike the inline runner's picker commit, the wrap
                // map is NOT cleared here. A cutscene record's picker
                // picks a branch of one linear scene (the Mei beat's
                // mid-conversation choice); clearing the map let the
                // record replay already-played choreography before
                // re-wrapping. Re-emission menus live in interaction
                // records (the inline runner), not timeline records.
                self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_CONFIRM_CUE);
                let choice = panel.picker_cursor();
                let target = panel.picker().and_then(|pk| pk.jump_target(choice));
                match target {
                    Some(t) => tl.pc = t,
                    None => tl.done = true,
                }
                let continuation = panel.picker().map(|pk| pk.continuation);
                let held = HeldBox::after_picker_commit(panel, continuation);
                self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                self.dialog.close_box(&held);
                tl.held_box = Some(held);
                tl.dialog = None;
            } else if panel.is_done() {
                tl.pc = panel.pc;
                let held = HeldBox::after_press(panel, post_page_byte(panel));
                self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                self.dialog.close_box(&held);
                tl.held_box = Some(held);
                tl.dialog = None;
                end_interaction_at_post_box_byte(tl);
            } else if panel.is_waiting_for_input() {
                // Multi-page conversation: turn the page in place (the
                // timeline stays parked on the segment until the last
                // page is dismissed).
                if frame_pad {
                    panel.advance_page_in_call(self.clock.frame_step);
                } else {
                    panel.advance_page();
                }
                // The turn walks the talker's cursor past the page it leaves, as
                // the last page's press does, so it restarts the hold too. The
                // press that opens a picker leaves the cursor where it is.
                // REF: FUN_80039B7C (0x80039C78..0x80039C88)
                if !panel.menu_active() {
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                }
                if panel.is_done() {
                    tl.pc = panel.pc;
                    let held = HeldBox::after_press(panel, post_page_byte(panel));
                    self.dialog.close_box(&held);
                    tl.held_box = Some(held);
                    tl.dialog = None;
                    end_interaction_at_post_box_byte(tl);
                }
            } else {
                // Still typing or scrolling: the pager's skip latch
                // completes the page (`legaia_engine_dialog::dialog_window`).
                if !panel.opening_call_now() {
                    panel.confirm_while_typing();
                }
            }
        }
    }

    /// Run one frame slice of a spawned partition-2 record context through
    /// the field VM - the shared core behind the modal cutscene timeline
    /// ([`Self::step_cutscene_timeline`], `modal = true`) and the concurrent
    /// helper contexts ([`Self::step_helper_contexts`], `modal = false`).
    ///
    /// Both shapes get the full retail context semantics: run-until-yield
    /// under a step budget, cross-context (`0x80`-bit) pokes resolved onto
    /// the spawned per-actor channels, the channel-completion handshake park
    /// (`B3 <id> <bit>`), the flag-test step-past rules, and the
    /// backward-wrap completion detection. Only `modal` differences apply:
    /// - `modal` sets [`crate::world::CutsceneState::in_timeline`] while the VM steps (the
    ///   op-49 name-entry / narration-draw host-hook scoping); a helper
    ///   context runs with ordinary field-VM host semantics.
    /// - a `0x1F` inline-dialog segment parks a modal timeline on an owned
    ///   dialog panel (input-routed by the caller); a helper context has no
    ///   modal input routing, so it completes at the segment instead.
    /// - inline narration blocks only exist on modal timelines (helper
    ///   installs don't parse them), so those branches are modal-only in
    ///   practice.
    ///
    /// Returns `false` when the context is still PARKED on the
    /// channel-completion handshake (nothing else ran this frame); `true`
    /// when a slice ran (the caller then applies its frame cap / teardown).
    // REF: FUN_8003BDE0
    /// One vsync of a player compass-walk leg (`B7 F8` / `C1 F8`): the walk
    /// kernel's spend against the player actor. `true` while the leg still
    /// has units left (and the park timeout has not run out).
    // REF: FUN_8003774C (the 0x37 / 0x41 arm)
    pub(super) fn step_player_glide(
        &mut self,
        glide: &mut legaia_engine_field::cutscene_timeline::TimelinePlayerGlide,
    ) -> bool {
        glide.frames += 1;
        let done = match self.player_actor_slot {
            Some(p) if (p as usize) < self.actors.len() => {
                let ms = &self.actors[p as usize].move_state;
                glide.state.world_x = ms.world_x;
                glide.state.world_z = ms.world_z;
                let done = legaia_engine_motion_vm::motion_vm::compass_walk(
                    &mut glide.state,
                    glide.body0,
                    glide.body1,
                    glide.rate,
                );
                let (nx, nz) = (glide.state.world_x, glide.state.world_z);
                let ms = &mut self.actors[p as usize].move_state;
                ms.world_x = nx;
                ms.world_z = nz;
                // `+0x16` is the settle's, as on the walk-to-tile leg.
                self.snap_player_y_unless_settling();
                done
            }
            // No player actor to move: nothing plays the leg out.
            _ => true,
        };
        !done && glide.frames < WALK_PARK_TIMEOUT
    }

    /// One vsync of an NPC compass-walk leg (`B7 <id>` / `C1 <id>`): the
    /// walk kernel's spend against the placement's live position. `true`
    /// while the leg still has units left (and the park timeout has not run
    /// out).
    // REF: FUN_8003774C (the 0x37 / 0x41 arm)
    fn step_npc_glide(
        &mut self,
        glide: &mut legaia_engine_field::cutscene_timeline::TimelineNpcGlide,
    ) -> bool {
        glide.frames += 1;
        let Some(&(x, z)) = self.npcs.positions.get(&glide.slot) else {
            return false;
        };
        glide.state.world_x = x;
        glide.state.world_z = z;
        let frame = self.clock.display_frames;
        let from = self
            .npcs
            .glide_from
            .entry(glide.slot)
            .or_insert((frame, x, z));
        if from.0 != frame {
            *from = (frame, x, z);
        }
        let done = legaia_engine_motion_vm::motion_vm::compass_walk(
            &mut glide.state,
            glide.body0,
            glide.body1,
            glide.rate,
        );
        self.npcs
            .positions
            .insert(glide.slot, (glide.state.world_x, glide.state.world_z));
        !done && glide.frames < WALK_PARK_TIMEOUT
    }

    /// Write a timeline rotate's heading onto its target: a placement's
    /// render heading, or the player's `render_26` for `None`.
    fn set_timeline_facing(&mut self, slot: Option<u8>, heading: i16) {
        match slot {
            Some(slot) => {
                self.npcs.headings.insert(slot, heading);
            }
            None => {
                if let Some(a) = self
                    .player_actor_slot
                    .and_then(|s| self.actors.get_mut(usize::from(s)))
                {
                    a.move_state.render_26 = heading;
                }
            }
        }
    }

    /// The live heading a timeline rotate starts from - see
    /// [`Self::set_timeline_facing`].
    fn timeline_facing(&self, slot: Option<u8>) -> Option<i16> {
        match slot {
            Some(slot) => self.npcs.headings.get(&slot).copied(),
            None => self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .map(|a| a.move_state.render_26),
        }
    }

    /// Post-slice bookkeeping for the **modal** cutscene timeline: apply the
    /// frame cap, arm the prologue hand-off safety net, and drop or
    /// re-install the timeline. Split from [`Self::step_cutscene_timeline`]
    /// so the frame slice itself ([`Self::run_spawned_record_slice`]) is
    /// shared with the concurrent helper contexts, which apply their own
    /// (plain) cap in [`Self::step_helper_contexts`] instead.
    fn finish_cutscene_timeline_frame(
        &mut self,
        mut tl: legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        // Frame cap: real disc bytecode must never hang the tick. The opdeene
        // prologue gets the generous cap - its record arms the hand-off bit
        // at its TOP (`GFLAG_SET 26` at body `+0x17`) and then STAGES the
        // vignettes for the narration's duration, so "bit armed" must not
        // complete it (that early-out silently dropped the whole vignette
        // choreography - camera beats, actor-channel pokes - after two ops).
        // Every opening-chain leg gets the generous cap: the `opstati` /
        // `opurud` records stage their Mist vignettes with multi-hundred-frame
        // `WaitFrames` between narration crawls (opurud alone waits ~2000
        // frames of choreography), so the tight anti-hang cap would cut the
        // chain mid-scene. `town01`'s opening (chain flag already cleared)
        // keeps the tight cap.
        let cap = if tl.arms_prologue_handoff || self.cutscene.opening_chain_active {
            PROLOGUE_TIMELINE_MAX_FRAMES
        } else {
            CUTSCENE_TIMELINE_MAX_FRAMES
        };
        if tl.frames >= cap && !tl.done {
            tl.done = true;
            self.note_capped_timeline(&tl, true);
        }
        Self::hold_finished_record_for_walk(&mut tl);
        if tl.done {
            self.land_player_walk_past_record(&mut tl);
            self.hand_npc_legs_to_kernel(&mut tl);
        }
        if tl.arms_prologue_handoff {
            // Safety net: if the record terminated without executing its
            // `GFLAG_SET 26`, arm the hand-off statically so the prologue
            // can't stall.
            if tl.done && self.flags.story_flags & PROLOGUE_HANDOFF_FLAG == 0 {
                self.arm_prologue_handoff();
            }
            self.cutscene.timeline = Some(tl);
        } else if tl.done {
            // Timeline finished (or capped): drop it so the view reverts
            // from the cutscene camera to normal field gameplay.
            let restore = tl.restore_hidden_on_complete;
            self.release_interaction_context(&tl);
            self.restore_owed_player_scale(&tl.bytecode, tl.pc, &tl.visited);
            self.cutscene.timeline = None;
            // The town01 OPENING choreography `MoveTo`s the townsfolk to the
            // off-map hide box to clear the establishing shot. Nothing
            // reloads the scene between the cutscene and free-roam, so that
            // install marks the timeline restore-on-complete or the field
            // render draws each hidden NPC off-screen (the "town NPCs vanish
            // after New Game" symptom). A mid-scene walk-on beat does NOT
            // restore: its hide-box seats are story choreography (the Mei
            // beat walks her out and despawns her - retail keeps her hidden
            // until the next scene entry re-runs her spawn prologue).
            if restore {
                self.restore_hidden_field_npcs();
            }
        } else {
            self.cutscene.timeline = Some(tl);
        }
    }

    /// Hand a finished touch-resumed timeline's PC back to its placement
    /// channel ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::interaction_slot`]):
    /// the two are one retail context, so the next touch resumes where this
    /// interaction's `0x21` left it. No-op for a spawned-record timeline.
    // REF: FUN_80039B7C
    fn release_interaction_context(
        &mut self,
        tl: &legaia_engine_field::cutscene_timeline::CutsceneTimeline,
    ) {
        let Some(slot) = tl.interaction_slot else {
            return;
        };
        if let Some(c) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
        {
            c.pc = tl.pc;
            // The interaction's `0x21` disengages the context
            // (`0x80039E68..0x80039EE4` clears `+0x10 & 0x100`).
            c.ctx.flags &= !0x100;
            // The timeline ran the context's own record: its `31 03` is the
            // context's.
            c.ctx.flags |= tl.ctx.flags & legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT;
        }
        // ...and to the talk runner's copy of the same cursor. The engine
        // keeps two (the channel's for engagements and the timeline, the
        // talk record's for a button press); retail has one, so a talk after
        // this interaction must resume where it ended. `town01`'s Tetsu
        // (`P1[10]`) is the case that shows it: the spar's return runs his
        // context from `+0x7FB` as this timeline, through `72 27 05 00` (the
        // `0x20C` raise only once the measuring's `0x227` is up) to the `21`
        // at `+0xA47`. A talk restarted at `+0x7FB` after the measuring took
        // the raise retail never reaches, and the softlock of a spar fought
        // before the measuring went away in the retail-faithful mode.
        if let Some(rec) = self.npcs.dialog_prologue.get_mut(&slot)
            && tl.pc < rec.body.len()
        {
            rec.entry_pc = tl.pc;
            rec.resume = true;
        }
    }

    /// The first slice of the helper just installed, inside the frame that
    /// spawned it.
    ///
    /// `FUN_80020DE0` appends a record's context to the actor list, and the
    /// walk reads each node's link before it ticks the node (`lw s1,(s1)` at
    /// `0x800251D8`), so a spawn is reached in the same walk unless its
    /// spawner stood last on the list. Films read the record past its first
    /// slice on the vsync it appears for a system script's spawn (`edkorout`
    /// flat `23`) and a record's (`conc2` `P2[11]`, `nilboa` `P2[7]`). Left to
    /// the next tick, off the game-frame grid, every wait the record opened
    /// with ran two vsyncs long, and the slice's one-off work was dropped
    /// from the frame's price. A spawner that stands last
    /// ([`Self::record_spawn_waits_a_walk`]: `uru` `P2[30]` and `P2[34]`)
    /// leaves its record for the next frame, and this is not called.
    ///
    /// The placements and objects it pokes stand on later lists, so they take
    /// the frame's tick behind it as they do behind a walk-on's first slice.
    /// `eddoman` `P2[7]` restarts flat `21`'s clip (`A2 15 0F`) there and
    /// waits on its end latch: the retail film reads the cursor at `32` on
    /// that frame, the bind's step and the tick's.
    ///
    /// REF: FUN_8002519C, FUN_8003BDE0, FUN_80020DE0, FUN_800204F8
    pub fn step_last_helper_in_spawn_pass(&mut self) {
        if !self.clock.game_tick_fired {
            return;
        }
        let Some(tl) = self.field_vm.helper_contexts.pop() else {
            return;
        };
        let others = std::mem::replace(&mut self.field_vm.helper_contexts, vec![tl]);
        self.with_slice_behind_the_tick(true, Self::step_helper_contexts);
        self.field_vm.helper_contexts.splice(0..0, others);
    }

    /// Step every concurrent helper context ([`crate::world::FieldVmState::helper_contexts`]) one
    /// frame slice - the per-frame sweep over the mid-play spawned records,
    /// running each through the shared [`Self::run_spawned_record_slice`]
    /// core (`modal = false`). Helper contexts execute alongside the modal
    /// cutscene timeline and the per-actor channels without seizing the
    /// camera, but hold the pad while they run
    /// ([`Self::script_context_engages_player`]); a context that completes (wrapped its
    /// choreography, ran off its bytecode, or hit the plain
    /// [`CUTSCENE_TIMELINE_MAX_FRAMES`] cap) is dropped from the table.
    // REF: FUN_8003BDE0
    pub fn step_helper_contexts(&mut self) {
        if self.field_vm.helper_contexts.is_empty() {
            return;
        }
        let mut contexts = std::mem::take(&mut self.field_vm.helper_contexts);
        // One dialog box, and it has one owner: the modal timeline's box when
        // it shows one, else the first helper holding a box. A helper that
        // reached its text while the box is taken waits for it without
        // typing, paging or taking the pager's automatic press - retail's
        // runner leaves such a context at `+0x9C = 1` and claims the box only
        // once its state word `0x801F2734` reads free (`1` / `4` / `7`,
        // `0x80039F9C..0x80039FD8`). Contexts that are not on text keep
        // their slice every frame: the runner gates on the context's own
        // `+0x9C`, never on the box.
        // REF: FUN_80039B7C
        let timeline_box = self
            .cutscene
            .timeline
            .as_ref()
            .is_some_and(|t| t.dialog.is_some());
        let mut owner = if timeline_box {
            None
        } else {
            contexts
                .iter()
                .filter(|tl| !tl.done && tl.dialog.is_some())
                .map(|tl| tl.dialog_claim)
                .min()
        };
        let timeline_halted: Vec<Option<u8>> = self
            .cutscene
            .timeline
            .iter()
            .flat_map(|t| t.halted_targets())
            .collect();
        let mut cut_short = false;
        for i in 0..contexts.len() {
            if contexts[i].done {
                continue;
            }
            // Recomputed per context: an earlier sibling may have just armed
            // or landed its leg this frame.
            let mut halted = timeline_halted.clone();
            halted.extend(
                contexts
                    .iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i)
                    .flat_map(|(_, h)| h.halted_targets()),
            );
            self.field_vm.halted_elsewhere = halted;
            self.field_vm.record_behind_stepping = i + 1 < contexts.len();
            let tl = &mut contexts[i];
            if tl.waits_next_walk {
                if !self.clock.script_slice_due() {
                    continue;
                }
                tl.waits_next_walk = false;
            }
            if pager_draws_anew(&self.clock) {
                drop_one_frame_held_box(&mut tl.held_box);
            }
            // Parked on a card's page: the pager types it and presses for
            // itself, as on the modal timeline.
            // REF: FUN_80039B7C
            if tl.card_pager.is_some() {
                self.drive_card_pager(tl);
                if tl.card_pager.is_some() {
                    self.step_legs_under_box(tl);
                    continue;
                }
            }
            // Parked on its text segment: the box, not the slice, advances
            // it; the park holds the frame cap like the modal timeline's.
            if tl.dialog.is_some() {
                if owner != Some(tl.dialog_claim) {
                    self.step_legs_under_box(tl);
                    continue;
                }
                owner = None;
                self.drive_script_dialog(tl, true);
                if tl.dialog.is_some() || tl.done {
                    self.step_legs_under_box(tl);
                    continue;
                }
            }
            if self.run_spawned_record_slice(tl, false)
                && tl.frames >= CUTSCENE_TIMELINE_MAX_FRAMES
                && !tl.done
            {
                tl.done = true;
                cut_short = true;
                let cap = crate::world::CappedTimeline {
                    scene: self.active_scene_label.clone(),
                    modal: false,
                    len: tl.bytecode.len(),
                    pc: tl.pc,
                    op: tl.bytecode.get(tl.pc).copied().unwrap_or(0),
                };
                log::warn!("timeline cap ended a helper record: {cap:?}");
                if cap.op == 0x49 {
                    self.drop_capped_op49_screen(
                        crate::field_submode_screen::Op49ParkOwner::HelperContext,
                    );
                }
                self.cutscene.capped.push(cap);
            }
        }
        self.field_vm.halted_elsewhere.clear();
        for tl in contexts.iter().filter(|tl| tl.done) {
            self.restore_owed_player_scale(&tl.bytecode, tl.pc, &tl.visited);
        }
        for tl in contexts.iter_mut() {
            Self::hold_finished_record_for_walk(tl);
        }
        for tl in contexts.iter_mut().filter(|tl| tl.done) {
            self.land_player_walk_past_record(tl);
            self.hand_npc_legs_to_kernel(tl);
        }
        contexts.retain(|tl| !tl.done);
        self.field_vm.helper_contexts = contexts;
        // Stranded-player rescue: a spawned record can `MoveTo` the PLAYER as
        // part of its choreography (izumi's first-visit record parks the
        // party at the spring pocket, a spot the base collision grid walls
        // in; retail plays the whole modal cutscene there and leaves the
        // scene through the record's closing `0x3F`). If the frame cap cuts
        // the engine's rendition short with the player left inside a wall /
        // off the floor (walk component size 0), re-seat them at the scene's
        // resolved cold spawn so a partially-executed record can never
        // strand the player where no direction unblocks. A record that
        // reached its own end is left alone, as retail leaves it: `town0e`'s
        // epilogue record parks the party off the map for its last shot and
        // stops on a `21`, and a re-seat there turned that shot around.
        if cut_short
            && self.field_vm.helper_contexts.is_empty()
            && matches!(self.mode, legaia_engine_mode::mode::SceneMode::Field)
            // A record that ended by leaving the scene (`chitei2`'s rescue
            // beat jumps the party into the drain pipe, then `0x3F`) parks
            // the hand-off behind the streaming actor; the departing scene's
            // last frames must not show the party yanked back to its spawn.
            && self.scene_transition_hold.is_none()
            && self.pending_named_scene_transition.is_none()
            && let Some((sx, sz)) = self.props.resolved_cold_spawn
            && let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get(slot as usize)
            && self.field_walk_component_size(actor.move_state.world_x, actor.move_state.world_z)
                == 0
            // ... and only when the collision grid really boxes them in. Floor
            // a placed object provides has no walk-visible bit, but it is open
            // collision the player walks off: `chitei2`'s collapse beat leaves
            // the party on the escape platform (partition-0 record 31's mesh)
            // to run down its stairs onto the corridor floor, and yanking them to the cold spawn skipped
            // the boulder beat that platform leads to. Nor is open ground
            // with no floor bit at all: `taiku`'s post-boss cutscene leaves the
            // party on the collapse escape route, and the rescue carried them
            // back to the scene's spawn, off the route the escape timer runs.
            && self.field_collision_boxed_in(
                actor.move_state.world_x,
                actor.move_state.world_z,
                STRANDED_COLLISION_REACH,
            )
            // ... and only when the resolved spawn itself is on open floor: a
            // scene with no walkability data at all (a cutscene shell) reads
            // component 0 everywhere, and yanking the player there would be
            // wrong.
            && self.field_walk_component_size(sx, sz) > 0
        {
            let y = self.sample_field_floor_height(sx as i32, sz as i32) as i16;
            if let Some(actor) = self.actors.get_mut(slot as usize) {
                log::info!(
                    "field: spawned record left the player at ({},{}) inside a wall; \
                     re-seating at the resolved cold spawn ({sx},{sz})",
                    actor.move_state.world_x,
                    actor.move_state.world_z
                );
                actor.move_state.world_x = sx;
                actor.move_state.world_z = sz;
                actor.move_state.world_y = y;
            }
        }
    }

    /// Un-park every field NPC a cutscene left at the off-map hide box
    /// ([`legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ`]), dropping its
    /// [`crate::world::FieldNpcState::positions`] / [`crate::world::FieldNpcState::headings`] overrides so
    /// the field render falls back to the NPC's MAN spawn tile.
    ///
    /// The `town01` opening cutscene hides the townsfolk at that box for its
    /// establishing shot; since no scene reload sits between the cutscene and
    /// free-roam, the overrides have to be cleared explicitly when the timeline
    /// completes (retail restores the town when control returns). No-op when
    /// nothing is parked there.
    fn restore_hidden_field_npcs(&mut self) {
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        let restored: Vec<u8> = self
            .npcs
            .positions
            .iter()
            .filter(|&(_, &(x, z))| x == hide && z == hide)
            .map(|(&slot, _)| slot)
            .filter(|&slot| {
                !self
                    .field_vm
                    .retired_placements
                    .contains(&usize::from(slot))
            })
            .collect();
        for slot in restored {
            // A slot the spawn-prologue pre-run ALREADY parked at scene entry
            // ([`Self::pre_run_field_channel_prologues`]) is story-hidden, not
            // cutscene-hidden: restore it to its entry state (which may itself
            // be the hide box) rather than resurrecting it at the raw MAN
            // spawn tile - the exact ghost the prologue park exists to
            // prevent.
            match self.npcs.entry_positions.get(&slot) {
                Some(&entry_pos) => {
                    self.npcs.positions.insert(slot, entry_pos);
                }
                None => {
                    self.npcs.positions.remove(&slot);
                    self.npcs.headings.remove(&slot);
                }
            }
        }
    }
}

/// The count `+0x54` a leg in flight and a `4A` on the same actor share, after
/// the wait's visit: the wait adds the frame step and zeroes the word as it
/// ends, so a turn it outran starts its budget over from where it stands.
/// `town0d` `P1[28]+0x77` (`4C 85 12 00 F8`, `4A 12 00`) turns three quarters
/// of the way in eight vsyncs and takes eighteen more for the rest.
///
/// REF: FUN_801DE840 (0x801E09D4..0x801E09F0), FUN_8003774C
fn wait_on_leg_count(count: u16, delta: u16, target: u16) -> u16 {
    let next = count.wrapping_add(delta);
    if (next as i16) < target as i16 {
        next
    } else {
        0
    }
}

/// Whether the pager draws again on this vsync, which ends a box held for its
/// press's own frame ([`HeldBox::until_next_line`] clear). `FUN_801D84D0` is a
/// list-0 actor tick: the picture it left stays up until the next game frame
/// opens, so on a frame of two or three vsyncs the box does too.
///
/// REF: FUN_801D84D0
pub(crate) fn pager_draws_anew(clock: &legaia_engine_vm::frame_clock::FrameClock) -> bool {
    !clock.game_tick_live || clock.game_tick_fired
}

/// Drop a held box ([`HeldBox`]) that was shown for its press's own frame:
/// the idle state after the dispatch has cleared it by the next pager call.
fn drop_one_frame_held_box(held: &mut Option<HeldBox>) {
    if held.as_ref().is_some_and(|h| !h.until_next_line) {
        *held = None;
    }
}

/// The post-page byte the pager's state `0x19` dispatches a finished box on
/// (`*pbVar14 & 0x7F`, `0x801D8FDC`): the byte at the panel's cursor.
pub(in crate::world) fn post_page_byte(
    panel: &legaia_engine_dialog::dialog::OwnedDialogPanel,
) -> Option<u8> {
    panel.bytes.get(panel.pc).map(|b| b & 0x7F)
}

/// Apply `FUN_80038050`'s verdict on the byte after a dismissed box to the
/// runner: a parking byte ends the talk with the cursor left on it (recorded
/// in [`legaia_engine_field::inline_dialogue::InlineDialogue::parked_pc`]); `0x21` and the
/// continuing bytes are left to the VM loop, which already ends on a raw
/// `0x21` and runs the rest. A prop-bound run (door / cupboard record) keeps
/// running through its tail: the parking rule is pinned on NPC talks only.
///
/// REF: FUN_80039B7C (`0x80039C84..0x80039D60`, the talk end after a box),
/// FUN_80038050
fn end_talk_at_post_box_byte(id: &mut legaia_engine_field::inline_dialogue::InlineDialogue) {
    if id.prop_anchor.is_some() {
        return;
    }
    if let legaia_engine_field::inline_dialogue::TalkDispatch::EndParked(pc) =
        legaia_engine_field::inline_dialogue::talk_dispatch(&id.bytecode, id.pc)
    {
        id.parked_pc = Some(pc);
        id.done = true;
    }
}

/// [`end_talk_at_post_box_byte`] for a touch-resumed placement context the
/// engine runs as the interaction timeline
/// ([`legaia_engine_field::cutscene_timeline::CutsceneTimeline::interaction_slot`]):
/// it is the same dialog-SM context, so the byte after a dismissed box gets
/// the same verdict. A parking byte ends the interaction with the cursor left
/// on it, and [`World::release_interaction_context`] hands that cursor back
/// to the placement's channel for the next touch to run.
///
/// Without it the context ran the parking jump as an op. `town0d`'s Tetsu
/// closes his "Nothing in particular." branch with a box followed by
/// `26 02 00` / `26 3A F6`, the loop-back to his greeting: the talk
/// restarted from its first line on every way out and never handed the
/// player back. A spawned cutscene record keeps running through; the rule is
/// the touched actor's.
///
/// REF: FUN_80039B7C (`0x80039C84..0x80039D60`, the talk end after a box),
/// FUN_80038050
fn end_interaction_at_post_box_byte(
    tl: &mut legaia_engine_field::cutscene_timeline::CutsceneTimeline,
) {
    if tl.interaction_slot.is_none() {
        return;
    }
    if let legaia_engine_field::inline_dialogue::TalkDispatch::EndParked(pc) =
        legaia_engine_field::inline_dialogue::talk_dispatch(&tl.bytecode, tl.pc)
    {
        tl.pc = pc;
        tl.done = true;
    }
}

/// Whether the loop body `from..=to` (a backward jump's target up to the jump
/// itself) waits on the player: it carries an op-`0x42` mode-1 test (the
/// held-pad poll) or a picker (`0x27..=0x2A`). Walked on decoded op
/// boundaries, so a `0x42` byte inside another op's operands does not count.
///
/// Such a loop is a record waiting on the player, not a wrapped
/// choreography, so the timeline's natural-termination rule must not end it.
/// Retail's `0x42` mode-1 arm compares the packed held pad `_DAT_8007B850`
/// (see `script-vm.md`); a picker's arm that jumps back to ask again is the
/// player saying No: `rikuroa` `P2[54]` asks Noa's question until the answer
/// is Yes.
fn loop_waits_on_player(bytecode: &[u8], from: usize, to: usize) -> bool {
    let mut pc = from;
    while pc <= to {
        let Ok(insn) = legaia_scene_formats::field_disasm::decode(bytecode, pc) else {
            return false;
        };
        if insn.size == 0 {
            return false;
        }
        if matches!(
            insn.info,
            legaia_scene_formats::field_disasm::InsnInfo::CondJmp { mode: 1, .. }
                | legaia_scene_formats::field_disasm::InsnInfo::Picker { .. }
        ) {
            return true;
        }
        pc += insn.size;
    }
    false
}

#[cfg(test)]
mod tests;

/// Seat a box's pager call on the game frame, under
/// [`WorldToggles::pager_frame_phase`](super::WorldToggles::pager_frame_phase):
/// the call runs on the vsync a game frame opens and on no other.
///
/// `FUN_801D84D0` is a list-0 actor tick, so retail's pager calls are its
/// game frames. The panel otherwise keeps its own count of vsyncs since its
/// last call, which leaves the frame grid wherever the step changes inside
/// a box or the pager's rest holds the count: `teien` `P2[1]`'s second box
/// reads `0x19` on vsync `230`, between the frames that open on `228` and
/// `231`, against retail's `228`, and its page lands a frame late.
///
/// REF: FUN_801D84D0
pub(crate) fn pager_call_on_game_frame(
    toggles: &super::WorldToggles,
    clock: &legaia_engine_vm::frame_clock::FrameClock,
    panel: &mut legaia_engine_dialog::dialog::OwnedDialogPanel,
) {
    if toggles.pager_frame_phase && clock.game_tick_live {
        panel.seat_pager_phase(u8::from(!clock.game_tick_fired));
    }
}
