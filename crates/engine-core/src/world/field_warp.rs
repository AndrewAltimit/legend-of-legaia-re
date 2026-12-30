//! The field's **timed kind-0 warp** - the World half of the walk-on
//! dispatcher `FUN_801D1EC4`'s warp arms (the scene host owns the tile
//! compare and the trigger tables; this owns the timer, the fades, the
//! landing and the clip state the dispatcher and scene entry reset).
//!
//! Retail does not teleport on the crossing. The kind-0 arm arms a `0x26`-frame
//! timer and two fades, the player tick keeps the pad controller off while it
//! runs, and the player is seated at the destination on the frame the timer
//! runs out - the bottom of the fade to black - followed by a `0x28`-frame
//! hold before the pad comes back. See
//! [`legaia_engine_field::field_warp_tile`] for the byte-level reading.

use super::*;
use legaia_engine_field::field_warp_tile as warp_tile;

/// The clip control word `+0x62` a new player object starts with: the
/// halfword at `+2` of its spawn template `0x800705FC` (`FUN_80020DE0`
/// copies it at `0x80020EB8`). No hold, no clamp: the clip loops.
pub const PLAYER_SPAWN_CLIP_WORD: u16 = 0x15;

/// What one frame of the warp timer did, for the scene host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldWarpTick {
    /// No warp in flight: the host runs its tile compare.
    Idle,
    /// A warp is counting down: the host skips its tile compare, as retail's
    /// timer-running half returns before it.
    Running,
    /// The warp landed this frame. The player is seated; the host restamps
    /// its crossing tile and runs the kind-1 record at `query_tile`.
    Landed {
        /// The tile the landing queries its kind-1 record at
        /// ([`warp_tile::landing_query_tile`]).
        query_tile: (u8, u8),
        /// The tile the player now stands on (`world >> 7`), which retail
        /// stores as the crossing tile (`0x801D1FB4..0x801D1FE4`).
        landing_tile: (u8, u8),
    },
}

/// A `FUN_801D58F0` fade as the template `FUN_80024E80` loads. The trailing
/// id word is left `0` for [`legaia_engine_system::fade::spawn_fade`] to stamp.
///
/// The field overlay's `FUN_801D58F0` is exactly this repack: it stores `a0`
/// at `[0]`, its fifth argument at `[1]`, the bytes of `a1` / `a2` at
/// `[3..=5]` / `[7..=9]`, `a3` at `[10]` and its sixth argument at `[11]`,
/// then calls `FUN_80024E80(template, 0)` (`0x801D58F0..0x801D5968`). Other
/// slot-A images hold unrelated code at the same VA, hence the stem.
///
/// PORT: overlay_field_0897_801d58f0
pub fn warp_fade_template(
    f: &warp_tile::WarpFade,
    delay: i16,
) -> legaia_engine_system::fade::FadeTemplate {
    legaia_engine_system::fade::FadeTemplate {
        kind: f.kind,
        duration: f.duration,
        start_rgb: warp_tile::WarpFade::rgb(f.from_rgb),
        end_rgb: warp_tile::WarpFade::rgb(f.to_rgb),
        mode: [delay, f.hold, 0],
    }
}

impl World {
    /// The kind-0 arm of `FUN_801D1EC4`: store the destination (half-tiles),
    /// start the warp timer, put up the fade to black and schedule the fade
    /// back in. Also clears the player's movement lock, as the arm does
    /// after its two fades (`0x801D2254..0x801D2264`).
    ///
    /// Both fades are actors from this pass on: the fade-in runs its
    /// `0x29`-vsync start delay beside the ramp that takes the screen down.
    /// The lists' walk reaches them behind the dispatcher in the pass that
    /// spawns them, so the pass that crosses already draws the first step: a
    /// PCSX-Redux film of Rim Elm's house door (`town01`) loses `18` of `255`
    /// on the first frame that stands the player past the crossing, and the
    /// fade-in's first step shows `40` vsyncs behind it.
    ///
    /// REF: FUN_801D1EC4 (ported as [`warp_tile::arm_warp`]), FUN_801D58F0
    pub fn arm_field_warp(&mut self, dest: (u8, u8)) {
        let step = if self.toggles.smooth_actors {
            0
        } else {
            self.field_fade_vsyncs()
        };
        for f in warp_tile::arm_warp(&mut self.locomotion.warp, dest) {
            let mut seat = None;
            legaia_engine_system::fade::spawn_fade(&mut seat, &warp_fade_template(&f, f.delay), 0);
            if let Some(fade) = seat.as_mut().filter(|_| step > 0) {
                fade.step_vsyncs(step);
            }
            self.presentation.module_fades.extend(seat);
        }
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(slot as usize)
        {
            actor.move_state.flags &= !warp_tile::MOVEMENT_LOCK;
        }
    }

