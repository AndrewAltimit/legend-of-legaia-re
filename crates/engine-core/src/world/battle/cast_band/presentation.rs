//! The cast modules' **presentation calls**, fired from one generic hook.
//!
//! Every slot-B module arm reaches the same handful of shared helpers - the
//! screen-fade spawn `FUN_80024E80`, the armed wash `FUN_8004695C`, CLUT
//! copies through `MoveImage`, and the stores that arm PROT 0898's colour
//! wash `FUN_801F2410`. Their arguments are literals the arm computes, so
//! they are decoded off the module image as data
//! ([`legaia_overlay_images::cast_presentation`], carried on the cast-effect
//! pool) and fired here, after the module's tick, on the arm that made them.
//! No tick body is edited per site.
//!
//! ## When a site fires
//!
//! The decoder places each site on its phase arm and reads off the arm's
//! control flow whether it runs on the pass that moves the phase
//! ([`SiteTiming::Pass`]), on the passes that hold ([`SiteTiming::Hold`]), or
//! on every pass ([`SiteTiming::Every`]). The engine sees an arm's pass as
//! the module phase moving off `phase_in` (or the body finishing); the arm
//! ran on every tick the module was ticked on it.
//!
//! A call that leaves something behind - a fade actor, a VRAM copy, a
//! parameter store - fires **once**: on the passing tick for a `Pass` site,
//! on the arm's first tick otherwise (a `Hold` / `Every` fade spawned on
//! every frame would stack a fresh fade actor per frame, which the arm's
//! own guards prevent in retail). A per-frame call - the armed wash, which
//! is one-shot per arm (`gp+0x9D4` cleared by its drain), and the alpha
//! ramps - fires on every tick its timing covers.
//!
//! ## Only where the port paces the arm
//!
//! A call is placed in time by its arm, so it is only as right as the
//! port's pacing of that arm. Many tick ports walk their arms one per tick
//! where retail holds each on a countdown or a poll (PROT 0913's body runs
//! its 21 arms in 21 ticks; retail holds its arm 2 through the band's whole
//! flash-out), and firing their fades there would stack seconds of ramps
//! into a few frames. So on an arm the decoder marks as able to hold
//! ([`legaia_overlay_images::cast_presentation::PhaseDispatch::holding`]),
//! the hook fires only once the engine has held it at least one tick: its
//! `Every` / `Hold` one-shots on the first holding tick, its `Pass` sites on
//! the pass after a hold. An arm the engine passes on its first tick is
//! counted as unpaced and its calls are skipped. An arm that cannot hold
//! (no gate, or no phase write) fires as it runs.
//!
//! The stage byte `ctx[+0x278]` an arm stores is state the battle frame's
//! ambient pass reads (the backdrop pair driven to black at `>= 2`, the
//! ground grid off on bit 0), so it lands whenever its arm reaches it,
//! paced or not - except in the modules whose tick ports already store it
//! (`STAGE_BYTES_PORTED_BY_HAND`).
//!
//! The colour wash itself is the dispatchers' tail: once the module's writes
//! for the tick are in, an armed block (`alpha != 0`) steps its scroll and
//! draws ([`legaia_render_kernels::cast_colour_wash`]).
//!
//! ## What is not fired here
//!
//! - Sites the decoder could not place (spawn-stager arms) or resolve.
//! - The streak ribbon `FUN_801E1D98`: its anchor is a stack trio the arm
//!   computes from seats and the camera, which the data decode does not fold.
//!   The directors that draw one hand it in `ArmDirection::ribbons` (PROT
//!   0904's bolts, PROT 0909's charge, PROT 0934's ring).
//! - The party CLUT reload (`LoadImage` of a 240x1 row out of a RAM copy).
//! - Modules whose fades are already carried by a hand port: PROT 0905
//!   (Vera's director), PROT 0954 (ported whole), PROT 0966 (its one fade
//!   seat); and PROT 0903's CLUT copy (Gimard's director).
//!
//! REF: FUN_80024E80, FUN_8004695C, FUN_80058490, FUN_801F2410, FUN_801E1D98

use super::*;
use legaia_engine_mode::mode::SceneMode;
use legaia_overlay_images::cast_presentation::{
    HandleSlot, PresentationCall, PresentationSite, SiteTiming, WashStore,
};

/// The context word the summon band and the modules park a fade actor in
/// (`ctx[+0x102C]`).
const BAND_FADE_SLOT: HandleSlot = HandleSlot::Ctx(0x102C);

/// Modules whose tick ports hold every arm retail holds, so an arm the
/// engine passes on its first tick is one retail passes too - in practice
/// the stream request and CD poll arms, which wait on a read the engine's
/// resident stream answers at once. Their calls fire although the arm never
/// held (PROT 0910's arm 2 kills the band's flash-out behind its CD poll).
const BODY_PACED: [u32; 4] = [910, 911, 912, 913];

/// Modules whose fades a hand port already spawns.
const FADES_PORTED_BY_HAND: [u32; 3] = [905, 954, 966];
/// The `FUN_80024E80` call of PROT 0934's hit ladder.
const OZMA_LADDER_FADE_DECODED_SITE: u32 = 0x801F_907C;

/// PROT 0921's kill of its stager caller, which its hand port makes
/// (`World::apply_iota_writes`): the decoder places it on the arm's first
/// held pass, past the countdown test it sits behind.
const IOTA_CALLER_KILL_SITE: u32 = 0x801F_7944;
/// Modules whose message-bar raise a hand port already makes: PROT 0940
/// (Glare's caption, raised as the roll resolves), 0941 (the enemy Steal's
/// composed line), 0954 (Fatal Decision, ported whole) and the two that
/// compose a victim's line in arm 0 or arm `0x11` and raise it arms later,
/// 0907 (Nighto) and 0916 (Aluru) (`World::apply_cast_kill_results`).
const MESSAGE_BARS_PORTED_BY_HAND: [u32; 5] = [907, 916, 940, 941, 954];
/// Module bodies whose message-bar raise a hand port makes because the
/// decode cannot see the branch it sits on: PROT 0955's Kiss of Death raises
/// its line on the roll's miss leg only, and both legs leave arm 4 for arm 5.
///
/// PROT 0956's Paralyzing Wave picks its line by the victim's character id
/// on the marking leg only (`World::raise_paralyzing_wave_caption`); the
/// decode resolves one of the three stores and raised Vahn's line for any
/// victim, a guarded one included.
const MESSAGE_BAR_BODIES_PORTED_BY_HAND: [(u32, u32); 2] = [
    (
        955,
        legaia_engine_cast::cast_module_ticks::KISS_OF_DEATH_TICK,
    ),
    (956, PARALYZING_WAVE_TICK),
];

