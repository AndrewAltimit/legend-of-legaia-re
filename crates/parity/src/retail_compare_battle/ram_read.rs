//! [`RetailBattle::from_ram`]: reading a battle save state's encounter out
//! of main RAM.

use super::*;

/// `ctx[+0x274]` - the next actor the initiative pick `FUN_801DABA4` chose.
pub(super) const NEXT_ACTOR: u32 = 0x274;
/// The magic-capture fade (`ctx[+0x07] = 0x6F`): audio duck and a CD wait,
/// with no framing call of its own (`docs/subsystems/battle-action.md`).
const CAPTURE_FADE_STATE: u8 = 0x6F;
/// The capture band's module state, which runs the slot-B tick and arms no
/// framing of its own.
const CAPTURE_MODULE_STATE: u8 = 0x70;

pub(super) fn in_ram(p: u32) -> bool {
    (0x8000_0000..0x8020_0000).contains(&p)
}

pub(super) fn combatant(ram: &[u8], slot: u32) -> Option<Combatant> {
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    Some(Combatant {
        hp: game_anchors::u16_at(ram, p + 0x14C),
        hp_max: game_anchors::u16_at(ram, p + 0x14E),
        mp: game_anchors::u16_at(ram, p + 0x150),
        mp_max: game_anchors::u16_at(ram, p + 0x152),
    })
}

/// The slot-B module image's span: a cast module links at `0x801F69D8` and
/// its records sit inside it (`docs/subsystems/cast-module.md`).
const SLOT_B: std::ops::Range<u32> = 0x801F_69D8..0x8020_0000;

/// `FUN_80021DF4`, the part tick a move-VM node carries at `+0x0C`.
const PART_TICK: u32 = 0x8002_1DF4;

/// Every live part whose record lies in the slot-B module image, as its
/// record `+0x48` and wait `+0x54`, in actor-list order; a node whose kill
/// bit (`+0x10 & 8`) is up is left out. The waits are the parts' ages on the
/// RAM's pass: a replay pass whose parts hold the same `(record, wait)`
/// multiset stands on that pass, whatever the module's countdown reads.
pub(crate) fn retail_part_ages(ram: &[u8]) -> Vec<(u32, i16)> {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && SLOT_B.contains(&game_anchors::u32_at(ram, n + 0x48))
        })
        .map(|n| {
            (
                game_anchors::u32_at(ram, n + 0x48),
                game_anchors::u16_at(ram, n + 0x54) as i16,
            )
        })
        .collect()
}

/// Every live part of a record a slot-B cast module seats on every pass
/// ([`per_pass_spawn_records`](legaia_engine_cast::cast_module_camera::per_pass_spawn_records)),
/// in actor-list order, as a
/// [`CastPartSeed`](legaia_engine_effects::summon::CastPartSeed): its record
/// `+0x48` and the halfwords at
/// [`CAST_PART_SEED_OFFSETS`](legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS).
/// A node whose kill bit (`+0x10 & 8`) is up is left out.
///
/// Those parts are the passes' history: their count and ages follow the
/// frame driver's cadence and PROT 0962's rays each carry a `rand()` roll.
/// A part seated once is left to the replay, whose own state is aligned to
/// the displayed frame - the RAM runs one frame-pair ahead of it, and a
/// growing channel seated from the RAM overshoots the frame on screen.
///
/// Ultra Charge's camera-locked shot discs
/// ([`ULTRA_CHARGE_SHOT_DISCS`](legaia_engine_cast::cast_module_camera::ULTRA_CHARGE_SHOT_DISCS))
/// are seated too: their growth channel is a clock of the frames since arm
/// 0, and taken back over the two passes' steps it lands on the frame on
/// screen (`cort_evolved_ultra_charge_mid_cast` `.901` to `.918`; Ultra
/// Charge's rings, seated the same way, measured no better and are left to
/// the replay).
///
/// The seeds are taken back to the displayed frame the same way
/// ([`displayed_part_halfword`]): each integrated word less the vsyncs the
/// part tick ran on it since - the two passes' own steps ([`pass_steps`]),
/// not twice the history's [`frame_step`]. A history of clamped entries
/// (`cort_evolved_ultra_charge_mid_cast` holds sixteen `0x2BC`s) reads step
/// `3` off the clamp where every pass ran step `4`, and the rays stood two
/// vsyncs' turn off the frame on screen.
///
/// PROT 0905's arm-0 glows
/// ([`VERA_OPEN_GLOWS`](legaia_engine_cast::cast_module_camera::VERA_OPEN_GLOWS))
/// are seated the same way: they rise `+0x3E` and widen `+0xB6` from arm 0
/// on, the same clock as their wait. The replay's glows stand a pass older
/// against the band's flash-out than retail's (the flash steps from the pass
/// after the `0x34` exit that seats both, the glows on it), so aligned on
/// the flash, `vera_summon_mid_cast` drew them a pass wider (`.988`); seated
/// off the RAM a lag back they stand where the screen shows them.
///
/// PROT 0955's Void Accessories records
/// ([`VOID_RECORDS`](legaia_engine_cast::cast_module_camera::VOID_RECORDS))
/// too: the star turns `+0x84 = -256` a step from arm 0, so its roll is a clock
/// of the passes since, whose steps a replay does not re-deal.
///
/// The parts a capture-cell stager seats with `rand()` rolls
/// ([`ROLLED_STAGER_RECORDS`](legaia_engine_cast::cast_module_ticks::ROLLED_STAGER_RECORDS))
/// are seated the same way, their lean rate `+0x84` with them: Call Wave's
/// rays fan at angles the replay's own stream does not deal.
///
/// PROT 0946's Big Wave waves
/// ([`CALL_WAVE_WAVE_RECORD`](legaia_engine_cast::cast_module_ticks::CALL_WAVE_WAVE_RECORD))
/// as well: the stager seats one every five frames, and each closes its
/// radii `+0xB4` / `+0xB6` on the caster at `+0xC0` / `+0xC2` (`-16`) a vsync
/// while its level fades in at `-64`, so a wave's radii and level are a
/// clock of its age. A `--retail-parts` film of the cast has the displayed
/// frame of `battle_noaru_slippery_v2_big_wave_mid_cast` two passes behind
/// its RAM, its youngest wave not yet seated and the oldest still out at
/// radii `256 / 384`, past the screen's corners; the replay's waves stood on
/// its own passes and drew the rays into the top corners.
///
/// PROT 0964's Element Change flame cones and their emitter
/// ([`ELEMENT_CHANGE_CONE_RECORDS`](legaia_engine_cast::cast_module_camera::ELEMENT_CHANGE_CONE_RECORDS))
/// too: the emitter turns at `+0x82` from arm 0 and every cone keeps the yaw
/// it was seated on, so each cone's yaw is a clock of the passes since. The
/// emitter's record `0x801F8EB8` is also PROT 0958's (Blazing Slash), so it is
/// seated only beside a live cone.
///
/// PROT 0964's Rogue strikes' two glows too
/// ([`ELEMENT_STRIKE_FLUSH_SPARES`](legaia_engine_cast::cast_module_camera::ELEMENT_STRIKE_FLUSH_SPARES),
/// the white `0x801F9058` and the element's coloured one): arm 0 seats them
/// once and each opens its radius `+0xB6` at its own `+0xC2` a vsync, so a
/// glow's radius is a clock of the vsyncs since, `(set - +0x54) / 8` on its
/// one long wait. The replay steps them on its own passes, which are not
/// retail's: `battle_rugi_rogue_rogue_thunder_mid_cast` holds the blue glow
/// at wait `880` and radius `290`, a wait the replay's step-`4` passes never
/// stand on (`952`, `920`, `888`), and the frame it drew from `952` stood the
/// dome one vsync short of the displayed frame's, a step of blue dimmer
/// across its whole disc. Only while a Rogue strike or Element Change
/// ([`rogue_cast_in_flight`]) holds the module: the records are slot-B
/// addresses another module's image may reuse.
///
/// The lag is [`cast_part_lag_vsyncs`]'s.
pub(super) fn retail_cast_parts(ram: &[u8]) -> Vec<legaia_engine_effects::summon::CastPartSeed> {
    use legaia_engine_cast::cast_module_camera::{
        ELEMENT_CHANGE_CONE_RECORDS, ELEMENT_STRIKE_FLUSH_SPARES, ULTRA_CHARGE_SHOT_DISCS,
        VERA_OPEN_GLOWS, VOID_RECORDS,
    };
    use legaia_engine_cast::cast_module_ticks::{
        CALL_WAVE_WAVE_RECORD, ROLLED_STAGER_EXTRA_OFFSETS, ROLLED_STAGER_RECORDS,
    };
    let per_pass: Vec<u32> =
        legaia_engine_cast::cast_module_camera::per_pass_spawn_records().collect();
    let lag = cast_part_lag_vsyncs(ram);
    let nodes = crate::retail_compare_script::actor_nodes(ram);
    let live = |n: u32| {
        game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
            && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
    };
    let cones = nodes.iter().any(|&n| {
        live(n) && ELEMENT_CHANGE_CONE_RECORDS[1..].contains(&game_anchors::u32_at(ram, n + 0x48))
    });
    let glows = rogue_cast_in_flight(ram);
    nodes
        .into_iter()
        .filter(|&n| {
            let rec = game_anchors::u32_at(ram, n + 0x48);
            (live(n) || ((cones || glows) && part_killed_on_screen(ram, n, lag)))
                && SLOT_B.contains(&rec)
                && (per_pass.contains(&rec)
                    || (cones && ELEMENT_CHANGE_CONE_RECORDS.contains(&rec))
                    || (glows && ELEMENT_STRIKE_FLUSH_SPARES.contains(&rec))
                    || ROLLED_STAGER_RECORDS.contains(&rec)
                    || ULTRA_CHARGE_SHOT_DISCS.contains(&rec)
                    || VERA_OPEN_GLOWS.contains(&rec)
                    || VOID_RECORDS.contains(&rec)
                    || rec == CALL_WAVE_WAVE_RECORD)
                && !length_restarted_inside_lag(ram, n, lag)
        })
        .map(|n| {
            let tag = game_anchors::u32_at(ram, n + 0x48);
            let extra: &[u16] = if ROLLED_STAGER_RECORDS.contains(&tag) {
                &ROLLED_STAGER_EXTRA_OFFSETS
            } else {
                &[]
            };
            // A part its program killed on the pass before the RAM's stopped
            // ticking there: its words are that pass's, one step short of
            // the lag ([`part_killed_on_screen`]), and its level, however it
            // stands on the clamp, is taken back the rest.
            let killed = game_anchors::u32_at(ram, n + 0x10) & 0x8 != 0;
            let lag = if killed {
                lag - killed_pass_step(ram)
            } else {
                lag
            };
            let level = (killed || level_ramping(ram, n))
                .then(|| (0x78, displayed_morph_halfword(ram, n, 0x78, lag)));
            legaia_engine_effects::summon::CastPartSeed {
                tag,
                pokes: legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS
                    .iter()
                    .chain(extra)
                    .map(|&o| (o, displayed_part_halfword(ram, n, o, lag)))
                    .chain(level)
                    .collect(),
            }
        })
        .collect()
}

/// The BIOS `rand()` stream word the displayed frame's draw dealt its
/// jittered rings from, or `None` when no live part draws one.
///
/// The default draw-kind-4 builder `FUN_80028158` draws three words a column
/// for shapes `4` / `5` (`jal 0x80056798` at `0x800289F4`, `0x80028A78`,
/// `0x80028AA4`), so such a ring's spikes are the stream's words at its draw
/// and change every pass. The frame driver `FUN_80046A20` draws one more
/// word a pass in its update, ahead of the render passes (`jal 0x80056798`
/// at `0x80046D2C`, its result overwritten at `0x80046D34`). A state is
/// saved behind its newest pass's draw, so its seed word `0x80009010`
/// stands past every draw of that pass, and the displayed pass's rings
/// began `passes` driver words and `passes + 1` passes of ring words before
/// it.
///
/// `battle_noaru_slippery_v2_big_wave_mid_cast` holds one such ring, Big
/// Wave's `0x801F7D34` (mode `0x20`, 32 columns). A PCSX-Redux run on from
/// the state with the generator's callers counted draws `1` word at
/// `0x80046D34` and `96` at the builder's three sites every pass, the
/// driver's word first, and the first word after the load is the driver's.
/// Dealt from the word `2 + 3 * 96` back, the still draws retail's ring
/// (`.9997`, `.9523` on the replay's own stream).
///
/// A cast whose module arm draws from the stream in its tick moves the
/// word by draws the RAM does not count; the seat is then one more stream
/// the replay does not stand on, as it is unseated.
pub(super) fn displayed_draw_rand(ram: &[u8]) -> Option<u32> {
    let ring_words: u32 = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && game_anchors::u16_at(ram, n + 0x56) == 4
        })
        .map(|n| {
            let mode = game_anchors::u16_at(ram, n + 0x9E);
            if mode & 0x6000 != 0 || !matches!((mode >> 3) & 0xF, 4 | 5) {
                return 0;
            }
            // The builder's count word: `+0x9C + ((+0xC8 >> 3) << 8)`, its
            // low byte the columns (`0x8001B128..0x8001B15C`).
            3 * (u32::from(game_anchors::u16_at(ram, n + 0x9C)) & 0xFF)
        })
        .sum();
    if ring_words == 0 {
        return None;
    }
    let passes = u32::from(displayed_passes_back(ram));
    Some(legaia_engine_system::rand::world_lcg_step_back(
        game_anchors::u32_at(ram, legaia_engine_system::rand::BIOS_RAND_SEED_ADDR),
        passes + (passes + 1) * ring_words,
    ))
}

/// Vsyncs between a part killed on the pass before the RAM's and the RAM:
/// the newest pass's step ([`pass_steps`]).
fn killed_pass_step(ram: &[u8]) -> i32 {
    i32::from(pass_steps(ram)[0])
}

/// The Rogue strikes' ray (PROT 0964, `FUN_801F8BF8` arm 1): four a volley,
/// a volley every twelve vsyncs.
const ROGUE_STRIKE_RAY: u32 = 0x801F_9008;

/// Whether an Element Change cone (one of
/// [`ELEMENT_CHANGE_CONE_RECORDS`](legaia_engine_cast::cast_module_camera::ELEMENT_CHANGE_CONE_RECORDS)
/// past the emitter) or a Rogue strike's ray ([`ROGUE_STRIKE_RAY`]) is dead
/// in the RAM but drew on the displayed frame.
///
/// Each cone's program fades it out at `+0x90 = 512` (`64` a vsync) and kills
/// it when its last wait runs out, the oldest cone of the fan first, one every
/// three passes. A killed part stays on its list with `+0x10` bit `0x8` and
/// is not ticked again, so its words are its last pass's. On
/// `battle_rugi_rogue_element_change_mid_cast` the oldest cone holds wait
/// `-8` and level `0x1000` (its siblings `56 .. 440` and `0x200 .. 0xE00`,
/// `768` apart): neither of the two ordering tables the state keeps links it
/// (the newest draws six cones at the RAM's levels, `111 .. 15` inner red;
/// the one before six at a pass younger, `119 .. 23`), so it died on the
/// pass before the RAM's, and the frame on screen, two passes back, drew it
/// one pass before its death at level `0xF00`. Left out, the fan stood a red
/// step or two short over its whole width; seated with every word one pass
/// short of the lag, the still draws retail's frame pixel for pixel, where a
/// level one vsync of fade either side of `0xF00` leaves it well short.
///
/// A ray narrows at `+0xCA = -96` (`12` a vsync) over its last wait and dies
/// at width `0`. `battle_rugi_rogue_rogue_thunder_mid_cast` and
/// `battle_rugi_rogue_rogue_flame_mid_cast` hold a volley of four dead on
/// wait `-8` beside five live ones, `96` of wait apart; the frame on screen
/// drew the four a pass before they closed.
///
/// A dead part counts while the lag reaches past its death pass, its wait
/// inside the one pass's countdown (`8` a vsync).
fn part_killed_on_screen(ram: &[u8], node: u32, lag: i32) -> bool {
    use legaia_engine_cast::cast_module_camera::ELEMENT_CHANGE_CONE_RECORDS;
    let step = killed_pass_step(ram);
    let wait = i32::from(game_anchors::i16_at(ram, node + 0x54));
    let rec = game_anchors::u32_at(ram, node + 0x48);
    game_anchors::u32_at(ram, node + 0x0C) == PART_TICK
        && game_anchors::u32_at(ram, node + 0x10) & 0x8 != 0
        && (ELEMENT_CHANGE_CONE_RECORDS[1..].contains(&rec) || rec == ROGUE_STRIKE_RAY)
        && lag > step
        && (-8 * step..=0).contains(&wait)
}

/// The ids PROT 0964 runs: Element Change `0xAF` and the Rogue strikes
/// Wind / Thunder / Flame `0xB0..=0xB2` (the `beq` / `slti` tree at
/// `0x801F6A68`).
const ROGUE_MODULE_ACTIONS: std::ops::RangeInclusive<u8> = 0xAF..=0xB2;