    /// `true` while a kind-0 warp is counting down.
    pub fn field_warp_in_flight(&self) -> bool {
        self.locomotion.warp.timer > 0
    }

    /// One frame of the warp: count the timer down, and on the landing frame
    /// apply the landing - the encounter step counter re-rolled when it is
    /// spent (`0x801D1F64` / `0x801D1F6C`), the movement lock cleared, the
    /// player seated at
    /// `(dest_x * 64 + 64, (dest_z + 1) * 64)` on the floor there, and a
    /// player `MoveTo` event so the hosts' camera re-pins the way retail's
    /// `FUN_801DAA50` call does.
    ///
    /// Each running frame (and the landing frame) also tears down the live
    /// text balloon - retail tags the pool actor running `0x801DA7F0`.
    ///
    /// The landing parks the `-1000` landed sentinel in the timer, and it
    /// stands until the system channel's next tick: retail's entity tick
    /// `FUN_801DA51C` runs the scene's system script and only then clears the
    /// word (`0x801DA7C4..0x801DA7D8`), so the script's pass on the landing
    /// sees it. That is what lets a room selector's `4C 2x` turn the player
    /// with the pad octant it installs for the room he landed in
    /// (`0x801E0EE4..0x801E0EFC`). [`Self::step_field_frame_slice`] makes the
    /// clear after the slice ([`warp_tile::clear_landed_sentinel`]). The
    /// channel's dialogue / lock gates are not modelled - the landing frame
    /// has neither up.
    ///
    /// REF: FUN_801D1EC4 (ported as [`warp_tile::tick_warp_timer`]),
    /// FUN_801DDF48, FUN_80019278, FUN_801DA51C
    pub fn tick_field_warp(&mut self) -> FieldWarpTick {
        self.tick_field_warp_timer()
    }

    fn tick_field_warp_timer(&mut self) -> FieldWarpTick {
        let delta = self.move_vm.ramp_ratio.max(1);
        // The timer-running half opens by tagging the live `4C E1` text
        // balloon (the first pool actor whose handler is `0x801DA7F0`, found
        // through `FUN_8003CF04`) for tear-down: `ori v0, v0, 8` into its
        // `+0x10` at `0x801D1F14..0x801D1F20`, on every frame the timer
        // enters positive - the landing frame included. So a caption up at
        // the crossing does not survive the fade.
        if self.locomotion.warp.timer > 0 {
            self.cutscene.text_balloon = None;
        }
        let counter = self.encounters.step_counter;
        match warp_tile::tick_warp_timer(&mut self.locomotion.warp, delta, counter) {
            warp_tile::WarpStep::Idle => FieldWarpTick::Idle,
            warp_tile::WarpStep::Running => FieldWarpTick::Running,
            warp_tile::WarpStep::Landed {
                world,
                query_tile,
                reroll,
            } => {
                if reroll {
                    self.reroll_encounter_step_counter();
                }
                let y =
                    self.sample_field_floor_height(i32::from(world.0), i32::from(world.1)) as i16;
                if let Some(slot) = self.player_actor_slot
                    && let Some(actor) = self.actors.get_mut(slot as usize)
                {
                    let ms = &mut actor.move_state;
                    ms.flags &= !warp_tile::MOVEMENT_LOCK;
                    ms.world_x = world.0;
                    ms.world_z = world.1;
                    ms.world_y = y;
                }
                // The landing's camera re-centre, `FUN_80017EC8(x >> 7, z >> 7,
                // ..)` at `0x801D1FE0`: re-latch the region box on the
                // destination tile and re-plan the windowed static-object list
                // (`FUN_801D7B50`) - the door into a house interior is what
                // brings the interior's unbound placements into the list.
                // REF: FUN_80017EC8
                self.recentre_field_window(i32::from(world.0) >> 7, i32::from(world.1) >> 7);
                // Then the `[4C 39]` sequence in code (`0x801D1FE8`):
                // `FUN_801DE3E0` at the destination halved, whose zone query
                // rewrites the region-type mask there.
                // REF: FUN_801DE3E0
                self.zone_query_region_mask(i32::from(query_tile.0), i32::from(query_tile.1));
                // The same query loads the destination's camera block, and the
                // landing then snaps the camera onto it and clamps the focus
                // (`jal 0x801DB8EC` at `0x801D2008`, `jal 0x801DAA50` at
                // `0x801D2010`): the camera stands on the destination's shot
                // from the landing frame, under the fade, instead of easing
                // the old region's block across the door.
                // REF: FUN_801DB8EC, FUN_801DAA50
                self.push_camera_zone_request(
                    legaia_engine_field::camera::CameraZoneRequest::QueryAtTile {
                        x: query_tile.0,
                        z: query_tile.1,
                    },
                );
                self.push_camera_zone_request(
                    legaia_engine_field::camera::CameraZoneRequest::SnapAndClamp,
                );
                self.pending_field_events.push(
                    legaia_engine_field::field_events::FieldEvent::MoveTo {
                        world_x: world.0 as u16,
                        world_z: world.1 as u16,
                        is_player: true,
                    },
                );
                let tile = |w: i16| (i32::from(w) >> 7).clamp(0, 0x7F) as u8;
                FieldWarpTick::Landed {
                    query_tile,
                    landing_tile: (tile(world.0), tile(world.1)),
                }
            }
        }
    }

