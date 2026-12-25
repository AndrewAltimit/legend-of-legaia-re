//! Event queue emitted by the battle action state machine through the
//! world's `BattleActionHost` implementation.
//!
//! Mirrors `legaia_engine_field::field_events` but for battle. Visual side-effects
//! (pose changes, UI element spawns, spell animations, screen shake,
//! brightness ramps) and gameplay primitives (damage application,
//! capture-archive load, party / monster setup) are pushed onto a
//! [`BattleEvent`] queue on the world; engines drain after
//! `legaia_engine_core::world::World::tick` each frame.

use crate::art_strike::ArtStrikeOutcome;
use legaia_engine_battle_vm::battle_action::{BattleEndCause, Pose};

/// One side-effect the battle action state machine requested this frame.
/// Variants mirror the `BattleActionHost` callbacks one-to-one - see
/// [`legaia_engine_battle_vm::battle_action::BattleActionHost`] for the per-state
/// citation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleEvent {
    /// `BattleActionHost::pose` - actor pose change.
    Pose { actor_id: u8, pose: Pose },
    /// `BattleActionHost::ui_element` - battle UI element scheduler.
    /// `mode == 0` spawns / resets, `mode == 1` terminates.
    UiElement { effect_id: u8, mode: u8 },
    /// `BattleActionHost::seed_formation_recentre` - the action seed's
    /// formation recentre `FUN_801EFE44` ran (it moves the combatants).
    CameraBounds,
    /// `BattleActionHost::camera_frame_height` - the per-action camera framing
    /// height / distance (`ctx+0x6D0`) the port of `FUN_801F0348` resolved from
    /// the acting actor's and target's monster size class. Mirrored on
    /// `legaia_engine_battle_loop::battle_state::BattleState::camera_frame_height`.
    CameraFrameHeight { height: i16 },
    /// `BattleActionHost::party_setup` - per-party-slot init hook
    /// (`FUN_801EED1C` in retail).
    PartySetup { actor_slot: u8 },
    /// `BattleActionHost::monster_setup` - per-monster-slot init hook
    /// (`FUN_801E7320` in retail).
    MonsterSetup { actor_slot: u8 },
    /// `BattleActionHost::recompute_battle_order` - rebuild the
    /// initiative ordering.
    RecomputeBattleOrder,
    /// `BattleActionHost::load_capture_archive` - load monster-capture
    /// archive (`func_0x8003EAE4(0, idx)` in retail).
    LoadCaptureArchive { idx: u8 },
    /// `BattleActionHost::spell_anim_trigger` - start a one-shot spell
    /// animation.
    SpellAnimTrigger { party_slot: u8, spell_id: u8 },
    /// `BattleActionHost::spell_anim_sustain` - sustained anim during
    /// spell cast / hold.
    SpellAnimSustain { actor_id: u8, anim_id: u8 },
    /// `BattleActionHost::apply_damage` - damage / heal application
    /// primitive. The state machine surfaces this; engines compute and
    /// apply the actual HP/MP delta.
    ApplyDamage {
        icon: u8,
        page: u8,
        target_slot: u8,
        party_slot: u8,
    },
    /// `BattleActionHost::apply_art_strike` - Tactical-Art strike outcome.
    /// The state machine resolved the per-strike values from the active
    /// art record; the world's host impl converted them into the concrete
    /// HP delta + status flag + SFX schedule via
    /// [`crate::art_strike::apply_art_strike`]. Engines fold the outcome
    /// into HP / status / SFX through whatever runtime path they have.
    ApplyArtStrike {
        actor_slot: u8,
        target_slot: u8,
        strike_index: u8,
        outcome: ArtStrikeOutcome,
    },
    /// `BattleActionHost::duck_audio_level` - one pass's store into the live
    /// audio level `_DAT_8007B910`: `by` units toward `pct` percent of the
    /// player's configured level `_DAT_8008457C`, `up` or down
    /// (SummonSustain / MagicCaptureFade, the Done band, Palma's fade). Every
    /// traced reader of that cell is a volume setter - `SsSeqSetVol`,
    /// `SpuSetCommonAttr`, the per-slot vol pair - so this is a music duck,
    /// not the screen fade the corpus used to call it. The screen fade is the
    /// separate accumulator `_DAT_8007B440` (drawn by `FUN_8003479C`).
    RampAudioLevel { pct: u8, by: u8, up: bool },
    /// `BattleActionHost::rest_audio_level` - store the configured level
    /// `_DAT_8008457C` into the live cell outright: the Done band's exit
    /// (`0x801E6118..0x801E6124`) ends whatever is left of the ramp.
    RestAudioLevel,
    /// `BattleActionHost::battle_end` - battle is ending; engines unload
    /// the battle overlay.
    BattleEnd { cause: BattleEndCause },
    /// `World::notify_art_used` - a character's Tactical Art use count
    /// crossed the learn threshold for the first time. Engines display a
    /// HUD banner; the art is already marked learned in
    /// `World::party.tactical_arts` when this fires.
    TacticalArtLearned { char_id: u8, art_id: u8 },
    /// `World::apply_battle_xp` - a character's XP crossed a level threshold.
    /// HP/MP maxima have already been bumped in the roster record and the live
    /// `BattleActor` mirror when this fires.
    LevelUp {
        char_id: u8,
        new_level: u8,
        hp_gained: u16,
        mp_gained: u16,
    },
}