/// Whether the acting seat `ctx[+0x13]` is casting one of PROT 0964's ids
/// (its action byte `+0x1DF`, [`ROGUE_MODULE_ACTIONS`]).
fn rogue_cast_in_flight(ram: &[u8]) -> bool {
    let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
    if !in_ram(ctx) {
        return false;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    in_ram(actor) && ROGUE_MODULE_ACTIONS.contains(&game_anchors::u8_at(ram, actor + 0x1DF))
}

/// Vsyncs a slot-B cast part on the displayed frame lags the RAM's by: the
/// two passes' steps, except on a capture saved after the flip with the
/// current table still empty ([`fade_passes_back`] `Some(1)`), where the
/// newest table under the other record drew the parts' RAM state and the
/// screen shows the pass before it - one pass, the RAM pass's own step.
///
/// `horn_summon_mid_cast` reads that way. Its newest table draws each
/// sparkle's packets at the RAM's own depth-cue level (the middle volley's
/// `0x100` as `0xEFEFEF`, the youngest's `0xD00` as `0x2F2F2F`), so the
/// parts take their ticks with the fade actor, not with the logic words the
/// two-pass law covers. Seated a pass back (step `3`) the sparks land on
/// retail's: `image` `.988` to `1.000` (mae `4.3` to `3.5`); seated two
/// passes back each stood one pass further out along its converging path
/// and one pass dimmer in its fade-in.
fn cast_part_lag_vsyncs(ram: &[u8]) -> i32 {
    let steps = pass_steps(ram).map(i32::from);
    match fade_passes_back(ram) {
        Some(1) => steps[0],
        _ => steps.iter().sum(),
    }
}

/// Whether part `node`'s depth-cue level `+0x78` is under its ramp (a
/// non-zero rate `+0x90`, `(+0x90 * 8) >> 6` a vsync): then the level is a
/// clock of the part's age like its banks, and a seed carries it taken back
/// the display lag ([`displayed_morph_halfword`]).
///
/// Horn's sparkle triples (`0x801F859C` / `0x801F85FC` / `0x801F865C`) open
/// at level `0x1000` (black: op `0x0C`, far colour black) and fade in at
/// `-0x100` a vsync (op `0x0D`). `horn_summon_mid_cast` holds three
/// volleys, the youngest three vsyncs in (`0xD00`) and born inside the
/// lag, so the displayed frame drew it black; the seat had cloned an older,
/// fully lit replay part for it, and four sparks the screen does not show
/// drew at full brightness.
///
/// A level standing on the clamp its rate runs toward names no age and is
/// left to the replay: the post-VM clamp `0x80022BC0..0x80022C1C` zeroes a
/// level that wrapped below `0` and saturates one past `0x1000`, so Horn's
/// oldest volley (level `0`, rate `-0x800`) finished its fade some time
/// before the RAM's pass. A part its program killed on the pass skips the
/// clamp (the kill test at `0x80022BB4..0x80022BB8` jumps past it), which is
/// how Meta's fan holds `0x132C`.
fn level_ramping(ram: &[u8], node: u32) -> bool {
    let rate = game_anchors::u16_at(ram, node + 0x90) as i16;
    let level = game_anchors::u16_at(ram, node + 0x78);
    (rate < 0 && level != 0) || (rate > 0 && level != 0x1000)
}

/// The render banks an effect-script table part's seed carries: its
/// rotation trio `+0x24..+0x28`.
const ACTION_FX_SEED_OFFSETS: [u16; 3] = [0x24, 0x26, 0x28];

/// What a growing default-arm node's seed carries on top of
/// [`ACTION_FX_SEED_OFFSETS`]: the radii `+0xB4 / +0xB6`, the heights
/// `+0xB8 / +0xBA` and the length `+0xC8` the emitter `FUN_80028158` reads
/// (`src = node + 0x9C`, so `src[+0x18..+0x1E]`; `+0xC8 >> 3` is the
/// phase). The part tick grows them off `+0xC0..+0xC6` / `+0xCA` every
/// pass in render modes `2` and `6`, so like the banks they are a clock of
/// the node's age: Tail Fire's floor ring (record `0x801F5EB0`) on
/// `battle_gimard_tail_fire_a` holds radii `224 / 320` at rates
/// `224 / 320` in RAM, and the displayed frame drew it a lag smaller -
/// mostly hidden behind Vahn's boots, where the replay's ring, seated on
/// its own clock, stood a white band around them.
const DEFAULT_ARM_CHANNEL_OFFSETS: [u16; 5] = [0xB4, 0xB6, 0xB8, 0xBA, 0xC8];

const FLOOR_RING_RECORD: u32 = 0x801F_5EB0;

use legaia_engine_effects::action_effect_script::HEAL_CUE_RECORDS;

/// What a heal cue pillar's seed carries beyond
/// [`CAST_PART_SEED_OFFSETS`](legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS):
/// the program counter `+0x70`, the scale `+0x72`, the colour word
/// `+0x74` / `+0x76`, the level `+0x78`, the turn rates `+0x80..+0x84` and the
/// level / scale rates `+0x90..+0x94`, with the counters `+0x96..+0x9A`.
/// `battle_menu_rugi_barra_retail` holds four, `pc 25` on a `192` wait,
/// turning `+-1872` about Y with the level ramp `-2048` holding `0`.
const HEAL_CUE_PROGRAM_OFFSETS: [u16; 14] = [
    0x70, 0x72, 0x74, 0x76, 0x78, 0x80, 0x82, 0x84, 0x90, 0x92, 0x94, 0x96, 0x98, 0x9A,
];

/// A heal cue pillar's first morph lane `+0xA0`, the ring's width: it grows
/// its up rate `+0xB8` (`91`) a vsync for the cue's whole wait, so like the
/// banks it is a clock of the part's age and is seated taken back the display
/// lag ([`displayed_morph_halfword`]). A `--retail-parts` film of the cue
/// (`battle_rugi_barra_strike` played on to the round-end regen) steps it
/// `0x111` a step-`3` pass and `0x16C` a step-`4` one; the RAM of
/// `battle_menu_rugi_barra_retail` holds `0xC71`, two passes ahead of the
/// rings on screen.
const HEAL_CUE_LANE: u16 = 0xA0;

/// The art speed lines: the effect-script table arm's codes `10`, `45`,
/// `46` and `47` (`0x801F6324[10]`, `[45..=47]`), each a library mesh `13`
/// ray fan seated by `FUN_801DEA50` on the acting actor's facing turned
/// half a circle. Their programs set a colour word, a morph lane, a level
/// rate and a wait and halt (op `0x0C`, `0x0A`, `0x0D`, `0x09`, `0x08`):
/// nothing moves or turns them, so the pose the RAM holds is the one every
/// frame since the seat drew. The replay seats its fan on its own facing
/// and ground, which the capture's displayed seat replaces only after the
/// seat: `minigame_muscle_dome_retail_skeleton_hyper_arts` holds code
/// `45`'s fan at `(-32, -170, -139)` turned `2144` (Vahn's `96` plus
/// `0x800`), where the replay seated it at `(-26, -170, -147)` turned
/// `2125`, and every ray stood a few pixels off retail's.
const SPEED_LINE_RECORDS: [u32; 4] = [0x801F_55F8, 0x801F_5628, 0x801F_5658, 0x801F_5688];

/// Whether part `node` is a draw-kind-4 node on the default arm
/// (`+0x56 == 4`, `+0x9E & 0x6000 == 0`, `0x8001B128..0x8001B134`) in a
/// render mode whose channel block grows (`+0x5A` `2` or `6`,
/// `0x80021E78..0x80021FA0`).
fn is_growing_default_arm(ram: &[u8], node: u32) -> bool {
    let h = |o: u32| game_anchors::u16_at(ram, node + o);
    h(0x56) == 4 && h(0x9E) & 0x6000 == 0 && matches!(h(0x5A), 2 | 6)
}

/// What a burst child's seed carries on top of [`CAST_PART_SEED_OFFSETS`]
/// (position, banks, wait, channel block): the three words the burst
/// `FUN_801F30C4` rolls off `rand()` for it - spread `+0x3E`, tail `+0x98`
/// and, through the seater's `rot[1] & 0xFFF`, heading `+0x96` - and the
/// scale `+0x72` it writes beside them.
///
/// [`CAST_PART_SEED_OFFSETS`]: legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS
const BURST_CHILD_EXTRA_OFFSETS: [u16; 4] = [0x3E, 0x72, 0x96, 0x98];

/// What a growing morph part's seed carries on top of its rotation trio:
/// its depth-cue level `+0x78` and its first morph lane's weight `+0xA0`.
/// Both are clocks of the part's age - the melee ray burst grows its lane
/// `0x155` a vsync and ramps its level `0x100` a vsync - and the replay
/// seats its burst on its own pass, not on retail's
/// (`rim_elm_gimard_victory`: lane `0xFFC` and level `0x400` in the RAM,
/// `2728` and `0` on screen, where the replay's had grown `2387`).
const MORPH_SEED_OFFSETS: [u16; 2] = [0x78, 0xA0];

/// The melee ray bursts: the effect-script table arm's codes `0` and `9`
/// (`0x801F6324[0]` / `[9]`, pool meshes `8` / `9`).
const RAY_BURST_RECORDS: [u32; 2] = [0x801F_5484, 0x801F_54B4];

/// The summon invoke clip's ray fan (record `0x801F5A04`), whose lane
/// weight `+0xA0` is seeded beside its banks, taken back the display lag
/// ([`displayed_morph_halfword`]): the lane is how far each ray reaches,
/// and it grows `+0xB8 * DAT_1F800393` a pass from the seat, so a replay
/// that seats the fan a pass off retail's draws every ray a pass long or
/// short. `swordie_summon_mid_cast` holds `0xBB0` at rate `0x88` against a
/// replay standing past the displayed `0x990`.
const LANE_SEEDED_FANS: [u32; 1] = [0x801F_5A04];

/// Whether part `node` is a [`LANE_SEEDED_FANS`] fan under its depth-cue
/// ramp: a level `+0x78` off zero with a rate `+0x90`. The fan fades out
/// that way at the end of the invoke clip, `(+0x90 * 8) >> 6` a vsync
/// toward its black far colour (`0x199` at Meta's and Freed's `0xCC8`),
/// so like its banks the level is a clock of its age and is seated taken
/// back the display lag ([`displayed_morph_halfword`]).
/// `meta_summon_mid_cast` holds `0x132C` in the RAM, which its newest
/// table drew black (the level past `0x1000`), while the displayed frame,
/// four vsyncs back, drew the rays at `0xCC8`; the replay stood at `0xFFA`
/// and drew no rays.
fn fan_level_ramping(ram: &[u8], node: u32) -> bool {
    LANE_SEEDED_FANS.contains(&game_anchors::u32_at(ram, node + 0x48))
        && game_anchors::u16_at(ram, node + 0x78) != 0
        && level_ramping(ram, node)
}

/// Whether a killed fan (`+0x10 & 8`, its program's end reached on the
/// RAM's pass) still drew on the displayed frame: under its level ramp
/// ([`fan_level_ramping`]), and short of black `lag` vsyncs back. Meta's
/// fan is killed on the pass after the newest table drew it at `0xFFA`; the
/// frame on screen is a pass older again.
fn fan_fading_through_lag(ram: &[u8], node: u32, lag: i32) -> bool {
    fan_level_ramping(ram, node) && displayed_morph_halfword(ram, node, 0x78, lag) < 0x1000
}

/// Whether a killed floor ring (`+0x10 & 8`) still drew on the displayed
/// frame: its program fades it on the level ramp `+0x78` / `+0x90` and halts
/// it past black, so a ring killed inside the lag was short of black `lag`
/// vsyncs back. `battle_jou_cort_181_strike`'s first stomp stands at level
/// `0x1100` in the RAM, `256` a vsync; eight vsyncs back it drew at `0x900`,
/// the wide faint ring outside the two live ones.
fn ring_fading_through_lag(ram: &[u8], node: u32, lag: i32) -> bool {
    is_floor_ring(ram, node)
        && game_anchors::u16_at(ram, node + 0x78) != 0
        && level_ramping(ram, node)
        && displayed_morph_halfword(ram, node, 0x78, lag) < 0x1000
}

/// The walk's mark on a halted actor (`+0x10 |= 0x0200_0000`).
const ACTOR_MARKED: u32 = 0x0200_0000;

/// The display lag of a part node's own fields. The actor-list walk
/// `FUN_8002519C` ticks a node only while its halt bit `8` is clear
/// (`0x800251E8`); the first walk to find it set raises the mark
/// `0x0200_0000` instead and skips the tick (`0x80025298..0x800252A8`), and
/// the next tears it down (`0x80025214`). A marked node was halted inside
/// its own tick a pass before the RAM's, so its fields are that pass's and
/// stand one pass nearer the displayed frame. `mule_summon_mid_cast`'s fan
/// is marked at level `0x132C` and drew `0xFFA` - black - on the frame on
/// screen, where `meta_summon_mid_cast`'s, halted on the RAM's own pass at
/// the same level, drew its rays at `0xCC8`.
fn node_lag(ram: &[u8], node: u32, lag: i32) -> i32 {
    if game_anchors::u32_at(ram, node + 0x10) & ACTOR_MARKED != 0 {
        (lag - i32::from(frame_step(ram))).max(0)
    } else {
        lag
    }
}

/// Only the ray bursts are seeded this way ([`is_ray_burst`]). Other
/// morphing parts are left to the replay: seeded the same way, Ultra
/// Charge's (`cort_evolved_ultra_charge_mid_cast`) lost half its frame.
///
/// A ray burst's level `+0x78` or lane weight `+0xA0` as the displayed
/// frame held it: the level gains `(+0x90 * 8) >> 6` a vsync
/// (`part_motion::level_block`), the lane its up rate `+0xB8` a vsync
/// (`FUN_80020740`), and both clamp to `0..=0x1000`, so taken back they
/// stay inside it.
pub(super) fn displayed_morph_halfword(ram: &[u8], node: u32, off: u16, lag: i32) -> u16 {
    let h = |o: u32| i32::from(game_anchors::u16_at(ram, node + o) as i16);
    let per_vsync = if off == 0x78 { h(0x90) >> 3 } else { h(0xB8) };
    // A level whose program switched its rate inside the lag ran the old
    // rate before it ([`part_rate_history`]).
    let delta = (off == 0x78)
        .then(|| part_rate_history::rewound_delta(ram, node, 0x90, lag))
        .flatten()
        .unwrap_or(per_vsync * lag);
    (h(u32::from(off)) - delta).clamp(0, 0x1000) as u16
}

/// Whether part `node` is a melee ray burst under its envelope gate (`+0x10`
/// bit `0x1000`, op `0x0A`), lane clamped or not.
fn is_ray_burst(ram: &[u8], node: u32) -> bool {
    RAY_BURST_RECORDS.contains(&game_anchors::u32_at(ram, node + 0x48))
        && game_anchors::u32_at(ram, node + 0x10) & 0x1000 != 0
}

/// The ray burst's position `+0x14..+0x18`. The burst stands where its
/// program put it at its spawn (no velocity, no speed), and its level ramp
/// `+0x78` fades it out without moving it, so the RAM's position is every
/// frame's it drew on, the displayed one included. The replay's strike point
/// is its own: `battle_melee_hit_spark`'s burst stands at `(-5, -330, 368)`
/// in the RAM and `(-4, -330, 378)` in the replay, and
/// `battle_garmel_party_gala_flying_knee_mid`'s at `(21, -330, 38)` drew
/// its rays three pixels right on the replay's point (`.969`, seated
/// `.987`). That burst's ramp began three vsyncs before the RAM's pass, inside
/// the six-vsync display lag, and its rays stand on the displayed frame
/// where the RAM's position puts them (`ot-raster.py` over the state's
/// tables), so the ramp's age does not gate the seat.
const RAY_BURST_POSITION_OFFSETS: [u16; 3] = [0x14, 0x16, 0x18];

/// A ray burst's last wait: its program counter `+0x70` on it and the length
/// the wait `+0x54` counts down from on the burst's own clock, `8` a vsync
/// from the hit.
const RAY_BURST_LAST_WAIT: (u16, i32) = (22, 192);

/// A ray burst's lane weight `+0xA0` on the displayed frame where the RAM's
/// has reached its `0x1000` clamp: the wait still names the burst's age. The
/// lane grows its up rate `+0xB8` a vsync from the hit and the wait stands at
/// `192 - 8 * age` (lanes `3069` and `4092` at waits `120` and `96`, ages `9`
/// and `12`, the newest numeral's timer beside them).
/// `battle_jou_party_vahn_chain_late` holds wait `56`, seventeen vsyncs, so its
/// rays stood at nine on the screen, `3069` of `4096`.
fn clamped_ray_burst_lane(ram: &[u8], node: u32, lag: i32) -> Option<(u16, u16)> {
    let h = |o: u32| i32::from(game_anchors::u16_at(ram, node + o));
    let (pc, span) = RAY_BURST_LAST_WAIT;
    if h(0xA0) < 0x1000 || h(0x70) != i32::from(pc) {
        return None;
    }
    let lane = h(0xB8) * ((span - h(0x54)) / 8 - lag).max(0);
    (lane < 0x1000).then_some((0xA0, lane as u16))
}

/// [`MORPH_SEED_OFFSETS`] a ray burst can still be seeded on: a level or
/// lane on its `0x1000` clamp names no age of its own
/// ([`clamped_ray_burst_lane`]).
fn ray_burst_morph_offsets(ram: &[u8], node: u32) -> Vec<u16> {
    MORPH_SEED_OFFSETS
        .iter()
        .copied()
        .filter(|&o| game_anchors::u16_at(ram, node + u32::from(o)) < 0x1000)
        .collect()
}

/// Every live effect-script table part (`FUN_80021DF4` nodes whose record
/// `+0x48` lies in the resident battle overlay below the slot-B image -
/// the `0x801F6324` prototypes `FUN_801DEA50`'s table arm seats) that is
/// turning (a non-zero rate in `+0x80..+0x84`), in actor-list order, as a
/// [`CastPartSeed`](legaia_engine_effects::summon::CastPartSeed) of its
/// rotation trio as the displayed frame held it ([`displayed_part_halfword`]).
///
/// A turning part's banks are a clock of its age in vsyncs: the part tick
/// adds the rate times the frame step every pass, so a part seated on a
/// step-`2` pass has turned two vsyncs' worth by its first draw, where the
/// replay's per-vsync seat has turned one. The summon invoke clip's ray fan
/// (record `0x801F5A04`, `-56` a vsync about Y) reads that way: one vsync
/// ahead of the displayed frame in the replay (`freed_summon_mid_cast`
/// `+0x26` `812` against the displayed `868`), every ray standing a few
/// degrees off retail's. Only the banks are seated - the part's program
/// words (wait, PC, level ramp) may have been rewritten inside the display
/// lag and are not recovered - plus, on a growing default-arm node (seated
/// whether or not it turns), its channel block
/// ([`DEFAULT_ARM_CHANNEL_OFFSETS`]), the same clock.
pub(super) fn retail_action_fx_parts(
    ram: &[u8],
) -> Vec<legaia_engine_effects::summon::CastPartSeed> {
    let lag = i32::from(display_lag_vsyncs(ram));
    let overlay = legaia_game_tables::move_power::BATTLE_OVERLAY_BASE..SLOT_B.start;
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            let rec = game_anchors::u32_at(ram, n + 0x48);
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && (game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                    || fan_fading_through_lag(ram, n, node_lag(ram, n, lag))
                    || ring_fading_through_lag(ram, n, node_lag(ram, n, lag)))
                && overlay.contains(&rec)
                && (is_burst_child(rec)
                    || HEAL_CUE_RECORDS.contains(&rec)
                    || SPEED_LINE_RECORDS.contains(&rec)
                    || is_growing_default_arm(ram, n)
                    || is_ray_burst(ram, n)
                    || (0x80..=0x84)
                        .step_by(2)
                        .any(|o| game_anchors::u16_at(ram, n + o) != 0))
        })
        .map(|n| {
            let lag = node_lag(ram, n, lag);
            let tag = game_anchors::u32_at(ram, n + 0x48);
            // A heal cue pillar stands on its program's last wait: the seed
            // carries its program state with it and seats the part itself
            // (`World::install_action_fx_part_snapshot`).
            if HEAL_CUE_RECORDS.contains(&tag) {
                return legaia_engine_effects::summon::CastPartSeed {
                    tag,
                    pokes: legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS
                        .iter()
                        .chain(&HEAL_CUE_PROGRAM_OFFSETS)
                        .map(|&o| match o {
                            HEAL_CUE_LANE => (o, displayed_morph_halfword(ram, n, o, lag)),
                            _ => (o, displayed_part_halfword(ram, n, o, lag)),
                        })
                        .collect(),
                };
            }
            let offsets: Vec<u16> = if is_burst_child(tag) {
                legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS
                    .iter()
                    .chain(&BURST_CHILD_EXTRA_OFFSETS)
                    .copied()
                    .collect()
            } else if SPEED_LINE_RECORDS.contains(&tag) {
                RAY_BURST_POSITION_OFFSETS
                    .iter()
                    .chain(&ACTION_FX_SEED_OFFSETS)
                    .copied()
                    .collect()
            } else if is_growing_default_arm(ram, n) {
                ACTION_FX_SEED_OFFSETS
                    .iter()
                    .chain(&DEFAULT_ARM_CHANNEL_OFFSETS)
                    .copied()
                    .collect()
            } else if is_ray_burst(ram, n) {
                return legaia_engine_effects::summon::CastPartSeed {
                    tag,
                    pokes: RAY_BURST_POSITION_OFFSETS
                        .iter()
                        .chain(&ACTION_FX_SEED_OFFSETS)
                        .map(|&o| (o, displayed_part_halfword(ram, n, o, lag)))
                        .chain(
                            ray_burst_morph_offsets(ram, n)
                                .into_iter()
                                .map(|o| (o, displayed_morph_halfword(ram, n, o, lag))),
                        )
                        .chain(clamped_ray_burst_lane(ram, n, lag))
                        .collect(),
                };
            } else {
                ACTION_FX_SEED_OFFSETS.to_vec()
            };
            let lane = (LANE_SEEDED_FANS.contains(&tag)
                && game_anchors::u32_at(ram, n + 0x10) & 0x1000 != 0
                && game_anchors::u16_at(ram, n + 0xA0) < 0x1000)
                .then(|| (0xA0, displayed_morph_halfword(ram, n, 0xA0, lag)));
            let level = (fan_level_ramping(ram, n) || is_floor_ring(ram, n))
                .then(|| (0x78, displayed_morph_halfword(ram, n, 0x78, lag)));
            // A floor ring stands where the strike's stomp seated it, a point
            // on a walk the replay runs on its own clock - or never runs, when
            // it stands the caster on the walked ground: the scale `+0x72`
            // lets the snapshot seat such a ring itself.
            let stood: Vec<(u16, u16)> = RAY_BURST_POSITION_OFFSETS
                .iter()
                .chain(&[0x72])
                .filter(|_| is_floor_ring(ram, n))
                .map(|&o| (o, game_anchors::u16_at(ram, n + u32::from(o))))
                .collect();
            legaia_engine_effects::summon::CastPartSeed {
                tag,
                pokes: offsets
                    .iter()
                    .map(|&o| (o, displayed_part_halfword(ram, n, o, lag)))
                    .chain(lane)
                    .chain(level)
                    .chain(stood)
                    .collect(),
            }
        })
        .collect()
}

