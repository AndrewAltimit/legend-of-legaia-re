//! The three **3D-scene** minigames on the play page - the Muscle Dome, the
//! Baka Fighter duel and the Noa dance - as the page draws them: the live
//! session read-outs, the per-game text HUD, and delegates to the shared
//! presentation bundle for the meshes, animation banks, VRAM and hub art.
//!
//! The rules engines run in the engine's `World` off the routed pad word:
//!
//! - **Muscle Dome** (`World::tick_muscle_dome`): the selection is the
//!   battle's command flow (`muscle_dome::DomeMenu` - the ring, Auto |
//!   Command, the direction entry under the AP budget, the review, Begin |
//!   Reselect, the Ra-Seru list off the ring's right arm), drawn through the
//!   battle HUD builders the page's fights use; a decided leg is reported to the open
//!   contest on Cross and a finished ladder settles into the coin bank. The
//!   door warp opens **no contest** (the scene host stages stand-ins), so
//!   this host opens one on entry from the arena overlay's course ladder and
//!   the world's unlock flags - the same `DomeContest::from_overlay` the
//!   native launcher runs - which is what makes a leg pay, and what names the
//!   monster the page draws. The hub screens (intro card, ROUND banner,
//!   between-legs INTERVAL + score tally) run retail's own fade / hold
//!   envelopes ([`legaia_engine_minigames::muscle_dome::HubScreen`]) off the
//!   world's leg / contest edges, ported from the native window's
//!   `tick_muscle_hub`; the quads come out of the PROT 0977 sprite table
//!   through the shared `muscle_dome_hud` emitters.
//! - **Baka Fighter** (`World::tick_baka_fighter`): Square / Circle / Cross
//!   commit attack types 1 / 2 / 3 (retail's face-button read), Triangle the
//!   port's chargeable special; the result screen's tally
//!   banks into the mode-24 winnings the return warp pays out. The opponent
//!   the scene host rotated in is reproduced here (the same frame-keyed pick,
//!   cross-checked against the fight's prize) so the page draws the fighter
//!   the rules are running.
//! - **Dance** (`World::tick_dance`): Square / Circle / Triangle are the
//!   judged buttons; the song ends the run on its own.
//!
//! Start leaves any of the three (`World::poll_minigame_escape`).

use legaia_engine_battle_menus::muscle_dome_session::{MuscleDomeSession, MusclePhase};
use legaia_engine_minigame_scenes::venue_link::VenueRunSpan;
use legaia_engine_minigames::dance::DanceGame;
use legaia_engine_minigames::muscle_dome::DomeContest;
use legaia_engine_ui::TextDraw;
use legaia_engine_ui::muscle_dome_hud::{self as hud, HudSprite};
use wasm_bindgen::prelude::*;

use crate::play_minigames::{DIM, WHITE, row};
use crate::runtime::LegaiaRuntime;
use legaia_web_minigames::duel_surface;

/// PROT entry of the arena roster / init overlay (course ladder, score
/// table, hub sprite table).
const ARENA_OVERLAY_PROT_INDEX: u32 =
    legaia_engine_minigames::muscle_dome::ARENA_OVERLAY_PROT_INDEX as u32;
/// PROT entry of the dome data container whose LZS section 0 carries the
/// two hub-page TIMs (`other6.lzs` slot 0).
const HUB_CONTAINER_PROT_INDEX: u32 =
    legaia_minigame_formats::muscle_dome::HUB_CONTAINER_PROT_INDEX;

// ------------------------------------------------------------- Muscle Dome

/// Muscle Dome presentation state: the staged opponent and the hub sprite
/// table (the hub's screen timers are the world's, `MinigameState::muscle_hub`).
#[derive(Default)]
pub(crate) struct MuscleUi {
    /// The monster the contest's `(course, round)` stages, off the PROT 0977
    /// ladder. `None` when the ladder did not decode (the page then draws
    /// the text HUD alone).
    pub(crate) monster_id: Option<u16>,
    /// Pristine parse of the PROT 0977 sprite table; the emitters write
    /// variants back, so every frame runs over a copy.
    sprite_table: Option<Vec<HudSprite>>,
    /// Where the course card's strips sit on this disc.
    seats: hud::CourseCardSeats,
    /// The hub pages' palette STP classes (whether a semi packet blends).
    palette_stp: legaia_engine_ui::ringside_backdrop::HubPaletteStp,
    /// This frame's hub screen primitives, built by
    /// [`LegaiaRuntime::play_mg_muscle_hub_prims_stage`]: the count and the
    /// geometry the page's screen-primitive pass draws.
    hub_geom: Option<(u32, legaia_render_kernels::screen_prim::OverlayGeometry)>,
    prev_phase: Option<MusclePhase>,
    /// Count of turns resolved this leg (the page's clip-trigger edge).
    pub(crate) turns_resolved: u32,
}

impl LegaiaRuntime {
    fn muscle_session(&self) -> Option<&MuscleDomeSession> {
        self.scene_host.host()?.world.minigames.muscle_dome.as_ref()
    }

    /// Entry: open the contest the door warp did not, stage the ladder's
    /// monster, parse the hub sprite table.
    pub(crate) fn enter_muscle_ui(&mut self) {
        self.minigame_ui.muscle = MuscleUi::default();
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        let raw = host
            .index
            .entry_bytes_extended(ARENA_OVERLAY_PROT_INDEX)
            .ok();
        if host.world.minigames.muscle_contest.is_none()
            && let Some(raw) = raw.as_deref()
        {
            let flags = host.world.muscle_contest_flags();
            host.world.minigames.muscle_contest = DomeContest::from_overlay(raw, &flags);
        }
        let (course, round) = host
            .world
            .minigames
            .muscle_contest
            .as_ref()
            .map_or((0usize, 0u32), |c| (c.course(), c.round()));
        let ui = &mut self.minigame_ui.muscle;
        ui.monster_id = raw
            .as_deref()
            .and_then(legaia_engine_minigames::muscle_dome::parse_course_ladder)
            .and_then(|ladder| {
                let rounds = &ladder.get(course)?.rounds;
                let n = (round as usize).min(rounds.len().checked_sub(1)?);
                Some(rounds.get(n)?.monster_id as u16)
            });
        ui.sprite_table = raw.as_deref().map(hud::parse_sprite_table);
        ui.seats = raw
            .as_deref()
            .map(hud::CourseCardSeats::from_overlay)
            .unwrap_or_default();
        if let Some((t0, t1)) = self.muscle_hub_tims() {
            self.minigame_ui.muscle.palette_stp =
                legaia_engine_ui::ringside_backdrop::HubPaletteStp::from_tims(&t0, &t1);
        }
    }

    /// Step the Muscle Dome leg's arts-entry Triangle list window one sim
    /// tick - the session's step (`BootSession::step_muscle_arts_list_slide`;
    /// retail's battle menu SM runs the arts-list driver every frame, which
    /// the engine's pad tick does not). Its own step of `tick_frame`, as it
    /// is of the native window's frame path. No-op with no leg open.
    pub(crate) fn tick_muscle_arts_list_slide(&mut self) {
        if let Some(s) = self.scene_host.session_mut() {
            s.step_muscle_arts_list_slide();
        }
    }

    /// Per-tick inside the dome: the turn-resolved edge the page keys its
    /// swing clips on.
    pub(crate) fn tick_muscle_ui(&mut self) {
        let phase = self.muscle_session().map(|s| s.phase());
        let ui = &mut self.minigame_ui.muscle;
        if ui.prev_phase == Some(MusclePhase::Resolve) && phase != Some(MusclePhase::Resolve) {
            ui.turns_resolved = ui.turns_resolved.wrapping_add(1);
        }
        ui.prev_phase = phase;
    }

    /// Sound what the arena hub fired. The screen timers are the world's
    /// own (`World::tick_muscle_hub`, run by the shared scene host every
    /// tick, which also hands the next leg its fight), so this host - like
    /// the native window - only sounds the CD-XA line and the tally keys,
    /// through the session's step (`BootSession::sound_muscle_hub`).
    pub(crate) fn tick_muscle_hub(&mut self) {
        if let Some(s) = self.scene_host.session_mut() {
            s.sound_muscle_hub();
        }
    }