/// PROT 0955's "froze with fear." line, whose name escape arm 0 patches.
const TERROR_SCREAM_LINE: (u32, u32) = (955, 0x801F_9AD0);

/// PROT 0956's `0x75` tick body.
pub(in crate::world::battle::cast_band) const PARALYZING_WAVE_TICK: u32 = 0x801F_69D8;
/// The `+0x16E` bit PROT 0956's arm 2 marks its victim with (`0x801F6FC0`).
pub(in crate::world::battle::cast_band) const PARALYZING_WAVE_MARK: u16 = 0x0400;
/// Modules whose CLUT copy a hand port already issues.
const VRAM_MOVES_PORTED_BY_HAND: [u32; 1] = [903];
/// Modules whose tick ports (or chain-body tables) store the stage byte
/// `ctx[+0x278]` themselves. The hook fires after the tick, so a decoded
/// store would land behind a write the port orders after it in the same
/// tick (PROT 0923's stager stores `3` once its arm 0 has stored `0`).
///
/// PROT 0960's arm-4 store (`sb s6,0x278`, `s6 = 3` off the phase switch's
/// `li s6,0x3` at `0x801F758C`) is its director's, with the rest of the arm.
///
/// PROT 0953's arm-8 clear (`sb zero,0x278` at `0x801F75E4`) sits behind the
/// arm's countdown and settle gates, on its way out; fired at the arm's
/// entry it lit the stage back up under the strike's starfield while the
/// party still reeled. Its director stores the `3`s and the clear.
///
/// PROT 0917's arm-6 store of `3` (`0x801F71F4`) sits in the branch the
/// arc's word takes from `0xA1` on, not at the arm's entry: fired there it
/// took the ground away for the arm's first hundred-odd vsyncs, where
/// retail's dimmed ground still shows ([`World::apply_barra_writes`]).
const STAGE_BYTES_PORTED_BY_HAND: [u32; 24] = [
    903, 904, 906, 907, 908, 909, 910, 911, 912, 913, 917, 918, 922, 923, 925, 927, 942, 953, 954,
    959, 960, 961, 963, 965,
];

/// PROT 0916's test ahead of the wash's end (`beq v1,zero` at `0x801F86B0`).
const ALURU_WASH_END_GATE: u32 = 0x801F_86B0;

/// Whether a site the decoder placed on every pass of its arm sits behind a
/// branch it cannot evaluate (`PresentationSite::conditional`), so that it
/// runs on the pass that leaves the arm and not on the arm's first tick: a
/// countdown or settle gate ahead of the arm's way out. PROT 0932's arm `0x16`
/// flushes its pool, spawns its white fade and clears the stage byte only
/// once its word is spent and the party has settled
/// (`0x801F8208..0x801F8374`); PROT 0924's arm `0xB` clears the stage byte
/// behind its countdown (`0x801F77C8..0x801F77E0`); PROT 0930's arm `0xB`
/// and PROT 0964's arm 1 fade out behind theirs (`0x801F7CAC`,
/// `0x801F6E2C`). Fired on the arm's first tick, each ended its cast's
/// picture a whole arm early.
///
/// The rule covers the one-off calls and the stores of state (a fade, a
/// pool flush, a parked part, a CLUT copy, a wash field set, the stage
/// byte). A ramp's add stays a per-pass step, an actor kill a walk over
/// handles the arm tests one by one, and an armed wash a per-pass re-arm. A
/// site behind a test of a word the engine carries keeps that test.
fn gated_on_the_way_out(s: &PresentationSite, word_in: Option<(u32, i32)>) -> bool {
    if !s.conditional || s.timing != SiteTiming::Every {
        return false;
    }
    if let (Some(g), Some((va, _))) = (s.guard, word_in)
        && g.word == va
    {
        return false;
    }
    matches!(
        s.call,
        PresentationCall::Fade(_)
            | PresentationCall::FadeStore { .. }
            | PresentationCall::PoolFlush
            | PresentationCall::PartStore { .. }
            | PresentationCall::VramMove { .. }
            | PresentationCall::StageByte { .. }
            | PresentationCall::WashField {
                store: Some(WashStore::Set(_)),
                ..
            }
    )
}

impl World {
    /// Fire the presentation calls of module `entry`'s arm `phase_in` for
    /// the tick that just ran. `body` is the trampoline-selected tick body
    /// (`None` for a module with one phase switch), `phase_out` the phase the
    /// tick left, `finished` whether the body returned done. `stepped` is
    /// the arm a state-touching stager passed ahead of the body on the same
    /// tick (into `phase_in`), whose calls fire first.
    pub(crate) fn fire_cast_presentation(
        &mut self,
        entry: u32,
        body: Option<u32>,
        stepped: Option<u8>,
        phase_in: u8,
        phase_out: u8,
        finished: bool,
    ) {
        self.casting.module_pres.armed_wash = None;
        if let Some(pres) = self
            .casting
            .effect_pool
            .as_ref()
            .and_then(|p| p.module(entry))
            .map(|m| Arc::clone(&m.presentation))
        {
            if let Some(arm) = stepped {
                self.fire_arm_calls(&pres, entry, body, arm, phase_in, false);
            }
            self.fire_arm_calls(&pres, entry, body, phase_in, phase_out, finished);
        }
        let (rest, ticked) = if phase_out != phase_in || finished {
            let rest = self.casting.module_cam.countdown.1;
            (rest, self.battle_frame_step().saturating_sub(1 + rest))
        } else {
            (0, 0)
        };
        self.casting.finish_cast_wash_tick(rest, ticked);
    }