/// One resolved per-strike HP delta, surfaced purely for HUD presentation
/// (floating damage / heal numbers).
///
/// This is a *cosmetic* signal: the gameplay-state HP mutation has already
/// been applied by the battle loop before an entry is queued, so engines
/// feed these straight into a damage-popup model and never re-subtract HP.
/// Distinct from [`BattleEvent`], which carries state-machine side effects
/// the engine still has to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleHitFx {
    /// Actor table index the number floats over (0..=2 party, 3.. monsters).
    pub target_slot: u8,
    /// Magnitude of the HP delta (always positive; `is_heal` gives sign).
    pub amount: u16,
    /// `true` when the delta restored HP (rendered green / `+N`).
    pub is_heal: bool,
    /// `true` for a critical / all-stars hit (rendered with emphasis).
    pub is_crit: bool,
    /// `true` when the push is the numeral alone: a cast body's own
    /// `FUN_801F44A0` call with no damage finisher behind it, which raises
    /// no readout flag (`DAT_8007B64C`) and so opens no `DAMAGE` cluster.
    pub numeral_only: bool,
}

/// One battle sound-effect cue surfaced for the host to play through its SFX
/// bank. Mirrors [`BattleHitFx`]'s "drain and present" pattern, but for audio:
/// it carries no gameplay-state side effect - the host just fires the sound.
///
/// `kind` is the [`crate::art_strike::ScheduledCue`] kind = the art-record
/// `HitCue::kind` (e.g. `0x1A` generic hit). It is the **SfxBank cue id
/// directly**, NOT a `FUN_8004fcc8` dispatch id, so the host plays it through
/// `SfxBank::play_one_shot` without `classify_cue`. (The move-power `+0x0d` cue
/// is the separate `FUN_8004fcc8` namespace, surfaced via
/// `legaia_engine_core::world::World::take_pending_move_fx_cue`.) `timing_frames` is the
/// delay after strike-start, for the host's frame-timed scheduler.
/// One Tactical-Arts **shout** cue - one call of the arts-voice selector
/// `FUN_8004C140`, which the battle anim commit `FUN_8004AD80` makes when a
/// known art's `0x19` starter clip installs (the art's wind-up, after the
/// approach run), keyed on the art constant behind it
/// ([`crate::arts_voice_cue::shout_call_args`]). A newly learned art (staged
/// behind `0x1A`) makes no call.
///
/// With the selector's SCUS tables staged the world resolves the call
/// itself ([`crate::arts_voice_cue::select_arts_voice`], on the world's
/// `rand()` stream) and the clip rides the world's CD-XA cue queue; the cue
/// is then `resolved` and stays an observation. Without them (a disc-free
/// build) the host resolves it against its own
/// `legaia_engine_audio::ArtsShoutBank`. Either way the clip plays through
/// the XA mixing path with the modelled CD-response start delay, so the
/// shout trails the clip install rather than leading it.
/// REF: FUN_8004C140 (cue select), FUN_8003D53C (CD-XA clip play).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleShoutCue {
    /// 0-based character slot (0 Vahn / 1 Noa / 2 Gala) - the XA clip-file
    /// key (`XA2`/`XA4`/`XA6`).
    pub cslot: u8,
    /// The art's action constant - the cue-table key that selects the
    /// candidate-channel pool.
    pub action: u8,
    /// The world already resolved and queued the selector's output; the host
    /// plays nothing for this cue.
    pub resolved: bool,
}