    /// This frame's hub draws, the decomposition the native window draws
    /// too (`legaia_engine_screens::minigame_hud::muscle_hub_sprites`).
    /// Empty before the sprite table parses.
    fn muscle_hub_sprites(&self) -> Vec<legaia_engine_screens::minigame_hud::HubSprite> {
        let ui = &self.minigame_ui.muscle;
        let (Some(table), Some(host)) = (ui.sprite_table.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        legaia_engine_screens::minigame_hud::muscle_hub_sprites(
            &host.world,
            table,
            ui.seats,
            &ui.palette_stp,
        )
    }

    /// The ringside still variant the hub draws this frame, if any.
    fn muscle_hub_still_variant(&self) -> Option<u32> {
        self.muscle_hub_sprites()
            .iter()
            .find_map(|s| match s.source {
                legaia_engine_screens::minigame_hud::HubSpriteSource::Still { variant } => {
                    Some(variant)
                }
                _ => None,
            })
    }

    /// The two hub-page TIMs out of the dome data container (extraction
    /// 1220, LZS section 0 = `[12-byte header][TIM][TIM]`), CLUTs as uploaded.
    fn muscle_hub_tims(&self) -> Option<(psx_tim::Tim, psx_tim::Tim)> {
        let host = self.scene_host.host()?;
        let entry = host
            .index
            .entry_bytes_extended(HUB_CONTAINER_PROT_INDEX)
            .ok()?;
        // The shared decoder applies the arena's upload STP (the VRAM CLUT
        // words), the same call the native window and the dome page make.
        legaia_minigame_formats::muscle_dome::hub_page_tims(&entry)
    }
}

// ------------------------------------------------------------ Baka Fighter

/// Baka Fighter presentation state: which roster fighter the rules are
/// running against.
#[derive(Default)]
pub(crate) struct BakaUi {
    /// Roster id of the opponent (`1..=16`); `0` until an entry resolves it.
    pub(crate) opponent: usize,
}

impl LegaiaRuntime {
    fn baka_session(&self) -> Option<&legaia_engine_minigames::baka_fighter::BakaFight> {
        self.scene_host
            .host()?
            .world
            .minigames
            .baka_fighter
            .as_ref()
    }

    /// Entry: the opponent is whoever the fight seated - the cabinet's
    /// first rung, read straight off the rules engine rather than
    /// reconstructed from the entry frame.
    pub(crate) fn enter_baka_ui(&mut self) {
        self.minigame_ui.baka = BakaUi::default();
        if let Some(f) = self.baka_session() {
            self.minigame_ui.baka.opponent = f.opponent_roster();
        }
    }

    /// Per-tick inside the duel: drain the rules kernel's SFX cues (the
    /// exchange hit, `BAKA_CUE_HIT`) into the page's scheduler - the native
    /// window's `drain_baka_sfx_cues`.
    pub(crate) fn tick_baka_ui(&mut self) {
        // A rung the cabinet seats inside the visit needs nothing here: the
        // duel surface (`play_mg_baka_scene_frame`) rebuilds its buffers and
        // VRAM when the seated pair changes, on both play hosts.
        // The session's step (`BootSession::enqueue_baka_sfx_cues`), counted
        // for the page's readout whether or not a director heard the cues.
        let queued = self
            .scene_host
            .session_mut()
            .map_or(0, |s| s.enqueue_baka_sfx_cues());
        self.sfx.queued += queued;
        // The round chrome's announcer line (`FUN_8003D53C`): the session's
        // step, the native window's `tick_baka_chrome` call.
        if let Some(s) = self.scene_host.session_mut() {
            s.sound_baka_announcer();
        }
    }

    /// Whether this frame draws the Baka cabinet / round-chrome widgets as
    /// retail quads: a duel is posed and its VRAM - which the page uploads
    /// off `play_mg_baka_scene_vram` - carries the PROT 1203 pages the
    /// widget table samples (`BakaDuelSurface::hud_art_resident`). The
    /// native window's `baka_hud_art_drawn` twin.
    pub(crate) fn baka_hud_art_drawn(&self) -> bool {
        self.baka_session().is_some() && self.minigame_ui.baka_surface.hud_art_resident()
    }

    /// The Baka Fighter screen layer as screen-space PSX primitives against
    /// the duel VRAM: the duel HUD (`FUN_801d2afc` - bars, pips, combo,
    /// attack icons, the STAGE strip) and the cabinet's and round chrome's
    /// widgets (`FUN_801d5ed0`), through the one shared builder
    /// (`minigame_hud::baka_screen_prims`) the native window calls too.
    /// Empty unless [`Self::baka_hud_art_drawn`].
    pub(crate) fn baka_hud_prims(&self) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if !self.baka_hud_art_drawn() {
            return Vec::new();
        }
        let Some(f) = self.baka_session() else {
            return Vec::new();
        };
        legaia_engine_screens::minigame_hud::baka_screen_prims(
            &self.minigame_ui.baka_surface,
            f,
            self.side_room(),
        )
    }

    /// The Baka Fighter frame's text: the retail number drawers and, while
    /// the HUD pages are not resident, the chrome labels - what the native
    /// window draws. The status rows (`minigame_status::baka_status_rows`)
    /// are the caption's, not this list's.
    pub(crate) fn baka_hud_text_draws(&self, font: &legaia_font::Font) -> Vec<TextDraw> {
        let Some(f) = self.baka_session() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // The tally's number drawers (the right-aligned score field and the
        // `0x10` px "GET COIN" strip), plus the round digit on a frame
        // without the duel HUD's art, at the ported cell layout the native
        // window draws: placement `minigame_hud::baka_digit_placements`,
        // quads `baka_strips`, both shared. With the art resident the duel
        // HUD's own STAGE cells draw in the prim pass (`baka_hud_prims`).
        let placed = legaia_engine_screens::minigame_hud::baka_digit_placements(
            f,
            self.baka_hud_art_drawn(),
        );
        out.extend(legaia_engine_ui::baka_strips::baka_digit_strip_draws_for(
            font,
            &placed,
            legaia_engine_ui::text_lines::STATUS_ROW_DIM_INK,
        ));
        // The round chrome (`BakaChrome`: intro card, ROUND banner,
        // countdown) and the "NEXT GAME / PAY OUT" sheet, through the label
        // kernels the native window draws with.
        // With the duel VRAM's HUD pages resident both draw as retail quads
        // in the prim pass (`baka_hud_prims`); the labels are the fallback.
        use legaia_engine_minigames::{baka_cabinet as bcab, baka_fighter_chrome as bc};
        if !self.baka_hud_art_drawn() {
            out.extend(legaia_engine_ui::baka_strips::baka_widget_label_draws_for(
                font,
                &bc::chrome_labels(&legaia_engine_screens::minigame_hud::baka_chrome_draws(
                    f,
                    self.side_room(),
                )),
                WHITE,
            ));
            // The cabinet's own widgets: the attract prompt, the "PLAYER
            // SELECT" banner and the "NEXT GAME / PAY OUT" sheet.
            out.extend(legaia_engine_ui::baka_strips::baka_widget_label_draws_for(
                font,
                &bcab::choice_sheet_labels(&f.cabinet_cells()),
                WHITE,
            ));
        }
        if !self.baka_hud_art_drawn() && f.cabinet().choice_sheet().is_some() {
            let pot = self
                .scene_host
                .host()
                .map(|h| h.world.minigames.winnings)
                .unwrap_or(0);
            out.extend(legaia_engine_ui::baka_strips::baka_digit_strip_draws_for(
                font,
                &bcab::choice_pot_placements(pot),
                WHITE,
            ));
        }
        out
    }
}

// ------------------------------------------------------------------- Dance

impl LegaiaRuntime {
    fn dance_session(&self) -> Option<&DanceGame> {
        self.scene_host.host()?.world.minigames.dance.as_ref()
    }

    /// The dance HUD frame's text fallback, in retail's 320x240 stage
    /// coordinates. The score / called-arrow status rows
    /// (`minigame_status::dance_status_rows`) are the caption's, not this
    /// list's.
    pub(crate) fn dance_hud_text_draws(&self, font: &legaia_font::Font) -> Vec<TextDraw> {
        let Some(g) = self.dance_session() else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // The retail-coordinate HUD frame - the three dancers' score
        // readouts, their box brackets, the Lv gauges and the beat tracks -
        // laid out by the engine (`DanceGame::hud_frame_rows`, the
        // presentation half of `FUN_801d231c`), and scaled by the caller's
        // single `scale_stage_text_draws`, the transform the native window
        // applies to this block.
        // With the hall's HUD page resident the frame draws as retail's own
        // quads in the prim pass (`dance_hud_prims`); these rows are the
        // fallback without it - the same either/or the native window takes.
        let frame_rows = if host.world.minigames.dance_hud_art_staged {
            Vec::new()
        } else {
            g.hud_frame_rows(g.rival_hud_visible())
        };
        for r in frame_rows {
            out.extend(row(
                font,
                &r.text,
                (r.x, r.y),
                if r.dim { DIM } else { WHITE },
            ));
        }
        out
    }
}