    /// The walk-on arm's clip write under `_DAT_8007B6A8`: a kind-1 hit in a
    /// flagged scene resets the clip base to idle and raises the player's
    /// party-bank bit (`0x801D218C..0x801D21BC`). The touch post
    /// `FUN_801D5B5C` makes the same write (`0x801D5B90..0x801D5BAC`).
    ///
    /// REF: FUN_801D1EC4
    pub fn field_walk_on_clip_reset(&mut self) {
        if self.party.scene_save_allowed {
            self.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_IDLE;
            self.locomotion.player_party_bank = true;
        }
    }

    /// Scene entry's reset of the warp and clip globals: no warp carries
    /// across a scene change, the clip base starts at idle (SCUS
    /// `0x8003B364`, `addiu v0, zero, 2; sw v0, _DAT_8007BDD8`) and the
    /// op-`4C CE` clip override is dropped (SCUS `0x8003B6F0`,
    /// `sw zero, _DAT_8007B6AC`) - both inside the map init `FUN_8003AEB0`.
    pub fn reset_field_warp_and_clip(&mut self) {
        self.locomotion.warp = legaia_engine_field::field_warp_tile::WarpTimer::default();
        // The load frees the old scene's actors, a warp's fades with them.
        self.presentation
            .module_fades
            .retain(|f| f.mode[2] == MAP_INSTALL_FADE_ID);
        self.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_IDLE;
        self.locomotion.player_party_bank = true;
        self.locomotion.clip_override = 0;
        self.locomotion.player_live_model = None;
        self.locomotion.player_rig_dirty = false;
        self.locomotion.player_rig_bound = Some(self.player_rig_source());
    }

    /// Seat the player's clip base, bank and rate as the MAN loader does on
    /// every field load, a door's or a return's: base idle, the party-bank
    /// bit up, rate `8` (`0x8003B304..0x8003B364`), and the clip bound anew
    /// from the base.
    ///
    /// The clip control word `+0x62` is not the loader's. A door's player is
    /// a new object whose word is the template's
    /// ([`PLAYER_SPAWN_CLIP_WORD`], [`Self::spawn_player_clip`]); a return
    /// from a battle or a minigame puts the old object back with its word,
    /// and a clamp a record left on it comes down on the first game frame
    /// the player is free ([`Self::release_free_player_clamp`]).
    ///
    /// The op-`4C CE` clip override is not touched: its clear at
    /// `0x8003B6F0` sits on the loader's ordinary arm, which the
    /// back-from-battle entry skips.
    ///
    /// REF: FUN_8003AEB0
    pub(in crate::world) fn rest_player_clip(&mut self) {
        self.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_IDLE;
        self.locomotion.player_party_bank = true;
        self.locomotion.player_clip_rate = legaia_engine_field::field_anim::CLIP_RATE as i16;
        if let Some(anim) = self.locomotion.player_anim.as_mut() {
            anim.respawn();
        }
    }

    /// The clip words of a freshly spawned player: MAIN INIT's cold arm
    /// spawns him from the template `0x800705FC` (`0x801D6D6C..0x801D6D7C`),
    /// whose `+2` halfword is the clip control word, and the loader seats the
    /// rest ([`Self::rest_player_clip`]).
    ///
    /// REF: FUN_801D6704, FUN_80020DE0
    pub(in crate::world) fn spawn_player_clip(&mut self) {
        self.rest_player_clip();
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(slot as usize)
        {
            actor.move_state.local_flags = PLAYER_SPAWN_CLIP_WORD;
        }
    }

    /// Take the clamp bit off a free player's clip word. The player's tick
    /// stores `+0x62 &= 0xFFF7` on every game frame he is neither engaged nor
    /// under the system lock, ahead of the warp pair and so also through the
    /// post-load hold (`0x801D1694..0x801D16D4`).
    ///
    /// A record can raise the clamp for a gesture and never lower it:
    /// `town0b` `P2[26]` does (`AB F8 03`) before it starts its fight. A
    /// player who kept it would play each clip once and stand on its last
    /// frame.
    ///
    /// PORT: FUN_801D1344 (`0x801D1694..0x801D16D4`)
    pub(in crate::world) fn release_free_player_clamp(&mut self, slot: usize) {
        let ms = &mut self.actors[slot].move_state;
        if ms.flags & 0x0008_0000 == 0
            && self.flags.story_flags & crate::world::save::FIELD_SYSTEM_LOCK_BIT == 0
        {
            ms.local_flags &= !legaia_engine_vm::actor_tick::CLIP_CLAMP;
        }
    }