    /// One arm's calls for this tick ([`Self::fire_cast_presentation`]).
    fn fire_arm_calls(
        &mut self,
        pres: &legaia_overlay_images::cast_presentation::CastPresentation,
        entry: u32,
        body: Option<u32>,
        phase_in: u8,
        phase_out: u8,
        finished: bool,
    ) {
        let key = (body.unwrap_or(0), phase_in);
        let first = self.casting.module_pres.entered != Some(key);
        self.casting.module_pres.entered = Some(key);
        if first {
            self.casting.module_pres.arm_held = 0;
        }
        let passed = phase_out != phase_in || finished;
        // Pacing: a holdable arm fires only once the engine has held it.
        let holds = pres.arm_holds(body, phase_in);
        let held = self.casting.module_pres.arm_held;
        // A module whose countdown gates the engine ports
        // (`cast_module_camera::summon_holds`, or a director that carries the
        // whole chain, `ModuleProfile::director_body`) holds exactly as long
        // as retail, so an arm it passes on its first tick is one retail runs
        // in a single pass too (PROT 0918's ungated arm 17, whose kill of
        // arm 15's held white fade would otherwise never fire).
        let engine_paced =
            legaia_engine_cast::cast_module_camera::summon_holds::summon_holds(entry).is_some()
                || legaia_engine_cast::cast_module_camera::module_profile(entry)
                    .is_some_and(|p| p.director_body);
        // The module's CD poll arm holds only on the drive, and the engine
        // paces that wait through its drive model (`World::arm_module_drive`):
        // a poll the modelled drive answers at once is one retail's drive
        // answered inside the arm's own pass too, so its pass still fires.
        // PROT 0904's arm 3 spawns its `(0xC0, 0xC0, 0xFF)` rise there
        // (`0x801F6DB4`), behind the stream poll.
        let drive_paced = self
            .casting
            .drive_arms
            .is_some_and(|(a, _)| a.poll_arm == phase_in);
        let paced =
            !holds || held > 0 || engine_paced || drive_paced || BODY_PACED.contains(&entry);
        let first_hold = holds && !passed && held == 0;
        let first_pass = engine_paced && first && passed;
        if holds && passed && held == 0 && !drive_paced {
            self.casting.module_pres.unpaced_arms += 1;
        }
        if !passed {
            self.casting.module_pres.arm_held += 1;
        }
        let sites: Vec<PresentationSite> = pres.arm_sites(body, phase_in).copied().collect();
        // `LEGAIA_DIAG_CAST_PRES=1`: one line per module tick that has
        // sites, for lining an engine frame up against a retail state.
        static DIAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *DIAG.get_or_init(|| std::env::var_os("LEGAIA_DIAG_CAST_PRES").is_some())
            && (first || passed)
        {
            eprintln!(
                "cast-pres: PROT {entry} body {:08X} arm {phase_in} -> {phase_out} first={first} \
                 holds={holds} held={held} sites={}",
                body.unwrap_or(0),
                sites.len()
            );
        }
        // The fade sites that spawned on this tick: a `FadeStore` parks the
        // fade its own call just made, whatever timing the decoder gave the
        // store. A store in the delay slot of the arm's exit jump (PROT 0922
        // arm 11, `0x801F746C`) reads as `Every`, which on a held arm fires on
        // the first hold - before the pass that spawns its fade - and left
        // that held fade unkillable.
        let mut spawned_now: Vec<u32> = Vec::new();
        for s in &sites {
            // PROT 0934's ladder fade, spawned per hit by its hand port
            // (`World::ozma_hit_ladder`): the site sits inside the arm's
            // threshold test, which the decoder cannot place.
            if entry == 934 && s.va == OZMA_LADDER_FADE_DECODED_SITE {
                continue;
            }
            if entry == 921 && s.va == IOTA_CALLER_KILL_SITE {
                continue;
            }
            // PROT 0961's arm 5 ends its held white only with a party member
            // standing; a wipe leaves it over the picture.
            if entry == legaia_engine_cast::cast_module_ticks::DEAD_END_CRISIS_ENTRY
                && legaia_engine_cast::cast_module_ticks::DEAD_END_CRISIS_STANDING_BRANCH
                    .contains(&s.va)
                && !self.dead_end_crisis_party_standing()
            {
                continue;
            }
            // PROT 0946's arm 8 drains the wash behind its countdown
            // (`World::drain_big_wave_wash`), which the decoder cannot place.
            if entry == 946
                && legaia_engine_cast::cast_module_camera::WAVE_ARM8_WASH_SITES.contains(&s.va)
            {
                continue;
            }
            // A site behind a test of the module's own word runs only on
            // the passes the word admits; a word the engine does not carry
            // leaves the site to its timing.
            if let (Some(g), Some((va, value))) = (s.guard, self.casting.module_pres.word_in)
                && g.word == va
                && !g.admits(value)
            {
                continue;
            }
            // PROT 0916's arms `0x12` and `0x13` share their tail, and the kill
            // of the parked wash with the white fall that replaces it sits
            // behind `word > 3 * scalar << 6` (`slt` at `0x801F86AC`), which only
            // arm `0x13`'s last pass reaches.
            if entry == 916 && phase_in == 0x12 && s.va > ALURU_WASH_END_GATE {
                continue;
            }
            // Past a ported countdown gate a site runs on the pass alone
            // (`summon_holds::gate_va`), whatever timing the decoder read.
            let timing = match legaia_engine_cast::cast_module_camera::summon_holds::gate_va(
                entry, phase_in,
            ) {
                Some(gate) if s.va > gate => SiteTiming::Pass,
                _ if entry == 916 && phase_in == 0x13 && s.va > ALURU_WASH_END_GATE => {
                    SiteTiming::Pass
                }
                _ if gated_on_the_way_out(s, self.casting.module_pres.word_in) => SiteTiming::Pass,
                _ => s.timing,
            };
            let once = match timing {
                SiteTiming::Pass => passed && paced,
                SiteTiming::Every if holds => first_hold || first_pass,
                SiteTiming::Hold if holds => first_hold,
                SiteTiming::Hold | SiteTiming::Every => first,
            };
            let each = match timing {
                SiteTiming::Pass => passed && paced,
                SiteTiming::Hold => !passed,
                SiteTiming::Every => paced || !passed,
            };
            match s.call {
                PresentationCall::Fade(f) if once && !FADES_PORTED_BY_HAND.contains(&entry) => {
                    if let Some(t) = fade_from_block(&f, self.casting.fade_block) {
                        self.casting.fade_block = Some(t);
                        let id = f.id.unwrap_or(1);
                        let mut seat = None;
                        legaia_engine_system::fade::spawn_fade(&mut seat, &t, id);
                        if let Some(mut state) = seat {
                            // A fade an arm's exit spawned: its own tick runs
                            // later in that pass, so it takes the frame's step at
                            // once. An arm's first pass already runs a frame early
                            // on the engine's cadence.
                            if passed {
                                state.step_vsyncs(self.battle_frame_step().max(1));
                            }
                            spawned_now.push(s.va);
                            self.casting.module_pres.fades.push(HookFade {
                                site: s.va,
                                slot: None,
                                state,
                            });
                        }
                    }
                }
                // The arm parks the fade it just spawned (`sw v0, slot`).
                PresentationCall::FadeStore { fade, slot }
                    if once || spawned_now.contains(&fade) =>
                {
                    if slot == BAND_FADE_SLOT {
                        self.casting.module_pres.band_fade_unparked = true;
                    }
                    let fades = &mut self.casting.module_pres.fades;
                    for f in fades.iter_mut().filter(|f| f.slot == Some(slot)) {
                        f.slot = None;
                    }
                    self.casting
                        .module_pres
                        .part_slots
                        .retain(|&(s, _)| s != slot);
                    if let Some(f) = fades.iter_mut().rev().find(|f| f.site == fade) {
                        f.slot = Some(slot);
                    }
                }
                // `ori 0x8` into the parked actor's flag word: the actor list
                // drops it.
                PresentationCall::ActorKill { slot } if once => {
                    // The summon band parks its flash-out in the same slot
                    // (`sw v0,0x102C(v1)` at `0x801E4BC0`), so a module that
                    // kills the slot before parking a fade of its own ends
                    // the band's flash: PROT 0910's arm 2 cuts it short
                    // (`0x801F6D14`) and fades its own `0x10`-frame flash.
                    let parked_here = self
                        .casting
                        .module_pres
                        .fades
                        .iter()
                        .any(|f| f.slot == Some(slot));
                    // A module whose fades are hand-ported kills its own
                    // (PROT 0905's arm 4 ends its arm-2 white rise there).
                    if slot == BAND_FADE_SLOT
                        && !parked_here
                        && !self.casting.module_pres.band_fade_unparked
                        && !FADES_PORTED_BY_HAND.contains(&entry)
                    {
                        self.presentation.fade = None;
                        self.casting.module_pres.band_fade_unparked = true;
                    }
                    self.casting
                        .module_pres
                        .fades
                        .retain(|f| f.slot != Some(slot));
                    // A part parked in the slot: the actor list drops it
                    // (PROT 0923's arms walk their whole handle array this
                    // way, `0x801F7C5C..0x801F7CB0`).
                    let mut killed = Vec::new();
                    self.casting.module_pres.part_slots.retain(|&(s, rec)| {
                        if s == slot {
                            killed.push(rec);
                        }
                        s != slot
                    });
                    if !killed.is_empty()
                        && let Some(scene) = self.casting.active_summon.as_mut()
                    {
                        for part in &mut scene.parts {
                            if part.tag.is_some_and(|t| killed.contains(&t)) {
                                part.finished = true;
                            }
                        }
                    }
                }
                // The part-pool flush `FUN_80050E74` halts whatever sits in
                // the pool's `0x80` words, and a module may park its own fade
                // in the tail the allocator never fills: PROT 0930's arm 3
                // parks its held white at `0x801C92EC` (`sw v0,-0x6D14(v1)`
                // at `0x801F6E8C`), and arm 4's flush (`0x801F6EE8`) is what
                // ends it as the arm's own fade-out takes over. Left alive,
                // the held additive white whited out the rest of the cast.
                PresentationCall::PoolFlush if once => {
                    self.casting
                        .module_pres
                        .fades
                        .retain(|f| !f.slot.is_some_and(|s| s.in_part_pool()));
                    // The parts the flush reaches are the ones the image
                    // seated through the pool wrapper `FUN_80050ED4`; a part
                    // seated straight through `FUN_80021B04` is in no pool
                    // word and lives on (PROT 0930's arm-9 record
                    // `0x801F8F44`, parked in its own image).
                    // A part stager's seats are pool seats too where it goes
                    // through the wrapper: Terra's rays outlived arm `0xB`'s
                    // flush (`0x801F78CC`) into the sweep's shot, Horn's
                    // rings arm `0xA`'s (`0x801F7758`) into the burst's.
                    let pooled = |p: &legaia_engine_effects::summon::SummonPartRuntime| {
                        p.tag.is_some_and(|t| pres.pooled.contains(&t))
                    };
                    let module = self.casting.active_summon.iter_mut();
                    module
                        .flat_map(|s| &mut s.parts)
                        .filter(|p| pooled(p))
                        .for_each(|p| p.finished = true);
                    // ... and what the effect scripts have running.
                    self.casting
                        .active_action_fx
                        .iter_mut()
                        .flat_map(|s| &mut s.parts)
                        .for_each(|p| p.finished = true);
                }
                // The arm parks a part it seats (`sw v0, slot` after the
                // spawn call).
                PresentationCall::PartStore { record, slot } if once => {
                    let ps = &mut self.casting.module_pres.part_slots;
                    ps.retain(|&(s, _)| s != slot);
                    ps.push((slot, record));
                    for f in self
                        .casting
                        .module_pres
                        .fades
                        .iter_mut()
                        .filter(|f| f.slot == Some(slot))
                    {
                        f.slot = None;
                    }
                }
                // A message bar raised with a line of the module's own image
                // (`0x800774AC = line; FUN_801D8DE8(0x5B, 0)`), on the pass
                // that leaves the arm the way the raise sits on: Call Wave's
                // arm 0 raises it on its way into arm 1, while Big Wave
                // leaves the same arm for arm 4 without it. A raise whose way
                // out did not fold, or one of several on the same way out
                // (a branch the decode cannot tell apart), is left alone.
                PresentationCall::HudElement {
                    element: Some(legaia_overlay_images::cast_presentation::MESSAGE_BAR_ELEMENT),
                    mode: Some(0),
                    text: Some(text),
                    exit: Some(exit),
                } if passed
                    && (paced
                        || legaia_engine_cast::cast_module_camera::capture_camera_director(
                            entry,
                            body.unwrap_or(legaia_engine_cast::cast_module_camera::SINGLE_BODY),
                        )
                        .is_some())
                    && exit.from_arm(phase_in) == phase_out
                    && !MESSAGE_BARS_PORTED_BY_HAND.contains(&entry)
                    && !body.is_some_and(|b| {
                        MESSAGE_BAR_BODIES_PORTED_BY_HAND.contains(&(entry, b))
                    })
                    && sites
                        .iter()
                        .filter(|o| message_bar_exit(&o.call) == Some(exit))
                        .count()
                        == 1 =>
                {
                    self.raise_module_message_bar(entry, text);
                }
                PresentationCall::VramMove { rect, dst }
                    if once && !VRAM_MOVES_PORTED_BY_HAND.contains(&entry) =>
                {
                    if let ([Some(x), Some(y), Some(w), Some(h)], [Some(dx), Some(dy)]) =
                        (rect, dst)
                    {
                        self.battle.vram_moves.push(
                            legaia_engine_field::script_vram_move::ScriptVramMove {
                                src: (x, y),
                                size: (w, h),
                                dst: (dx, dy),
                            },
                        );
                    }
                }
                // The stage byte `ctx[+0x278]` is state, not a draw: it
                // lands whenever the arm's own control flow reaches it,
                // paced or not, and the battle frame's ambient pass reads
                // it (`World::tick_battle_ambient`).
                PresentationCall::StageByte { value: Some(v) }
                    if match timing {
                        SiteTiming::Pass => passed,
                        SiteTiming::Hold => !passed,
                        SiteTiming::Every => true,
                    } && !STAGE_BYTES_PORTED_BY_HAND.contains(&entry)
                        && legaia_engine_cast::cast_module_camera::stage_store_runs(
                            entry,
                            s.va,
                            self.casting.capture_spell,
                        ) =>
                {
                    self.casting.module_ctx_278 = v;
                    // Big Wave's branch halves the caster's animation rate
                    // `+0x21D` beside the store (`lbu; srl 1; sb` at
                    // `0x801F6BFC..0x801F6C08`): Zeto sways at half speed
                    // through the band, until the Done arm's restore
                    // (`FUN_801E93C8`).
                    if entry == 946
                        && s.va == legaia_engine_cast::cast_module_camera::WAVE_BIG_STAGE_STORE
                        && passed
                        && let Some(a) = self
                            .actors
                            .get_mut(usize::from(self.battle_ctx.active_actor))
                    {
                        a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(
                            a.battle.anim_rate.get() >> 1,
                        );
                    }
                }
                PresentationCall::ArmedWash { rgb: Some(rgb) } if each => {
                    self.casting.module_pres.armed_wash = Some(rgb);
                }
                // A store behind the module's word runs on every pass the
                // word admits (the guard test above), not on the arm's first
                // tick alone: PROT 0928's arm 3 sets its starfield's mode,
                // band and rate on each pass from `word >= scalar * 160`.
                PresentationCall::WashField {
                    field,
                    store: Some(WashStore::Set(v)),
                    ..
                } if once || (s.guard.is_some() && each) => {
                    // A store of the frame step itself arms the wash at the
                    // pass's whole step, and the tail's scroll opens on it
                    // (`ModulePresentation::finish_cast_wash_tick`): the
                    // decode folds the step at one vsync, which left
                    // Genocidal Cannon's stars three lines under retail's
                    // from arm 1 to the cast's end, and Doomsday's whole ramp
                    // under its starfield `step - 1` short.
                    let v = if field == 0x27A
                        && legaia_engine_cast::cast_module_camera::WASH_ARM_STEP_STORES
                            .contains(&(entry, s.va))
                    {
                        let step = self.battle_frame_step().max(1);
                        self.casting.module_pres.wash_pass_vsyncs = step;
                        i32::from(step)
                    } else {
                        v
                    };
                    self.casting.module_pres.wash.store(field, v);
                }
                PresentationCall::WashField {
                    field,
                    store: Some(WashStore::Add(d)),
                    ..
                } if each
                    // PROT 0931's epilogue walks the alpha both ways on a
                    // module word (`World::pulse_jedo_wash`).
                    && !(entry == 931
                        && field == 0x27A
                        && legaia_engine_cast::cast_module_camera::JEDO_PULSE_PHASES
                            .contains(&phase_out)) =>
                {
                    let bound = sites.iter().find_map(|c| match c.call {
                        PresentationCall::WashField {
                            field: f,
                            store: Some(WashStore::Clamp(b)),
                            ..
                        } if f == field => Some(b),
                        _ => None,
                    });
                    // The alpha ramps add the frame step `*(0x1F800393)`,
                    // which the decoder folds at one vsync, the share of an
                    // engine tick. A site on the arm's way out runs on the one
                    // tick that passes, where retail's pass adds the whole
                    // step: PROT 0946's Big Wave enters arm 6 on
                    // `alpha += step` (`0x801F70EC..0x801F7100`), so at step
                    // `4` a fold of `1` left the whole ramp three short.
                    let d = if field == 0x27A && matches!(timing, SiteTiming::Pass) {
                        let step = self.battle_frame_step().max(1);
                        self.casting.module_pres.wash_pass_vsyncs = step;
                        d * i32::from(step)
                    } else if passed && matches!(timing, SiteTiming::Every) {
                        // A ramp an arm runs on every pass runs on the one that
                        // leaves it too, and retail's adds the whole step there
                        // (PROT 0965's arms 4 to 7 slide the starfield's `v`
                        // base by `*(0x1F800393)` ahead of their gates,
                        // `0x801F6ED8..0x801F6EE8`). The tick that hands over
                        // stands for the vsyncs of its pass the engine does not
                        // tick, as the scroll's does
                        // (`ModulePresentation::finish_cast_wash_tick`).
                        d * (1 + i32::from(self.casting.module_cam.countdown.1))
                    } else {
                        d
                    };
                    let w = &mut self.casting.module_pres.wash;
                    let v = w.load(field);
                    w.store(field, wash_add(field, v, d, bound));
                }
                _ => {}
            }
        }
    }