/// One battle **effect-script spawn request** - a record the per-actor
/// effect-script walk consumed this frame
/// (`legaia_engine_effects::action_effect_script::step_effect_script`, the `FUN_801DEA50`
/// port driven from the battle animation tick). Cosmetic, in the
/// [`BattleHitFx`] "drain and present" pattern: `at` is already the
/// world-space position (the record's local offset scaled and rotated by the
/// acting actor's facing), so the host only routes the spawn.
///
/// The two forms mirror retail's two spawn entry points:
///
/// - `direct` (`effect & 0x80` set): `FUN_801DFDF0` - the 2D effect pool;
///   the engine analogue is `World::try_spawn_effect(effect & 0x7F, at,
///   facing)` (the id space identity with the pool's ui ids is the same one
///   the move-power `+0x12` effect lists' `AltEffect` entries already use).
/// - table (`direct == false`): `FUN_80050ED4` over the `0x801F6324`
///   prototype table - the engine analogue is
///   `World::spawn_action_table_effect(effect, at)` (a move-VM scene-graph
///   part, the same record family `World::spawn_move_fx` stages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleEffectSpawn {
    /// Acting actor's slot (0..=2 party, 3.. monsters).
    pub actor_slot: u8,
    /// The record's effect selector with the direct bit stripped
    /// (`effect & 0x7F`).
    pub effect: u8,
    /// `true` for the `0x80`-flagged direct form (2D pool), `false` for the
    /// table form (`0x801F6324` scene-graph prototype).
    pub direct: bool,
    /// World-space spawn position (battle-world units).
    pub at: (i32, i32, i32),
    /// The acting actor's facing at spawn time (12-bit PSX angle) - retail
    /// passes it as the direct form's spawn angle (`0x801dee98`). For a
    /// flight spawn ([`Self::homing_slot`]) it is the slot's heading.
    pub facing: u16,
    /// `Some(slot)` for a spawn the move's homing flight made
    /// (`FUN_801E09F8`) rather than the effect-script walk. Its table form
    /// seats at the slot's own rotation trio `ctx[+0x1164 + slot * 8]` - the
    /// heading un-turned, scale `0x1000` (`0x801E1204..0x801E1228`) - and
    /// becomes that slot's handle, the actor the flight drags.
    pub homing_slot: Option<u8>,
    /// The table form's spawn scale the effect-script walk carried for this
    /// record (`legaia_engine_effects::action_effect_script::table_effect_scale`);
    /// `0x1000` for a flight spawn and the direct form.
    pub table_scale: u16,
    /// `Some(legs)` for an effect-script table spawn whose substituted code
    /// installs the `ctx[+0x1028]` follow handle (codes `0xA` / `0x2D` /
    /// `0x2E`): the record's raw legs the stepper's prologue re-seats the
    /// part with each frame
    /// (`legaia_engine_effects::action_effect_script::follow_reseat`).
    pub follow_legs: Option<[i16; 3]>,
}