    /// The tail of every map install: `FUN_8003ADAC`, the one call at the
    /// end of the MAN installer `FUN_8003AEB0` (`jal 0x8003adac` at
    /// `0x8003BAE0`, reached on both of the installer's player-seat arms).
    ///
    /// - **The post-load pad hold.** It clears the player's `+0x10 & 0x80000`
    ///   bit and stores `_DAT_8007B6B4 = 0x28` (`li v0,0x28; sw v0,-0x494c(v1)`
    ///   at `0x8003ADF8..0x8003ADFC`) - the hold a kind-0 warp's landing writes
    ///   too ([`warp_tile::POST_WARP_HOLD_FRAMES`]). The field frame pump
    ///   `FUN_801D1344` keeps the pad controller off until it drains, the
    ///   region reader rolls no encounter (`0x801DA14C`) and the party HUD
    ///   stays in its entry arm (`0x801D0DEC`).
    /// - **The entry fade pair.** Two fade actors through `FUN_80024E80`
    ///   with id `1` (`li a1,0x1`): a [`MAP_INSTALL_FADE_FRAMES`]-frame ramp
    ///   from white to black, then an [`MAP_INSTALL_BLACK_FRAMES`]-frame white
    ///   held at white, each holding `1` frame
    ///   (`0x8003AE20..0x8003AE94`, see [`map_install_fade_templates`]). The
    ///   kind is the blend: `2` (`B - F`) normally, so the scene comes up out
    ///   of black, or `1` (`B + F`, out of white) once, when bit `0x10` of
    ///   `0x8008575B` - system flag `0x1B` - is set; the routine clears it
    ///   (`0x8003AE00..0x8003AE1C`).
    ///
    /// Every scene load runs the installer, a return from battle included. A
    /// retail capture of a `vell` random encounter left by Run reads
    /// `_DAT_8007B6B4 = 0x28` on the field-back load (game mode `2`) and the
    /// screen black for the first `12` field vsyncs, then rising to the
    /// scene's own level by vsync `33` - the `0x1E`-frame subtractive ramp
    /// over a scene whose brightest texels sit under its first values.
    ///
    /// PORT: FUN_8003ADAC
    pub fn seat_map_install_tail(&mut self) {
        self.locomotion.warp.hold = warp_tile::POST_WARP_HOLD_FRAMES;
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(slot as usize)
        {
            actor.move_state.flags &= !warp_tile::MOVEMENT_LOCK;
        }
        // A scene load tears the old scene's contexts down without their
        // release arm: no release edge carries across it.
        self.dialog.script_engaged_prev = false;
        let from_white = self.system_flag_test(MAP_INSTALL_WHITE_FLAG);
        if from_white {
            self.system_flag_clear(MAP_INSTALL_WHITE_FLAG);
        }
        // The load takes the old scene's fades down with its actors. A pair
        // still running from an install moments ago (a save resumed as its
        // scene comes up) would darken this one's ramp a second time.
        self.presentation
            .module_fades
            .retain(|f| f.mode[2] != MAP_INSTALL_FADE_ID);
        for t in map_install_fade_templates(from_white) {
            let mut seat = None;
            legaia_engine_system::fade::spawn_fade(&mut seat, &t, MAP_INSTALL_FADE_ID);
            self.presentation.module_fades.extend(seat);
        }
    }

    /// Open the field's curtain behind a menu-overlay screen (a shop, the
    /// prize counter): the tail of the session that drew it closed
    /// ([`MenuReturnLift`]). Called as the field takes its frames back.
    pub fn start_menu_return_lift(&mut self) {
        self.presentation.menu_return_lift = Some(MenuReturnLift::default());
    }

    /// Whether the lift [`Self::start_menu_return_lift`] started still runs.
    /// The session's last phase lowers the completion gate `+0x3E`
    /// (`sh zero,0x3e` at `0x801ED52C`), on which `FUN_801F159C` stores the
    /// op-`0x49` Done sentinel (`0x801F16AC`), and the op's Done arm
    /// (`0x801E08D8`) takes it the same frame: the merchant's record moves
    /// past its shop a pass after the curtain is gone.
    ///
    /// REF: FUN_801ED308 (case 5), FUN_801F159C (`0x801F1678..0x801F16AC`)
    pub fn menu_return_lift_running(&self) -> bool {
        self.presentation.menu_return_lift.is_some()
    }

    /// The lifting curtain's level this frame, for the wipe emitter's port
    /// (`legaia_render_kernels::wipe_curtain`).
    pub fn menu_return_curtain(&self) -> Option<u8> {
        self.presentation.menu_return_lift.map(|l| l.level())
    }