/// Every live effect-script table part as the RAM holds it, its program's
/// words with its pose: what a film running on from the state's own instant
/// walks on ([`retail_action_fx_parts`] takes the displayed frame's, for a
/// still). Nothing is taken back, so every word is the part's own.
pub(super) fn ram_action_fx_parts(ram: &[u8]) -> Vec<legaia_engine_effects::summon::CastPartSeed> {
    let overlay = legaia_game_tables::move_power::BATTLE_OVERLAY_BASE..SLOT_B.start;
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && overlay.contains(&game_anchors::u32_at(ram, n + 0x48))
        })
        .map(|n| legaia_engine_effects::summon::CastPartSeed {
            tag: game_anchors::u32_at(ram, n + 0x48),
            pokes: legaia_engine_effects::summon::CAST_PART_SEED_OFFSETS
                .iter()
                .chain(&HEAL_CUE_PROGRAM_OFFSETS)
                .chain(&[0x3C, 0x3E, 0x40, 0x42])
                .map(|&o| (o, game_anchors::u16_at(ram, n + u32::from(o))))
                .collect(),
        })
        .collect()
}

/// The effect script's floor ring (`0x801DEEC0..0x801DEF08`), record
/// `0x801F5EB0`.
fn is_floor_ring(ram: &[u8], node: u32) -> bool {
    game_anchors::u32_at(ram, node + 0x48) == FLOOR_RING_RECORD
}

/// The party approach entry: state `0x14` stages `+0x1DA = 1` for a party
/// attacker out of reach, and the anim tick stamps the committed slot into
/// the ring id `+0x1FB` (`0x80047FCC`).
const PARTY_WALK_CLIP: u8 = 1;

/// [`RetailBattle::approach_start`]: the acting party seat's live pair on the
/// ring slot just older than its walk, and its target's idle cursor one slot
/// older again. Only in the strike loop (`0x1E..=0x20`) of a party Attack or
/// arts string (category `0` / `3`) whose first swing has not committed (the
/// seat's `+0x1D9` still the idle `0`), and only when the ring holds the
/// whole walk and both older slots.
fn approach_start(ram: &[u8], ctx: u32) -> Option<ApproachStart> {
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if seat >= 3 || !matches!(game_anchors::u8_at(ram, ctx + 7), 0x1E..=0x20) {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + seat * 4);
    if !in_ram(p) || !matches!(game_anchors::u8_at(ram, p + 0x1DE), 0 | 3) {
        return None;
    }
    // Ahead of the first swing's commit only. That commit's strike-loop tail
    // steps the attacker along the range law (`FUN_8004AD80`,
    // `0x8004BF7C..0x8004C118`) and every swing after it moves the pair
    // again; past it the captured pair and the undrift seats measure better
    // than a replay of the whole walk (`battle_ropeway_party_vahn_slash_kick_mid`
    // `.676` to `.375` with the walk replayed).
    if game_anchors::u8_at(ram, p + 0x1D9) != 0 {
        return None;
    }
    let id = |k: u32| game_anchors::u8_at(ram, p + RING_ID + k);
    let newest = (0..RING_SLOTS).find(|&k| id(k) == PARTY_WALK_CLIP)?;
    let seed = (newest..RING_SLOTS).find(|&k| id(k) != PARTY_WALK_CLIP)?;
    let at = p + POSITION_RING + seed * 8;
    let ground = [
        game_anchors::u32_at(ram, at) as i32 as i16,
        game_anchors::u32_at(ram, at + 4) as i32 as i16,
    ];
    let entered = seed + 1;
    let target = u32::from(game_anchors::u8_at(ram, p + 0x1DD));
    let target_idle = (entered < RING_SLOTS)
        .then(|| ring_clip(ram, target, entered))
        .flatten()
        .filter(|&(clip, _)| clip == 0)
        .map(|(_, cursor)| (target as u8, i32::from(cursor)));
    Some(ApproachStart {
        ground,
        target_idle,
    })
}