impl LegaiaRuntime {
    /// The live fishing session's ripple rings in raw world space
    /// ([`legaia_engine_minigame_scenes::fishing_venue::FishingVenue::ripple_world_mesh`]);
    /// `None` outside fishing or with no live ripple.
    fn fishing_ripple_mesh(&self) -> Option<legaia_tmd::mesh::VramMesh> {
        let host = self.scene_host.host()?;
        if host.world.mode != legaia_engine_mode::mode::SceneMode::Fishing {
            return None;
        }
        let m = host.world.minigames.fishing_venue.ripple_world_mesh();
        (!m.indices.is_empty()).then_some(m)
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    // ------------------------------------------------------ Muscle Dome

    /// The live dome leg's state for the page's clip triggers:
    ///
    /// ```json
    /// { "live": true, "phase": "select", "turn": 2, "hp": [400, 310],
    ///   "budget": 120, "costs": [30, 30, 30, 30], "spent": 60, "queued": 2,
    ///   "last_damage": [0, 90],
    ///   "plays": [ { "attacker": 0, "cmd": 12, "damage": 90 } ],
    ///   "turns_resolved": 1, "arts_list_slide": 0, "magic_open": false }
    /// ```
    pub fn play_mg_muscle_state_json(&self) -> String {
        let Some(s) = self.muscle_session() else {
            return r#"{"live":false}"#.to_string();
        };
        let phase = match s.phase() {
            MusclePhase::Select => "select",
            MusclePhase::Resolve => "resolve",
            MusclePhase::TurnOver => "turn_over",
            MusclePhase::Won => "won",
            MusclePhase::Lost => "lost",
        };
        let plays: Vec<serde_json::Value> = s
            .last_turn_plays()
            .iter()
            .map(|p| {
                serde_json::json!({
                    "attacker": p.attacker,
                    "cmd": p.cmd,
                    "damage": p.damage,
                })
            })
            .collect();
        serde_json::json!({
            "live": true,
            "phase": phase,
            "turn": s.turn(),
            "hp": [s.hp(0), s.hp(1)],
            "budget": s.budget(0),
            "costs": s.hand(0).iter().map(|c| c.cost).collect::<Vec<_>>(),
            "spent": s.spent(0),
            "queued": s.queue(0).len(),
            "last_damage": s.last_turn_damage(),
            "plays": plays,
            "turns_resolved": self.minigame_ui.muscle.turns_resolved,
            "arts_list_slide": s.arts_list_slide(),
            "magic_open": s.magic_open(),
            // The press the shared scripted driver makes this frame
            // (`MuscleDomeSession::scripted_press`), as a pad mask; `null`
            // outside the selection or while the battle-open hold runs.
            "scripted_press": s.scripted_press().map(|b| b.mask()),
        })
        .to_string()
    }

    /// This frame's hub draws as JSON, `{ ok, quads: [...] }`, for the
    /// disc-gated tests: one row per
    /// `legaia_engine_screens::minigame_hud::HubSprite`, back to front -
    /// `source` (`page` / `still` / `shade`), `sheet` + `pal` for a page,
    /// `variant` + `tpage` (the 15-bit page its first column sits in) for the
    /// still, `x y dw dh` the frame rect, `u v w h` the texel rect (page
    /// texels; still-sheet pixels), `color` the modulation (`0x80` neutral;
    /// the shade's subtracted value), `abr` the blend or `null`. A
    /// re-entered hub's still leads the list (retail links it at the
    /// ordering table's far end). `quads` is empty when no screen is up.
    pub fn play_mg_muscle_hub_quads_json(&self) -> String {
        use legaia_engine_screens::minigame_hud::{HubSpriteSource, still_page};
        let rows: Vec<serde_json::Value> = self
            .muscle_hub_sprites()
            .iter()
            .map(|s| {
                let mut row = serde_json::json!({
                    "x": s.dst.0, "y": s.dst.1, "dw": s.dst.2, "dh": s.dst.3,
                    "u": s.src.0, "v": s.src.1, "w": s.src.2, "h": s.src.3,
                    "color": s.color,
                    "abr": s.abr,
                });
                let extra = match s.source {
                    HubSpriteSource::Page { sheet, pal, .. } => {
                        serde_json::json!({ "source": "page", "sheet": sheet, "pal": pal })
                    }
                    HubSpriteSource::Still { variant } => serde_json::json!({
                        "source": "still", "variant": variant, "tpage": still_page(s.src.0).0,
                    }),
                    HubSpriteSource::Shade => serde_json::json!({ "source": "shade" }),
                };
                if let (Some(r), serde_json::Value::Object(e)) = (row.as_object_mut(), extra) {
                    r.extend(e);
                }
                row
            })
            .collect();
        serde_json::json!({
            "ok": self.minigame_ui.muscle.sprite_table.is_some(),
            "quads": rows,
        })
        .to_string()
    }

    /// Build this frame's hub screen primitives and return how many there
    /// are (`0`: no hub screen is up, and the page draws nothing). The draws
    /// are [`Self::play_mg_muscle_hub_quads_json`]'s, as
    /// `legaia_engine_screens::minigame_hud::hub_sprite_prims` over the hub's
    /// own VRAM ([`Self::play_mg_muscle_hub_vram`]), through the shared
    /// `screen_prim::build_geometry` every other screen layer takes: the page
    /// draws them with its screen-primitive pass, the rasteriser the
    /// window's screen layers share, not a canvas of their own. Read the
    /// buffers with the `play_mg_muscle_hub_prim_*` accessors.
    ///
    /// Widescreen: the hub keeps the centred 4:3 stage column on a widened
    /// canvas (`build_geometry_widened`), where the native window draws it
    /// as a sprite overlay in its stage rect; the stage-sized build
    /// stretched the course and ROUND cards across the whole canvas.
    pub fn play_mg_muscle_hub_prims_stage(&mut self) -> u32 {
        use legaia_render_kernels::screen_prim::{
            PSX_DISPLAY_H, PSX_DISPLAY_W, build_geometry_widened,
        };
        // PSX mode's shade parts its quad's halves (`gouraud_row_halves`).
        legaia_render_kernels::ui_tint::set_fill_rows(self.page_toggles.psx_render);
        let sprites = self.muscle_hub_sprites();
        legaia_render_kernels::ui_tint::set_fill_rows(false);
        let prims = legaia_engine_screens::minigame_hud::hub_sprite_prims(&sprites);
        let n = prims.len() as u32;
        let widen = self.page_toggles.view_widen;
        self.minigame_ui.muscle.hub_geom = (n > 0).then(|| {
            (
                n,
                build_geometry_widened(&prims, PSX_DISPLAY_W as u32, PSX_DISPLAY_H as u32, widen),
            )
        });
        n
    }

    /// The staged hub primitives' vertex stream, in the `ScreenVertex`
    /// layout [`Self::play_screen_prim_vertex_bytes`] documents.
    pub fn play_mg_muscle_hub_prim_vertex_bytes(&self) -> Vec<u8> {
        self.minigame_ui
            .muscle
            .hub_geom
            .as_ref()
            .map(|(_, g)| g.vertex_bytes_with_flags(self.psx_screen_rule_flags()))
            .unwrap_or_default()
    }

    /// The staged hub primitives' index buffer, in draw order.
    pub fn play_mg_muscle_hub_prim_indices(&self) -> Vec<u32> {
        self.minigame_ui
            .muscle
            .hub_geom
            .as_ref()
            .map(|(_, g)| g.indices.clone())
            .unwrap_or_default()
    }

    /// The staged hub primitives' run table, `[class_code, index_start,
    /// index_count]` triples as [`Self::play_screen_prim_runs`].
    pub fn play_mg_muscle_hub_prim_runs(&self) -> Vec<u32> {
        self.minigame_ui
            .muscle
            .hub_geom
            .as_ref()
            .map(|(_, g)| g.run_words())
            .unwrap_or_default()
    }

    /// Which hub VRAM image this frame wants: `-1` none (the hub pages did not
    /// decode), else `0` for the two hub pages alone or `1 + variant` with
    /// ringside still `variant` laid at `(384, 0)` too. The page re-uploads
    /// [`Self::play_mg_muscle_hub_vram`] when this changes.
    pub fn play_mg_muscle_hub_vram_key(&self) -> i32 {
        if self.minigame_ui.muscle.sprite_table.is_none() {
            return -1;
        }
        self.muscle_hub_still_variant()
            .map_or(0, |v| 1 + v.min(1) as i32)
    }

    /// The hub's own VRAM image for [`Self::play_mg_muscle_hub_vram_key`]
    /// (`legaia_engine_ui::ringside_backdrop::hub_vram`), `1024 x 512` 16-bit
    /// words; empty when the hub pages do not decode.
    pub fn play_mg_muscle_hub_vram(&self) -> Vec<u8> {
        let Some((t0, t1)) = self.muscle_hub_tims() else {
            return Vec::new();
        };
        let still = self.muscle_hub_still_variant().and_then(|v| {
            self.scene_host.host().and_then(|h| {
                h.index
                    .entry_bytes_extended(
                        legaia_minigame_formats::ringside_still::PROT_INDEX_DEFAULT + v.min(1),
                    )
                    .ok()
            })
        });
        legaia_engine_ui::ringside_backdrop::hub_vram(&t0, &t1, still.as_ref().map(|b| &b[..]))
            .as_bytes()
            .to_vec()
    }

    /// Pose the dome's 3D arena surface for this frame
    /// (`legaia_engine_minigame_scenes::muscle_dome_scene::MuscleDomeSurface::frame`,
    /// the call the native window makes too) and return its generation - or
    /// `-1` when no dome session is live or its scene does not decode. A
    /// generation the page has not seen means the static buffers and the
    /// VRAM changed (a new rung seated a new monster): re-read them before
    /// the positions.
    pub fn play_mg_muscle_scene_frame(&mut self) -> i32 {
        let host = self.scene_host.host();
        let world = host.map(|h| &h.world);
        let live = world.is_some_and(|w| {
            w.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
                && !w.minigames.muscle_arena_covered()
        });
        let session = world
            .filter(|_| live)
            .and_then(|w| w.minigames.muscle_dome.as_ref());
        let contest = world.and_then(|w| w.minigames.muscle_contest.as_ref());
        let read = |i: usize| host.and_then(|h| h.index.entry_bytes(i as u32).ok());
        // The fighter the leg seats (`World::muscle_fighter_record`, the
        // "Fight as" pick through `play_mg_set_muscle_fighter`) - the native
        // window's dome surface reads the same word.
        let char_slot = world.map_or(0, |w| u32::from(w.muscle_fighter_record()));
        let surface = &mut self.minigame_ui.muscle_surface;
        if let Some(w) = world {
            surface.set_camera_option(w.toggles.battle_camera as u8);
        }
        let sim_tick = world.map_or(0, |w| w.clock.sim_ticks);
        match surface.frame_at(read, session, contest, char_slot, sim_tick) {
            Some(_) => surface.generation() as i32,
            None => -1,
        }
    }

    /// This frame's posed positions, `[x, y, z]` per vertex, raw retail world
    /// coordinates (Y down): the fighter, the monster, then the arena.
    pub fn play_mg_muscle_scene_positions(&self) -> Vec<f32> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[u, v]`.
    pub fn play_mg_muscle_scene_uvs(&self) -> Vec<u8> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[cba, tsb]`.
    pub fn play_mg_muscle_scene_cba_tsb(&self) -> Vec<u16> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[r, g, b, textured]`.
    pub fn play_mg_muscle_scene_flat_rgba(&self) -> Vec<u8> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.flat_rgba.clone())
            .unwrap_or_default()
    }

    /// Triangle indices.
    pub fn play_mg_muscle_scene_indices(&self) -> Vec<u32> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.indices.clone())
            .unwrap_or_default()
    }

    /// The seated dome's VRAM (character pool + palette, monster pool, arena
    /// pages); empty with no scene.
    pub fn play_mg_muscle_scene_vram(&self) -> Vec<u8> {
        self.minigame_ui
            .muscle_surface
            .vram()
            .map(|v| v.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// The dome camera's view-projection for a raw (Y-down) world vertex,
    /// column-major (`DomeCamera::vp_raw`, the battle camera script's pose
    /// for the leg - the matrix the native window draws the dome with).
    /// Empty with no scene.
    pub fn play_mg_muscle_scene_vp(&self, aspect: f32) -> Vec<f32> {
        self.minigame_ui
            .muscle_surface
            .scene()
            .map(|s| s.camera.vp_raw(aspect).to_vec())
            .unwrap_or_default()
    }

    // ---------------------------------------------------------- Fishing

    /// Pose the fishing pond surface for this frame
    /// (`legaia_engine_minigame_scenes::fishing_scene::FishingSurface::frame`, the call
    /// the native window makes too) and return its generation - or `-1`
    /// outside a fishing session or when the pond does not decode. A new
    /// generation means the static buffers and the VRAM changed.
    pub fn play_mg_fishing_scene_frame(&mut self) -> i32 {
        let Some(host) = self.scene_host.host() else {
            return -1;
        };
        let live = host.world.mode == legaia_engine_mode::mode::SceneMode::Fishing;
        let surface = &mut self.minigame_ui.fishing_surface;
        match surface.frame(
            &host.index,
            &host.world.minigames,
            live,
            host.world.party_field_equip(),
        ) {
            Some(_) => surface.generation() as i32,
            None => -1,
        }
    }

    /// This frame's posed positions, `[x, y, z]` per vertex, raw retail world
    /// coordinates (Y down): the three seated bodies, then the pond.
    pub fn play_mg_fishing_scene_positions(&self) -> Vec<f32> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[u, v]`.
    pub fn play_mg_fishing_scene_uvs(&self) -> Vec<u8> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[cba, tsb]`.
    pub fn play_mg_fishing_scene_cba_tsb(&self) -> Vec<u16> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[r, g, b, textured]`.
    pub fn play_mg_fishing_scene_flat_rgba(&self) -> Vec<u8> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.flat_rgba.clone())
            .unwrap_or_default()
    }

    /// Each vertex's ground cell, 8 floats a vertex
    /// (`FishingSurface::ground_refs`, `[x0, z0, x1, z1, y00, y10, y01, y11]`
    /// on the walk ground's span, zeros elsewhere): the refs the native
    /// window uploads with the pond in PSX mode, so a ground cell stands at
    /// its bucket and a ring on the water links in front of it. Empty with
    /// no scene or no ground.
    pub fn play_mg_fishing_scene_ground_refs(&self) -> Vec<f32> {
        self.minigame_ui
            .fishing_surface
            .ground_refs()
            .map(|r| r.into_iter().flatten().collect())
            .unwrap_or_default()
    }

    /// Triangle indices.
    pub fn play_mg_fishing_scene_indices(&self) -> Vec<u32> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.indices.clone())
            .unwrap_or_default()
    }

    /// Where each stretch of [`Self::play_mg_fishing_scene_indices`] links in
    /// PSX mode, as [`Self::play_mg_baka_scene_link_runs`] names them.
    pub fn play_mg_fishing_scene_link_runs(&self) -> Vec<u32> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| VenueRunSpan::words(&s.link_runs))
            .unwrap_or_default()
    }

    /// The pond's VRAM (the venue upload + the field-character atlases);
    /// empty with no scene.
    pub fn play_mg_fishing_scene_vram(&self) -> Vec<u8> {
        self.minigame_ui
            .fishing_surface
            .vram()
            .map(|v| v.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// The venue camera's view-projection for a raw (Y-down) world vertex,
    /// column-major (`FishingScene::vp_raw`, the matrix the native window
    /// draws the pond with). Empty with no scene.
    pub fn play_mg_fishing_scene_vp(&self, aspect: f32) -> Vec<f32> {
        self.minigame_ui
            .fishing_surface
            .scene()
            .map(|s| s.vp_raw(aspect).to_vec())
            .unwrap_or_default()
    }

    /// This frame's fishing ripple rings - the overlay's own ripple parts
    /// the lead's retarget roll seats (`FishingVenue::ripple_world_mesh`) -
    /// as one mesh in the pond's raw world space, so the page draws them in
    /// the pond's pass under [`Self::play_mg_fishing_scene_vp`]. The native
    /// window draws the same parts through its effect pass
    /// (`World::active_effect_kind4_draws`). The accessors below read the
    /// same rings; all are empty with no live ripple. Returns the vertex
    /// count.
    pub fn play_mg_fishing_ripple_vertex_count(&self) -> u32 {
        self.fishing_ripple_mesh()
            .map_or(0, |m| m.positions.len() as u32)
    }

    /// The rings' link runs in PSX mode (`FishingVenue::ripple_link_runs`),
    /// over their own index list, as [`Self::play_mg_baka_scene_link_runs`]
    /// names them.
    pub fn play_mg_fishing_ripple_link_runs(&self) -> Vec<u32> {
        self.fishing_ripple_mesh()
            .and(self.scene_host.host())
            .map(|h| VenueRunSpan::words(&h.world.minigames.fishing_venue.ripple_link_runs()))
            .unwrap_or_default()
    }

    /// Ripple vertex positions, `[x, y, z]` raw retail world (Y down).
    pub fn play_mg_fishing_ripple_positions(&self) -> Vec<f32> {
        self.fishing_ripple_mesh()
            .map(|m| m.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Ripple per-vertex `[u, v]`.
    pub fn play_mg_fishing_ripple_uvs(&self) -> Vec<u8> {
        self.fishing_ripple_mesh()
            .map(|m| m.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Ripple per-vertex `[cba, tsb]` (the TSB's bit 15 = semi-transparent).
    pub fn play_mg_fishing_ripple_cba_tsb(&self) -> Vec<u16> {
        self.fishing_ripple_mesh()
            .map(|m| m.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Ripple per-vertex `[r, g, b, 255]`: the packet colour each textured
    /// ring vertex modulates by.
    pub fn play_mg_fishing_ripple_flat_rgba(&self) -> Vec<u8> {
        self.fishing_ripple_mesh()
            .map(|m| {
                m.colors
                    .iter()
                    .flat_map(|c| [c[0], c[1], c[2], 255])
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Ripple triangle indices, local to the ripple vertices.
    pub fn play_mg_fishing_ripple_indices(&self) -> Vec<u32> {
        self.fishing_ripple_mesh()
            .map(|m| m.indices)
            .unwrap_or_default()
    }

    // ----------------------------------------------------- Baka Fighter

    /// The live duel's state, through the one builder the standalone page's
    /// `baka_state_json` uses (`legaia_web_minigames::baka_state_json_for`) - so
    /// the play page reads the strike clock, the display clips and the
    /// afterimage passes too.
    pub fn play_mg_baka_state_json(&self) -> String {
        match self.baka_session() {
            Some(f) => legaia_web_minigames::baka_state_json_for(f),
            None => r#"{"live":false}"#.to_string(),
        }
    }

    /// Pose the duel's 3D surface for this frame
    /// (`legaia_engine_minigame_scenes::baka_duel_scene::BakaDuelSurface::frame`, the
    /// call the native window makes too) and return its generation - or `-1`
    /// when no duel is live. A generation the page has not seen means the
    /// static buffers and the VRAM changed (a rung seated a new opponent):
    /// re-read them before the positions.
    pub fn play_mg_baka_scene_frame(&mut self) -> i32 {
        let host = self.scene_host.host();
        let fight = host.and_then(|h| h.world.minigames.baka_fighter.as_ref());
        let read =
            |i: usize| host.and_then(|h| h.index.entry_bytes(i as u32).ok().map(|b| b.to_vec()));
        let surface = &mut self.minigame_ui.baka_surface;
        surface.set_view_extra(legaia_engine_camera::widescreen::stage_extra(
            self.page_toggles.view_widen,
        ));
        match surface.frame(read, fight) {
            Some(_) => surface.generation() as i32,
            None => -1,
        }
    }

    /// The scene's attribute generation
    /// (`BakaDuelScene::attr_generation`): it moves when a pose rewrote the
    /// UVs, CBA/TSB words or colours - the impact effect's flip-book cells
    /// and fades - so the page re-reads those without re-uploading the VRAM.
    /// `-1` with no scene.
    pub fn play_mg_baka_scene_attr_generation(&self) -> i32 {
        duel_surface::attr_generation(&self.minigame_ui.baka_surface)
    }

    /// This frame's posed positions, `[x, y, z]` per vertex, raw retail world
    /// coordinates (Y down).
    pub fn play_mg_baka_scene_positions(&self) -> Vec<f32> {
        duel_surface::positions(&self.minigame_ui.baka_surface)
    }

    /// Per-vertex `[u, v]`.
    pub fn play_mg_baka_scene_uvs(&self) -> Vec<u8> {
        duel_surface::uvs(&self.minigame_ui.baka_surface)
    }

    /// Per-vertex `[cba, tsb]`.
    pub fn play_mg_baka_scene_cba_tsb(&self) -> Vec<u16> {
        duel_surface::cba_tsb(&self.minigame_ui.baka_surface)
    }

    /// Per-vertex `[r, g, b, flag]` (the hybrid textured / fill layout).
    pub fn play_mg_baka_scene_flat_rgba(&self) -> Vec<u8> {
        duel_surface::flat_rgba(&self.minigame_ui.baka_surface)
    }

    /// Triangle indices.
    pub fn play_mg_baka_scene_indices(&self) -> Vec<u32> {
        duel_surface::indices(&self.minigame_ui.baka_surface)
    }

    /// Where each stretch of [`Self::play_mg_baka_scene_indices`] links in
    /// PSX mode, `[first index, index count, link]` each
    /// (`legaia_engine_minigame_scenes::venue_link::VenueRunSpan::words`).
    pub fn play_mg_baka_scene_link_runs(&self) -> Vec<u32> {
        self.minigame_ui
            .baka_surface
            .scene()
            .map(|s| VenueRunSpan::words(&s.link_runs()))
            .unwrap_or_default()
    }

    /// The duel VRAM for the seated opponent.
    pub fn play_mg_baka_scene_vram(&self) -> Vec<u8> {
        duel_surface::vram(&self.minigame_ui.baka_surface)
    }

    /// The arena camera's view-projection for a raw (Y-down) world vertex,
    /// column-major (`DuelCamera::vp_raw`, the matrix the native window
    /// draws the duel with).
    pub fn play_mg_baka_scene_vp(&self, aspect: f32) -> Vec<f32> {
        self.baka_session()
            .map(|f| f.duel_camera().vp_raw(aspect).to_vec())
            .unwrap_or_default()
    }

    /// Whether the Baka roster / art / stage packs decoded.
    pub fn play_mg_baka_presentation_ready(&self) -> bool {
        self.minigame_art()
            .is_some_and(|a| a.baka_presentation_ready())
    }

    pub fn play_mg_baka_fighter_positions(&self, side: u32, id: u32) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.baka_fighter_positions(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_uvs(&self, side: u32, id: u32) -> Vec<i32> {
        self.minigame_art()
            .map(|a| a.baka_fighter_uvs(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_cba_tsb(&self, side: u32, id: u32) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_fighter_cba_tsb(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_indices(&self, side: u32, id: u32) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_fighter_indices(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_object_ids(&self, side: u32, id: u32) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_fighter_object_ids(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_flat_rgba(&self, side: u32, id: u32) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.baka_fighter_flat_rgba(side, id))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_fighter_part_count(&self, side: u32, id: u32) -> u32 {
        self.minigame_art()
            .map(|a| a.baka_fighter_part_count(side, id))
            .unwrap_or(0)
    }

    pub fn play_mg_baka_anim_dims(&self, side: u32, id: u32, action: u32) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_anim_dims(side, id, action))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_anim_pose_frames(
        &self,
        side: u32,
        id: u32,
        action: u32,
        target_part_count: u32,
    ) -> Vec<i32> {
        self.minigame_art()
            .map(|a| a.baka_anim_pose_frames(side, id, action, target_part_count))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_stage_positions(&self, index: usize) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.baka_stage_positions(index))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_stage_uvs(&self, index: usize) -> Vec<i32> {
        self.minigame_art()
            .map(|a| a.baka_stage_uvs(index))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_stage_cba_tsb(&self, index: usize) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_stage_cba_tsb(index))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_stage_indices(&self, index: usize) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.baka_stage_indices(index))
            .unwrap_or_default()
    }

    pub fn play_mg_baka_stage_flat_rgba(&self, index: usize) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.baka_stage_flat_rgba(index))
            .unwrap_or_default()
    }

    /// The duel VRAM for roster `opponent`.
    pub fn play_mg_baka_duel_vram(&self, opponent: u32) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.baka_duel_vram(opponent))
            .unwrap_or_default()
    }

    /// Which side each fighter stands on and faces
    /// (`LegaiaMinigames::baka_duel_facing_json`).
    pub fn play_mg_baka_duel_facing_json(&self) -> String {
        self.minigame_art()
            .map(|a| a.baka_duel_facing_json())
            .unwrap_or_else(|| {
                r#"{"player":{"side":-1,"facing":1},"opponent":{"side":1,"facing":-1}}"#.to_string()
            })
    }

    // ------------------------------------------------------------ Dance

    /// The live dance run in the standalone page's `dance_state_json` shape
    /// (the fields its body renderer reads), off the world's session.
    pub fn play_mg_dance_state_json(&self) -> String {
        let Some(g) = self.dance_session() else {
            return r#"{"live":false}"#.to_string();
        };
        let rivals: Vec<serde_json::Value> = (1..g.dancer_count())
            .map(|i| {
                serde_json::json!({
                    "score": g.dancer_score(i),
                    "gauge": g.dancer_gauge(i),
                    "lane": g.dancer_lane(i),
                    "kind": g.dancer_kind(i),
                    "triangles": g.dancer_triangles(i),
                })
            })
            .collect();
        serde_json::json!({
            "live": true,
            "score": g.score(),
            "gauge": g.gauge(),
            "lane": g.lane(),
            "beat": g.beat_index(),
            "phase": g.intra_beat_phase(),
            "judged": g.judged_symbol(),
            "displayed": g.required_symbol(),
            "triangles": g.triangles(),
            "feedback": g.triangle_feedback(),
            "rivals": rivals,
            "song_timer": g.song_timer(),
            "song_len": g.song_len(),
            "over": g.finished(),
            "passed": g.passed(),
            // The pose each face rig's live window holds (`-1` = none).
            "faces": g.face_rig_poses().map(|p| p.map_or(-1, i32::from)),
        })
        .to_string()
    }

    /// The step chart the run plays (`{ "rows": [[u8; 32], ...] }`, one row
    /// per difficulty lane), off the world's session.
    pub fn play_mg_dance_chart_json(&self) -> String {
        let Some(g) = self.dance_session() else {
            return r#"{"rows":[]}"#.to_string();
        };
        let rows: Vec<Vec<u8>> = (0..8usize)
            .map_while(|lane| g.chart_row(lane).map(|r| r.to_vec()))
            .collect();
        serde_json::json!({ "rows": rows }).to_string()
    }

    pub fn play_mg_dance_body_ready(&self) -> bool {
        self.minigame_art().is_some_and(|a| a.dance_body_ready())
    }

    /// Pose the dance floor's bodies for this frame through the engine's
    /// cast surface (`legaia_engine_minigame_scenes::dance_cast_scene::DanceCastSurface::frame`
    /// over the world's run - the call the native window makes too) and
    /// return its generation, or `-1` when no run is live. A generation the
    /// page has not seen means the static buffers changed (a run on another
    /// mode seated another cast): re-read them before the positions.
    pub fn play_mg_dance_scene_frame(&mut self) -> i32 {
        self.play_mg_dance_scene_frame_placed(false)
    }

    /// [`Self::play_mg_dance_scene_frame`] with the bodies placed where the
    /// GTE puts them through the venue camera when `exact` (the page draws
    /// PSX mode; the native window's placement through the one kernel
    /// `ActorGtePlace`).
    pub fn play_mg_dance_scene_frame_placed(&mut self, exact: bool) -> i32 {
        let place = exact
            .then(|| self.resolve_camera_frame().field_view())
            .flatten()
            .map(|v| legaia_render_kernels::gte::ActorGtePlace::new(&v));
        if !self.minigame_ui.dance_surface.has_assets()
            && let Some((assets, origin)) = self.minigame_art().and_then(|a| a.dance_cast_assets())
        {
            self.minigame_ui.dance_surface.set_assets(Some(assets));
            self.minigame_ui.dance_origin = origin;
        }
        let game = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance.as_ref());
        let surface = &mut self.minigame_ui.dance_surface;
        match surface.frame_placed(game, place.as_ref()) {
            Some(_) => surface.generation() as i32,
            None => -1,
        }
    }

    /// This frame's posed positions, `[x, y, z]` per vertex, in the frame the
    /// page's baked hall is drawn in (raw retail world coordinates re-based
    /// on the hall origin, `LegaiaMinigames::dance_venue_vp`'s frame).
    pub fn play_mg_dance_scene_positions(&self) -> Vec<f32> {
        let (ox, oy, oz) = self.minigame_ui.dance_origin;
        self.minigame_ui
            .dance_surface
            .scene()
            .map(|s| {
                s.positions
                    .iter()
                    .flat_map(|p| [p[0] - ox, p[1] - oy, p[2] - oz])
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Per-vertex `[u, v]`.
    pub fn play_mg_dance_scene_uvs(&self) -> Vec<u8> {
        self.minigame_ui
            .dance_surface
            .scene()
            .map(|s| s.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[cba, tsb]`.
    pub fn play_mg_dance_scene_cba_tsb(&self) -> Vec<u16> {
        self.minigame_ui
            .dance_surface
            .scene()
            .map(|s| s.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// Per-vertex `[r, g, b, flag]` (the hybrid textured / fill layout).
    pub fn play_mg_dance_scene_flat_rgba(&self) -> Vec<u8> {
        self.minigame_ui
            .dance_surface
            .scene()
            .map(|s| s.flat_rgba.clone())
            .unwrap_or_default()
    }

    /// Triangle indices.
    pub fn play_mg_dance_scene_indices(&self) -> Vec<u32> {
        self.minigame_ui
            .dance_surface
            .scene()
            .map(|s| s.indices.clone())
            .unwrap_or_default()
    }

    /// The dance camera over the baked hall's frame: the world's staged
    /// venue camera (`World::minigames.dance_venue`, which
    /// `dance_venue::sync_dance_venue` re-frames every staged frame on the
    /// run's keyframe track - the camera the native window draws the hall
    /// with), else the entry's pose (`LegaiaMinigames::dance_venue_vp`).
    /// Empty when the cast did not decode.
    pub fn play_mg_dance_venue_vp(&self, aspect: f32) -> Vec<f32> {
        let Some(art) = self.minigame_art() else {
            return Vec::new();
        };
        let staged = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance_venue.as_ref())
            .map(|s| s.camera);
        match staged {
            Some(camera) => art.dance_venue_vp_with(&camera, aspect),
            None => art.dance_venue_vp(aspect),
        }
    }

    /// The world point the page's dance hall, tiles and cast positions are
    /// re-based on, `[x, y, z]` (raw retail Y-down, whole units); empty when
    /// the cast did not decode. The play page adds it back to draw the hall
    /// in raw world coordinates under [`Self::play_mg_dance_venue_vp_world`],
    /// as the native window draws it (`mvp: cam`): under PSX mode's GTE draw
    /// camera the hall's one draw then takes the camera's own registers, and
    /// a re-based frame would floor the camera translation apart from the
    /// window's.
    pub fn play_mg_dance_origin(&self) -> Vec<f32> {
        self.minigame_art()
            .and_then(|a| a.dance_origin())
            .map(|(x, y, z)| vec![x, y, z])
            .unwrap_or_default()
    }

    /// [`Self::play_mg_dance_venue_vp`] over raw world coordinates: the
    /// frame's venue camera (`FieldCameraFrame::Venue`, the
    /// view the native window draws the hall through), Y-up for the page.
    /// Empty off a dance.
    pub fn play_mg_dance_venue_vp_world(&mut self, aspect: f32) -> Vec<f32> {
        let in_dance = self
            .scene_host
            .host()
            .is_some_and(|h| h.world.mode == legaia_engine_mode::mode::SceneMode::Dance);
        if !in_dance {
            return Vec::new();
        }
        let Some(view) = self.resolve_camera_frame().field_view() else {
            return Vec::new();
        };
        crate::play_camera::y_down_vp(view.vp(aspect)).to_vec()
    }

    /// One frame of the hall's ambient tree (`World::stage_dance_ambient`,
    /// the palette cyclers and strip scrollers that repaint the hall's VRAM):
    /// the whole image when it wrote, for the page to re-upload, else empty.
    /// Staged on the first frame of a dance and put back after the last, as
    /// the native window's venue copy does.
    pub fn play_mg_dance_ambient_step(&mut self) -> Vec<u8> {
        if !self.dance_ambient_step() {
            return Vec::new();
        }
        self.minigame_ui
            .dance_ambient_vram
            .as_ref()
            .map(|v| v.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// [`Self::play_mg_dance_ambient_step`] without the megabyte copied out:
    /// the rows `[lo, hi)` the tree wrote since the last call
    /// (`Vram::take_touched_rows`), for the page to re-send through
    /// [`Self::play_mg_dance_ambient_rows_view`], or empty when it wrote
    /// nothing. A fresh hall image counts every row.
    pub fn play_mg_dance_ambient_step_rows(&mut self) -> Vec<u32> {
        if !self.dance_ambient_step() {
            return Vec::new();
        }
        match self
            .minigame_ui
            .dance_ambient_vram
            .as_mut()
            .and_then(|v| v.take_touched_rows())
        {
            Some((lo, hi)) => vec![lo as u32, hi as u32],
            None => Vec::new(),
        }
    }

    /// Rows `[lo, hi)` of the hall's ambient image, whole rows of 2048
    /// bytes, as a view of the engine's own: valid until the next call into
    /// the engine, so the page hands it straight to GL.
    pub fn play_mg_dance_ambient_rows_view(&self, lo: u32, hi: u32) -> js_sys::Uint8Array {
        let bytes: &[u8] = self
            .minigame_ui
            .dance_ambient_vram
            .as_ref()
            .map_or(&[], |v| v.as_bytes());
        let row = psx_tim::VRAM_WIDTH * 2;
        let end = (hi as usize * row).min(bytes.len());
        let start = (lo as usize * row).min(end);
        // SAFETY: as `field_vram_view`.
        unsafe { js_sys::Uint8Array::view(&bytes[start..end]) }
    }

    /// The ambient tree's frame step behind both exports: whether it wrote.
    fn dance_ambient_step(&mut self) -> bool {
        let in_dance = self.scene_host.host().is_some_and(|h| {
            h.world.mode == legaia_engine_mode::mode::SceneMode::Dance
                && h.world.minigames.dance_venue.is_some()
        });
        if !in_dance {
            self.minigame_ui.dance_ambient_vram = None;
            if let Some(h) = self.scene_host.host_mut() {
                h.world.restore_dance_ambient();
            }
            return false;
        }
        let staged = self
            .scene_host
            .host()
            .is_some_and(|h| h.world.ambient.venue_restore.is_some());
        if !staged {
            let body = self.play_mg_dance_body_vram();
            if body.is_empty() {
                return false;
            }
            let mut vram = psx_tim::Vram::new();
            vram.write_block(0, 0, 1024, 512, &body);
            self.minigame_ui.dance_ambient_vram = Some(vram);
            if let Some(h) = self.scene_host.host_mut()
                && let Some(bytes) =
                    legaia_engine_minigame_scenes::dance_venue::venue_stager_bytes(&h.index)
            {
                if let (Some(res), Some(hall)) = (
                    h.resources.as_ref(),
                    self.minigame_ui.dance_ambient_vram.as_mut(),
                ) {
                    h.world.carry_walked_in_cells(&res.vram, hall);
                }
                h.world.stage_dance_ambient(&bytes);
            }
            // The tree's first pass is the next frame's, as on the native
            // window (`sync_dance_venue`, whose staging frame steps nothing):
            // a pass here ran the hall's flip-books a frame ahead for the whole
            // dance.
            return false;
        }
        let Some(vram) = self.minigame_ui.dance_ambient_vram.as_mut() else {
            return false;
        };
        let Some(h) = self.scene_host.host_mut() else {
            return false;
        };
        h.world.step_dance_ambient(vram)
    }

    pub fn play_mg_dance_body_vram(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.dance_body_vram())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_env_positions(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_env_positions())
            .unwrap_or_default()
    }

    /// The baked hall's vertices in their record's own coordinates
    /// (`LegaiaMinigames::dance_env_local_positions`), drawn under
    /// [`Self::play_mg_dance_env_records`].
    pub fn play_mg_dance_env_local_positions(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_env_local_positions())
            .unwrap_or_default()
    }

    /// The baked hall's records and their placements, 36 words each
    /// (`LegaiaMinigames::dance_env_records`): the native window draws each
    /// record under its own model matrix, so PSX mode takes each record's
    /// own GTE registers.
    pub fn play_mg_dance_env_records(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_env_records())
            .unwrap_or_default()
    }

    /// The records of [`Self::play_mg_dance_env_records`] that turn with the
    /// staged venue camera, 33 words each
    /// (`LegaiaMinigames::dance_env_turned_records_with`): the smoke columns.
    pub fn play_mg_dance_env_turned_records(&self) -> Vec<f32> {
        let camera = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance_venue.as_ref())
            .map(|s| s.camera);
        match (self.minigame_art(), camera) {
            (Some(art), Some(camera)) => art.dance_env_turned_records_with(&camera),
            _ => Vec::new(),
        }
    }

    /// The marker block's last positions in each span's own coordinates
    /// (`LegaiaMinigames::dance_marker_local_positions`): read after
    /// [`Self::play_mg_dance_marker_step`].
    pub fn play_mg_dance_marker_local_positions(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_marker_local_positions())
            .unwrap_or_default()
    }

    /// The marker block's spans and their placements
    /// (`LegaiaMinigames::dance_marker_records`).
    pub fn play_mg_dance_marker_records(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_marker_records())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_env_uvs(&self) -> Vec<i32> {
        self.minigame_art()
            .map(|a| a.dance_env_uvs())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_env_cba_tsb(&self) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.dance_env_cba_tsb())
            .unwrap_or_default()
    }

    /// The first vertex of the baked hall's farthest-corner records
    /// (`LegaiaMinigames::dance_env_far_vertex_start`).
    pub fn play_mg_dance_env_far_vertex_start(&self) -> u32 {
        self.minigame_art()
            .map(|a| a.dance_env_far_vertex_start())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_env_indices(&self) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.dance_env_indices())
            .unwrap_or_default()
    }

    /// This frame's drawable subset of [`Self::play_mg_dance_env_indices`]:
    /// the triangles the PSX GPU draws under the staged venue camera (the
    /// camera [`Self::play_mg_dance_venue_vp`] frames with), through the
    /// kernel the native window cuts its hall with
    /// (`dance_venue::psx_gpu_visible_indices`).
    pub fn play_mg_dance_env_visible_indices(&self) -> Vec<u32> {
        let Some(art) = self.minigame_art() else {
            return Vec::new();
        };
        let staged = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance_venue.as_ref())
            .map(|s| s.camera);
        match staged {
            Some(camera) => art.dance_env_visible_indices_with(&camera),
            None => art.dance_env_visible_indices(),
        }
    }

    /// This frame's drawable subset of [`Self::play_mg_dance_marker_indices`]
    /// under the staged venue camera, over the positions the last
    /// [`Self::play_mg_dance_marker_step`] returned: the marker tiles and the
    /// animated hall props (the stage-entrance curtain among them) cut by the
    /// kernel the native window cuts them with
    /// (`dance_venue::psx_gpu_visible_indices`). Off the art's own track before
    /// the venue is staged, as [`Self::play_mg_dance_env_visible_indices`] falls back.
    pub fn play_mg_dance_marker_visible_indices(&self) -> Vec<u32> {
        let Some(art) = self.minigame_art() else {
            return Vec::new();
        };
        let staged = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance_venue.as_ref())
            .map(|s| s.camera);
        match staged {
            Some(camera) => art.dance_marker_visible_indices_with(&camera),
            None => art.dance_marker_visible_indices(),
        }
    }

    /// [`Self::play_mg_dance_env_visible_indices`] and
    /// [`Self::play_mg_dance_marker_visible_indices`] worked out for this
    /// frame and kept: a serial that moves whenever either subset differs
    /// from the last call's, so the page fetches them
    /// ([`Self::play_mg_dance_visible_env_kept`],
    /// [`Self::play_mg_dance_visible_marker_kept`]) only on a change rather
    /// than copying and hashing both every frame.
    pub fn play_mg_dance_visible_serial(&mut self) -> u32 {
        let env = self.play_mg_dance_env_visible_indices();
        let marker = self.play_mg_dance_marker_visible_indices();
        let kept = &mut self.minigame_ui.dance_visible;
        if kept.0 != env || kept.1 != marker {
            *kept = (env, marker);
            self.minigame_ui.dance_visible_serial =
                self.minigame_ui.dance_visible_serial.wrapping_add(1);
        }
        self.minigame_ui.dance_visible_serial
    }

    /// The env subset [`Self::play_mg_dance_visible_serial`] kept.
    pub fn play_mg_dance_visible_env_kept(&self) -> Vec<u32> {
        self.minigame_ui.dance_visible.0.clone()
    }

    /// The marker-block subset [`Self::play_mg_dance_visible_serial`] kept.
    pub fn play_mg_dance_visible_marker_kept(&self) -> Vec<u32> {
        self.minigame_ui.dance_visible.1.clone()
    }

    pub fn play_mg_dance_env_flat_rgba(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.dance_env_flat_rgba())
            .unwrap_or_default()
    }

    /// `LegaiaMinigames::dance_env_flat_rgba_cued`: the PSX-mode colours.
    pub fn play_mg_dance_env_flat_rgba_cued(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.dance_env_flat_rgba_cued())
            .unwrap_or_default()
    }

    /// `LegaiaMinigames::dance_env_normals`.
    pub fn play_mg_dance_env_normals(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_env_normals())
            .unwrap_or_default()
    }

    /// `LegaiaMinigames::dance_env_ground_refs`.
    pub fn play_mg_dance_env_ground_refs(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_env_ground_refs())
            .unwrap_or_default()
    }

    /// The hall's animated props placed through the GTE under the staged venue
    /// camera, for a PSX-mode frame
    /// (`LegaiaMinigames::dance_props_through_gte`). Empty before the venue is
    /// staged.
    pub fn play_mg_dance_props_through_gte(&self) -> Vec<f32> {
        let Some(world) = self.scene_host.host().map(|h| &h.world) else {
            return Vec::new();
        };
        match (self.minigame_art(), world.minigames.dance_venue.as_ref()) {
            (Some(art), Some(staged)) => art.dance_props_through_gte(
                &staged.camera,
                world.minigames.dance.as_ref().map(|d| d.hall_props()),
            ),
            _ => Vec::new(),
        }
    }

    pub fn play_mg_dance_marker_tiles(&self) -> u32 {
        self.minigame_art()
            .map(|a| a.dance_marker_tiles())
            .unwrap_or(0)
    }

    pub fn play_mg_dance_marker_uvs(&self) -> Vec<i32> {
        self.minigame_art()
            .map(|a| a.dance_marker_uvs())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_marker_cba_tsb(&self) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.dance_marker_cba_tsb())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_marker_indices(&self) -> Vec<u32> {
        self.minigame_art()
            .map(|a| a.dance_marker_indices())
            .unwrap_or_default()
    }

    pub fn play_mg_dance_marker_flat_rgba(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.dance_marker_flat_rgba())
            .unwrap_or_default()
    }

    /// `LegaiaMinigames::dance_marker_flat_rgba_cued`: the PSX-mode colours.
    pub fn play_mg_dance_marker_flat_rgba_cued(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.dance_marker_flat_rgba_cued())
            .unwrap_or_default()
    }

    /// `LegaiaMinigames::dance_marker_normals`.
    pub fn play_mg_dance_marker_normals(&self) -> Vec<f32> {
        self.minigame_art()
            .map(|a| a.dance_marker_normals())
            .unwrap_or_default()
    }

    /// The marker flipbook's positions without advancing it (the initial
    /// upload).
    pub fn play_mg_dance_marker_positions(&mut self) -> Vec<f32> {
        self.minigame_ui
            .art
            .as_mut()
            .map(|a| a.dance_marker_positions())
            .unwrap_or_default()
    }

    /// The block's positions for this frame, each tile on the mesh the running
    /// dance's flipbook names (`step_marker_mesh`, a clock of the hall's game
    /// frames) - what the native window draws, and the wall panels and stage
    /// screens are these tiles. A page clock of its own ran them out of phase.
    /// With no game up (`frame_delta` retail frames on the art's own clock) the
    /// tiles step as the minigames page's do.
    pub fn play_mg_dance_marker_step(&mut self, frame_delta: u8) -> Vec<f32> {
        let bias = legaia_scene_formats::field_objects::FIELD_ACTOR_PACK_BIAS as i16;
        let game = self
            .scene_host
            .host()
            .and_then(|h| h.world.minigames.dance.as_ref());
        let meshes: Option<Vec<Option<i16>>> = game.map(|d| {
            (0..legaia_engine_field::dance_marker::MARKER_SCRIPT_ROWS)
                .map(|class| d.step_marker_mesh(class).map(|mesh| mesh - bias))
                .collect()
        });
        // The hall's animated props on the run's clip clock.
        let props = game.map(|d| d.hall_props());
        let Some(art) = self.minigame_ui.art.as_mut() else {
            return Vec::new();
        };
        match meshes {
            Some(m) => art.dance_marker_positions_for(|c| m.get(c).copied().flatten(), props),
            None => art.dance_marker_step(frame_delta),
        }
    }
}

#[cfg(test)]
mod muscle_fighter_tests {
    use crate::runtime::LegaiaRuntime;

    /// One arena warp into `koin1`'s dome with roster record `pick` seated,
    /// returning the page's `char_slot` and the surface's vertex count.
    fn dome_with(bytes: Vec<u8>, pick: Option<u32>) -> (u64, usize) {
        let mut rt = LegaiaRuntime::new();
        rt.load_disc(bytes, String::new()).expect("disc loads");
        rt.enter_field("koin1").expect("enter koin1");
        let mut party = legaia_save::Party::zeroed(3);
        for i in 0..3 {
            let mut hms = party.members[i].hp_mp_sp();
            hms.hp_max = 300;
            hms.hp_cur = 300;
            party.members[i].set_hp_mp_sp(hms);
        }
        rt.world_mut().load_party(party);
        if let Some(p) = pick {
            assert!(rt.play_mg_set_muscle_fighter(p), "record {p} is filled");
        }
        assert!(rt.play_mg_debug_warp(5));
        for _ in 0..2 {
            rt.tick_frame().expect("tick");
        }
        assert_eq!(rt.scene_mode(), "MuscleDome");
        // The leg on the session's own command flow, whose arena this is.
        rt.world_mut().minigames.muscle_battle_monster = None;
        // The first visit's hub stands on black; the arena comes after it.
        for _ in 0..2000 {
            if !rt.world_mut().minigames.muscle_hub.first_visit_up() {
                break;
            }
            rt.tick_frame().expect("tick");
        }
        let g: serde_json::Value = serde_json::from_str(&rt.play_mg_game_json()).unwrap();
        assert!(
            rt.play_mg_muscle_scene_frame() >= 0,
            "the dome surface builds"
        );
        (
            g["muscle"]["char_slot"].as_u64().unwrap(),
            rt.play_mg_muscle_scene_positions().len(),
        )
    }

    /// The dome surface seats the leg's fighter (`World::muscle_fighter_record`),
    /// the record the battle leg's party swap fields: a "Fight as" pick
    /// changes the body on the dome panel too, not only in the battle.
    #[test]
    fn the_dome_surface_seats_the_picked_fighter() {
        let Some(bytes) = std::env::var("LEGAIA_DISC_BIN")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
        else {
            eprintln!("LEGAIA_DISC_BIN unset - skipping");
            return;
        };
        let (vahn_slot, vahn_verts) = dome_with(bytes.clone(), None);
        let (gala_slot, gala_verts) = dome_with(bytes, Some(2));
        eprintln!("[ok] dome surface: Vahn {vahn_verts} verts, Gala {gala_verts} verts");
        assert_eq!((vahn_slot, gala_slot), (0, 2));
        assert_ne!(vahn_verts, gala_verts, "Gala's battle form is not Vahn's");
    }
}