    /// The cast modules' full-screen washes for this frame, as screen
    /// primitives both hosts composite under the text layer: PROT 0898's
    /// colour wash (behind the scene, farthest bucket). Empty outside a
    /// resident cast module.
    ///
    /// The armed wash (`FUN_8004695C`, [`Self::cast_armed_wash`]) is not
    /// among them. Its drain `FUN_80046978` links the subtractive quad at
    /// `otlen - 1`, the farthest bucket, so retail runs it before every scene
    /// primitive of the frame: it darkens what the buffer still holds from
    /// an earlier frame (a decay trail), and everything this frame draws
    /// lands on top at full strength. Both hosts composite these primitives
    /// over a scene already drawn into a cleared target, where the quad
    /// could only subtract from the frame's own pixels: it dimmed every
    /// additive cast layer by the wash colour (Horn's arm-9 rings and crowns
    /// drew a fraction as bright as retail's, its white blades topped out
    /// near `0xDF`). A frame built from scratch holds no earlier pixels, so
    /// the composite leaves the wash out.
    pub fn cast_wash_prims(&self) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        let resident = self.casting.summon_stager.is_some() || self.casting.capture_spell.is_some();
        if self.mode != SceneMode::Battle || !resident {
            return Vec::new();
        }
        let p = &self.casting.module_pres;
        let mut out = Vec::new();
        if p.wash_live {
            use legaia_render_kernels::cast_colour_wash::{band_prims, scanline_prims};
            let stage_h = i32::from(legaia_render_kernels::screen_prim::PSX_DISPLAY_H);
            out.extend(band_prims(&p.wash, stage_h));
            out.extend(scanline_prims(&p.wash, stage_h));
        }
        out
    }

    /// Whether the resident module's band wash is drawn this frame over the
    /// ordering table's farthest bucket
    /// ([`legaia_render_kernels::cast_colour_wash::CastColourWash::covers_far_bucket`]).
    pub fn cast_wash_covers_far_bucket(&self) -> bool {
        self.cast_module_resident()
            && self.casting.module_pres.wash_live
            && self.casting.module_pres.wash.covers_far_bucket()
    }

    /// Whether this frame's picture depends on what the buffer still holds.
    /// A retail battle frame's farthest bucket holds an opaque black rect, and
    /// an arm that arms the wash (`FUN_8004695C`) has it hold the subtractive
    /// quad instead ([`Self::cast_armed_wash_prim`]): that frame's additive layers
    /// land over the frames before (Ozma's fans go white that way), and the
    /// first frame with no arm clears again (its arm 25 opens on black).
    pub fn cast_frame_persists(&self) -> bool {
        self.cast_armed_wash().is_some()
    }

    /// How many vsyncs back a persisting frame's page was drawn: retail's
    /// double buffer builds each frame on the page it drew two battle frames
    /// before, so two spans of the running frame. A pass under a streaming
    /// clip spans its step and an overrun vsync, and Genocidal Cannon's arm 6
    /// runs at span `5`, where a fixed eight vsyncs read a page one frame
    /// newer than retail's and decayed the arm's white a frame ahead.
    ///
    /// The frames before need not have run this one's span: a frame after an
    /// overrun spans a vsync less than the one before it, and twice its own
    /// span read the frame *before* last on its closing vsync (Thunder Storm's
    /// arms 4 to 6 under the span law showed the previous frame's white burst
    /// there). So the page is found by the frames' own starts
    /// (`BattleState::frame_start_ticks`): the same vsync of the frame two
    /// back, or that frame's last when it ran shorter.
    pub fn cast_frame_persist_vsyncs(&self) -> u64 {
        if let Some(fight) = self.baka_wash_fight() {
            return 2 * fight.frame_span_vsyncs();
        }
        let t = self.clock.display_frames;
        match self.battle.frame_start_ticks {
            [Some(s0), Some(s1), Some(s2)] if s2 < s1 && s1 <= s0 && s0 <= t => {
                let into = t - s0;
                let target = s2 + into.min(s1 - s2 - 1);
                t - target
            }
            _ => 2 * self.battle.frame_clock.span(),
        }
    }

    /// The armed wash as the drain draws it (`FUN_80046978`), for a host that
    /// keeps its target ([`Self::cast_frame_persists`]): subtractive, in the
    /// farthest bucket, each lane times the frame step `0x1F800393` and
    /// clamped to `0xFF` (`lbu a0,0x7f(a3)` / `mult` / `slti 0x100` at
    /// `0x80046994..0x800469EC`): at step `4` the `0x101010` PROT 0934's arms
    /// 6..24 arm is the `(64, 64, 64)` a retail ordering table holds, at step
    /// `3` it is `(48, 48, 48)`. The step is the frame's
    /// ([`Self::module_frame_step`]); a fixed `4` darkened every step-`3` and
    /// step-`2` frame of Ozma's arms by a quarter or a half again.
    pub fn cast_armed_wash_prim(&self) -> Option<legaia_render_kernels::screen_prim::ScreenPrim> {
        use legaia_render_kernels::screen_prim::{CornerDepth, ScreenPrim, fade_prim};
        let rgb = self.cast_armed_wash()?;
        let step = match self.baka_wash_fight() {
            Some(fight) => fight.running_step(),
            None => u32::from(self.module_frame_step()),
        };
        let scaled = |shift: u32| (((rgb >> shift) & 0xFF) * step).min(0xFF);
        let word = scaled(16) << 16 | scaled(8) << 8 | scaled(0);
        // The drain links it at `otlen - 1` after the dispatchers' tail has
        // linked the colour wash's strips there, and a bucket draws its last
        // link first: the quad drains the earlier frame and the strips land
        // on it whole. Both hosts append it behind the wash for that order.
        let mut prim = fade_prim(word, 2, legaia_render_kernels::cast_colour_wash::WASH_OT);
        if let ScreenPrim::Flat(q) = &mut prim {
            q.depth = Some(CornerDepth::new([1.0; 4]));
        }
        Some(prim)
    }

    /// The armed wash (`FUN_8004695C(rgb)`) the resident module's last tick
    /// armed, or else the tint pass's Super Art arm
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::art_wash_armed`]),
    /// if any: the colour the drain `FUN_80046978` would subtract in
    /// the farthest bucket before the frame draws ([`Self::cast_wash_prims`]
    /// says why no host composites it).
    ///
    /// The Baka Fighter cabinet arms the same wash from its own epilogue, so
    /// a secret challenger's zooming line leaves a trail.
    pub fn cast_armed_wash(&self) -> Option<u32> {
        if let Some(fight) = self.baka_wash_fight() {
            return fight.cabinet_frame().wash;
        }
        if self.cast_module_resident()
            && let Some(rgb) = self.casting.module_pres.armed_wash
        {
            return Some(rgb);
        }
        // The tint pass's own arm (`FUN_80050120`, `0x800508AC..0x800508B4`),
        // under a Super Art's black stage.
        (self.mode == SceneMode::Battle && self.battle.art_wash_armed).then_some(ART_WASH_RGB)
    }

    /// Whether a frame may soon build on the ones before it
    /// ([`Self::cast_frame_persists`]), so a host keeps the frames it draws: a
    /// cast module on the battle band, or a Super / Miracle Art's solo latch
    /// `ctx[+0x243] == 2`, under which the tint pass arms the wash once the
    /// backdrop has faded out ([`ART_WASH_RGB`]).
    pub fn battle_frame_ring_keep(&self) -> bool {
        self.baka_wash_fight().is_some()
            || self.cast_module_resident()
            || (self.mode == SceneMode::Battle
                && self.battle_ctx.gauge_rearm_latch == 2
                && !Self::art_wash_probe_off())
    }

    /// The duel while a secret rung is up, whose cabinet arms the wash
    /// (`FUN_801CF388`, `0x801D21AC..0x801D21C8`).
    fn baka_wash_fight(&self) -> Option<&legaia_engine_minigames::baka_fighter::BakaFight> {
        use legaia_engine_minigames::baka_cabinet::SecretOpponent;
        let fight = self.minigames.baka_fighter.as_ref()?;
        (self.mode == SceneMode::BakaFighter
            && fight.cabinet().secret_opponent() != SecretOpponent::None)
            .then_some(fight)
    }

    /// `LEGAIA_DIAG_NO_ART_WASH=1` (a probe) leaves the tint pass's wash
    /// unarmed, so a Super Art's black-stage frames clear as before.
    pub(crate) fn art_wash_probe_off() -> bool {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *OFF.get_or_init(|| std::env::var_os("LEGAIA_DIAG_NO_ART_WASH").is_some())
    }

    /// A cast module is on the battle band, so a frame may soon build on the
    /// ones before it ([`Self::cast_frame_persists`]).
    pub fn cast_module_resident(&self) -> bool {
        self.mode == SceneMode::Battle
            && (self.casting.summon_stager.is_some() || self.casting.capture_spell.is_some())
    }
}

/// The colour `FUN_80050120` arms the screen wash with under a Super Art's
/// black stage (`lui a0,0x14` / `ori a0,a0,0x1414` at `0x800508AC`).
pub const ART_WASH_RGB: u32 = 0x0014_1414;

/// The way out of its arm a message-bar raise sits on.
fn message_bar_exit(
    call: &PresentationCall,
) -> Option<legaia_overlay_images::cast_presentation::PhaseExit> {
    match *call {
        PresentationCall::HudElement {
            element: Some(legaia_overlay_images::cast_presentation::MESSAGE_BAR_ELEMENT),
            mode: Some(0),
            exit,
            ..
        } => exit,
        _ => None,
    }
}

impl World {
    /// Raise the message bar (HUD element `0x5B`) with the line at `va` in
    /// module `entry`'s resident image, its name escapes spliced with the
    /// roster's names, under the acting seat. The bar spawns at seat A and
    /// glides to seat B ([`legaia_engine_battle_loop::battle_state::BattleState::message_bar_glide`]).
    /// A line that is empty in the image is a buffer the module composes at
    /// run time; nothing is raised for it here. PROT 0907's and 0916's are
    /// composed by hand ([`Self::raise_composed_message_bar`], from
    /// [`Self::apply_cast_kill_results`]).
    ///
    /// PORT: FUN_801D8DE8 (element `0x5B` raised by a cast module arm, mode `0`)
    /// PROT 0956's arm-2 caption on the victim it marks
    /// (`0x801F6FC8..0x801F7050`): the victim's character id
    /// `0x8007BD10[seat]` picks Vahn's line `0x801F8664`, Noa's `0x801F8678`
    /// or Gala's `0x801F868C` into `0x800774AC`, then `FUN_801D8DE8(0x5B, 0)`
    /// and `ctx[+0x18] = 0x5B`. Any other id raises the bar on whatever line
    /// the word already held, which the port leaves down. A victim the arm
    /// does not mark (downed, or carrying Numb Guard / Master Guard) is
    /// staged with its reaction instead and gets no caption.
    pub(in crate::world::battle::cast_band) fn raise_paralyzing_wave_caption(
        &mut self,
        victim: u8,
    ) {
        const LINES: [u32; 3] = [0x801F_8664, 0x801F_8678, 0x801F_868C];
        if victim >= self.party.party_count {
            return;
        }
        if let Some(&va) = LINES.get(self.party_roster_slot(usize::from(victim))) {
            self.raise_module_message_bar(956, va);
        }
    }

    /// Raise the message bar with a line a module composes at run time: the
    /// `subject` actor's display name (`+0x1BC`, copied into the module's
    /// buffer by `FUN_8003CA78`) followed by the line at `va` in module
    /// `entry`'s image (appended by `FUN_8003CAC4`), or the line alone with
    /// no subject. The HUD resolves the name
    /// (`engine-battle-hud::battle_message_bar`). Nothing is raised without
    /// the module's image.
    ///
    /// REF: FUN_8003CA78, FUN_8003CAC4
    pub(crate) fn raise_composed_message_bar(&mut self, entry: u32, va: u32, subject: Option<u8>) {
        let Some(mut raw) = self
            .casting
            .effect_pool
            .as_ref()
            .and_then(|p| p.module(entry))
            .and_then(|m| crate::world::battle::monster_ai::module_line(&m.bytes, va))
            .filter(|l| !l.is_empty())
        else {
            return;
        };
        // Terror Scream's one line names its victim by a store: arm 0 finds
        // the `0xC1` escape (`FUN_8003CBF8`) and writes the victim's character
        // id less one behind it (`0x801F7860..0x801F7898`). The image's own
        // operand is `0`, Vahn.
        if (entry, va) == TERROR_SCREAM_LINE
            && let Some(victim) = self
                .actors
                .get(usize::from(self.battle_ctx.active_actor))
                .map(|a| a.battle.active_target)
                .filter(|&v| v < self.party.party_count)
        {
            patch_name_escape(&mut raw, self.party_roster_slot(usize::from(victim)) as u8);
        }
        let text = self.expand_name_escapes(&raw);
        self.store_message_bar_element();
        self.battle.steal_caption = Some(legaia_engine_battle::battle_steal::StealCaption {
            text,
            owner: self.battle_ctx.active_actor,
            subject,
        });
        self.battle.message_bar_glide = Some(
            legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
        );
    }

    /// The store every raise of the message bar makes behind its spawner
    /// call: `ctx[+0x18] = 0x5B`. The byte is the element the Done band's
    /// teardown unloads first with mode `1` (`lbu v0,0x7(s5)` /
    /// `jal 0x801D8DE8` / `li a1,0x1` at `0x801E6178..0x801E618C`), so a bar
    /// still up at the end of its action sinks there. The cast modules
    /// store it at `0x801F7DF4` (PROT 0907), `0x801F87D0` (0916),
    /// `0x801F719C` (0940), `0x801F7B08` (0941, through the saved
    /// `ctx + 0x11`), `0x801F7E98` (0942, 0943), `0x801F6D20` (0945),
    /// `0x801F6CEC` (0946), `0x801F6DF8` (0953), `0x801F8300` and
    /// `0x801F838C` (0954's outcome lines), every raise of 0955 and
    /// `0x801F7050` (0956); the melee steal's two raises at `0x8004B38C`
    /// and `0x8004B638`. PROT 0954's stop prompt (`0x801F7598`) is the one
    /// raise with no store: its own arm sends it back down.
    pub(in crate::world) fn store_message_bar_element(&mut self) {
        let element = legaia_overlay_images::cast_presentation::MESSAGE_BAR_ELEMENT;
        self.battle_ctx.message_id = element;
        self.battle_ctx.action_ui_element = element;
    }

    pub(crate) fn raise_module_message_bar(&mut self, entry: u32, va: u32) {
        self.raise_composed_message_bar(entry, va, None);
    }
}

/// `ctx[field] += d` as the modules' ramps store it: a byte that wraps,
/// bounded by the literal the arm's bound test stores (`if (a > 0x80) a =
/// 0x80` on the way up, `if (a < step) a = 0` on the way down).
fn wash_add(field: u16, v: i32, d: i32, bound: Option<i32>) -> i32 {
    if field == 0x32A || field == 0x32C {
        return v + d;
    }
    if d < 0 {
        match bound {
            Some(b) if v < -d => b,
            _ => (v + d) & 0xFF,
        }
    } else {
        let n = (v + d) & 0xFF;
        match bound {
            Some(b) if n > b => b,
            _ => n,
        }
    }
}