/// Pool slot `slot`'s clip and cursor `depth` slots down its history rings:
/// a party seat's ring id is its committed clip slot; a monster's clip-record
/// ring is resolved through its record's entry array. `None` for an empty
/// seat or a pointer the array does not hold.
fn ring_clip(ram: &[u8], slot: u32, depth: u32) -> Option<(u8, u16)> {
    if slot >= 8 || depth >= RING_SLOTS {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let cursor = game_anchors::u16_at(ram, p + RING_CURSOR + depth * 2);
    if slot < 3 {
        return Some((game_anchors::u8_at(ram, p + RING_ID + depth), cursor));
    }
    let record = game_anchors::u32_at(ram, 0x801C_9348 + (slot - 3) * 4);
    let shown = game_anchors::u32_at(ram, p + RING_RECORD + depth * 4);
    if !in_ram(record) || !in_ram(shown) {
        return None;
    }
    let idx = (0..MONSTER_ENTRY_SEARCH)
        .find(|&i| game_anchors::u32_at(ram, record + 0x4C + i * 4) == shown)?;
    Some((idx as u8, cursor))
}

/// A battle actor's ring-id history `+0x1FB`: one byte a battle frame,
/// slot 0 the live frame (`FUN_80049348` reads `+0x1FB + s0`).
const RING_ID: u32 = 0x1FB;
/// Its anim-cursor history `+0x17A`: one halfword a battle frame.
const RING_CURSOR: u32 = 0x17A;
/// The clip-record history ring: the committed entry pointer, a word a
/// battle frame, slot 0 the live one (`FUN_80047430`, `0x80047E58..0x80048060`).
pub(super) const RING_RECORD: u32 = 0x234;
/// Entries the displayed-clip lookup searches in a monster record's entry
/// array (`+0x4C`): the archive's own action count bound.
const MONSTER_ENTRY_SEARCH: u32 = 64;

/// Pool slot `slot`'s clip and cursor on the displayed frame
/// ([`RetailBattle::displayed_clips`]): slot [`DISPLAYED_FRAMES_BACK`] of the
/// clip-record ring resolved through the monster record's entry array, and
/// the same slot of the cursor ring. `None` for a party slot, an empty seat,
/// or a pointer the array does not hold.
fn displayed_monster_clip(ram: &[u8], slot: u32) -> Option<(u8, u16)> {
    if slot < 3 {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let record = game_anchors::u32_at(ram, 0x801C_9348 + (slot - 3) * 4);
    if !in_ram(record) {
        return None;
    }
    let shown = game_anchors::u32_at(ram, p + RING_RECORD + DISPLAYED_FRAMES_BACK * 4);
    if !in_ram(shown) {
        return None;
    }
    let idx = (0..MONSTER_ENTRY_SEARCH)
        .find(|&i| game_anchors::u32_at(ram, record + 0x4C + i * 4) == shown)?;
    let cursor = game_anchors::u16_at(ram, p + RING_CURSOR + DISPLAYED_FRAMES_BACK * 2);
    Some((idx as u8, cursor))
}
/// Party seat `slot`'s clip and cursor `depth` slots down its history rings:
/// the clip-record ring `+0x234` holds the committed entry pointer, which is
/// an element of the member's clip table, the array `FUN_80052FA0` builds and
/// stores at `0x801C9360 + seat * 4`; its index is the clip the engine
/// plays. The ring id `+0x1FB` is not: a commit off a reused slot keeps the
/// old id (`battle_jou_party_vahn_chain_late`: Vahn's previous arrow, table
/// entry `13`, under id `0`).
pub(super) fn party_ring_clip(ram: &[u8], slot: u32, depth: u32) -> Option<(u8, u16)> {
    const PARTY_CLIP_TABLES: u32 = 0x801C_9360;
    const PARTY_CLIP_SEARCH: u32 = 40;
    if slot >= 3 || depth >= RING_SLOTS {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    let table = game_anchors::u32_at(ram, PARTY_CLIP_TABLES + slot * 4);
    let shown = game_anchors::u32_at(ram, p + RING_RECORD + depth * 4);
    if !in_ram(p) || !in_ram(table) || !in_ram(shown) {
        return None;
    }
    let idx =
        (0..PARTY_CLIP_SEARCH).find(|&i| game_anchors::u32_at(ram, table + i * 4) == shown)?;
    let cursor = game_anchors::u16_at(ram, p + RING_CURSOR + depth * 2);
    Some((idx as u8, cursor))
}

/// The ring's depth (`0x1F` shifts and slot 0).
const RING_SLOTS: u32 = 32;
/// The walk entry a monster's approach plays: the tag-`1` entry `0x14`
/// stages (`FUN_80050E2C`, the fallback at `0x801E32B0`).
const MONSTER_WALK_ENTRY: u32 = 1;

/// Monster pool slot `slot`'s walk cursor on its arrival pass, as that pass's
/// advance left it ahead of the cut ([`legaia_engine_battle_loop::battle_state::CaptureApproach::arrival_walk`]).
/// The history rings hold one slot a pass, slot `0` the live one: the
/// newest walk slot `k` follows a commit at slot `k - 1` (another record, at
/// cursor `0`), and the walk's last advance is slot `k` less slot `k + 1` on
/// the same record. The arrival pass's walk reads one more such advance
/// (`FUN_801DEA50` at `0x800478B8`, ahead of the bit-0 cut at `0x800478F4`).
/// `battle_jou_cort_181_strike`'s Cort: walk cursors `.., 176, 188`, then
/// the idle at `0`, `16`, `32`, so the arrival read `200`. `None` for a party
/// slot, a ring with no walk behind a commit, or a walk advance the ring
/// cannot read.
pub(super) fn arrival_walk_cursor(ram: &[u8], slot: u32) -> Option<u16> {
    if !(3..8).contains(&slot) {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    let record = game_anchors::u32_at(ram, 0x801C_9348 + (slot - 3) * 4);
    if !in_ram(p) || !in_ram(record) {
        return None;
    }
    let walk = game_anchors::u32_at(ram, record + 0x4C + MONSTER_WALK_ENTRY * 4);
    let rec = |k: u32| game_anchors::u32_at(ram, p + RING_RECORD + k * 4);
    let cur = |k: u32| game_anchors::u16_at(ram, p + RING_CURSOR + k * 2);
    let k = (1..RING_SLOTS - 1).find(|&k| rec(k) == walk && rec(k - 1) != walk)?;
    if !in_ram(walk) || cur(k - 1) != 0 || rec(k + 1) != walk {
        return None;
    }
    let advance = cur(k).checked_sub(cur(k + 1)).filter(|&a| a > 0)?;
    Some(cur(k) + advance)
}
/// The acting monster's heading on the displayed frame when that frame's pass
/// still ran its approach walk, in the strike loop's RAM (`0x1E`).
///
/// The approach re-faces the walker every pass on the bearing from the
/// target's **live** pair onto its own (`0x801E3568..0x801E3588`: `lh` of
/// the target's `+0x38` / `+0x34`), the arrival pass included
/// (`0x801E34C4..` / `0x801E3518..`), where the strike loop bears from the
/// target's **body** pair `+0x40` / `+0x3C` (`0x801E36F0..0x801E371C`). The
/// RAM's heading is the loop's, so a frame drawn on a walk pass stood on the
/// other law: `battle_noaru_songi_strike`'s Songi holds `2269` off Gala's
/// body pair `(9, -33)`, and drew `2298` off her live pair `(0, 0)`.
///
/// The displayed pass is the walk's while its clip-record slot holds the
/// monster's walk entry. That pass's store read the pairs its own move had
/// not yet stepped, position-ring slot `DISPLAYED_FRAMES_BACK + 1` (as
/// [`camera_align::walk_heading`]). `None` off the strike loop, on a party
/// seat, or where the displayed slot is not the walk's.
pub(super) fn displayed_walk_heading(ram: &[u8], ctx: u32) -> Option<u16> {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    if game_anchors::u8_at(ram, ctx + 7) != 0x1E || game_anchors::u8_at(ram, ctx + 0x15) != 0 {
        return None;
    }
    let slot = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if !(3..8).contains(&slot) {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    let record = game_anchors::u32_at(ram, 0x801C_9348 + (slot - 3) * 4);
    if !in_ram(p) || !in_ram(record) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, p + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    let walk = game_anchors::u32_at(ram, record + 0x4C + MONSTER_WALK_ENTRY * 4);
    let shown = game_anchors::u32_at(ram, p + RING_RECORD + DISPLAYED_FRAMES_BACK * 4);
    if !in_ram(walk) || shown != walk {
        return None;
    }
    let pos = |a: u32| {
        let at = a + POSITION_RING + (DISPLAYED_FRAMES_BACK + 1) * 8;
        [
            game_anchors::u32_at(ram, at) as i32 as i16,
            game_anchors::u32_at(ram, at + 4) as i32 as i16,
        ]
    };
    let (a, t) = (pos(p), pos(target));
    Some(bearing_12bit_approx(t[1], t[0], a[1], a[0]).wrapping_add(0x800) & 0xFFF)
}

/// The acting monster's heading on the displayed frame of a capture-band
/// module cast (`0x70`) whose walk took its first step inside the display
/// lag: the cast-begin facing store's, not the walk arm's.
///
/// The cast-begin arm faces the caster on its target's **live** pair
/// (`0x801E4334..0x801E43A4`, `actor_position` = `+0x34` / `+0x38`), where a
/// walking module arm re-faces it every pass on the target's **body** pair
/// `+0x40` / `+0x3C` ahead of its step (PROT 0952's arms 0 and 1,
/// `0x801F7240..0x801F7260` / `0x801F735C..0x801F7380`). A frame drawn
/// before the first arm pass still stands on the cast-begin store. A
/// PCSX-Redux write watch from `tunnelc_xain_pre_bloody_horns` reads it:
/// `0x801E43A4` stores `3010` (Xain at `(594, 202)`, Gala live at
/// `(-766, 71)`), arm 0 stores `2996` twenty vsyncs on and steps him to
/// `(550, 196)`, and arm 1 then holds `2996..3006` along the walk;
/// `battle_tunnelc_xain_bloody_horns_2_mid_cast` is saved two step-2 passes
/// after arm 0, on `(506, 190)`, and the frame on screen is the one before
/// the arm, on `(594, 202)` and `3010`.
///
/// The displayed pass is before the walk while the position ring's displayed
/// slot and the slot before it hold one pair and the live slot another.
/// `None` off the band, on a party seat, on a group target, or where the
/// ring does not show a first step inside the lag.
pub(super) fn displayed_cast_begin_heading(ram: &[u8], ctx: u32) -> Option<u16> {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    if game_anchors::u8_at(ram, ctx + 7) != 0x70 {
        return None;
    }
    let slot = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if !(3..8).contains(&slot) {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, p + 0x1DD));
    if target_slot > 7 || target_slot == slot {
        return None;
    }
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot * 4);
    if !in_ram(target) {
        return None;
    }
    let pos = |a: u32, k: u32| {
        let at = a + POSITION_RING + k * 8;
        [
            game_anchors::u32_at(ram, at) as i32 as i16,
            game_anchors::u32_at(ram, at + 4) as i32 as i16,
        ]
    };
    let shown = pos(p, DISPLAYED_FRAMES_BACK);
    if pos(p, DISPLAYED_FRAMES_BACK + 1) != shown || pos(p, 0) == shown {
        return None;
    }
    let t = pos(target, DISPLAYED_FRAMES_BACK);
    Some(bearing_12bit_approx(t[1], t[0], shown[1], shown[0]).wrapping_add(0x800) & 0xFFF)
}

/// The lowest ring id the ghost walk draws (`sltiu v0,v0,0x11` at
/// `0x80049460`).
const GHOST_RING_ID_MIN: u8 = 0x11;

/// Pool slot `slot`'s tint blend `+0x0C` on the displayed frame, when
/// its tint state machine sits in the decay arm (`+0x21C == 0`), else `None`,
/// with the colour lanes `+0x04` beside it while they still ease home.
///
/// With the lanes home (`0x20080200`) the blend is all that is left of a
/// flash: the cue-group expander
/// `FUN_801E22C8` stamps `+0x0C = 0x2000` beside a non-neutral colour word
/// (`0x801E24EC..0x801E24F0`), and the decay arm of `FUN_80050120` drains it
/// by `0x20` a vsync once the lanes are home. Until it reaches zero the tint
/// pass `FUN_8004A908` copies it to the node's `+0x78` and skips the
/// distance fade (`bne v0,zero` on `+0x0C` at `0x8004AA04`), so a far body
/// draws at its own colour where a drained one draws darker. A replay keeps
/// no record of when the flash fired (`taiku_topaz_pre_hyper_heal` holds
/// `0x17C0` on all three seats, `rugi_berserker_3_pre_spore_gas` on Vahn and
/// Gala). The displayed frame drew `lag` vsyncs of drain earlier.
///
/// Before that the lanes ease to `0x200` by `8` a vsync (`FUN_80050F30` at
/// scale `1`, `0x800501A4..0x800501BC`) under the stamped blend, so a lane off
/// home stood `8 * lag` further off it on the displayed frame, inside the ten
/// bits the stamp filled. `battle_menu_rugi_barra_retail` stands `35` vsyncs
/// past the round-end regen's cue: Vahn's lanes hold `743 / 743 / 280` (his
/// yellow `1023 / 1023 / 0`), Gala's blue `743`.
///
/// A body felled on the RAM's own pass has its death arm raised (`+0x21C ==
/// 2`) and not yet run: that arm stores the blend `0x1000` every time
/// (`sw s3,0xc(s1)` at `0x80050240`), so any other blend is the decay arm's
/// last word and dates the displayed frame as before.
/// `minigame_muscle_dome_retail_tornado_flame` holds `0x940` there, six
/// vsyncs past the `0xA00` on screen.
pub(super) fn displayed_tint_blend(ram: &[u8], slot: u32, lag: u16) -> Option<(u16, Option<u32>)> {
    const NEUTRAL: u32 = 0x2008_0200;
    const FLASH: u32 = 0x2000;
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let blend = game_anchors::u32_at(ram, p + 0x0C);
    let felled = game_anchors::u8_at(ram, p + 0x21C) == 2 && blend != 0x1000;
    if game_anchors::u8_at(ram, p + 0x21C) != 0 && !felled {
        return None;
    }
    let word = game_anchors::u32_at(ram, p + 0x04);
    // A dim let go eases home with no blend left, its lanes feeding the
    // distance fade (`zora_glare_petrify_post`: three seats on `280`, the
    // displayed `248`). Lanes spent to zero are another body's word.
    if blend == 0 && word & 0x3FFF_FFFF == 0 {
        return None;
    }
    // A flash spent by the RAM's pass is seated spent. The replay's own
    // flash fired on the replay's clock, and one still draining at its gate
    // weights the body by the blend where retail's frame drew the distance
    // fade (`battle_bylon_gimard_v2_strike`: `0xA0` left on three seats of
    // the replay, every one `0` in the RAM, Noa a 5-bit step off across her
    // body). The drain is `0x2000` long, so a flash that ran out inside the
    // display lag is the rare case; that frame's blend is not in the RAM,
    // and a capture with the sidecar's tint rows names it.
    if blend == 0 && word == NEUTRAL {
        return Some((0, None));
    }
    if word == NEUTRAL {
        return Some((
            (blend + 0x20 * u32::from(lag)).min(FLASH.max(blend)) as u16,
            None,
        ));
    }
    let lanes = (0..3).fold(0u32, |out, i| {
        let lane = (word >> (10 * i) & 0x3FF) as i32;
        let back = match lane.cmp(&0x200) {
            std::cmp::Ordering::Greater => (lane + 8 * i32::from(lag)).min(0x3FF),
            std::cmp::Ordering::Less => (lane - 8 * i32::from(lag)).max(0),
            std::cmp::Ordering::Equal => lane,
        };
        out | (back as u32) << (10 * i)
    });
    Some((blend as u16, Some(lanes)))
}

/// A seat's bystander dim as the displayed frame drew it: the blend `+0x0C`
/// and the colour lanes `+0x04` walked back `lag` vsyncs, for a seat whose
/// tint state machine sits in the dim arm (`+0x21C == 1`), else `None`.
///
/// A clip commit whose header byte `+0x87` is set raises the arm on every
/// live body but the actor and its target (`FUN_8004E13C`), and
/// `FUN_80050120`'s arm 1 eases the lanes toward `0x20` a channel (`0x80` in
/// the ten-bit lanes) at scale `4` under weight `0x1000`: `32` lane units a
/// vsync (`FUN_80050F30`, `8 * scale`). The RAM's lanes are the newest pass's;
/// the frame on screen stood `32 * lag` units nearer the neutral `0x200` the
/// dim set out from.
/// `battle_ropeway_orb_heal_mid_cast` holds `0xC0` on the three party seats
/// (colour `0x30`); its displayed table ghosts Vahn and Gala in a flat
/// `0x4F`, and seated seven vsyncs back (`0x1A0`) the still reads `.9917`
/// against `.8850`.
///
/// A walk back that reaches neutral or runs past it puts the commit after
/// the displayed frame: that frame drew the body undimmed, in the decay arm
/// with its lanes home, which the seat names by its blend
/// ([`legaia_engine_battle_vm::battle_formulas::DIM_PREDATES_BLEND`]). On
/// neutral exactly, the lanes have eased for the lag's passes and no more,
/// so the arm rose after the displayed pass's ease; had that pass drawn the
/// arm, it would have drawn the lanes at full weight, a flat `0x80` on every
/// packet, which is not on screen. `battle_jou_spoon_v3_hyper_heal_mid_cast`
/// holds four seats at `0x140` six vsyncs on: seated undimmed it reads
/// `.9998`, in the arm on neutral lanes `.8644`, left on the RAM's lanes
/// `.9302`. `battle_bubu2_spoon_heal_mid_cast` (`0x180`, four vsyncs)
/// reads `.9996` from `.9675`.
/// `battle_nilboa_aluru_v2_aluru_cannon_mid_cast` holds the two ghost
/// Alurus at `0x180` (four vsyncs of dim) behind a lag of six or more; the
/// state's older ordering table draws their packets undimmed (record 1:
/// `0x808080`, `0x4F794F`, `0x497949`, where the RAM's record 0 draws
/// `0x606060`), and seated so the still reads `.9634` against `.8741`.
///
/// Lanes on their home `0x80` say nothing of when they landed. Where the
/// acting seat's history rings date the commit that raised the dim, the
/// displayed lanes come off that date instead ([`dim_commit_dated_lanes`]).
pub(super) fn displayed_dim_lanes(ram: &[u8], slot: u32, lag: u16) -> Option<(u16, u32)> {
    const DIM_HOME: i32 = 0x80;
    const NEUTRAL_LANE: i32 = 0x200;
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) || game_anchors::u8_at(ram, p + 0x21C) != 1 {
        return None;
    }
    let blend = game_anchors::u32_at(ram, p + 0x0C);
    let word = game_anchors::u32_at(ram, p + 0x04);
    if std::env::var_os("LEGAIA_DIAG_NO_DIM_COMMIT_DATE").is_none()
        && let Some(lanes) = dim_commit_dated_lanes(ram, word)
    {
        return Some((blend.min(0xFFFF) as u16, lanes | (word & 0xC000_0000)));
    }
    let walk = 32 * i32::from(lag);
    let mut lanes = 0u32;
    for i in 0..3 {
        let lane = (word >> (10 * i) & 0x3FF) as i32;
        let back = match lane.cmp(&DIM_HOME) {
            std::cmp::Ordering::Greater if lane < NEUTRAL_LANE => lane + walk,
            std::cmp::Ordering::Less => (lane - walk).max(0),
            _ => lane,
        };
        if lane < NEUTRAL_LANE && back >= NEUTRAL_LANE {
            return Some((
                legaia_engine_battle_vm::battle_formulas::DIM_PREDATES_BLEND as u16,
                legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL,
            ));
        }
        lanes |= (back as u32) << (10 * i);
    }
    Some((blend.min(0xFFFF) as u16, lanes | (word & 0xC000_0000)))
}

/// A bystander's dim lanes on the displayed frame, dated by the commit that
/// raised them, or `None` where the rings do not date it or the commit is
/// not older than the displayed pass.
///
/// The clip commit `FUN_8004AD80` calls `FUN_8004E13C` when the committed
/// entry's header byte `+0x87` is set (`lbu v0,0x87(v1)` / `jal 0x8004E13C`
/// at `0x8004BE18..0x8004BE28`), raising the dim on every body but the
/// acting seat `ctx[+0x13]` and its target. The acting seat's clip-record
/// ring `+0x234` and cursor ring `+0x17A` hold one slot a pass, so the live
/// clip's commit is the oldest slot of the run on its record, at cursor `0`.
/// Arm 1 then eases each lane `32` a vsync from the neutral `0x200` toward
/// its home `0x80` on every pass after the commit's
/// ([`crate::retail_compare_battle::recent_pass_steps`] gives each pass's
/// step). The date is taken only where it reproduces the RAM's own lanes.
/// Pass for pass, the displayed frame drew the lanes of the passes after the
/// commit up to its own.
///
/// `battle_jou_orb_v3_grand_beam_displayed_pass`: Orb `$3`'s Grand Beam clip
/// (entry `10`, `+0x87 = 1`) committed four step-`3` passes back, so the two
/// dimmed Orbs reached `0x80` on the RAM's pass and stood at `0x140` on the
/// displayed one, two passes after the commit.
fn dim_commit_dated_lanes(ram: &[u8], word: u32) -> Option<u32> {
    const DIM_HOME: i32 = 0x80;
    const NEUTRAL_LANE: i32 = 0x200;
    const EASE_PER_VSYNC: i32 = 32;
    let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
    if !in_ram(ctx) {
        return None;
    }
    let actor = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if actor >= 8 {
        return None;
    }
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + actor * 4);
    if !in_ram(p) {
        return None;
    }
    let rec = |k: u32| game_anchors::u32_at(ram, p + RING_RECORD + k * 4);
    let cur = |k: u32| game_anchors::u16_at(ram, p + RING_CURSOR + k * 2);
    let live = rec(0);
    if !in_ram(live) || game_anchors::u8_at(ram, live + 0x87) == 0 {
        return None;
    }
    let steps = crate::retail_compare_battle::recent_pass_steps(ram);
    let commit = (0..steps.len() as u32 - 1)
        .take_while(|&k| rec(k) == live)
        .find(|&k| cur(k) == 0 && rec(k + 1) != live)?;
    let eased = |passes: std::ops::Range<u32>| {
        let vsyncs: i32 = passes.map(|k| i32::from(steps[k as usize])).sum();
        (NEUTRAL_LANE - EASE_PER_VSYNC * vsyncs).max(DIM_HOME)
    };
    let now = eased(0..commit);
    if (0..3).any(|i| (word >> (10 * i) & 0x3FF) as i32 != now) {
        return None;
    }
    // A commit on the displayed pass or after it is left to the walk back:
    // the pass that committed may or may not have drawn its own first ease
    // (`battle_bubu2_spoon_heal_mid_cast` drew neutral there,
    // `battle_jou_spoon_v3_hyper_heal_mid_cast` and
    // `battle_jou_aluru_v3_aluru_cannon_mid_cast` did not), which the rings
    // do not say.
    if commit <= DISPLAYED_FRAMES_BACK {
        return None;
    }
    let shown = eased(DISPLAYED_FRAMES_BACK..commit) as u32;
    Some(shown | shown << 10 | shown << 20)
}

/// A seat's colour lanes `+0x04` as the displayed frame drew them, for a
/// seat whose tint state machine sits in one of its fixed-colour arms
/// (`+0x21C` of `3`, `4` or `6..=10`), else `None`.
///
/// Those arms ease each ten-bit lane toward the arm's target (`colour << 2`)
/// by `8 * scale` a vsync (`FUN_80050F30`, the scales of
/// [`legaia_engine_battle_vm::battle_formulas::colour_arm`]) under weight
/// `0x1000`, so the RAM's lanes are the newest pass's and the frame on
/// screen stood `8 * scale * lag` units further from the target. A lane on
/// its target says nothing of when it got there and stays. When the arm was
/// raised is a module's timing, which a replay does not keep: Power Up's
/// arm 1 raises `7` on the caster (`0x801F7EB8`), and
/// `battle_nilboa_neo_grude_power_up_mid_cast` holds Neo Grude's lanes at
/// `928 / 96 / 96` where the displayed frame drew `864 / 160 / 160`, eight
/// vsyncs of the soft red's ease back.
pub(super) fn displayed_arm_lanes(ram: &[u8], slot: u32, lag: u16) -> Option<u32> {
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let state = game_anchors::u8_at(ram, p + 0x21C);
    if state == legaia_engine_battle_vm::battle_formulas::STATE_DIM {
        return None;
    }
    let (target, scale) = legaia_engine_battle_vm::battle_formulas::colour_arm(state)?;
    let word = game_anchors::u32_at(ram, p + 0x04);
    let walk = 8 * i32::from(scale) * i32::from(lag);
    let lanes = (0..3).fold(0u32, |out, i| {
        let lane = (word >> (10 * i) & 0x3FF) as i32;
        let goal = i32::from(target[i]) << 2;
        let back = match lane.cmp(&goal) {
            std::cmp::Ordering::Less => (lane - walk).max(0),
            std::cmp::Ordering::Greater => (lane + walk).min(0x3FF),
            std::cmp::Ordering::Equal => lane,
        };
        out | (back as u32) << (10 * i)
    });
    Some(lanes | (word & 0xC000_0000))
}

/// Every after-image ghost the **displayed** frame drew, as the history
/// ring holds it ([`legaia_engine_capture::ghost_ring`]).
///
/// The walk `FUN_80049348` reads ring slots `step` and `2 * step` back from
/// the frame it draws, `step = 8 / +0x21D` (`1` for a zero rate), doubled on
/// a monster seat (`0x800493F0..0x80049428`), and skips a slot whose ring id
/// is `0x10` or below. The displayed frame was drawn
/// [`DISPLAYED_FRAMES_BACK`] slots before the RAM's, so each ghost on
/// screen is that many slots further down. Only a ghost of the clip the
/// displayed frame shows (the same ring id) is seated: the engine re-poses
/// it from the body's playing clip. A depth the gate closed is seeded as
/// undrawn, so a replay whose art committed earlier on its own clock draws
/// no ghost there either (`battle_vahn_tri_somersault_super`: the art's
/// first slot is 5, so the walk's depth 4 from the displayed slot 2 reads a
/// ring id of `0` and retail draws one ghost, the replay two).
///
/// A party seat's ring id is its committed dynamic slot `+0x1D9`
/// (`0x80047FCC`), which names the clip the engine must be playing; a
/// monster's is `record[+0x77] + 0x10` (`0x80048044..0x80048060`), which
/// does not, so the monster row takes its clip off the clip-record ring
/// ([`retail_monster_ghost_ring`]).
pub(super) fn retail_ghost_ring(
    ram: &[u8],
    party_count: u8,
    monster_count: u8,
) -> Vec<legaia_engine_capture::ghost_ring::GhostRingSeed> {
    let mut out = Vec::new();
    for pool in 0..u32::from(party_count.clamp(1, 3)) {
        let slot = pool;
        let p = game_anchors::u32_at(ram, ACTOR_TABLE + pool * 4);
        if !in_ram(p) {
            continue;
        }
        let rate = u32::from(game_anchors::u8_at(ram, p + 0x21D));
        let step = (8u32.checked_div(rate).unwrap_or(0)).max(1);
        let shown = game_anchors::u8_at(ram, p + RING_ID + DISPLAYED_FRAMES_BACK);
        for depth in [step, 2 * step] {
            let at = DISPLAYED_FRAMES_BACK + depth;
            if at >= RING_SLOTS {
                continue;
            }
            let id = game_anchors::u8_at(ram, p + RING_ID + at);
            let (Ok(slot), Ok(depth)) = (u8::try_from(slot), u8::try_from(depth)) else {
                continue;
            };
            // The walk drew nothing here: the replay must not either.
            if id < GHOST_RING_ID_MIN {
                out.push(legaia_engine_capture::ghost_ring::GhostRingSeed {
                    slot,
                    clip: id,
                    depth,
                    drawn: false,
                    cursor: 0,
                    x: 0,
                    z: 0,
                });
                continue;
            }
            if id != shown {
                continue;
            }
            out.push(legaia_engine_capture::ghost_ring::GhostRingSeed {
                slot,
                clip: id,
                depth,
                drawn: true,
                cursor: game_anchors::u16_at(ram, p + RING_CURSOR + at * 2),
                x: i32::from(game_anchors::u32_at(ram, p + POSITION_RING + at * 8) as i16),
                z: i32::from(game_anchors::u32_at(ram, p + POSITION_RING + at * 8 + 4) as i16),
            });
        }
    }
    out.extend(retail_monster_ghost_ring(ram, party_count, monster_count));
    out
}

/// [`retail_ghost_ring`] for the monster row. A monster's ring id
/// `record[+0x77] + 0x10` names no clip, so the clip a ghost re-poses is the
/// clip-record ring `+0x234` resolved through the monster record's entry
/// array (as [`displayed_monster_clip`] does for the body), and a depth is
/// seated only where that ring holds the clip the displayed frame shows:
/// the engine re-poses a ghost from the body's playing clip. The walk
/// doubles a monster seat's depths (`0x8004941C..0x80049428`).
///
/// A walker whose walk loops (its live pair cut back at each loop) left its
/// ghosts at the ring's pairs across the cut, which the replay's own ring,
/// begun on the seat, does not hold: `battle_nilboa_gi_delilas_strike`'s two
/// ghosts trail its body by the walk's pairs two loops apart.
fn retail_monster_ghost_ring(
    ram: &[u8],
    party_count: u8,
    monster_count: u8,
) -> Vec<legaia_engine_capture::ghost_ring::GhostRingSeed> {
    let mut out = Vec::new();
    let pc = u32::from(party_count.clamp(1, 3));
    for m in 0..u32::from(monster_count.min(5)) {
        let pool = 3 + m;
        let p = game_anchors::u32_at(ram, ACTOR_TABLE + pool * 4);
        let record = game_anchors::u32_at(ram, 0x801C_9348 + m * 4);
        if !in_ram(p) || !in_ram(record) {
            continue;
        }
        let Some((clip, _)) = displayed_monster_clip(ram, pool) else {
            continue;
        };
        let shown = game_anchors::u32_at(ram, p + RING_RECORD + DISPLAYED_FRAMES_BACK * 4);
        let rate = u32::from(game_anchors::u8_at(ram, p + 0x21D));
        let step = 2 * (8u32.checked_div(rate).unwrap_or(0)).max(1);
        let Ok(slot) = u8::try_from(pc + m) else {
            continue;
        };
        for depth in [step, 2 * step] {
            let at = DISPLAYED_FRAMES_BACK + depth;
            if at >= RING_SLOTS {
                continue;
            }
            let Ok(depth) = u8::try_from(depth) else {
                continue;
            };
            let id = game_anchors::u8_at(ram, p + RING_ID + at);
            if id < GHOST_RING_ID_MIN {
                out.push(legaia_engine_capture::ghost_ring::GhostRingSeed {
                    slot,
                    clip,
                    depth,
                    drawn: false,
                    cursor: 0,
                    x: 0,
                    z: 0,
                });
                continue;
            }
            if game_anchors::u32_at(ram, p + RING_RECORD + at * 4) != shown {
                continue;
            }
            out.push(legaia_engine_capture::ghost_ring::GhostRingSeed {
                slot,
                clip,
                depth,
                drawn: true,
                cursor: game_anchors::u16_at(ram, p + RING_CURSOR + at * 2),
                x: i32::from(game_anchors::u32_at(ram, p + POSITION_RING + at * 8) as i16),
                z: i32::from(game_anchors::u32_at(ram, p + POSITION_RING + at * 8 + 4) as i16),
            });
        }
    }
    out
}

/// Whether `record` is one of the two stager records the battle burst
/// `FUN_801F30C4` seats its twelve children on (the wide arm's
/// `0x801F5DA4`, the narrow arm's `0x801F5D0C`). Each child's heading,
/// spread and tail are three `rand()` draws, so where a burst's rays and
/// puffs point is the stream's history since the fight began, which no
/// replay re-deals: `battle_melee_hit_spark`'s Somersault holds twelve
/// narrow-arm rays fanned at headings no seed reproduces.
fn is_burst_child(record: u32) -> bool {
    [
        legaia_engine_vm::battle_burst::BurstMode::Wide,
        legaia_engine_vm::battle_burst::BurstMode::Narrow,
    ]
    .iter()
    .any(|m| m.record_addr() == record)
}

/// Part `node`'s halfword `+off` as the displayed frame held it, `lag`
/// vsyncs before the RAM: the part tick `FUN_80021DF4` integrates, a frame
/// at a time and scaled by the frame step times the rate byte `8` (`>> 6`),
/// so one vsync's worth is the rate `>> 3`.
///
/// - the render banks `+0x24..+0x28` by `+0x80..+0x84` (`0x80022918..`);
/// - the position `+0x14..+0x18` by the velocity `+0x3C..+0x40` and, on X
///   / Z, the speed `+0x98` along the heading `+0x96` (`0x800229B4..`);
///   both skipped for render modes `3` and `5` (`0x800228A0..0x800228B0`);
/// - the channels `+0xB4..+0xBA` and `+0xC8` by `+0xC0..+0xC6` / `+0xCA` in
///   render modes `2` and `6` (`0x80021E78..0x80021FA0`);
/// - the wait `+0x54`, drained by the same product (`8` a vsync).
///
/// A word the part's program rewrote inside the lag is not recovered.
/// Whether part `node`'s length channel `+0xC8` rewinds past zero over the
/// display lag: the channel grows from zero off op `0x1C`'s rate, so such a
/// part was (re)started inside the lag and the displayed frame did not draw
/// it at the length a seed could carry. Seated at `0` it drew whole, since
/// the ring builder reads a zero length as the full ray -
/// `zeto_call_wave_mid_cast`'s spent second volley put a horizontal ray
/// (roll `3059`) across a frame that shows none. The seed leaves such a
/// part out, and the seat retires the replay's part of the record it would
/// have landed on.
fn length_restarted_inside_lag(ram: &[u8], node: u32, lag: i32) -> bool {
    let h = |o: u32| i32::from(game_anchors::u16_at(ram, node + o) as i16);
    let per_vsync = if matches!(h(0x5A), 2 | 6) {
        h(0xCA) >> 3
    } else {
        0
    };
    let now = h(0xC8);
    now >= 0 && per_vsync > 0 && now - per_vsync * lag < 0
}

pub(crate) fn displayed_part_halfword(ram: &[u8], node: u32, off: u16, lag: i32) -> u16 {
    let h = |o: u32| i32::from(game_anchors::u16_at(ram, node + o) as i16);
    let now = h(u32::from(off));
    let mode = h(0x5A);
    let moves = mode != 3 && mode != 5;
    // Each integrated word's per-pass term is `(x * delta) >> shift`, `delta`
    // the pass's step times the game-speed byte ([`rewound_passes`]).
    let term = match off {
        0x24 | 0x26 | 0x28 if moves => Some((h(u32::from(off) + 0x5C), 6)),
        0x14 | 0x16 | 0x18 if moves => {
            let heading = (h(0x96) & 0xFFF) as u16;
            let (sin, cos) = legaia_engine_system::trig::trig12(heading);
            let speed = h(0x98);
            let along = match off {
                0x14 => i32::from(sin).wrapping_mul(speed),
                0x18 => i32::from(cos).wrapping_mul(speed),
                _ => 0,
            };
            match off {
                0x16 => Some((h(0x3E), 6)),
                _ => Some((along.wrapping_add(h(u32::from(off) + 0x28) << 12), 18)),
            }
        }
        0xB4 | 0xB6 | 0xB8 | 0xBA if mode == 2 || mode == 6 => Some((h(u32::from(off) + 0x0C), 6)),
        0xC8 if mode == 2 || mode == 6 => Some((h(0xCA), 6)),
        _ => None,
    };
    let per_vsync = match (off, term) {
        (0x54, _) => -8,
        (_, Some((x, shift))) => x.wrapping_mul(8) >> shift,
        _ => 0,
    };
    // A rate the program switched inside the lag ran its old value before
    // the switch ([`part_rate_history`]).
    let history = match off {
        0xC8 if mode == 2 || mode == 6 => Some(0xCA),
        0xB4 | 0xB6 | 0xB8 | 0xBA if mode == 2 || mode == 6 => Some(off + 0x0C),
        _ => None,
    }
    .and_then(|rate| part_rate_history::rewound_delta(ram, node, rate, lag))
    .or_else(|| term.and_then(|(x, shift)| rewound_passes(ram, x, shift, lag)));
    let then = now - history.unwrap_or(per_vsync * lag);
    // The length channel `+0xC8` grows from zero off op `0x1C`'s rate: one
    // that rewinds past zero was (re)started inside the lag and stood at
    // zero on screen. Call Wave's spent volley reads `0` at rate `96`; taken
    // back eight vsyncs it would read `-96`, a ray drawn backwards.
    if off == 0xC8 && now >= 0 && per_vsync > 0 && then < 0 {
        return 0;
    }
    then as u16
}

/// What an integrated part word gained over the lag's passes, a pass adding
/// `(x * delta) >> shift`, `delta` the pass's step times the game-speed byte
/// `8`, each pass floored on its own (`FUN_80021DF4`): the channel block
/// `+0xB4..+0xBA` / `+0xC8 += (rate * delta) >> 6` (`0x80021E90..0x80021F98`),
/// the rotation banks `+0x24/+0x26/+0x28` and `+0x16` the same
/// (`0x800228B8..0x800228F8`), and `+0x14` / `+0x18 += ((trig * speed +
/// (vel << 12)) * delta) >> 18`, in the 32-bit products retail takes. The
/// vsync law `(x * 8 >> shift) * lag` floors once a vsync: Call Wave's rays
/// at lean rates `68`, `-114` and `-21` stood `4`, `6` and `2` roll units off
/// two step-`4` passes back, and their sub-pixel lines broke into other
/// dashes. `None` when the lag is not a run of the capture's newest whole
/// passes.
fn rewound_passes(ram: &[u8], x: i32, shift: u32, lag: i32) -> Option<i32> {
    let delta = i32::from(legaia_engine_effects::summon::RETAIL_CHANNEL_DELTA);
    let mut left = lag;
    let mut sum = 0i32;
    for step in recent_pass_steps(ram).map(i32::from) {
        if left <= 0 {
            break;
        }
        sum = sum.wrapping_add(x.wrapping_mul(step * delta) >> shift);
        left -= step;
    }
    (left == 0).then_some(sum)
}

/// `ctx[+0x273]` - the pushes the damage-number ring took this action.
const RING_PUSHES: u32 = 0x273;
/// `ctx[+0x83C + i * 4]` - ring entry `i`'s amount.
const RING_VALUE: u32 = 0x83C;
/// `ctx[+0x318 + i * 2]` - ring entry `i`'s pool slot.
const RING_SEAT: u32 = 0x318;
/// The ring's entry count (`FUN_801F44A0` folds its cursor `mod 8`).
const RING_LEN: u8 = 8;
/// The string's running total `DAT_8007BD14` (`0x801EEA64..0x801EEA78`).
const COMBO_TOTAL: u32 = 0x8007_BD14;

/// The weapon-trail sweep's capture scratch: sixteen steps of three control
/// points, eight bytes a step and `0x80` a point (`FUN_80048310`,
/// `0x80048374..0x800483E0`), as `x, y, z` per point per step. A strike's
/// first trailing pass draws onto a step an earlier sweep left here.
const TRAIL_SCRATCH: u32 = 0x801C_8DA0;

pub(super) fn trail_scratch(ram: &[u8]) -> Vec<i16> {
    let out: Vec<i16> = (0..16u32)
        .flat_map(|step| (0..3u32).map(move |point| TRAIL_SCRATCH + 8 * step + 0x80 * point))
        .flat_map(|at| (0..3u32).map(move |k| at + 2 * k))
        .map(|at| game_anchors::u16_at(ram, at) as i16)
        .collect();
    if out.iter().all(|&v| v == 0) {
        Vec::new()
    } else {
        out
    }
}

/// What the string in flight has run up on its victim `target` and not yet
/// taken off its HP: the victim's own `+0x00` word.
///
/// Each hit adds to it, and the kernel's HP write is what moves it out -
/// `lw a1,0x0(v0)` / `sw zero,0x0(v1)` / `sw a1,-0x42ec(v0)` at
/// `0x801EEA60..0x801EEA78` takes the word off the HP, clears it and
/// publishes it to `DAT_8007BD14`. A state saved between two hits of a
/// string therefore reads `0` (or the last string's figure) at the global
/// and the sum of the hits landed so far here.
pub(super) fn open_string_sum(ram: &[u8], target: u8) -> u32 {
    (3..8)
        .contains(&target)
        .then(|| game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(target) * 4))
        .filter(|&p| p != 0)
        .map_or(0, |p| game_anchors::u32_at(ram, p))
}