    /// The lift's pass of a game frame, ahead of the frame's scripts.
    pub(crate) fn step_menu_return_lift(&mut self) {
        if !self.clock.game_tick_fired && self.clock.game_tick_live {
            return;
        }
        let step = self.clock.frame_step;
        if let Some(lift) = self.presentation.menu_return_lift.as_mut()
            && !lift.pass(step)
        {
            self.presentation.menu_return_lift = None;
        }
    }

    /// Take back what [`Self::seat_map_install_tail`] seated: its fade pair
    /// and the post-load pad hold. Retail has no such step - every MAN
    /// install is an arrival. The port's editor re-entries are not: an
    /// expansion pack's hot reload re-enters the map the player stands on
    /// after each workbench edit, and a quiet arrival is the workbench
    /// preview's own entry of a map. Both come straight up on the new scene
    /// instead of out of black, with the pad free. Called right after the
    /// entry, when the only id-`1` module fades live are the installer's.
    pub fn retire_map_install_tail(&mut self) {
        self.locomotion.warp.hold = 0;
        self.presentation
            .module_fades
            .retain(|f| f.mode[2] != MAP_INSTALL_FADE_ID);
    }

    /// The post-warp / post-load hold still to drain, retail's
    /// `_DAT_8007B6B4`.
    pub fn post_load_hold(&self) -> i32 {
        self.locomotion.warp.hold
    }

    /// Whether a script context shows a text box this tick - the engine's
    /// reading of retail's yield: the script runner parks a context on a
    /// sub-`0x20` op, which is a text segment, and that is when it raises
    /// `DAT_80073F02` (`0x80039FCC..0x80039FE4`).
    fn script_box_shown(&self) -> bool {
        self.dialog.current.is_some()
            || self
                .dialog
                .inline
                .as_ref()
                .is_some_and(|id| id.panel.is_some())
            || self
                .cutscene
                .timeline
                .as_ref()
                .is_some_and(|tl| tl.dialog.is_some())
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.dialog.is_some())
    }

    /// Whether a context the script runner `FUN_80039B7C` counts in the modal
    /// depth `_DAT_801C6EA4+0xA` is still open: a conversation, the modal
    /// timeline or a helper record that has run a slice or that a running
    /// script spawned (the spawn's own share of the depth). Retail bumps the
    /// depth at a context's slice (`0x80039D98`) and takes the context's
    /// share back when it ends, so the depth is non-zero exactly while one of
    /// these runs. A scene transition's hold and an expansion cutscene are
    /// the port's own holds, not runner contexts, so they do not count.
    fn script_runner_context_live(&self) -> bool {
        self.dialog.current.is_some()
            || self.dialog.inline.is_some()
            || self.cutscene_timeline_active()
            || self
                .field_vm
                .helper_contexts
                .iter()
                .any(|tl| tl.dialog.is_some() || tl.holds_player())
            // The record that opened a shop or a counter is parked on its op
            // until the menu session's return lift is through.
            || self.menu_return_lift_running()
    }

    /// The script runner's release hold, once a tick after the field frame.
    ///
    /// `FUN_80039B7C` tears a context down on its `0x21` (or on the
    /// structural advance `FUN_80038050` reporting the end) and subtracts the
    /// context's share from the modal depth `_DAT_801C6EA4+0xA`. When the
    /// depth reaches `0` the player is released: the engaged bit cleared,
    /// the control block's `+0x60` zeroed, and - if the yielded latch
    /// `DAT_80073F02` is up - the latch cleared and `_DAT_8007B6B4 = 0x10`
    /// (`0x80039D24..0x80039D60`, and the same arm at `0x80039EF8..0x80039F34`).
    /// So the pad stays off for [`warp_tile::SCRIPT_RELEASE_HOLD_FRAMES`]
    /// after the whole record, not after its last box: a record that keeps
    /// running behind a closed box (`town01`'s Tetsu scene, its op-`0x45`
    /// glide and `4C CD` after the last line) holds the pad from its `0x21`.
    ///
    /// The system channel's own pass ends at the same arm every free-roam
    /// tick (`FUN_801DA51C` steps it while the player is unlocked,
    /// `0x801DA78C..0x801DA7BC`). The latch has no store outside this routine,
    /// so a latch left up by a record a scene change tore down fires on the
    /// first unlocked tick of the next scene, over the post-load hold: the
    /// test is a level at depth `0`, not an edge of the engagement.
    ///
    /// PORT: FUN_80039B7C (`0x80039D44..0x80039D60`, `0x80039F1C..0x80039F34`
    /// the release hold, and `0x80039FE4` the yielded latch)
    pub fn tick_script_release_hold(&mut self) {
        if self.script_box_shown() {
            self.dialog.script_yield_latch = true;
        }
        let live = self.script_runner_context_live();
        // A record whose scene change is what ended it never reaches the
        // release arm: the latch goes up into the next scene with it.
        // `ropeway`'s ride shows its boxes and leaves for `station3`, whose
        // party readout the retail film draws 57 vsyncs in: `0x10` of this
        // hold and the `0x28` countdown, not the load's `0x28` twice.
        let ended = self.dialog.script_engaged_prev && !live && !self.scene_change_in_flight();
        self.dialog.script_engaged_prev = live;
        if !live
            && self.dialog.script_yield_latch
            && (ended || !self.field_player_movement_locked())
        {
            self.dialog.script_yield_latch = false;
            self.locomotion.warp.hold = warp_tile::SCRIPT_RELEASE_HOLD_FRAMES;
        }
    }

    /// Drop the post-load hold at once, for a tool or test that stands at a
    /// scene entry and drives a step kernel (`on_field_step`, the menu gate)
    /// without running the frames that drain it. Not a retail path: the
    /// game's own drain is the player tick's (`FUN_801D1344`, `0x801D1618`).
    pub fn release_post_load_hold(&mut self) {
        self.locomotion.warp.hold = 0;
    }

    /// `_DAT_8007B6B0` / `_DAT_8007B6B4`, the kind-0 warp's timer and the
    /// post-load pad hold, for the readers outside this crate (the field
    /// party HUD's rearm arm).
    pub fn field_warp_words(&self) -> (i32, i32) {
        (self.locomotion.warp.timer, self.locomotion.warp.hold)
    }
}