/// Write `member` behind a line's first `0xC1` name escape.
fn patch_name_escape(line: &mut [u8], member: u8) {
    if let Some(at) = line.iter().position(|&b| b == 0xC1)
        && let Some(operand) = line.get_mut(at + 1)
    {
        *operand = member;
    }
}

#[cfg(test)]
mod tests {
    use super::{patch_name_escape, wash_add};

    #[test]
    fn a_name_escape_takes_the_victim() {
        let mut line = *b"\xC1\x00 x";
        patch_name_escape(&mut line, 2);
        assert_eq!(&line, b"\xC1\x02 x");
        let mut cut = *b"x\xC1";
        patch_name_escape(&mut cut, 2);
        assert_eq!(&cut, b"x\xC1");
    }

    #[test]
    fn ramps_hold_at_their_bound() {
        assert_eq!(wash_add(0x27A, 0x7F, 1, Some(0x80)), 0x80);
        assert_eq!(wash_add(0x27A, 0x80, 1, Some(0x80)), 0x80);
        assert_eq!(wash_add(0x27A, 1, -2, Some(0)), 0);
        assert_eq!(wash_add(0x27A, 5, -1, Some(0)), 4);
        assert_eq!(wash_add(0x286, 0, -1, None), 0xFF);
    }
}