/// The hits the action in flight has landed on each pool slot's HP, off the
/// damage-number ring `FUN_801F44A0` pushes (inlined at `0x801E1898..0x801E1918`
/// in the monster cast tick, at `0x801EDDE4` in the melee kernel):
/// `(pool slot, amount)`.
///
/// The action seed `0x0C` zeroes the push count `ctx[+0x273]` and the cursor
/// `ctx[+0x262]` at the head of every action (`0x801E2C3C` / `0x801E2C40`),
/// so inside an action entries `0..count` are exactly its own pushes. Ahead
/// of that pass (the round states and `0x0C` itself) the ring still holds
/// the previous action's, which no replay re-deals, and a count past the
/// ring's length has overwritten its first hits; both read as none.
///
/// A push is not always on the bar yet. The monster cast tick stores the HP
/// beside its push (`0x801E1960`), but the melee kernel banks a swing's
/// damage in the victim's word `+0x00` (`0x801EDB40`, the amount it pushes)
/// and takes the whole bank off `+0x14C`
/// later (`0x801EEA3C`, zeroing the bank at `0x801EEA74`): a capture
/// mid-combo shows the hits on the ring and the victim's HP untouched
/// (`battle_vahn_tri_somersault_super`: `242` pushed, `442` banked, full
/// HP). What the bank still holds is taken off the slot's sum.
/// The ring's pushes in order, `(pool slot, amount)` - the hits the action
/// in flight resolved, each as the melee kernel landed it, `0` where the
/// number has left the screen and the ring no longer holds it. Empty outside
/// an action.
///
/// A string longer than the ring has wrapped it: push `i` sits in entry
/// `i mod 8` (the cursor `ctx[+0x262]` folds `mod 8` from the seed's zero),
/// so the newest eight are still read there and each older push is an
/// unknown amount on the slot its overwriter struck
/// (`cort_evolved_card_pre_doomsday`: ten pushes, `TOTAL 1978`). The count
/// still names the string, and the total its closing hit completes.
pub(super) fn action_hit_sequence(ram: &[u8], ctx: u32) -> Vec<(u8, u16)> {
    let state = game_anchors::u8_at(ram, ctx + 7);
    let count = game_anchors::u8_at(ram, ctx + RING_PUSHES);
    if game_anchors::u8_at(ram, ctx + 6) != 0xFF
        || PRE_SEED_STATES.contains(&state)
        || state == 0x0C
        || count > RING_WRAP_MAX
    {
        return Vec::new();
    }
    let count = u32::from(count);
    (0..count)
        .filter_map(|i| {
            let e = i % u32::from(RING_LEN);
            let seat = game_anchors::u16_at(ram, ctx + RING_SEAT + e * 2);
            let value = if i + u32::from(RING_LEN) < count {
                0
            } else {
                value_window_amount(ram, ctx, seat).map_or_else(
                    || game_anchors::u16_at(ram, ctx + RING_VALUE + e * 4) as i16,
                    |v| v as i16,
                )
            };
            (seat < 8).then_some((seat as u8, value.max(0) as u16))
        })
        .collect()
}

/// The longest string [`action_hit_sequence`] reads through a wrapped
/// ring: a party string's hits are its queue's swings and art beats, well
/// under this.
const RING_WRAP_MAX: u8 = 0x20;

/// `ctx[+0x85C + i * 4]` - ring entry `i`'s timer, `0x10 * step` a pass
/// (`0x801DF7B8..0x801DF7C8`).
const RING_TIMER: u32 = 0x85C;
/// The close-up accumulator `ctx[+0x87C]`: `8 * step` a pass since the
/// acting actor's last clip commit (`0x801D5900..0x801D5914`, zeroed at
/// `0x8004BF74`).
const CLOSE_UP_ACCUM: u32 = 0x87C;

/// How many of the ring's newest pushes ([`action_hit_sequence`]) the acting
/// body's playing clip landed: those whose timer is younger than the clip.
/// The timer gains `0x10` a vsync and the accumulator `8`, so a push the
/// clip made reads under twice the accumulator.
/// `battle_melee_hit_spark`'s Somersault holds accumulator `256` and its
/// closing `15` timer `288`, the string's two expired pushes `608`: one.
pub(super) fn clip_own_pushes(ram: &[u8], ctx: u32) -> u8 {
    let count = game_anchors::u8_at(ram, ctx + RING_PUSHES);
    if count > RING_LEN {
        return 0;
    }
    let age = 2 * game_anchors::u32_at(ram, ctx + CLOSE_UP_ACCUM);
    (0..u32::from(count))
        .rev()
        .take_while(|&i| game_anchors::u32_at(ram, ctx + RING_TIMER + i * 4) < age)
        .count() as u8
}

/// The row-aimed cast's seat list `0x801F6978` (four bytes, `0` ends it),
/// which the action seed `FUN_801E6D84` fills for spells `0x82` / `0x86` /
/// `0x8D` and the every-enemy target (`docs/subsystems/battle-hud.md`).
const VALUE_ROWS: u32 = 0x801F_6978;
/// The value window `0x801F6980`: one halfword per row, to which the
/// finisher adds each hit on that row's seat (`0x801DE3C4..0x801DE43C`).
const VALUE_WINDOW: u32 = 0x801F_6980;

/// A row-aimed cast's amounts, read off the value window where the ring
/// holds none. Such a cast pushes each struck seat on the damage-number ring
/// with a `0` amount (PROT 0904's rising frame: seats `3 / 5 / 4`, amounts
/// `0`) and adds the hit to its row's halfword instead, so the window is
/// where the landed amount lives. `Some(amount)` for `seat` when every ring
/// push this action reads `0` and the window lists `seat` with a non-zero
/// value; `None` otherwise, which leaves the ring's own reading.
fn value_window_amount(ram: &[u8], ctx: u32, seat: u16) -> Option<u16> {
    let count = u32::from(game_anchors::u8_at(ram, ctx + RING_PUSHES).min(RING_LEN));
    if count == 0 || (0..count).any(|i| game_anchors::u16_at(ram, ctx + RING_VALUE + i * 4) != 0) {
        return None;
    }
    (0..4u32)
        .map(|r| (r, game_anchors::u8_at(ram, VALUE_ROWS + r)))
        .take_while(|&(_, s)| s != 0)
        .find(|&(_, s)| u16::from(s) == seat)
        .map(|(r, _)| game_anchors::u16_at(ram, VALUE_WINDOW + r * 2))
        .filter(|&v| v != 0 && (v as i16) > 0)
}

pub(super) fn action_hits(ram: &[u8], ctx: u32) -> Vec<(u8, u16)> {
    let state = game_anchors::u8_at(ram, ctx + 7);
    let count = game_anchors::u8_at(ram, ctx + RING_PUSHES);
    if game_anchors::u8_at(ram, ctx + 6) != 0xFF
        || PRE_SEED_STATES.contains(&state)
        || state == 0x0C
        || count > RING_LEN
    {
        return Vec::new();
    }
    let mut pushed = [0u32; 8];
    for i in 0..u32::from(count) {
        let seat = game_anchors::u16_at(ram, ctx + RING_SEAT + i * 2);
        let value = value_window_amount(ram, ctx, seat).map_or_else(
            || game_anchors::u16_at(ram, ctx + RING_VALUE + i * 4) as i16,
            |v| v as i16,
        );
        if value > 0 && seat < 8 {
            pushed[seat as usize] += value as u32;
        }
    }
    (0..8u8)
        .filter_map(|slot| {
            let p = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(slot) * 4);
            let banked = if in_ram(p) {
                game_anchors::u32_at(ram, p)
            } else {
                0
            };
            let landed = pushed[slot as usize].saturating_sub(banked);
            (landed > 0).then_some((slot, landed.min(u32::from(u16::MAX)) as u16))
        })
        .collect()
}