/// Phases `3` to `5` of the menu session `FUN_801ED308` behind a shop or the
/// prize counter: one pass with the curtain shut
/// ([`PAUSE_WIPE_FULL`]), then [`PAUSE_WIPE_STEP`] times the frame step off
/// its level a pass (`0x801ED4CC..0x801ED4FC`), then the pass that lowers the
/// session's completion gate.
///
/// Filmed over the Retock Items Shop's Quit: the field's first pass on
/// vsync `103`, its middle rows showing from the level's `162` on, the
/// picture clear at `129` and the merchant's record past its op at `131`.
///
/// [`PAUSE_WIPE_FULL`]: legaia_engine_system::pause_wipe::PAUSE_WIPE_FULL
/// [`PAUSE_WIPE_STEP`]: legaia_engine_system::pause_wipe::PAUSE_WIPE_STEP
#[derive(Debug, Clone, Copy, Default)]
pub struct MenuReturnLift {
    /// The level the next pass draws, `None` before the first.
    level: Option<i32>,
}

impl MenuReturnLift {
    fn level(self) -> u8 {
        self.level
            .unwrap_or(legaia_engine_system::pause_wipe::PAUSE_WIPE_FULL) as u8
    }

    /// One pass; `false` once the session has ended.
    fn pass(&mut self, step: u8) -> bool {
        use legaia_engine_system::pause_wipe::{PAUSE_WIPE_FULL, PAUSE_WIPE_STEP};
        self.level = Some(match self.level {
            None => PAUSE_WIPE_FULL,
            Some(0) => return false,
            Some(l) => (l - PAUSE_WIPE_STEP * i32::from(step.max(1))).max(0),
        });
        true
    }
}

/// `FUN_8003ADAC`'s ramp length (`li v0,0x1e` at `0x8003AE28`).
pub const MAP_INSTALL_FADE_FRAMES: i16 = 0x1E;

/// `FUN_8003ADAC`'s held-white length (`li v0,0x8` at `0x8003AE68`).
pub const MAP_INSTALL_BLACK_FRAMES: i16 = 8;

/// The id `FUN_8003ADAC` hands the fade spawner (`li a1,0x1`), which is the
/// fade's ordering-table bucket.
pub const MAP_INSTALL_FADE_ID: i16 = 1;

/// System flag `0x1B` - bit `0x10` of `0x8008575B` (`lbu a0,0x1618(a2)` off
/// `a2 = 0x80084143`, `andi v0,a0,0x10`): the next map install fades in from
/// white instead of black, once.
pub const MAP_INSTALL_WHITE_FLAG: u16 = 0x1B;