/// A module fade's template as `FUN_80024E80` reads it: the words the arm
/// stored, and for a word it left alone the value the block `0x801C9070`
/// already held ([`legaia_engine_battle_loop::cast_fx_state::CastFxState::fade_block`]).
/// `None` when a word is unknown on both counts, or the id is.
fn fade_from_block(
    f: &legaia_overlay_images::cast_presentation::FadeCall,
    block: Option<legaia_engine_system::fade::FadeTemplate>,
) -> Option<legaia_engine_system::fade::FadeTemplate> {
    f.id?;
    let t = &f.template;
    let pick = |i: usize, old: Option<i16>| t[i].or(old);
    let b = block.as_ref();
    Some(legaia_engine_system::fade::FadeTemplate {
        kind: pick(0, b.map(|b| b.kind))?,
        duration: pick(1, b.map(|b| b.duration))?,
        start_rgb: [
            pick(3, b.map(|b| b.start_rgb[0]))?,
            pick(4, b.map(|b| b.start_rgb[1]))?,
            pick(5, b.map(|b| b.start_rgb[2]))?,
        ],
        end_rgb: [
            pick(7, b.map(|b| b.end_rgb[0]))?,
            pick(8, b.map(|b| b.end_rgb[1]))?,
            pick(9, b.map(|b| b.end_rgb[2]))?,
        ],
        mode: [
            pick(10, b.map(|b| b.mode[0]))?,
            pick(11, b.map(|b| b.mode[1]))?,
            0,
        ],
    })
}