impl RetailBattle {
    /// Read the battle observables; `Err` names why the state is not a
    /// seedable battle.
    pub fn from_ram(ram: &[u8]) -> std::result::Result<Self, String> {
        let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
        if !in_ram(ctx) {
            return Err(format!(
                "battle context pointer 0x{ctx:08X} not resident (battle still loading)"
            ));
        }
        let party_count = game_anchors::u8_at(ram, ctx);
        let monster_count = game_anchors::u8_at(ram, ctx + 1);
        if !(1..=3).contains(&party_count) || !(1..=5).contains(&monster_count) {
            return Err(format!(
                "battle context counts out of range (party {party_count}, monsters {monster_count})"
            ));
        }
        let monster_ids: Vec<u8> = (0..u32::from(monster_count).min(4))
            .map(|m| game_anchors::u8_at(ram, FORMATION_CELL + m))
            .collect();
        if monster_ids.iter().all(|&id| id == 0) {
            return Err("formation cell empty".into());
        }
        let action_state = game_anchors::u8_at(ram, ctx + 7);
        let active_actor = if game_anchors::u8_at(ram, ctx + 6) == 0xFF
            && PRE_SEED_STATES.contains(&action_state)
        {
            game_anchors::u8_at(ram, ctx + NEXT_ACTOR)
        } else {
            game_anchors::u8_at(ram, ctx + 0x13)
        };
        let active = Some(game_anchors::u32_at(
            ram,
            ACTOR_TABLE + u32::from(active_actor.min(7)) * 4,
        ))
        .filter(|&p| in_ram(p));
        let (
            displayed_cam_live,
            displayed_ghost_pose,
            displayed_cam_alt,
            walk_entry_poses,
            displayed_cam_chained,
            displayed_cam_proven,
            displayed_open_words,
        ) = {
            let passes = tween_passes_back(
                action_state,
                game_anchors::u16_at(ram, ctx + 0x6DA),
                DISPLAY_LAG_PASSES,
            );
            let done_arm = done_arm_pass(ram, ctx, action_state);
            let passes = if done_arm { passes.min(1) } else { passes };
            let passes = results_passes_back(ram, ctx, passes).unwrap_or(passes);
            // Each pass on its own step where the older ordering table's
            // floor confirms the newest one; the history's largest entry
            // for every pass otherwise.
            let older = magic_band_older_steps(ram);
            // A module shot built once has no re-arm for the floor to
            // confirm a clamped history against, so where the history ran
            // one step through the display lag and the pass before it, its
            // passes take that step (`0x2BC` the clamp, step `4`):
            // `battle_noaru_slippery_v2_big_wave_mid_cast` holds sixteen
            // clamped entries, and its frame stands two step-`4` passes back
            // on Big Wave's dolly (TR z `4928` drawn at `4704`, `image`
            // `.954` on two step-`3` passes, `.988` on these). A newest entry
            // that breaks the run names the pass to come, not the passes on
            // screen (`battle_map01_lippian_kiss_of_death_mid_cast`).
            let steps = older.unwrap_or_else(|| {
                if module_shot_walks_once(ram, ctx) && newest_step_run(ram).1 > 2 {
                    pass_steps(ram)
                } else {
                    display_pass_steps(ram)
                }
            });
            // The older reading keeps the largest increment's own divisor (the
            // cast-effect shot's is not case 6's `0xC`).
            let confirmed = older.is_none() && steps != [frame_step(ram); 2];
            // The walker tasks' chain walks the whole display lag, across
            // whatever tables its passes ran (`walker_tasks`).
            // A wipe's results table is armed behind the last action pass's
            // own case 6, whose tasks the pool still holds, so its chain runs
            // the whole lag across the arming pass where the table's own walk
            // back stops on it (`battle_jou_party_wipe_results_retail`).
            let wipe = game_anchors::u8_at(ram, ctx + 0x13) >= 3;
            let lag_steps: Vec<u8> = (0..usize::from(
                results_passes_back(ram, ctx, DISPLAY_LAG_PASSES)
                    .filter(|&n| !(wipe && n > 0))
                    .unwrap_or(DISPLAY_LAG_PASSES),
            ))
                .map(|n| steps.get(n).copied().unwrap_or(frame_step(ram)))
                .collect();
            let steps: Vec<u8> = (0..usize::from(passes))
                .map(|n| steps.get(n).copied().unwrap_or(frame_step(ram)))
                .collect();
            // The magic-capture fade `0x6F` re-arms case 6 on every pass, as
            // the branch `0x6E` does (`jal 0x801d5854` with `a1 = 6` at
            // `0x801E501C`), so it walks back on the re-arm's widening share.
            // Its endpoint moves, though: the pass ramps `ctx[+0x6D0]` down by
            // `16 * step` before it arms (`0x801E4FFC..0x801E5014`), so the
            // pass before the RAM's chased a TR z endpoint that much further
            // out ([`capture_fade_end_shift`]).
            // `0x70` arms no framing (`0x801E50C8..0x801E50E8`: the
            // module tick, then `0x71`), so once the module's arm 0 has
            // built its own shot (`ctx[+0x279]` past `0`) and that shot
            // is still walking, the table the RAM holds is the one the
            // arm built once (Lippian's Kiss of Death, PROT 0955 arm 0,
            // walked back past the shot's origin onto the fade's framing:
            // `module_shot`). Before arm 0 the table is the last one `0x6F`
            // armed.
            let module_shot = action_state == CAPTURE_MODULE_STATE
                && game_anchors::u8_at(ram, ctx + 0x279) > 0
                && module_shot_walking(ram, ctx);
            // ... unless the arm re-arms its shot every pass
            // (`capture_shot_rearms_every_pass`: Scythe Wind's arms 3..=5,
            // Bloody Horns' 3..=6), which walks back on the re-arm's widening
            // share as a framing re-armed every pass does
            // (`battle_dohaty_nova_v2_scythe_wind_mid_cast`, arm 4 at step 4:
            // TR z `2940` stood `2840` two passes back, not the once-built
            // table's `2860`; `image` `.860` to `.997`).
            let module_rearms = module_shot
                && active.is_some_and(|actor| {
                    legaia_engine_cast::cast_module_ticks::capture_body_for_action(
                        game_anchors::u8_at(ram, actor + 0x1DF),
                    )
                    .is_some_and(|(entry, body)| {
                        legaia_engine_cast::cast_module_camera::capture_shot_rearms_every_pass(
                            entry,
                            body,
                            game_anchors::u8_at(ram, ctx + 0x279),
                        )
                    })
                });
            let module_shot = module_shot && !module_rearms;
            // The setup states ahead of the seed arm no framing either
            // (`0x00` / `0x0A` / `0x0B`): the finished actor's table walks on
            // at its own increment (`jou_nova_v3_pre_scythe_wind`: yaw `2251`
            // on `2` a vsync reads best at `2242`, where the re-arm's widening
            // share took it to `2233`).
            let unarmed_setup = game_anchors::u8_at(ram, ctx + 6) == 0xFF
                && PRE_SEED_STATES.contains(&action_state);
            // The re-armed framing's own walk back, and the pose on the oldest
            // pass's upper root where it has one (`displayed_cam_live_alt`).
            // The return state re-arms case 7 or 8 on every held pass
            // (`jal 0x801D5854` at `0x801E56C0`), and both build their table
            // with the action shots' divisor (`li a3,0xc` at `0x801D67CC` /
            // `0x801D6EF0`, `inc = ceil(gap / a3)` at `0x801D8464`), which
            // the largest increment's own estimate can miss
            // (`minigame_muscle_dome_retail_tornado_flame`: focus z gap `8` on
            // `2` at step `3` reads `7`).
            let shot_divisor = confirmed || action_state == camera_align::RETURN_STATE;
            let plain_walk = |steps: &[u8], alt: bool| {
                let walk_arm = walk_arm_prior_end(ram, ctx);
                let prior = walk_arm.unwrap_or_else(|| {
                    let summon = summon_route_prior_end(ram, ctx, action_state);
                    let pull_in = strike_pull_in_prior_end(ram, ctx);
                    std::array::from_fn(|k| summon[k].or(pull_in[k]))
                });
                let shift = {
                    let mut shift = walker_end_shift(ram, ctx)
                        .or_else(|| arrival_end_shift_confirmed(ram, ctx))
                        .unwrap_or([0; 9]);
                    shift[1] = walk_heading(ram, ctx)
                        .map(|h| h.end_shift)
                        .or_else(|| clip_clock_end_shift(ram, ctx))
                        .unwrap_or(shift[1]);
                    shift
                };
                let low = displayed_cam_live_steps(
                    ram,
                    ctx,
                    steps,
                    shot_divisor,
                    prior,
                    shift,
                    walk_arm.is_some(),
                );
                let high = alt
                    .then(|| {
                        displayed_cam_live_alt(
                            ram,
                            ctx,
                            steps,
                            shot_divisor,
                            prior,
                            shift,
                            walk_arm.is_some(),
                        )
                    })
                    .flatten();
                (low, high)
            };
            // The framings re-armed every pass on the walker's re-arm law carry
            // the second root to the image child: the magic band's (`0x29..=0x2E`,
            // case `0xA`) and the strike loop's (`0x1E`, case 7 at `0x801E36EC`).
            // The child takes the upper root only where its own forward replay
            // lands on it (`pick_displayed_roots`); a seated strike replay
            // rarely walks retail's sweep, so most strikes keep the lower
            // (`battle_nilboa_aluru_v2_strike` takes the upper pitch, `24` to
            // `26`, `image` `.991` to `.994`).
            let plain = displayed_module_drift_live(ram, ctx, action_state, &steps).is_none()
                && action_state != CAPTURE_FADE_STATE
                && !capture_fade_exit_pass(ram, ctx)
                && !module_shot
                && !unarmed_setup
                && !chain_terminator_pass(
                    ram,
                    ctx,
                    action_state,
                    steps.first().copied().unwrap_or(1),
                )
                && !module_rearms;
            let displayed_alt = (plain
                && ((0x29..=0x2E).contains(&action_state) || action_state == 0x1E))
                .then(|| plain_walk(&steps, true).1)
                .flatten();
            let walk = |steps: &[u8]| {
                if let Some(p) = displayed_module_drift_live(ram, ctx, action_state, steps) {
                    p
                } else if action_state == CAPTURE_FADE_STATE || capture_fade_exit_pass(ram, ctx) {
                    displayed_cam_live_steps(
                        ram,
                        ctx,
                        steps,
                        confirmed,
                        [None; 9],
                        capture_fade_end_shift(ram, ctx, steps),
                        false,
                    )
                } else if module_shot
                    || unarmed_setup
                    || chain_terminator_pass(
                        ram,
                        ctx,
                        action_state,
                        steps.first().copied().unwrap_or(1),
                    )
                {
                    displayed_module_cam_live(ram, ctx, steps)
                } else if module_rearms {
                    // The arm's shot divisor is the builder's `0xC`.
                    displayed_cam_live_steps(ram, ctx, steps, true, [None; 9], [0; 9], false)
                } else {
                    plain_walk(steps, false).0
                }
            };
            let mut shown = walk(&steps);
            // The Done arm's own pass: the pass before it was the strike
            // band's exit, which walked case 7's stale increments.
            if done_arm
                && steps.len() == 1
                && let Some(p) = done_arm_strike_walk_back(ram, ctx, shown, display_pass_steps(ram))
            {
                shown = p;
            }
            // A turning shot re-aims the live yaw a fixed `step * n` on every
            // pass and lands it inside that pass, so the RAM's yaw reads on
            // its endpoint and the passes back stood those steps behind it
            // (`battle_balden_swordie_v2_vacuum_slicer_mid_cast`, case `0xE`
            // at step `3`: yaw `2594` draws at `2570`).
            if let Some(active) = active
                && (0x2A..=0x2E).contains(&action_state)
                && game_anchors::u8_at(ram, active + 0x1DE) == 2
            {
                let shot = game_anchors::u8_at(ram, active + 0x1E1);
                // The accumulator `ctx[+0x87C]` climbs `8 * step` a pass, so a
                // shot younger than the walk back displays the framing it
                // replaced: `RetailBattle::retake_turning_pose`'s case.
                let vsyncs: i32 = steps.iter().map(|&s| i32::from(s.max(1))).sum();
                let accum = i32::from(game_anchors::u16_at(ram, ctx + 0x87C));
                if let Some(rate) = turning_shot_rate(shot)
                    && accum > 8 * vsyncs
                {
                    shown.yaw = (shown.yaw - (vsyncs * rate) as f32).rem_euclid(4096.0);
                }
            }
            // Where the walker tasks the pool still holds chain back across
            // the display lag, they name the pose on screen outright, and the
            // ease law's roots and endpoint shifts stand aside.
            let chained = std::env::var_os("LEGAIA_DIAG_S12_NO_WALKER_TASKS")
                .is_none()
                .then(|| {
                    // A shot re-armed every pass is the builder's `0xC`.
                    walker_tasks::displayed_pose_over(
                        ram,
                        ctx,
                        &lag_steps,
                        shown,
                        module_rearms.then_some(0xC),
                    )
                })
                .flatten();
            // A results frame saved inside its arming pass, before the walker
            // ran, holds the pass before's pose: the walk back along the
            // results table stops at none, and the display stands one walk
            // further back on the tasks before it
            // (`walker_tasks::displayed_raw_pose_unwalked`). The chain over
            // an empty lag names the RAM's pose, which this replaces.
            let unwalked = (results_passes_back(ram, ctx, DISPLAY_LAG_PASSES) == Some(0))
                .then(|| {
                    walker_tasks::displayed_pose_unwalked_over(
                        ram,
                        ctx,
                        recent_pass_steps(ram)[1],
                        shown,
                    )
                })
                .flatten();
            let proven = chained.is_some() && unwalked.is_none() && walker_tasks::floor_proven();
            let open_words = if proven {
                walker_tasks::floor_open_words()
            } else {
                Vec::new()
            };
            let chained = unwalked.or(chained);
            if let Some(p) = chained {
                shown = p;
            }
            let chained = chained.is_some();
            // A re-arm every pass leaves increment `0` on a word already on
            // its endpoint. So a table that still carries one for a word the
            // floor of the pass before the RAM's shows landed was not armed
            // since: it was built once, and walks its own increments back, not
            // a re-arm's widening share
            // (`battle_taiku_thermo_void_accessories_mid_cast`, arm 2: pitch
            // `3936` on `-1` a pass back, TR z `1703` two passes back of
            // `1647` on `-7` at step `4`, `1715` by the share).
            let shown_once = (!chained && lag_steps.len() == usize::from(DISPLAY_LAG_PASSES))
                .then(|| {
                    let first = displayed_module_cam_live(ram, ctx, &lag_steps[..1]);
                    (camera_align::table_holds_a_landed_word(ram, ctx)
                        && super::camera_pool::on_older_floor(ram, &first) == Some(true))
                    .then(|| {
                        let run = |s: &[u8]| s.iter().map(|&s| i32::from(s.max(1))).sum();
                        // ... and dates its landed words, where the pool
                        // still holds the task it was armed over.
                        walker_tasks::once_built_pose(
                            ram,
                            ctx,
                            run(&lag_steps),
                            run(&lag_steps[..1]),
                        )
                        .map_or_else(
                            || displayed_module_cam_live(ram, ctx, &lag_steps),
                            |raw| walker_tasks::lay_raw_pose(raw.map(Some), shown),
                        )
                    })
                })
                .flatten();
            if let Some(p) = shown_once {
                shown = p;
            }
            // A focus word the walk back left on its endpoint, under a shot
            // re-armed every pass, is one the chain could not name: the
            // newer task landed it. Scythe Wind's arm 4 walks it from arm 3's
            // framing, so the arm's own re-arm walk names it
            // (`scythe_wind_arm4_focus_x`).
            if module_rearms
                && let Some(x) = scythe_wind_arm4_focus_x(ram, ctx, active, &lag_steps)
                && shown.focus[0] as i32
                    == i32::from(game_anchors::i16_at(ram, SCYTHE_WIND_PIN_VICTIM_X))
            {
                shown.focus[0] = x;
            }
            let mut further_steps = steps.clone();
            further_steps.push(steps.last().copied().unwrap_or(frame_step(ram)));
            let further_vsyncs = further_steps.iter().map(|&s| u32::from(s.max(1))).sum();
            // Where the walker tasks named the displayed pose, they name the
            // pass before it too, which is the one the ghost pass read: the
            // RAM's table walked a pass further back is a pose a follow
            // re-armed every pass never stood on
            // (`battle_tunnelc_xain_bloody_horns_mid_cast`: the table walk
            // puts the yaw at `2578`, where Noa clears the radius; the
            // chain's pass stands at `3090`, ten units off the shown `3100`,
            // and ghosts her as retail draws her).
            let further = chained
                .then(|| {
                    let mut lag = lag_steps.clone();
                    lag.push(lag_steps.last().copied().unwrap_or(frame_step(ram)));
                    walker_tasks::displayed_pose_over(
                        ram,
                        ctx,
                        &lag,
                        shown,
                        module_rearms.then_some(0xC),
                    )
                })
                .flatten()
                .unwrap_or_else(|| walk(&further_steps));
            let ghost =
                displayed_ghost_pose(ram, ctx, action_state, shown, further, further_vsyncs);
            // The second root only where the shown pose is the plain walk's
            // own (no later rule moved it).
            let alt = displayed_alt.filter(|_| !chained && shown == plain_walk(&steps, false).0);
            (
                shown,
                ghost,
                alt,
                walk_entry_poses(ram, ctx, &steps),
                chained,
                proven,
                open_words,
            )
        };
        Ok(Self {
            party_count,
            monster_count,
            flow: game_anchors::u8_at(ram, ctx + 6),
            action_state,
            run_state: game_anchors::u8_at(ram, RUN_STATE),
            stage_id: game_anchors::u8_at(ram, STAGE_ID),
            // The latched scripted-fight byte `ctx[+0x287]`, not the bit it
            // was latched from: battle setup stores `(0x8007BD60 >> 5) & 4`
            // once (`FUN_800513F0`), and the action SM's `0x5A` wipe scans
            // clear `0x8007BD60 & 0x80` at the end of an action, so a state
            // saved past the first action reads the source bit clear on a
            // scripted fight (115 of 460 library battle states).
            scripted: game_anchors::u8_at(ram, ctx + 0x287) != 0,
            stage_variant: game_anchors::u8_at(ram, PER_BATTLE_FLAGS) & 0x1F,
            map_define: game_anchors::u16_at(ram, MAP_DEFINE),
            special_word: game_anchors::u32_at(ram, 0x8007_BAC0),
            keep_backdrop_object_1: game_anchors::u8_at(ram, KEEP_BACKDROP_OBJECT_1) != 0,
            mystic_shield: game_anchors::u32_at(ram, MYSTIC_SHIELD_HANDLE) != 0,
            cast_parts: retail_cast_parts(ram),
            draw_rand: displayed_draw_rand(ram),
            part_ages: retail_part_ages(ram),
            action_fx_parts: retail_action_fx_parts(ram),
            effect_children: retail_effect_children(ram),
            effect_children_ram: retail_effect_children_ram(ram),
            effect_masters_ram: retail_effect_masters_ram(ram),
            ghost_ring: retail_ghost_ring(ram, party_count, monster_count),
            backdrop_slot_1_yaw: game_anchors::u16_at(ram, BACKDROP_SLOT_1_YAW),
            split_names: split_names(ram, &monster_ids),
            monster_ids,
            seat_chars: (0..u32::from(party_count))
                .map(|s| game_anchors::u8_at(ram, SEAT_CHARS + s))
                .collect(),
            record_hp_max: (0..u32::from(party_count))
                .map(|s| {
                    // The seat's word is 1-based: `0` names no record.
                    u32::from(game_anchors::u8_at(ram, SEAT_CHARS + s))
                        .checked_sub(1)
                        .map_or(0, |i| {
                            game_anchors::u16_at(ram, 0x8008_4708 + i * 0x414 + 0x104)
                        })
                })
                .collect(),
            changed_stats: (0..party_count)
                .filter_map(|s| {
                    let at = |a| game_anchors::u16_at(ram, a);
                    let char_id = game_anchors::u8_at(ram, SEAT_CHARS + u32::from(s));
                    let record = 0x8008_4708 + u32::from(char_id.checked_sub(1)?) * 0x414;
                    let actor = game_anchors::u32_at(ram, 0x801C_9370 + u32::from(s) * 4);
                    if !(0x8000_0000..0x8020_0000).contains(&actor) {
                        return None;
                    }
                    let stats: [u16; 10] =
                        std::array::from_fn(|k| at(actor + 0x158 + k as u32 * 2));
                    (stats[1] != at(record + 0x112) || stats[9] != at(record + 0x11A))
                        .then_some((s, stats))
                })
                .collect(),
            record_mp_max: (0..u32::from(party_count))
                .map(|s| {
                    u32::from(game_anchors::u8_at(ram, SEAT_CHARS + s))
                        .checked_sub(1)
                        .map_or(0, |i| {
                            game_anchors::u16_at(ram, 0x8008_4708 + i * 0x414 + 0x108)
                        })
                })
                .collect(),
            party_categories: (0..u32::from(party_count))
                .map(|s| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + s * 4);
                    if in_ram(p) {
                        game_anchors::u8_at(ram, p + 0x1DE)
                    } else {
                        0
                    }
                })
                .collect(),
            party: (0..u32::from(party_count))
                .map(|s| combatant(ram, s))
                .collect(),
            party_hp_shown: (0..u32::from(party_count))
                .map(|s| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + s * 4);
                    in_ram(p).then(|| {
                        (
                            game_anchors::u16_at(ram, p + 0x172),
                            game_anchors::u32_at(ram, p + 0x10) as i32,
                        )
                    })
                })
                .collect(),
            action_fx_parts_ram: ram_action_fx_parts(ram),
            tint_blends: (0..7u32)
                .map(|s| displayed_tint_blend(ram, s, display_lag_vsyncs(ram)))
                .collect(),
            dim_lanes: (0..7u32)
                .filter_map(|s| {
                    displayed_dim_lanes(ram, s, display_lag_vsyncs(ram))
                        .map(|(b, l)| (s as u8, b, l))
                })
                .collect(),
            arm_lanes: (0..7u32)
                .filter_map(|s| {
                    displayed_arm_lanes(ram, s, display_lag_vsyncs(ram)).map(|l| (s as u8, l))
                })
                .collect(),
            monsters: (0..u32::from(monster_count))
                .map(|m| combatant(ram, 3 + m))
                .collect(),
            active_actor,
            queued_action: active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1DF)),
            target_code: active.map_or(0, |p| seed_target_code(ram, ctx, p)),
            queued_category: active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1DE)),
            queued_shot: active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1E1)),
            summon_fade: summon_fade(ram),
            display_lag: retake_lag_vsyncs(ram, ctx),
            display_phase_lag: displayed_lag_vsyncs(ram),
            arrival_cue: arrival_columns(ram),
            arrival_pos: arrival_column_position(ram),
            dohati_gauge: dohati_gauge(ram),
            display_pass_lag: display_pass_steps(ram).iter().map(|&s| u16::from(s)).sum(),
            display_pass_backdrop_wind: display_pass_steps(ram)
                .iter()
                .map(|&s| u16::from(s >> 1))
                .sum(),
            display_pass_yaw_drift: display_pass_steps(ram)
                .iter()
                .map(|&s| legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(s))
                .sum(),
            display_wait_yaw_back: wait_arm_yaw_back(ram, ctx),
            display_fade_lag: displayed_fade_lag_vsyncs(ram),
            frame_step: frame_step(ram),
            step_run: newest_step_run(ram),
            ran_step_run: ran_step_run(ram),
            cost_ring: frame_cost_ring(ram),
            step_run_start: active.and_then(|p| {
                let (_, n) = newest_step_run(ram);
                let n = n as u32;
                if !in_ram(p) || n >= 16 {
                    return None;
                }
                // The body's own advances bound the run: the cursor ring
                // advances by the same amount every pass of a run
                // (`battle_melee_hit_spark`: eight advances of 12, then 8).
                // A pass advances by the frame before it, so the first long
                // frame was opened by the pass before the first long
                // advance - the ninth step-3 entry the history holds - and
                // that pass read the cursor one slot further back (`24`,
                // where the first advance of 12 left `32`). The seed opens
                // its frame on the pass whose action SM reads that cursor.
                let id = game_anchors::u8_at(ram, p + RING_ID);
                let at = |i: u32| i32::from(game_anchors::u16_at(ram, p + RING_CURSOR + i * 2));
                let adv = at(0) - at(1);
                let body = (0..n)
                    .take_while(|&i| {
                        at(i) - at(i + 1) == adv
                            && game_anchors::u8_at(ram, p + RING_ID + i + 1) == id
                    })
                    .count() as u32;
                let opener = body + 1;
                (adv > 0
                    && body > 0
                    && opener < RING_SLOTS
                    && game_anchors::u8_at(ram, p + RING_ID + opener) == id)
                    .then(|| (game_anchors::u8_at(ram, p + 0x1D9), at(opener)))
            }),
            cam_accum: game_anchors::u32_at(ram, ctx + 0x87C),
            band_word: game_anchors::i16_at(ram, ctx + 0x6D8),
            caster_clip: active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1D9)),
            caster_cursor: active
                .map(|p| game_anchors::u32_at(ram, p + 0x22C))
                .filter(|&node| in_ram(node))
                .map_or(0, |node| game_anchors::u16_at(ram, node + 0x68)),
            arrival_walk_cursor: arrival_walk_cursor(ram, u32::from(active_actor)),
            caster_latched: active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1DB)),
            walk_yaw_base: game_anchors::u16_at(ram, ctx + 0x6DA),
            cast_start_cam: None,
            cast_ground: None,
            cast_idle: None,
            swing_reseed_entry: active_actor < 3 && {
                let table =
                    game_anchors::u32_at(ram, PARTY_ENTRY_TABLES + u32::from(active_actor) * 4);
                in_ram(table)
                    && (0..PARTY_ENTRY_SLOTS).any(|slot| {
                        let e = game_anchors::u32_at(ram, table + slot * 4);
                        in_ram(e) && game_anchors::u8_at(ram, e + 0x87) == 2
                    })
            },
            ring_steps: recent_pass_steps(ram),
            party_combo_vsyncs: None,
            backdrop_cue: {
                let rec = game_anchors::u32_at(ram, ctx + 0x106C);
                in_ram(rec).then(|| game_anchors::u16_at(ram, rec + 0x78))
            },
            backdrop_latch: game_anchors::u8_at(ram, ctx + 0x243),
            track_coin: game_anchors::u8_at(ram, ctx + 0x26D) & 1,
            gimard_countdown: game_anchors::u32_at(
                ram,
                legaia_engine_cast::cast_module_camera::GIMARD_COUNTDOWN_VA,
            ) as i32,
            theeder_settle: game_anchors::u32_at(
                ram,
                legaia_engine_cast::cast_module_camera::THEEDER_SETTLE_VA,
            ) as i32,
            theeder_trail: game_anchors::u32_at(
                ram,
                legaia_engine_cast::cast_module_camera::THEEDER_TRAIL_COUNT_VA,
            ) as u8,
            cam_style: game_anchors::u8_at(ram, ctx + 0xD),
            prior_framing: prior_framing(ram, ctx),
            cam_tween: retail_cam_tween(ram, ctx),
            cam_tween_steps: std::array::from_fn(|k| {
                game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k as u32 * 4)
            }),
            older_floor: super::camera_pool::older_ground_quads(ram, ctx),
            turn_cursor: game_anchors::u8_at(ram, ctx + 0x1A),
            round: game_anchors::u8_at(ram, ctx + 0x28A),
            ambient_word: game_anchors::u8_at(ram, 0x8007_B7B0),
            cam_depth: game_anchors::u16_at(ram, ctx + 0x6D0),
            seat_category: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| game_anchors::u8_at(ram, p + 0x1DE))
                })
                .collect(),
            recent_steps: recent_pass_steps(ram),
            displayed_cam_live,
            displayed_cam_alt,
            displayed_cam_chained,
            displayed_cam_proven,
            displayed_open_words,
            walk_entry_poses,
            displayed_ghost_pose,
            displayed_cam_end: {
                // The endpoints the displayed frame's own pass chased, where
                // a walker moved them ([`walker_end_shift`]): the image child
                // stands the walker on the displayed ground, and its framing
                // arms those.
                let (_, end) = retail_cam_tween(ram, ctx);
                walker_end_shift(ram, ctx).map_or(end, |s| {
                    legaia_engine_camera::projection::BattleCamPose {
                        focus: [
                            end.focus[0] - s[6] as f32,
                            end.focus[1] - s[7] as f32,
                            end.focus[2] - s[8] as f32,
                        ],
                        ..end
                    }
                })
            },
            displayed_module_cam_live: displayed_module_cam_live(
                ram,
                ctx,
                &display_pass_steps(ram)[..usize::from(DISPLAY_LAG_PASSES).min(2)],
            ),
            cam_landed: camera_landed(ram, ctx),
            cam_drift_owned: displayed_module_drift_live(
                ram,
                ctx,
                game_anchors::u8_at(ram, ctx + 7),
                &[1],
            )
            .is_some(),
            menu_glide_left: displayed_menu_glide_left(
                ram,
                ctx,
                pass_steps(ram).iter().map(|&s| u16::from(s)).sum(),
            ),
            menu_glide_left_live: displayed_menu_glide_left(ram, ctx, 0),
            menu_glide_pose: displayed_menu_glide_pose(
                ram,
                ctx,
                pass_steps(ram).iter().map(|&s| u16::from(s)).sum(),
            ),
            camera_option: game_anchors::u8_at(ram, BATTLE_CAMERA_OPTION),
            sound_option: game_anchors::u8_at(ram, SOUND_OPTION),
            battle_id: game_anchors::u8_at(ram, BATTLE_ID_WORD),
            ai_counter: game_anchors::u32_at(ram, 0x801C_8FE4),
            death_game_table: std::array::from_fn(|i| {
                game_anchors::u32_at(ram, DEATH_GAME_TABLE + 4 * i as u32)
            }),
            hud_glides_landed: (0..HUD_GLIDE_SLOTS).all(|s| {
                game_anchors::u8_at(ram, ctx + HUD_GLIDE_TABLE + s * HUD_GLIDE_STRIDE) == 0
            }),
            combo_close: combo_close_values(ram, ctx),
            hud_glides_ram: hud_glide_seats(ram, ctx, 0),
            trail_scratch: trail_scratch(ram),
            hud_glides: {
                // Taken back over the two passes' own steps, as the
                // round-prompt and landed seats below are: a glide's
                // `elapsed` advances by each pass's step.
                // `zeto_call_wave_mid_cast`'s message bar reads `11` in the
                // RAM, `7` in the older ordering table (a step-`4` pass) and
                // `3` on screen, where twice the history's step-`3` word
                // would put it at `5`.
                let lag: u16 = pass_steps(ram).iter().map(|&s| u16::from(s)).sum();
                let mut seats = hud_glide_seats(ram, ctx, lag);
                // A round prompt whose open glide the table has already
                // cleared can still be unfolding on screen.
                if game_anchors::u8_at(ram, ctx + 6) == 0x1E
                    && seats.is_empty()
                    && let Some(seat) = round_prompt_pool_seat(ram, display_pass_steps(ram)[1])
                {
                    seats.push(seat);
                }
                // Retired records that landed on the frozen pass, still
                // mid-glide on screen.
                // The combo cluster, retired in the RAM but gliding on screen.
                if let Some(seat) = combo_cluster_timer_seat(ram, ctx, display_lag_vsyncs(ram))
                    && !seats.iter().any(|s| s.target == seat.target)
                {
                    seats.push(seat);
                }
                for seat in attack_arm_glide_seats(ram, ctx)
                    .into_iter()
                    .chain(spirit_band_glide_seats(ram, ctx, displayed_lag_vsyncs(ram)))
                    .chain(landed_glide_pool_seats(ram, ctx, display_pass_steps(ram)))
                {
                    if !seats.iter().any(|s| s.target == seat.target) {
                        seats.push(seat);
                    }
                }
                // The confirm's chips the `0xFE` arm drained, still leaving
                // the screen on the displayed frame.
                let mut steps = recent_pass_steps(ram);
                steps[..2].copy_from_slice(&display_pass_steps(ram));
                if let Some(seat) = commit_exit_pool_seat(ram, &steps)
                    && !seats.iter().any(|s| s.target == seat.target)
                {
                    seats.push(seat);
                }
                seats
            },
            popup_cells: displayed_popup_cells(ram),
            popup_law: displayed_popup_law(ram),
            popup_age: popup_age_seat(ram, ctx, display_lag_vsyncs(ram), frame_step(ram)),
            spirit_gauge: retail_spirit_gauge(ram, ctx, active, display_lag_vsyncs(ram)),
            arts_list: retail_arts_list(ram, ctx),
            hud_close_seats: (0..HUD_GLIDE_SLOTS)
                .any(|s| {
                    let r = ctx + HUD_GLIDE_TABLE + s * HUD_GLIDE_STRIDE;
                    game_anchors::u8_at(ram, r) != 0
                        && matches!(
                            [
                                game_anchors::i16_at(ram, r + 4),
                                game_anchors::i16_at(ram, r + 6)
                            ],
                            [16, -26] | [_, 234] | [328, 172]
                        )
                })
                .then(|| {
                    let actor = game_anchors::u8_at(ram, ctx + 0x13);
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(actor.min(7)) * 4);
                    let struck = in_ram(p).then(|| game_anchors::u8_at(ram, p + 0x1DD));
                    (
                        actor,
                        game_anchors::u8_at(ram, ctx + 0x20),
                        struck.filter(|&t| t < 8),
                    )
                }),
            hud_glides_unseen: {
                let lag = display_lag_vsyncs(ram);
                let live: Vec<u8> = (0..HUD_GLIDE_SLOTS)
                    .map(|s| ctx + HUD_GLIDE_TABLE + s * HUD_GLIDE_STRIDE)
                    .filter(|&r| game_anchors::u8_at(ram, r) != 0)
                    .map(|r| game_anchors::u8_at(ram, r + 1))
                    .collect();
                !live.is_empty() && live.iter().all(|&e| u16::from(e) < lag)
            },
            select_attack: game_anchors::u8_at(ram, SELECT_ATTACK_OPTION),
            entry_counter: game_anchors::u8_at(ram, ENTRY_COUNTER),
            absorbed_seru: game_anchors::u8_at(ram, ctx + 0x269),
            magic_level_up: game_anchors::u8_at(ram, ctx + 0x26) == MAGIC_LEVEL_BANNER,
            strike_cursor: game_anchors::u8_at(ram, ctx + 0x15),
            strike_stream_steer: false,
            strike_aim_steer: false,
            party_spare: false,
            round_pin: true,
            pose_seat: false,
            approach_terms: (
                game_anchors::u16_at(ram, ctx + 0x6D2) as i16,
                game_anchors::u16_at(ram, ctx + 0x6D4) as i16,
            ),
            acting_attack: active.map_or(0, |p| game_anchors::u16_at(ram, p + 0x158)),
            committed_queue: std::array::from_fn(|i| {
                active.map_or(0, |p| game_anchors::u8_at(ram, p + 0x1DF + i as u32))
            }),
            // A queue of bare direction swings was entered too: it rebuilds
            // through `Command`, where `Auto` would build its own queue and
            // play another action (`battle_rikuroa_party_vahn_chain_open`
            // holds `0E 0F 0E` and Auto's replay struck a single art clip).
            // So is one still waiting in `0x0A` for the seed pass to tokenize
            // it (`party_battle_vahn_hyper_elbow_pre`, `0C 0D 0C`), unless the
            // seat's Auto flag `ctx[+0x266 + seat]` says who built it, and one
            // walking in through `0x14..=0x19`, its first swing still ahead.
            arts_queue: active.is_some_and(|p| {
                let starter = (0..0x10)
                    .any(|i| matches!(game_anchors::u8_at(ram, p + 0x1DF + i), 0x19 | 0x1A));
                starter
                    || (match game_anchors::u8_at(ram, ctx + 7) {
                        0x0A | 0x14..=0x19 => {
                            active_actor < 3
                                && game_anchors::u8_at(ram, ctx + 0x266 + u32::from(active_actor))
                                    == 0
                        }
                        state => matches!(state, 0x1E..=0x20),
                    } && matches!(game_anchors::u8_at(ram, p + 0x1DF), 0x0C..=0x0F))
            }),
            acting_gauge: active.map(|p| {
                (
                    game_anchors::u16_at(ram, p + 0x154),
                    game_anchors::u16_at(ram, p + 0x156),
                )
            }),
            acting_spd: active.map(|p| {
                (
                    game_anchors::u16_at(ram, p + 0x164),
                    game_anchors::u16_at(ram, p + 0x166),
                )
            }),
            span_gate: span_gate(ram, ctx),
            // A win's pose byte: on a party wipe the sequencer frames the
            // monster that landed the blow and picks no pose (the pick is
            // phase 0's, which only a monster wipe runs), so the monster's
            // `+0x1DB` is no pose the engine's twin can match.
            win_pose: (span_gate(ram, ctx).is_end() && active_actor < 3)
                .then(|| active.map(|p| game_anchors::u8_at(ram, p + 0x1DB)))
                .flatten(),
            module_phase: game_anchors::u8_at(ram, ctx + 0x279),
            sideband_stage: game_anchors::u8_at(ram, ctx + 0x276),
            caster_latch: game_anchors::u32_at(
                ram,
                0x801C_8FE0 + (u32::from(active_actor) + 1) * 4,
            ),
            action_hits: action_hits(ram, ctx),
            action_hit_sequence: action_hit_sequence(ram, ctx),
            clip_pushes: clip_own_pushes(ram, ctx),
            combo_total: u32::from(game_anchors::u16_at(ram, COMBO_TOTAL)),
            open_string_sum: open_string_sum(
                ram,
                active.map_or(0, |p| seed_target_code(ram, ctx, p)),
            ),
            entry_latches: Vec::new(),
            entry_lowers: Vec::new(),
            entry_park: None,
            resident_shiny_seru: false,
            harvest_pacing: false,
            inflight_idle: [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
            // Only where the close-up's three-frame tween lands inside a pass
            // (`SUMMON_CAST_TWEEN_FRAMES`): on a shorter step the focus is
            // still walking toward the pair when the pass draws, a
            // position the tween's history decides and this reader does
            // not walk.
            summon_focus: active
                .filter(|_| {
                    use legaia_engine_battle_vm::battle_cam_script::{
                        SUMMON_CAST_STATES, SUMMON_CAST_TWEEN_FRAMES,
                    };
                    SUMMON_CAST_STATES.contains(&action_state)
                        && display_pass_steps(ram)
                            .iter()
                            .all(|&s| u32::from(s) >= SUMMON_CAST_TWEEN_FRAMES)
                })
                .and_then(|p| super::framing_body::displayed_framing_body(ram, p)),
            // `FUN_801DC0A0` case `0x12` re-arms the close-up every pass from
            // the live eye, so the replay's eye carries whatever its own
            // earlier passes left: on step `2` every increment is even and a
            // unit's parity never leaves the chain. The walker tasks hold
            // retail's own passes back to the displayed one.
            summon_eye: {
                use legaia_engine_battle_vm::battle_cam_script::SUMMON_CAST_STATES;
                SUMMON_CAST_STATES
                    .contains(&action_state)
                    .then(|| {
                        let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
                        super::walker_tasks::displayed_raw_pose_on(
                            ram,
                            ctx,
                            &display_pass_steps(ram),
                            None,
                        )
                    })
                    .flatten()
                    .map(|p| [p[3], p[4], p[5]])
            },
            // The module's sweeps knock the victims back a pass at a time on
            // retail's own steps; the position ring keeps one pair a pass,
            // so the displayed frame's ground is its slot two.
            module_band_ground: if matches!(action_state, 0x35 | 0x36) {
                (3..8u32)
                    .filter_map(|slot| {
                        let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                        (in_ram(p) && game_anchors::u16_at(ram, p + 0x14C) != 0).then(|| {
                            let at = p + POSITION_RING + DISPLAYED_FRAMES_BACK * 8;
                            (
                                slot as u8,
                                game_anchors::u32_at(ram, at) as i32 as i16,
                                game_anchors::u32_at(ram, at + 4) as i32 as i16,
                            )
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            },
            clip_cursors: (0..8u32)
                .filter_map(|slot| displayed_clip_cursor(ram, slot))
                .collect(),
            captured: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    let h = |o: u32| game_anchors::u16_at(ram, p + o) as i16;
                    // The acting seat stands where the RAM's case-7 arm framed
                    // it ([`strike_framed_body`]).
                    let body = strike_framed_body(ram, ctx)
                        .filter(|&(seat, _)| seat == slot)
                        .map_or([h(0x3C), h(0x40)], |(_, b)| b);
                    in_ram(p).then(|| {
                        (
                            [h(0x34), h(0x38)],
                            body,
                            game_anchors::u8_at(ram, p + 0x1D9),
                            if slot >= 3 {
                                let rec = game_anchors::u32_at(ram, 0x801C_9348 + (slot - 3) * 4);
                                if in_ram(rec) {
                                    game_anchors::u8_at(ram, rec + 0x1F)
                                } else {
                                    0
                                }
                            } else {
                                0
                            },
                        )
                    })
                })
                .collect(),
            make_way_countdown: game_anchors::u16_at(ram, ctx + 0x6D6) as i16,
            displayed_ground: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    let at = p + POSITION_RING + DISPLAYED_FRAMES_BACK * 8;
                    // A frozen idle pushes no history: its ring holds where
                    // it stood before the stone (`battle_korb2_warhalf_strike`'s
                    // Noa), its live pair where the frame drew it.
                    if in_ram(p) && frozen_idle(ram, p) {
                        return Some([
                            game_anchors::i16_at(ram, p + 0x34),
                            game_anchors::i16_at(ram, p + 0x38),
                        ]);
                    }
                    in_ram(p).then(|| {
                        [
                            game_anchors::u32_at(ram, at) as i32 as i16,
                            game_anchors::u32_at(ram, at + 4) as i32 as i16,
                        ]
                    })
                })
                .collect(),
            arm_ground: {
                let p = game_anchors::u32_at(
                    ram,
                    ACTOR_TABLE + u32::from(game_anchors::u8_at(ram, ctx + 0x13)) * 4,
                );
                let at = p + POSITION_RING + 8;
                in_ram(p).then(|| {
                    [
                        game_anchors::u32_at(ram, at) as i32 as i16,
                        game_anchors::u32_at(ram, at + 4) as i32 as i16,
                    ]
                })
            },
            approach_start: approach_start(ram, ctx),
            displayed_strike_heading: walk_heading(ram, ctx).map(|h| h.displayed),
            displayed_loop_heading: std::env::var_os("LEGAIA_DIAG_S2C_NO_LOOP_HEADING")
                .is_none()
                .then(|| {
                    walker_tasks::strike_heading_back(
                        ram,
                        ctx,
                        &display_pass_steps(ram)
                            [..usize::from(display_phase(ram).back.clamp(1, 2))],
                    )
                })
                .flatten(),
            displayed_walk_heading: displayed_walk_heading(ram, ctx)
                .or_else(|| displayed_cast_begin_heading(ram, ctx)),
            displayed_clips: (0..8u32)
                .map(|slot| displayed_monster_clip(ram, slot))
                .collect(),
            party_clips: (0..3u32)
                .map(|slot| {
                    let shown = party_ring_clip(ram, slot, DISPLAYED_FRAMES_BACK)?;
                    let live = party_ring_clip(ram, slot, 0)?;
                    Some((shown, live.0))
                })
                .collect(),
            displayed_move_labels: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    let shown =
                        game_anchors::u32_at(ram, p + RING_RECORD + DISPLAYED_FRAMES_BACK * 4);
                    if slot < 3 || !in_ram(p) || !in_ram(shown) {
                        0
                    } else {
                        game_anchors::u8_at(ram, shown + 0x77)
                    }
                })
                .collect(),
            displayed_recommit: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p)
                        && (0..DISPLAYED_FRAMES_BACK).any(|k| {
                            let id = |k: u32| game_anchors::u8_at(ram, p + RING_ID + k);
                            let cur = |k: u32| game_anchors::u16_at(ram, p + RING_CURSOR + k * 2);
                            id(k) != id(k + 1) || cur(k) < cur(k + 1)
                        })
                })
                .collect(),
            ground: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| {
                        [
                            game_anchors::u16_at(ram, p + 0x34) as i16,
                            game_anchors::u16_at(ram, p + 0x38) as i16,
                        ]
                    })
                })
                .collect(),
            facing: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| game_anchors::u16_at(ram, p + 0x46) & 0xFFF)
                })
                .collect(),
            seat_targets: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| game_anchors::u8_at(ram, p + 0x1DD))
                })
                .collect(),
            turn_owner: game_anchors::u8_at(ram, ctx + NEXT_ACTOR),
            formation_latch: game_anchors::u8_at(ram, ctx + 0x291),
            gauge_actor: {
                let char_index = game_anchors::u8_at(ram, 0x8007_BD00);
                (0..3u32)
                    .find(|&seat| {
                        game_anchors::u8_at(ram, 0x8007_BD10 + seat).wrapping_sub(1) == char_index
                    })
                    .map(|seat| seat as u8)
            },
            queued_strikes: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    (in_ram(p) && game_anchors::u8_at(ram, p + 0x1DE) == 3).then(|| {
                        let swings =
                            std::array::from_fn(|i| game_anchors::u8_at(ram, p + 0x1DF + i as u32));
                        (game_anchors::u8_at(ram, p + 0x1DD), swings)
                    })
                })
                .collect(),
            init_keys: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| game_anchors::u16_at(ram, p + 0x16C))
                })
                .collect(),
            defeat_lanes: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    (in_ram(p)
                        && game_anchors::u8_at(ram, p + 0x21C)
                            == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE)
                        .then(|| game_anchors::u32_at(ram, p + 4))
                })
                .collect(),
            status: (0..8u32)
                .map(|slot| {
                    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
                    in_ram(p).then(|| game_anchors::u16_at(ram, p + 0x16E))
                })
                .collect(),
            timed_message: {
                let hold = game_anchors::u32_at(ram, TIMED_MESSAGE_HOLD) as i32;
                let va = game_anchors::u32_at(ram, TIMED_MESSAGE_WORD);
                (hold > 0 && va != 0).then_some((va, hold.min(i32::from(i16::MAX)) as i16))
            },
            target_plate_cleared: game_anchors::u32_at(ram, TARGET_PLATE_WORD) == 0,
            results_drop: results_drop(ram, ctx),
            spoils_caption: game_anchors::u8_at(ram, ctx + 0x18)
                == legaia_engine_battle::battle_steal::STEAL_CAPTION_ELEMENT,
            target_fade_lane: active.and_then(|p| {
                let t = game_anchors::u8_at(ram, p + 0x1DD);
                let tp = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(t.min(7)) * 4);
                (t < 8 && in_ram(tp) && game_anchors::u8_at(ram, tp + 0x21C) == DEFEAT_FADE_STATE)
                    .then(|| (game_anchors::u32_at(ram, tp + 4) & 0x3FF) as u16)
            }),
            target_fade_clip: active.and_then(|p| {
                let t = game_anchors::u8_at(ram, p + 0x1DD);
                let tp = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(t.min(7)) * 4);
                if t >= 8
                    || !in_ram(tp)
                    || game_anchors::u8_at(ram, tp + 0x21C) != DEFEAT_FADE_STATE
                {
                    return None;
                }
                let lane = (game_anchors::u32_at(ram, tp + 4) & 0x3FF) as u16;
                // The displayed frame's cursor, the one the image child
                // seats the body on.
                let (_, clip, cursor) = displayed_clip_cursor(ram, u32::from(t))?;
                (lane == FADE_LANE_NEUTRAL && clip != 0)
                    .then(|| (clip, cursor.clamp(0, i32::from(u16::MAX)) as u16))
            }),
        })
    }
}