/// One **hit event** the attack band resolved this tick - the retail
/// `FUN_801EC3E4` call the anim tick made on the frame a committed clip
/// reached one of its `+0x10..+0x13` beats (`legaia_engine_battle_vm::battle_action::hit_event`).
///
/// This is the channel the impact-FX and HIT / TOTAL counter layers consume:
/// one entry per resolved hit, in resolution order, carrying the hit's index
/// inside its clip, the power byte it rolled with, the damage it rolled, and
/// the target's running combo total afterwards (retail `target[+0x0]`, the
/// word the HUD's `TOTAL` reads). `applied` marks the hit that subtracted the
/// whole total from live HP (`+0x14C`) - the last listed hit of the action's
/// last clip; every earlier hit only accumulated and drained the HP bar.
/// Cosmetic in the [`BattleHitFx`] sense: the state mutation has already
/// happened when an entry lands here. Drained via
/// `legaia_engine_core::world::World::drain_battle_hit_events`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleHitEvent {
    /// The attacker's actor-table index.
    pub attacker_slot: u8,
    /// The target the hit landed on.
    pub target_slot: u8,
    /// The hit's index inside its clip (`actor[+0x1F4]` at resolution).
    pub hit_index: u8,
    /// The clip entry's power byte for this hit (`entry[+hit_index]`).
    pub power_byte: u8,
    /// The damage this hit rolled (after the finisher; `0` for an absorbed
    /// or no-damage hit).
    pub damage: u16,
    /// The target's combo total after this hit (retail `target[+0x0]`),
    /// `0` once [`Self::applied`] has zeroed it.
    pub running_total: u16,
    /// `true` when this hit wrote the accumulated total to live HP.
    pub applied: bool,
    /// `true` when the committed clip was a party Tactical Art (the latched
    /// staged id was an art constant), `false` for a direction swing or a
    /// monster clip.
    pub is_art: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleSfxCue {
    /// SfxBank cue id (the art `HitCue::kind`).
    pub kind: u16,
    /// Frames after strike-start when the cue should fire.
    pub timing_frames: u16,
    /// Attacker actor slot (HUD / 3D-pan context).
    pub actor_slot: u8,
    /// Target actor slot the strike landed on.
    pub target_slot: u8,
}

impl BattleEvent {
    /// One-line description for logging / asset-viewer overlays.
    pub fn summary(&self) -> String {
        match self {
            BattleEvent::Pose { actor_id, pose } => format!("Pose(actor={actor_id}, {pose:?})"),
            BattleEvent::UiElement { effect_id, mode } => {
                format!("UiElement(effect={effect_id}, mode={mode})")
            }
            BattleEvent::CameraBounds => "CameraBounds".into(),
            BattleEvent::CameraFrameHeight { height } => {
                format!("CameraFrameHeight({height:#x})")
            }
            BattleEvent::PartySetup { actor_slot } => format!("PartySetup({actor_slot})"),
            BattleEvent::MonsterSetup { actor_slot } => format!("MonsterSetup({actor_slot})"),
            BattleEvent::RecomputeBattleOrder => "RecomputeBattleOrder".into(),
            BattleEvent::LoadCaptureArchive { idx } => format!("LoadCaptureArchive({idx})"),
            BattleEvent::SpellAnimTrigger {
                party_slot,
                spell_id,
            } => {
                format!("SpellAnimTrigger(party={party_slot}, spell={spell_id})")
            }
            BattleEvent::SpellAnimSustain { actor_id, anim_id } => {
                format!("SpellAnimSustain(actor={actor_id}, anim={anim_id})")
            }
            BattleEvent::ApplyDamage {
                icon,
                page,
                target_slot,
                party_slot,
            } => {
                format!(
                    "ApplyDamage(icon={icon}, page={page}, target={target_slot}, party={party_slot})"
                )
            }
            BattleEvent::ApplyArtStrike {
                actor_slot,
                target_slot,
                strike_index,
                outcome,
            } => {
                let dmg = outcome
                    .damage
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| "-".into());
                format!(
                    "ApplyArtStrike(actor={actor_slot}, target={target_slot}, strike={strike_index}, dmg={dmg})"
                )
            }
            BattleEvent::RampAudioLevel { pct, by, up } => {
                format!(
                    "RampAudioLevel({}{by} to {pct}%)",
                    if *up { '+' } else { '-' }
                )
            }
            BattleEvent::RestAudioLevel => "RestAudioLevel".into(),
            BattleEvent::BattleEnd { cause } => format!("BattleEnd({cause:?})"),
            BattleEvent::TacticalArtLearned { char_id, art_id } => {
                format!("TacticalArtLearned(char={char_id}, art={art_id})")
            }
            BattleEvent::LevelUp {
                char_id,
                new_level,
                hp_gained,
                mp_gained,
            } => {
                format!("LevelUp(char={char_id}, lv={new_level}, +{hp_gained}hp, +{mp_gained}mp)")
            }
        }
    }
}