#[cfg(test)]
mod fade_block_tests {
    use super::fade_from_block;
    use legaia_engine_system::fade::FadeTemplate;
    use legaia_overlay_images::cast_presentation::FadeCall;

    /// PROT 0914's arm 13 (`0x801F7670..0x801F7698`): end red and green are
    /// stored, end blue is not, so the fade ends on the blue arm 11's held
    /// fade left in the block.
    #[test]
    fn an_unstored_word_reads_the_last_template() {
        let gola = FadeCall {
            template: [
                Some(1),
                Some(64),
                None,
                Some(255),
                Some(64),
                Some(64),
                None,
                Some(1),
                Some(1),
                None,
                Some(0),
                Some(0),
                None,
            ],
            id: Some(1),
        };
        assert_eq!(fade_from_block(&gola, None), None);
        let arm_11 = FadeTemplate {
            kind: 1,
            duration: 256,
            start_rgb: [0, 0, 0],
            end_rgb: [255, 64, 64],
            mode: [0, -1, 0],
        };
        let t = fade_from_block(&gola, Some(arm_11)).expect("resolves on the block");
        assert_eq!(t.start_rgb, [255, 64, 64]);
        assert_eq!(t.end_rgb, [1, 1, 64]);
        assert_eq!(t.mode, [0, 0, 0]);
        assert_eq!(t.duration, 64);
    }
}