/// The two 13-halfword templates `FUN_8003ADAC` builds on its stack
/// (`sp+0x10..`): `[0]` kind (`s2`), `[1]` duration, `[3..=5]` start and
/// `[7..=9]` end RGB, `[10]` delay `0`, `[11]` hold `1` (`s1`). The first
/// ramps white to black; the second holds white for its whole length.
pub fn map_install_fade_templates(
    from_white: bool,
) -> [legaia_engine_system::fade::FadeTemplate; 2] {
    let kind = if from_white { 1 } else { 2 };
    let t = |duration: i16, end: i16| legaia_engine_system::fade::FadeTemplate {
        kind,
        duration,
        start_rgb: [0xFF; 3],
        end_rgb: [end; 3],
        mode: [0, 1, 0],
    };
    [
        t(MAP_INSTALL_FADE_FRAMES, 0),
        t(MAP_INSTALL_BLACK_FRAMES, 0xFF),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with_player() -> World {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.install_field_player(0);
        w
    }

    /// `FUN_8003ADAC`: the map install leaves `0x28` of hold and clears the
    /// movement lock; the hold keeps the pad controller off and the
    /// encounter roll held (`0x801DA14C`) until the player tick drains it.
    #[test]
    fn the_map_install_hold_gates_the_pad_and_the_roll_until_it_drains() {
        let mut w = world_with_player();
        let slot = w.player_actor_slot.unwrap() as usize;
        assert!(!w.encounter_roll_held());
        w.actors[slot].move_state.flags |= warp_tile::MOVEMENT_LOCK;
        w.seat_map_install_tail();
        // The entry pair: both subtractive, both full white on the first frame.
        assert_eq!(w.presentation.module_fades.len(), 2);
        assert_eq!(w.screen_fade_draws(), vec![(0xFF_FFFF, 2, 1); 2]);
        assert_eq!(w.field_warp_words(), (0, warp_tile::POST_WARP_HOLD_FRAMES));
        assert_eq!(
            w.actors[slot].move_state.flags & warp_tile::MOVEMENT_LOCK,
            0
        );
        assert!(w.encounter_roll_held(), "the hold holds the roll");
        assert!(warp_tile::pad_suppressed(&w.locomotion.warp));
        let mut ticks = 0;
        while w.field_warp_words().1 != 0 {
            w.step_field_locomotion();
            ticks += 1;
            assert!(
                ticks <= warp_tile::POST_WARP_HOLD_FRAMES,
                "the hold never drained"
            );
        }
        assert_eq!(
            ticks,
            warp_tile::POST_WARP_HOLD_FRAMES,
            "one per tick at ratio 1"
        );
        assert!(!w.encounter_roll_held());
    }

    /// An editor re-entry takes the install tail back: no fade draws, the
    /// pad is free, and a fade another seat spawned stays.
    #[test]
    fn retiring_the_install_tail_drops_its_fades_and_hold_only() {
        let mut w = world_with_player();
        let other = legaia_engine_battle_vm::battle_action::summon_fade_template(
            &legaia_engine_cast::cast_module_ticks::GENOCIDAL_CANNON_STAGER_FADE,
        );
        let mut seat = None;
        legaia_engine_system::fade::spawn_fade(&mut seat, &other, 3);
        w.presentation.module_fades.extend(seat);
        w.seat_map_install_tail();
        assert_eq!(w.presentation.module_fades.len(), 3);
        w.retire_map_install_tail();
        assert_eq!(w.presentation.module_fades.len(), 1, "the other fade stays");
        assert_eq!(w.presentation.module_fades[0].mode[2], 3);
        assert_eq!(w.post_load_hold(), 0);
        assert!(!warp_tile::pad_suppressed(&w.locomotion.warp));
    }

    /// System flag `0x1B` turns the pair additive, once: the install clears it.
    #[test]
    fn the_white_flag_turns_the_entry_pair_additive_once() {
        let mut w = world_with_player();
        w.system_flag_set(MAP_INSTALL_WHITE_FLAG);
        w.seat_map_install_tail();
        assert!(!w.system_flag_test(MAP_INSTALL_WHITE_FLAG), "consumed");
        assert!(w.screen_fade_draws().iter().all(|&(_, abr, _)| abr == 1));
        w.presentation.module_fades.clear();
        w.seat_map_install_tail();
        assert!(w.screen_fade_draws().iter().all(|&(_, abr, _)| abr == 2));
        // The ramp lands after its 0x1E frames and one held frame; the held
        // white is gone after its 8 and one.
        let mut lit = Vec::new();
        for _ in 0..40 {
            w.lead_screen_fades(1);
            lit.push(w.screen_fade_draws().len());
        }
        assert_eq!(lit.iter().position(|&n| n < 2), Some(8));
        assert_eq!(lit.iter().position(|&n| n == 0), Some(30));
    }

    #[test]
    fn a_second_install_restarts_the_entry_pair() {
        let mut w = world_with_player();
        w.seat_map_install_tail();
        let first = w.screen_fade_draws();
        w.lead_screen_fades(10);
        w.seat_map_install_tail();
        assert_eq!(w.screen_fade_draws(), first);
    }

    #[test]
    fn the_fade_template_is_the_retail_801d58f0_repack() {
        // `FUN_801D58F0(2, 0, 0xFFFFFF, 0, 0x1C, 0xE)`: kind, duration, the
        // two unpacked RGB triples, then `[10]` delay and `[11]` hold.
        let out = warp_tile::WARP_FADE_OUT;
        let t = warp_fade_template(&out, out.delay);
        assert_eq!(t.kind, 2);
        assert_eq!(t.duration, 0x1C);
        assert_eq!(t.start_rgb, [0, 0, 0]);
        assert_eq!(t.end_rgb, [0xFF, 0xFF, 0xFF]);
        assert_eq!(t.mode, [0, 0xE, 0]);
        let f = warp_tile::WarpFade {
            kind: 1,
            from_rgb: 0x0030_2010,
            to_rgb: 0x0060_5040,
            delay: 7,
            duration: 9,
            hold: -1,
        };
        let t = warp_fade_template(&f, f.delay);
        assert_eq!(t.start_rgb, [0x10, 0x20, 0x30]);
        assert_eq!(t.end_rgb, [0x40, 0x50, 0x60]);
        assert_eq!(t.mode, [7, -1, 0]);
    }

    #[test]
    fn a_warp_seats_the_player_only_when_the_timer_runs_out() {
        let mut w = world_with_player();
        let slot = w.player_actor_slot.unwrap() as usize;
        w.actors[slot].move_state.world_x = 100;
        w.actors[slot].move_state.world_z = 200;
        w.set_encounter_step_counter(300);
        w.arm_field_warp((21, 40));
        assert!(w.field_warp_in_flight());
        assert_eq!(w.presentation.module_fades.len(), 2, "both fades are up");
        let mut landed = None;
        for frame in 0..warp_tile::WARP_TIMER_FRAMES {
            match w.tick_field_warp() {
                FieldWarpTick::Running => {
                    assert_eq!(w.actors[slot].move_state.world_x, 100, "frame {frame}");
                }
                FieldWarpTick::Landed {
                    query_tile,
                    landing_tile,
                } => landed = Some((frame, query_tile, landing_tile)),
                FieldWarpTick::Idle => panic!("idle mid-warp"),
            }
        }
        let (frame, query, tile) = landed.expect("landed");
        assert_eq!(frame, warp_tile::WARP_TIMER_FRAMES - 1);
        assert_eq!(query, (10, 20));
        assert_eq!(tile, (11, 20), "(1408 >> 7, 2624 >> 7)");
        let ms = &w.actors[slot].move_state;
        assert_eq!((ms.world_x, ms.world_z), (21 * 64 + 64, 41 * 64));
        assert_eq!(w.encounter_step_counter(), 300, "a live counter carries");
        // The sentinel stands for the system channel's pass on the landing.
        assert_eq!(
            w.locomotion.warp.timer,
            warp_tile::WARP_LANDED_SENTINEL,
            "the landed sentinel waits for the system channel"
        );
        assert!(!w.field_warp_in_flight());
        // The hold keeps the pad off after the landing.
        assert!(legaia_engine_field::field_warp_tile::pad_suppressed(
            &w.locomotion.warp
        ));
        // The landing loads the destination's camera block and snaps onto it.
        use legaia_engine_field::camera::CameraZoneRequest as R;
        assert_eq!(
            w.take_camera_zone_requests(),
            [R::QueryAtTile { x: 10, z: 20 }, R::SnapAndClamp],
            "FUN_801DE3E0 at the destination halved, then FUN_801DB8EC / FUN_801DAA50"
        );
    }

    #[test]
    fn a_spent_counter_is_rerolled_at_the_landing() {
        let mut w = world_with_player();
        w.set_encounter_step_counter(0);
        w.arm_field_warp((0, 0));
        while !matches!(w.tick_field_warp(), FieldWarpTick::Landed { .. }) {}
        let c = w.encounter_step_counter();
        assert!(
            (488..=1460).contains(&c),
            "rerolled into the triangular band, got {c}"
        );
    }

    /// Smooth, the ramp starts from clear on the vsync behind the crossing.
    /// On retail's cadence the crossing's own frame draws the first step, and
    /// the fade-in's first shows forty vsyncs on.
    #[test]
    fn the_crossing_pass_draws_the_fades_first_step() {
        let mut w = world_with_player();
        w.arm_field_warp((0, 0));
        assert_eq!(w.presentation.module_fades[0].rgb(), [0; 3]);
        assert!(!w.presentation.module_fades[1].visible(), "still delayed");

        let mut w = world_with_player();
        w.toggles.smooth_actors = false;
        w.clock.game_tick_live = true;
        w.clock.game_tick_fired = true;
        w.clock.frame_step = 2;
        w.arm_field_warp((0, 0));
        let level = |w: &World| w.presentation.module_fades.last().unwrap().rgb()[0];
        assert_eq!(w.presentation.module_fades[0].rgb(), [18; 3]);
        for _ in 0..19 {
            w.step_screen_fades(w.field_fade_vsyncs());
        }
        assert!(!w.presentation.module_fades.last().unwrap().visible());
        w.step_screen_fades(w.field_fade_vsyncs());
        assert_eq!(level(&w), 236, "the delay's last pass ramps too");
        w.clock.game_tick_fired = false;
        w.step_screen_fades(w.field_fade_vsyncs());
        assert_eq!(level(&w), 236, "held between two frames");
        w.reset_field_warp_and_clip();
        assert!(w.presentation.module_fades.is_empty(), "a load drops them");
    }
}