/// A defeat-fade colour lane before its first step: the fade walks each
/// 10-bit lane of `+0x04` down from `0x200`.
const FADE_LANE_NEUTRAL: u16 = 0x200;

/// The timed message's hold `0x801F6964` (`FUN_80046A20` counts it down).
pub(super) const TIMED_MESSAGE_HOLD: u32 = 0x801F_6964;
/// Record `0x66`'s content word, `0x80076C10 + 0x66 * 0x18 + 0x14`.
pub(super) const TIMED_MESSAGE_WORD: u32 = 0x8007_75B4;
/// Record `0x51`'s content word, `0x80076C10 + 0x51 * 0x18 + 0x14`.
pub(super) const TARGET_PLATE_WORD: u32 = 0x8007_73BC;

/// The static spell table's records (`DAT_800754C8`, 12-byte stride); the
/// target shape is the record's `+2` byte (`docs/formats/spell-table.md`).
const SPELL_TABLE: u32 = 0x8007_54C8;
/// Spell target shape bits: ally side, all on that side.
const SHAPE_ALL_ALLIES: u8 = 0x22;

/// The acting seat's target byte as its action **seed** read it.
///
/// The magic band rewrites a group code in place once a lone combatant is
/// left on that side (`0x801E4298..0x801E4334`): `8` becomes
/// `ctx[+0x24A] - 1` (`sb t2,0x1dd(s3)` at `0x801E431C`) and `9` becomes
/// `ctx[+0x24B]` (`0x801E42D0`), the census's sole-survivor latches. A
/// capture past that point holds the slot, while the replay starts at the
/// seed, which tests the byte once: a party-wide cast seeded on the slot
/// opens the target's readout bar, which retail's seed on `8` never does
/// (`evolved_0x91_midcast`, Holy Eyes from a lone Vahn). So a Magic action
/// whose spell is all-allies and whose byte is the lone member's slot is
/// handed back as `8`. The `9` arm is left as read: no capture shows what
/// an all-enemies replay on the code would change.
pub(super) fn seed_target_code(ram: &[u8], ctx: u32, actor: u32) -> u8 {
    let raw = game_anchors::u8_at(ram, actor + 0x1DD);
    let magic = game_anchors::u8_at(ram, actor + 0x1DE)
        == legaia_engine_battle_vm::battle_action::ActionCategory::Magic.as_byte();
    if !magic {
        return raw;
    }
    let spell = u32::from(game_anchors::u8_at(ram, actor + 0x1DF));
    let shape = game_anchors::u8_at(ram, SPELL_TABLE + spell * 12 + 2);
    let lone_party = game_anchors::u8_at(ram, ctx + 0x24A);
    if shape & SHAPE_ALL_ALLIES == SHAPE_ALL_ALLIES && lone_party != 0 && raw == lone_party - 1 {
        legaia_engine_battle_vm::battle_cue_group::TARGET_PARTY_WIDE
    } else {
        raw
    }
}