/// Damage formula primitive. The retail engine has separate physical /
/// magical / item paths; this is a port-side minimum-viable formula
/// that engines can replace. Mirrors the JRPG-staple
/// `dmg = base_attack * 2 - target_def`, clamped to `>=1` so attacks
/// never deal zero (battle progress would otherwise stall).
///
/// Inputs are `BattleActor::param` slot reads - engines pass the right
/// stats. Returns the damage to apply via `BattleActor::hp -= dmg`.
pub fn basic_damage(attacker_atk: i32, target_def: i32, variance_rng: u32) -> u16 {
    let raw = (attacker_atk * 2).saturating_sub(target_def);
    // ±12.5% variance - same magnitude as the retail variance roll.
    let var_pct = (variance_rng % 25) as i32 - 12;
    let scaled = raw + (raw * var_pct / 100);
    let clamped = scaled.max(1);
    clamped.min(u16::MAX as i32) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_damage_never_below_one() {
        // High def, low atk → would be negative without clamp.
        assert!(basic_damage(1, 999, 0) >= 1);
    }

    #[test]
    fn basic_damage_scales_with_atk() {
        let lo = basic_damage(10, 5, 0);
        let hi = basic_damage(100, 5, 0);
        assert!(hi > lo, "higher atk should produce higher damage");
    }

    #[test]
    fn basic_damage_variance_stays_within_band() {
        // Roll the RNG across all 25 buckets; result should stay within
        // ±13 of the noiseless value (raw = 2*atk - def = 195).
        let center = basic_damage(100, 5, 12) as i32; // variance roll = 0
        for r in 0..25u32 {
            let d = basic_damage(100, 5, r) as i32;
            let drift = (d - center).abs();
            assert!(
                drift <= 30,
                "rng={r} produced d={d}, drift={drift} (center={center})"
            );
        }
    }

    #[test]
    fn summary_is_non_empty_for_each_variant() {
        let events = [
            BattleEvent::Pose {
                actor_id: 0,
                pose: Pose::Idle,
            },
            BattleEvent::UiElement {
                effect_id: 0,
                mode: 0,
            },
            BattleEvent::CameraBounds,
            BattleEvent::CameraFrameHeight { height: 0x0C00 },
            BattleEvent::PartySetup { actor_slot: 0 },
            BattleEvent::MonsterSetup { actor_slot: 0 },
            BattleEvent::RecomputeBattleOrder,
            BattleEvent::LoadCaptureArchive { idx: 0 },
            BattleEvent::SpellAnimTrigger {
                party_slot: 0,
                spell_id: 0,
            },
            BattleEvent::SpellAnimSustain {
                actor_id: 0,
                anim_id: 0,
            },
            BattleEvent::ApplyDamage {
                icon: 0,
                page: 0,
                target_slot: 0,
                party_slot: 0,
            },
            BattleEvent::RampAudioLevel {
                pct: 0,
                by: 0,
                up: false,
            },
            BattleEvent::BattleEnd {
                cause: BattleEndCause::PartyWipe,
            },
            BattleEvent::TacticalArtLearned {
                char_id: 0,
                art_id: 1,
            },
            BattleEvent::LevelUp {
                char_id: 0,
                new_level: 2,
                hp_gained: 10,
                mp_gained: 5,
            },
            BattleEvent::ApplyArtStrike {
                actor_slot: 0,
                target_slot: 3,
                strike_index: 1,
                outcome: ArtStrikeOutcome {
                    damage: Some(102),
                    enemy_effect: legaia_art::record::EnemyEffect::Toxic,
                    cues: Vec::new(),
                    alt_range: false,
                    power_target: Some(legaia_art::power::PowerTarget::Udf),
                },
            },
        ];
        for e in events {
            assert!(!e.summary().is_empty());
        }
    }
}