/// The arts list's list bits (`0x80` live, `0x01` open), its window's
/// slide counter and the pager's row offset (`FUN_801D3444` /
/// `FUN_801D3748`, PROT 0898).
const ARTS_LIST_BITS: u32 = 0x801F_4E09;
const ARTS_LIST_SLIDE: u32 = 0x801F_4E0A;
const ARTS_LIST_ROW_OFFSET: u32 = 0x8007_B458;

/// The open Triangle arts list as `(page, slide)`, while the menu is in the
/// entry state `0x50` and the list bits read live and open.
fn retail_arts_list(ram: &[u8], ctx: u32) -> Option<(u8, u8)> {
    if game_anchors::u8_at(ram, ctx + 6) != 0x50 {
        return None;
    }
    let bits = game_anchors::u8_at(ram, ARTS_LIST_BITS);
    if bits & 0x81 != 0x81 {
        return None;
    }
    let row = game_anchors::u8_at(ram, ARTS_LIST_ROW_OFFSET);
    Some((row / 5, game_anchors::u8_at(ram, ARTS_LIST_SLIDE)))
}

/// The arrival drop's first crystal column (PROT 0968 record `0x801F72D0`).
const ARRIVAL_COLUMN_RECORD: u32 = 0x801F_72D0;
/// The evolved Cort's formation head (`0x8007BD0C`).
const ARRIVAL_FORMATION_HEAD: u8 = 0xB5;

/// [`RetailBattle::split_names`] off the display names: a seat that shares
/// the nearest earlier twin's name whole was cloned, and one lettered behind
/// a twin still on the plain name was divided off it (the installer letters
/// both of a pair the formation seats together).
fn split_names(ram: &[u8], ids: &[u8]) -> Vec<legaia_engine_battle_vm::battle_action::SplitName> {
    use legaia_engine_battle_vm::battle_action::SplitName;
    let name = |m: usize| -> Vec<u8> {
        let a = game_anchors::u32_at(ram, ACTOR_TABLE + (3 + m as u32) * 4);
        if !in_ram(a) {
            return Vec::new();
        }
        (0..0x1Cu32)
            .map(|i| game_anchors::u8_at(ram, a + 0x1BC + i))
            .take_while(|&b| b != 0)
            .collect()
    };
    (0..ids.len())
        .map(|i| {
            let Some(j) = (0..i).rev().find(|&j| ids[j] == ids[i] && ids[i] != 0) else {
                return SplitName::Formation;
            };
            let (own, twin) = (name(i), name(j));
            if own.is_empty() || twin.is_empty() {
                SplitName::Formation
            } else if own == twin {
                SplitName::Cloned
            } else if own.len() > twin.len() && own.starts_with(&twin) {
                SplitName::Divided
            } else {
                SplitName::Formation
            }
        })
        .collect()
}

/// The evolved Cort's arrival columns as the displayed frame holds them,
/// once PROT 0968 has handed the fight back: the drop's column waits out
/// its program, then ramps its depth cue `+0x78` by `+0x90 >> 3` a vsync
/// toward black and halts (op `0x0D`, op `0x09 0x6B`, op `0x08`), so its
/// level dates the frame against the hand-back. `Some(Some(level))` with
/// the display lag's ramp taken back, `Some(None)` once no column is live,
/// `None` for any other fight or under the arrival itself.
pub(super) fn dohati_gauge(ram: &[u8]) -> Option<u16> {
    (game_anchors::u8_at(ram, FORMATION_CELL)
        == legaia_engine_battle_vm::battle_impact_fx::DOHATI_MONSTER_ID)
        .then(|| {
            let seat = game_anchors::u32_at(ram, 0x801C_9370 + 3 * 4);
            game_anchors::u16_at(ram, seat + 0x170)
        })
}

pub(super) fn arrival_columns(ram: &[u8]) -> Option<Option<u16>> {
    if game_anchors::u8_at(ram, FORMATION_CELL) != ARRIVAL_FORMATION_HEAD
        || game_anchors::u8_at(ram, STAGE_ID) != 0
    {
        return None;
    }
    let lag = i32::from(display_lag_vsyncs(ram));
    let column = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .find(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && game_anchors::u32_at(ram, n + 0x48) == ARRIVAL_COLUMN_RECORD
        });
    Some(column.map(|n| {
        let level = i32::from(game_anchors::u16_at(ram, n + 0x78));
        let rate = i32::from(game_anchors::u16_at(ram, n + 0x90)) >> 3;
        (level - rate * lag).clamp(0, 0x1000) as u16
    }))
}

/// Where the arrival's column node stands (`+0x14..+0x18`), for a capture
/// that still holds it ([`arrival_columns`]): the boss seat's position as the
/// drop seated it, which the boss may since have left.
pub(crate) fn arrival_column_position(ram: &[u8]) -> Option<[i16; 3]> {
    if game_anchors::u8_at(ram, FORMATION_CELL) != ARRIVAL_FORMATION_HEAD
        || game_anchors::u8_at(ram, STAGE_ID) != 0
    {
        return None;
    }
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .find(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && game_anchors::u32_at(ram, n + 0x48) == ARRIVAL_COLUMN_RECORD
        })
        .map(|n| std::array::from_fn(|k| game_anchors::i16_at(ram, n + 0x14 + 2 * k as u32)))
}

/// PROT 0957's dealt card table (`lui 0x8020` / `-0x5D78`, `0x801F7BBC`): four
/// words, cleared and dealt by Death Game's arm 0.
const DEATH_GAME_TABLE: u32 = 0x801F_A288;

/// The results report's text buffer `ctx + 0xA9`, and how far it is read.
const REPORT_TEXT: u32 = 0xA9;
const REPORT_TEXT_LEN: u32 = 0x80;
/// The report's item escape: `0xC2 <item>`, the byte the results frame
/// patches into the drop row's template (`0x8004F5C4..0x8004F600`).
const ITEM_ESCAPE: u8 = 0xC2;
/// The name escape `0xC1 <character>` the report opens with.
const NAME_ESCAPE: u8 = 0xC1;

/// The drop a won fight's results report shows ([`RetailBattle::results_drop`]):
/// on the results frame or past it, the report buffer `ctx + 0xA9` ends on
/// `G.` with no drop, or carries a third row whose item escape names the
/// item. The drop roll draws `rand()` once a monster seat behind the
/// members' level-ups (`0x8004F3D8..0x8004F5A0`), on a stream the replay does
/// not share, so the outcome is seeded rather than searched for
/// (`battle_jou_gala_finisher_hold_retail`: no drop in retail's report, a
/// Healing Flower on the replay's).
pub(super) fn results_drop(ram: &[u8], ctx: u32) -> Option<u8> {
    let won = game_anchors::u8_at(ram, seed_plan::END_SIGNAL) == 0xFE
        && game_anchors::u32_at(ram, seed_plan::END_PHASE_WORD) == 5
        && game_anchors::u16_at(ram, ctx + 0x6CE) >= 1;
    if !won {
        return None;
    }
    let mut at = ctx + REPORT_TEXT;
    let end = at + REPORT_TEXT_LEN;
    while at < end {
        match game_anchors::u8_at(ram, at) {
            0 => return Some(0),
            NAME_ESCAPE => at += 2,
            ITEM_ESCAPE => return Some(game_anchors::u8_at(ram, at + 1)),
            _ => at += 1,
        }
    }
    None
}

/// Whether the actor at `p` is a Stone or Numb body on its idle, whose tick
/// leaves ahead of the advance and of the history push (`andi v0,a0,0x404` on
/// `+0x16E` at `0x80047640`, `+0x1D9 == 0` at `0x8004764C`, `j 0x800480B0`).
fn frozen_idle(ram: &[u8], p: u32) -> bool {
    game_anchors::u16_at(ram, p + 0x16E)
        & legaia_engine_battle_vm::battle_anim_rate::FROZEN_IDLE_STATUS_BITS
        != 0
        && game_anchors::u8_at(ram, p + 0x1D9) == 0
}

/// The displayed frame's playing clip and node cursor of battle slot `slot`
/// (`RetailBattle::clip_cursors`): the cursor ring's displayed slot where the
/// record ring holds the node's own record back to it, else the node cursor
/// walked back the lag's advances.
pub(super) fn displayed_clip_cursor(ram: &[u8], slot: u32) -> Option<(u8, u8, i32)> {
    let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
    if !in_ram(p) {
        return None;
    }
    let node = game_anchors::u32_at(ram, p + 0x22C);
    if !in_ram(node) {
        return None;
    }
    let clip = game_anchors::u8_at(ram, p + 0x1D9);
    let cursor = i32::from(game_anchors::u16_at(ram, node + 0x68));
    // The frame on screen is the one built two game frames
    // before the RAM's ([`display_lag_vsyncs`]), and
    // each frame advances the cursor by `(frame step * rate
    // +0x21D * the entry's rate byte +0x78) >> 1` - `>> 2` for
    // a Slowed (`+0x16E & 0x1000`) member's idle
    // (`FUN_80047430`, `0x800476D8..0x80047764`).
    let entry = game_anchors::u32_at(ram, node + 0x4C);
    let entry_rate = if in_ram(entry) {
        i32::from(game_anchors::u8_at(ram, entry + 0x78))
    } else {
        0
    };
    let status = game_anchors::u16_at(ram, p + 0x16E);
    let slowed = status & 0x1000 != 0 && clip == 0;
    // A Stone or Numb body on its idle takes no advance at
    // all (`andi v0,a0,0x404` at `0x80047640`), so the frame
    // on screen shows the RAM's cursor.
    let frozen = frozen_idle(ram, p);
    // Each of the lag's passes on its own step
    // (`display_pass_steps`).
    let back: i32 = display_pass_steps(ram)
        .iter()
        .map(|&step| {
            let prod =
                i32::from(step) * i32::from(game_anchors::u8_at(ram, p + 0x21D)) * entry_rate;
            if frozen {
                0
            } else if slowed {
                prod >> 2
            } else {
                prod >> 1
            }
        })
        .sum();
    // The anim tick stamps the cursor it leaves into the history ring
    // `+0x17A` a pass, beside the committed record `+0x234`
    // (`0x80047E58..0x80048060`). Where every slot back to the displayed one
    // holds the node's own record, the ring names the displayed cursor
    // outright: across a natural-end re-commit, which zeroes the node cursor
    // and drops the advance's overshoot (`0x8004B068`), and across a state
    // saved inside the draw tick, whose node word holds a ghost's older ring
    // cursor (the after-image walk swaps it in around each ghost draw,
    // `0x8004950C`, and back at `0x80049568`). The walk back above sees
    // neither. A RAM cursor is never negative - the tick only adds, and the
    // commit, the battle set-up's `rand() % frames << 4` (`0x80051574`) and
    // the loop window store none below zero - so a walk back below zero is
    // the arithmetic crossing a commit (`battle_jou_gala_finisher_results_retail`'s
    // Gala, below: the walk back reads `-24`).
    //
    // A node cursor off the ring's newest stamp marks a state saved inside
    // the pass that body's tick or draw is running in: the tick stamps after
    // its commit (`jal 0x8004AD80` at `0x80047A3C` / `0x80047B54`, the stamp
    // at `0x80047EF8..0x80047F0C`), and the draw tick swaps a ghost's ring
    // cursor into the node word (`0x8004950C`). There the displayed cursor
    // sits a slot nearer (`battle_jou_gala_finisher_results_retail`'s Gala:
    // node `0` over ring `36, 24, 12`, the screen shows `24`, `image` `.8828`
    // to `.9992`, while Vahn and Noa, node on ring, show the displayed slot).
    // Grade capture: which of the two left the node word is not pinned.
    //
    // A state saved after the flip, its current table still empty and a
    // screen fade linked under the other record ([`fade_passes_back`]
    // `Some(1)`), shows the pass just before the newest: every body one slot
    // back. `horn_summon_mid_cast`'s Noa and Gala (rings `72, 60, 48` and
    // `124, 112, 100`, twelve a pass) stand on `60` and `112` on screen,
    // `.9361` to `.9999`, and `palma_summon_mid_cast` reads `.9922` to
    // `.9951`.
    let after_flip = std::env::var_os("LEGAIA_DIAG_NO_AFTER_FLIP_CLIPS").is_none()
        && fade_passes_back(ram) == Some(1);
    let back_slots = if after_flip
        || std::env::var_os("LEGAIA_DIAG_S4_NO_RING_STALE").is_none()
            && cursor != i32::from(game_anchors::u16_at(ram, p + RING_CURSOR))
    {
        DISPLAYED_FRAMES_BACK - 1
    } else {
        DISPLAYED_FRAMES_BACK
    };
    let ring_shown = (0..=back_slots)
        .all(|k| game_anchors::u32_at(ram, p + RING_RECORD + k * 4) == entry)
        .then(|| i32::from(game_anchors::u16_at(ram, p + RING_CURSOR + back_slots * 2) as i16));
    let shown = match ring_shown {
        // The frozen arm leaves the tick ahead of the history push
        // (`j 0x800480B0`), so its ring still holds the passes before the
        // stone (`zora_glare_petrify_post`'s Vahn: node `0` over ring
        // `0, 136, 128`).
        _ if frozen => cursor,
        Some(c) if in_ram(entry) => c,
        _ => cursor - back,
    };
    Some((slot as u8, clip, shown))
}

/// The round's turns-begun counter `0x801F69D0`: zeroed at the round's head
/// (`0x801E2ABC`) and by a run (`0x801E2E08`), raised by the action seed
/// (`0x801E2C24..0x801E2C38`).
const TURNS_BEGUN: u32 = 0x801F_69D0;

/// The Battle Camera option word (`Far` is `2`), which the action SM's
/// prologue tests before its counter drift and its setup-state orbit
/// (`0x801E29D0..0x801E29DC`).
const CAMERA_OPTION: u32 = 0x8008_46C0;
/// [`CAMERA_OPTION`]'s `Far`.
const CAMERA_OPTION_FAR: u32 = 2;

/// The yaw the two passes the display lags by turned the camera, signed so
/// that the RAM's yaw plus it is the displayed frame's, for a capture parked
/// in the action SM's wait arm `0x0A`.
///
/// Behind an earlier turn of the round (the turns-begun counter
/// `0x801F69D0` non-zero, `lw v0,0x69d0(v0)` at `0x801E2B9C`) the arm adds
/// the yaw counter's drift `4 * step / 3` a pass (`0x801E2BC0..`), so the
/// frame on screen stood short of the RAM's yaw.
///
/// On the round's first turn every pass orbits the yaw back `2 * step`, and
/// the pass that began the round turns it twice. That pass opens in the
/// commit confirm (`ctx[+6] = 0x6E`), so the battle tick `FUN_801D0748`
/// orbits it (`0x801D0784..0x801D07CC`, gated on the flow byte it read
/// before the menu SM commits); the commit stores flow `0xFF`, so the frame
/// driver runs the action SM in the same frame (`0x80047048`), whose
/// prologue orbits state `0x00` again (`0x801E2A3C..0x801E2A6C`) before the
/// arm zeroes the yaw counter `ctx[+0x6DA]` and stores `0x0A`. The counter
/// therefore dates the round's start: every `0x0A` pass after it adds the
/// prologue's drift `max(1, 4 * step / 3)` (`0x801E29E4..0x801E2A24`), so a
/// counter of zero means the RAM's own pass began the round. The pass
/// before it ran the confirm prompt, which the battle tick orbits too.
/// Under the `Far` option the prologue skips both its drift and its orbit.
pub(super) fn wait_arm_yaw_back(ram: &[u8], ctx: u32) -> i32 {
    let steps = display_pass_steps(ram);
    if game_anchors::u32_at(ram, TURNS_BEGUN) != 0 {
        return steps.iter().map(|&s| -(4 * i32::from(s) / 3)).sum();
    }
    let far = game_anchors::u32_at(ram, CAMERA_OPTION) == CAMERA_OPTION_FAR;
    let mut counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA));
    let mut back = 0;
    let mut opened = false;
    for &s in &steps {
        let s = i32::from(s);
        back += 2 * s;
        if opened || far {
            continue;
        }
        if counter == 0 {
            // The round's opening pass: the battle tick's orbit and the
            // prologue's on `0x00`.
            back += 2 * s;
            opened = true;
        } else {
            counter -= i32::from(
                legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(s as u8),
            );
        }
    }
    back
}

/// Scythe Wind's victim pin, x (`0x801F89D4`, saved by arm 0 at
/// `0x801F78E8..0x801F790C`); its z follows at `+4`.
const SCYTHE_WIND_PIN_VICTIM_X: u32 = 0x801F_89D4;
/// Scythe Wind's caster pin, x (`0x801F89DC`, saved by arm 2 at
/// `0x801F7AEC..0x801F7B10`).
const SCYTHE_WIND_PIN_CASTER_X: u32 = 0x801F_89DC;

/// The focus x (engine sign) Scythe Wind's arm 4 stood on `lag` passes before
/// the RAM's, walked forward from the arm's first pass.
///
/// Arm 3 frames the caster's pin every pass and leaves on the pass its
/// countdown (`0x801F89CC`, seeded `scalar << 5` by arm 2) drains to zero,
/// adding `scalar << 7` on the way out (`0x801F7C04`). Arm 4 drains
/// `scalar * step` ahead of each pass's shot and re-arms the shot on the
/// victim's pin (`0x801F7D30`, builder `0x801F7E08`, divisor `0xC`), so the
/// countdown counts its passes and the focus x walks
/// `ceil(gap / 0xC) * step` a pass from the caster's pin onto the victim's,
/// landing there. A word the walk back found on its endpoint may have
/// landed only on the pass after the display's: this names where it stood.
/// `battle_tunnelb_nova_scythe_wind_mid_cast`: eight step-`4` passes from
/// `709` (stored) read `785` two passes back, where the endpoint `788` stood
/// the image at `.7379`.
fn scythe_wind_arm4_focus_x(ram: &[u8], ctx: u32, active: Option<u32>, lag: &[u8]) -> Option<f32> {
    use legaia_engine_cast::cast_module_camera as cmc;
    let actor = active?;
    let body = legaia_engine_cast::cast_module_ticks::capture_body_for_action(
        game_anchors::u8_at(ram, actor + 0x1DF),
    )?;
    if body != (951, cmc::SCYTHE_WIND_BODY) || game_anchors::u8_at(ram, ctx + 0x279) != 4 {
        return None;
    }
    let scalar = cmc::SPEED_SCALAR;
    let cd = game_anchors::u32_at(ram, cmc::SCYTHE_WIND_COUNTDOWN) as i32;
    let steps = recent_pass_steps(ram);
    // The arm's passes, newest first, until their drains add up to the entry.
    let mut drained = 0;
    let mut passes = 0;
    while drained < (scalar << 7) - cd {
        drained += scalar * i32::from(*steps.get(passes)?.max(&1));
        passes += 1;
    }
    if drained != (scalar << 7) - cd || passes <= lag.len() {
        return None;
    }
    let from = -i32::from(game_anchors::i16_at(ram, SCYTHE_WIND_PIN_CASTER_X));
    let to = -i32::from(game_anchors::i16_at(ram, SCYTHE_WIND_PIN_VICTIM_X));
    let mut x = from;
    for back in (lag.len()..passes).rev() {
        let gap = to - x;
        if gap == 0 {
            break;
        }
        let inc = (gap.abs() + 0xB) / 0xC * gap.signum();
        x += inc * i32::from(steps[back].max(1));
        if (to - x).signum() != gap.signum() {
            x = to;
        }
    }
    Some(-x as f32)
}
