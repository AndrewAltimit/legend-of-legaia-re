//! The capture-class modules' per-arm part spawns: PROT 0966 (Evil Seru
//! Magic)'s tick body `FUN_801F6A74`, whose every `FUN_80050ED4` /
//! `FUN_80021B04` call seats a record at a literal point on its arm's pass,
//! read off the disassembly the way [`super::creature_arm_spawns`] is. The
//! host seats them there rather than the whole record set at the caster when
//! the capture band pages the module in (`0x6E`), which drew the records a
//! frame band early and in the wrong place.
//!
//! See `ghidra/scripts/funcs/overlay_cast_evil_seru_magic_0966_801f6a74.txt`.

use super::*;
use SpawnAnchor::LiteralScaled;

const fn spawn(record: u32, anchor: SpawnAnchor) -> ModuleSpawn {
    ModuleSpawn {
        record: SpawnRecord::Module(record),
        anchor,
    }
}
const E950_AB_0: [ModuleSpawn; 1] = [spawn(
    super::SHADOW_BREAK_OPENING_RECORD,
    SpawnAnchor::Caster { y: 0 },
)];
const E950_AB_2: [ModuleSpawn; 2] = [
    spawn(super::SHADOW_BREAK_BLADES[0], SpawnAnchor::Caster { y: 0 }),
    spawn(super::SHADOW_BREAK_BLADES[1], SpawnAnchor::Caster { y: 0 }),
];
const E950_AB_8: [ModuleSpawn; 3] = [
    spawn(super::SHADOW_BREAK_RISE[0], SpawnAnchor::Caster { y: 0 }),
    spawn(super::SHADOW_BREAK_RISE[1], SpawnAnchor::Caster { y: 0 }),
    spawn(super::SHADOW_BREAK_RISE[2], SpawnAnchor::Caster { y: 0 }),
];
const E950_AB_9: [ModuleSpawn; 1] = [spawn(
    super::SHADOW_BREAK_FALL_RECORD,
    SpawnAnchor::Caster { y: 0 },
)];
const E950_AB_10: [ModuleSpawn; 1] = [spawn(
    super::SHADOW_BREAK_BURST_RECORD,
    SpawnAnchor::Caster { y: 0 },
)];
const E966_2: [ModuleSpawn; 4] = [
    // 0x801F6E98
    spawn(
        0x801F9160,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F6EB0
    spawn(
        0x801F91BC,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F6EC8
    spawn(
        0x801F9218,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F6EE0
    spawn(
        0x801F92D0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
];
const E966_4: [ModuleSpawn; 1] = [
    // 0x801F6FB8
    spawn(
        0x801F9274,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
];
const E966_10: [ModuleSpawn; 15] = [
    // 0x801F714C
    spawn(
        0x801F9328,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F7164
    spawn(
        0x801F937C,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F717C
    spawn(
        0x801F93E4,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F7194
    spawn(
        0x801F9430,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F71AC
    spawn(
        0x801F9478,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F71C4
    spawn(
        0x801F94D0,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F71DC
    spawn(
        0x801F94F0,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F71F4
    spawn(
        0x801F957C,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F720C
    spawn(
        0x801F95C8,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F7224
    spawn(
        0x801F9610,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F723C
    spawn(
        0x801F9668,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F7254
    spawn(
        0x801F96B8,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F726C
    spawn(
        0x801F9724,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F7284
    spawn(
        0x801F9854,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F729C
    spawn(
        0x801F98B4,
        LiteralScaled {
            pos: [0, 0, 400],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
];
const E966_23: [ModuleSpawn; 18] = [
    // 0x801F8074
    spawn(
        0x801F9914,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8098
    spawn(
        0x801F9AD0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F80B4
    spawn(
        0x801F9B48,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F80D0
    spawn(
        0x801F9BC4,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F80EC
    spawn(
        0x801F9C40,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8108
    spawn(
        0x801F9CB8,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8124
    spawn(
        0x801F9D34,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8140
    spawn(
        0x801F9DB0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F815C
    spawn(
        0x801F9F54,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8178
    spawn(
        0x801F9FB4,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8194
    spawn(
        0x801FA018,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F81B0
    spawn(
        0x801FA07C,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F81CC
    spawn(
        0x801FA0E0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F81E8
    spawn(
        0x801FA144,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8204
    spawn(
        0x801F99A8,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F821C
    spawn(
        0x801F9A3C,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8234
    spawn(
        0x801F9E2C,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F824C
    spawn(
        0x801F9EC0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
];
const E966_26: [ModuleSpawn; 8] = [
    // 0x801F8428
    spawn(
        0x801FA1A8,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8440
    spawn(
        0x801FA208,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8458
    spawn(
        0x801FA284,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8470
    spawn(
        0x801FA2D0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F8488
    spawn(
        0x801FA388,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F84A0
    spawn(
        0x801FA3D0,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F84B8
    spawn(
        0x801FA418,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
    // 0x801F84D0
    spawn(
        0x801FA268,
        LiteralScaled {
            pos: [0, 0, 0],
            rot: [0, 0, 0],
            scale: 0x1000,
        },
    ),
];

/// A spawn whose program places it itself: every record below opens on a
/// `WORLD_SET` and a `RENDER_BANK_SET` (or is camera-locked), so the zeroed
/// stack trio the arm passes is only its seed.
const ZEROED: SpawnAnchor = LiteralScaled {
    pos: [0, 0, 0],
    rot: [0, 0, 0],
    scale: 0x1000,
};

// PROT 0962's `0xA5` body `FUN_801F69D8` (Cort's Ultra Charge), two arms.
// See `ghidra/scripts/funcs/overlay_cast_blade_breath_0962_801f69d8.txt`.
const E962_0: [ModuleSpawn; 4] = [
    // 0x801F6B5C: on the caster's `+0x34` / `+0x44` - the ring caller.
    spawn(0x801F86B8, SpawnAnchor::Caster { y: 0 }),
    // 0x801F6B74 / 0x801F6B8C / 0x801F6BA4: the shot trios; each record
    // waits, then turns itself to zero and locks to the camera.
    spawn(0x801F87F4, ZEROED),
    spawn(0x801F884C, ZEROED),
    spawn(0x801F88A4, ZEROED),
];
/// PROT 0962's three camera-locked shot discs (`E962_0`'s zeroed-trio
/// records, seated once by arm 0): each waits, turns itself to zero, locks
/// to the camera and grows its channel block a vsync at a time. The growth
/// is a clock of the frames since arm 0, which a capture reads back off the
/// part.
pub const ULTRA_CHARGE_SHOT_DISCS: [u32; 3] = [0x801F_87F4, 0x801F_884C, 0x801F_88A4];

// 0x801F6C68: arm 1 seats one ray on every pass, on the zeroed stack trio
// with a random roll `rand() % 0x1000` stored over its `z` angle
// (`0x801F6C34..0x801F6C6C`); the host supplies the roll as the arm point.
const E962_1_EVERY: [ModuleSpawn; 1] = [spawn(0x801F876C, SpawnAnchor::ArmPoint)];

// PROT 0938's `0xB7` body `FUN_801F69EC` (Cort's Mystic Circle).
// See `ghidra/scripts/funcs/overlay_cast_chaos_breath_0938_801f69ec.txt`.
const E938_0: [ModuleSpawn; 2] = [
    // 0x801F6B18 / 0x801F6B30: the circle and the ray caller, both
    // camera-locked by their own programs.
    spawn(0x801F7D5C, ZEROED),
    spawn(0x801F7DC4, ZEROED),
];
// 0x801F6CE0, on the countdown's expiry.
const E938_1: [ModuleSpawn; 1] = [spawn(0x801F7FE8, ZEROED)];
// 0x801F6DFC, on the caster's `+0x34` / `+0x44`.
const E938_2: [ModuleSpawn; 1] = [spawn(0x801F7F6C, SpawnAnchor::Caster { y: 0 })];
// 0x801F6FCC..0x801F7014, on the caster.
const E938_3: [ModuleSpawn; 4] = [
    spawn(0x801F7E3C, SpawnAnchor::Caster { y: 0 }),
    spawn(0x801F7E84, SpawnAnchor::Caster { y: 0 }),
    spawn(0x801F7EC8, SpawnAnchor::Caster { y: 0 }),
    spawn(0x801F7F10, SpawnAnchor::Caster { y: 0 }),
];

// PROT 0940's `0xAC` body `FUN_801F7240` (Cort's Mystic Shield), eight arms
// off the head table; every call is `FUN_80050ED4(caster + 0x34, caster +
// 0x44, record, 0x1000)`.
// See `ghidra/scripts/funcs/overlay_cast_glare_divide_0940_801f7240.txt`.
const CASTER: SpawnAnchor = SpawnAnchor::Caster { y: 0 };
// 0x801F73B4, on the countdown's expiry.
const E940_1: [ModuleSpawn; 1] = [spawn(0x801F82D4, CASTER)];
// 0x801F7514..0x801F755C, on the countdown's expiry.
const E940_3: [ModuleSpawn; 4] = [
    spawn(0x801F8530, CASTER),
    spawn(0x801F83B4, CASTER),
    spawn(0x801F841C, CASTER),
    spawn(0x801F8484, CASTER),
];
// 0x801F748C: arm 2's sparks, every eighth pass.
const E940_2_COUNTED: [ModuleSpawn; 1] = [spawn(0x801F8370, CASTER)];
// 0x801F7628 / 0x801F778C: arms 4 and 5, every eighth pass.
const E940_45_COUNTED: [ModuleSpawn; 1] = [spawn(0x801F84EC, CASTER)];

// PROT 0940's `0x3C` body `FUN_801F69F8` (Glare). Arm 0 seats its sphere
// through the pool wrapper on the shot it just built: `a0 = sp+0x20`, the
// negated caster focus, `a1 = sp+0x10`, the shot angles, scale `0x1000`
// (`0x801F6C58..0x801F6C6C`). Arm 1's pass flushes the pool
// (`jal 0x80050E74` at `0x801F6DE4`), which ends it.
// See `ghidra/scripts/funcs/overlay_cast_glare_divide_0940_801f69f8.txt`.
/// Glare's action id, the one PROT 0940's trampoline sends to `0x801F69F8`.
pub const GLARE_ACTION: u8 = 0x3C;
/// Curse All's action id, the one PROT 0944's trampoline sends to
/// `0x801F7470` (`super::CURSE_ALL_BODY`).
pub const CURSE_ALL_ACTION: u8 = 0x53;
/// The record Glare's arm 0 seats (`0x8020 - 0x7A74`).
pub const GLARE_SPHERE_RECORD: u32 = 0x801F_858C;
const E940_GLARE_0: [ModuleSpawn; 1] = [spawn(GLARE_SPHERE_RECORD, SpawnAnchor::ShotFocus)];

// PROT 0946's one tick body `FUN_801F69FC` (Zeto's Call Wave `0x55` and Big
// Wave `0x56`; [`super::wave_camera`] has the arms). Big Wave's calls sit on
// the caster's `+0x34` / `+0x44`, Call Wave's one on its `+0x3C` / `+0x44`.
// See `ghidra/scripts/funcs/overlay_cast_call_wave_0946_801f69fc.txt`.
// 0x801F6C48: Call Wave's arm 0 branch, the stager caller.
const E946_0_CALL: [ModuleSpawn; 1] = [spawn(0x801F78CC, SpawnAnchor::CasterBody)];
// 0x801F6F1C: Big Wave's wave caller.
const E946_4: [ModuleSpawn; 1] = [spawn(0x801F7C44, CASTER)];
// 0x801F6F90..0x801F7074, on the countdown's expiry.
const E946_5: [ModuleSpawn; 9] = [
    spawn(0x801F7A50, CASTER),
    spawn(0x801F7AC4, CASTER),
    spawn(0x801F7B60, CASTER),
    spawn(0x801F7BAC, CASTER),
    spawn(0x801F7C84, CASTER),
    spawn(0x801F7CDC, CASTER),
    spawn(0x801F7D34, CASTER),
    spawn(0x801F7AA8, CASTER),
    spawn(0x801F7B0C, CASTER),
];
// 0x801F71E8..0x801F7250, on the countdown's expiry, after the arm sets the
// halt bit on every handle it keeps (`0x801F7174..0x801F71A8`).
const E946_6: [ModuleSpawn; 4] = [
    spawn(0x801F7D84, CASTER),
    spawn(0x801F7E4C, CASTER),
    spawn(0x801F7DE8, CASTER),
    spawn(0x801F7EA0, CASTER),
];

// PROT 0944's `0x37` body `FUN_801F6A04` (Cort's Guilty Cross), six arms.
// See `ghidra/scripts/funcs/overlay_cast_guilty_cross_0944_801f6a04.txt`.
// 0x801F6D48 / 0x801F6D60, on the countdown's expiry, on the zeroed stack
// trios: both records open on a `WORLD_SET` and lock to the camera.
const E944_1: [ModuleSpawn; 2] = [spawn(0x801F8098, ZEROED), spawn(0x801F80F0, ZEROED)];
// 0x801F6F84..0x801F6FB4, on the victim's `+0x34` / `+0x44`, after the arm
// flushes the pool (`0x801F6E50`); the third is lifted ([`capture_spawn_pokes`]).
const E944_2: [ModuleSpawn; 3] = [
    spawn(0x801F8148, SpawnAnchor::Victim),
    spawn(0x801F8198, SpawnAnchor::Victim),
    spawn(0x801F81E8, SpawnAnchor::Victim),
];
// 0x801F71F8..0x801F7228, on the victim, as the hit lands.
const E944_3: [ModuleSpawn; 3] = [
    spawn(0x801F8210, SpawnAnchor::Victim),
    spawn(0x801F82E0, SpawnAnchor::Victim),
    spawn(0x801F8320, SpawnAnchor::Victim),
];

// PROT 0961's body `FUN_801F69D8` (Final Crisis / Dead End Crisis), three
// arms. See `ghidra/scripts/funcs/overlay_cast_dead_end_crisis_0961_801f69d8.txt`.
// 0x801F6C64, arm 0: on the caster's `+0x34` / `+0x44`.
const E961_0: [ModuleSpawn; 1] = [spawn(0x801F7AB4, SpawnAnchor::Caster { y: 0 })];
/// The point PROT 0961's arms 2 and 3 seat on: the caster's trio, lowered
/// `0x200` on height and depth when the first formation monster is `0xB5`
/// (`bne v0,s6` at `0x801F6F54`, `bne v1,v0` at `0x801F7168`).
const E961_LOWERED: SpawnAnchor = SpawnAnchor::CasterShifted {
    dy: -0x200,
    dz: -0x200,
};
const E961_LEVEL: SpawnAnchor = SpawnAnchor::CasterShifted { dy: 0, dz: 0 };
const E961_2_RECORDS: [u32; 3] = [0x801F7CA0, 0x801F7D00, 0x801F7D60];
const E961_3_RECORDS: [u32; 11] = [
    0x801F7EDC, 0x801F7F30, 0x801F7F84, 0x801F7FD8, 0x801F8048, 0x801F802C, 0x801F8094, 0x801F80FC,
    0x801F8164, 0x801F81B0, 0x801F81FC,
];
const fn e961(records: [u32; 3], anchor: SpawnAnchor) -> [ModuleSpawn; 3] {
    [
        spawn(records[0], anchor),
        spawn(records[1], anchor),
        spawn(records[2], anchor),
    ]
}
const fn e961_3(anchor: SpawnAnchor) -> [ModuleSpawn; 11] {
    let r = E961_3_RECORDS;
    [
        spawn(r[0], anchor),
        spawn(r[1], anchor),
        spawn(r[2], anchor),
        spawn(r[3], anchor),
        spawn(r[4], anchor),
        spawn(r[5], anchor),
        spawn(r[6], anchor),
        spawn(r[7], anchor),
        spawn(r[8], anchor),
        spawn(r[9], anchor),
        spawn(r[10], anchor),
    ]
}
// 0x801F6F88..0x801F6FB8, arm 2's pass.
const E961_2: [ModuleSpawn; 3] = e961(E961_2_RECORDS, E961_LOWERED);
const E961_2_LEVEL: [ModuleSpawn; 3] = e961(E961_2_RECORDS, E961_LEVEL);
// 0x801F719C..0x801F728C, arm 3's pass, after its pool flush (`0x801F7134`).
const E961_3: [ModuleSpawn; 11] = e961_3(E961_LOWERED);
const E961_3_LEVEL: [ModuleSpawn; 11] = e961_3(E961_LEVEL);
/// The first formation monster PROT 0961's arms 2 and 3 lower their point
/// for.
const E961_LOWERED_FORMATION: u8 = 0xB5;

/// The capture-class entries whose spawns are seated per arm instead of by
/// the pager.
pub const CAPTURE_SPAWN_ENTRIES: [u32; 9] = [938, 940, 944, 946, 959, 960, 961, 962, 966];

/// The records each director that works out its own points seats
/// ([`capture_director_seats_all`]), listed for the disc check that each names
/// a record of its module.
pub const CAPTURE_DIRECTOR_RECORDS: &[(u32, &[u32])] = &[
    (
        935,
        &[
            0x801F_8028,
            0x801F_8074,
            0x801F_811C,
            0x801F_80C0,
            0x801F_8178,
            0x801F_81CC,
            0x801F_8238,
            0x801F_826C,
        ],
    ),
    (
        941,
        &[
            0x801F_8218,
            0x801F_7E70,
            0x801F_7ED8,
            0x801F_7F38,
            0x801F_7FDC,
            0x801F_8020,
            0x801F_8070,
            0x801F_80C0,
            0x801F_8108,
            0x801F_8154,
        ],
    ),
    (942, &[0x801F_81B8]),
    (
        964,
        &[
            0x801F_8EB8,
            0x801F_8FF0,
            0x801F_9058,
            0x801F_90BC,
            0x801F_9120,
            0x801F_9184,
            0x801F_91E8,
            0x801F_9258,
            0x801F_923C,
            0x801F_92C0,
            0x801F_94A0,
            0x801F_9310,
            0x801F_9374,
            0x801F_93D8,
            0x801F_943C,
            0x801F_950C,
            0x801F_94F0,
            0x801F_9550,
            0x801F_95D8,
            0x801F_9640,
            0x801F_9690,
            0x801F_972C,
            0x801F_9790,
            0x801F_97F4,
            0x801F_9858,
            0x801F_96E8,
            0x801F_98BC,
            0x801F_9910,
            0x801F_9978,
            0x801F_9994,
            0x801F_99E4,
            0x801F_9A78,
            0x801F_9A34,
            0x801F_9AD0,
            0x801F_9B20,
        ],
    ),
    (
        947,
        &[
            0x801F_7900,
            0x801F_795C,
            0x801F_79B8,
            0x801F_7A00,
            0x801F_79DC,
            0x801F_7A44,
            0x801F_7A88,
        ],
    ),
    (
        948,
        &[
            0x801F_8564,
            0x801F_85B8,
            0x801F_860C,
            0x801F_867C,
            0x801F_86F0,
            0x801F_8748,
            0x801F_87A4,
            0x801F_87FC,
        ],
    ),
    (944, &[0x801F_7FD0, 0x801F_8038]),
    (
        953,
        &[
            0x801F_7BD0,
            0x801F_7C40,
            0x801F_7CB0,
            0x801F_7A3C,
            0x801F_7B48,
            0x801F_799C,
            0x801F_7A0C,
            0x801F_7854,
            0x801F_77C8,
            0x801F_7838,
            0x801F_78CC,
            0x801F_7AF8,
            0x801F_7D20,
        ],
    ),
    (
        951,
        &[
            0x801F_8348,
            0x801F_836C,
            0x801F_83FC,
            0x801F_8448,
            0x801F_8494,
            0x801F_8530,
            0x801F_859C,
            0x801F_85E8,
            0x801F_8978,
            0x801F_8644,
            0x801F_869C,
            0x801F_8704,
            0x801F_8774,
            0x801F_8830,
            0x801F_889C,
            0x801F_895C,
        ],
    ),
    (
        955,
        &[
            super::WHITE_SHIELD_RECORD,
            super::POWER_CHARGE_RECORD,
            super::KISS_OF_DEATH_ARM0_RECORDS[0],
            super::KISS_OF_DEATH_ARM0_RECORDS[1],
            super::KISS_OF_DEATH_PASS_RECORD,
            0x801F_95DC,
            0x801F_9630,
            0x801F_9684,
            0x801F_96D8,
            0x801F_9790,
            0x801F_980C,
            0x801F_9888,
            0x801F_9904,
            0x801F_9990,
            0x801F_9A0C,
        ],
    ),
    (
        957,
        &[
            0x801F_A06C,
            0x801F_A0D4,
            0x801F_A174,
            0x801F_A194,
            0x801F_A1D8,
            0x801F_A228,
        ],
    ),
];

/// Halfword stores a capture arm makes into a part it has just seated, as
/// `(actor offset, value)`, applied after the part's seat run: PROT 0944's
/// arm 2 parks the handle of `0x801F81E8` at `0x801F836C` and stores
/// `+0x16 = -0x1200`, `+0x42 = 1` (`0x801F6FBC..0x801F6FD0`). PROT 0928's
/// arm 4 points its crystal `0x801F9260` at deformation row 1
/// (`sb v1,0x6d(v0)`, `v1 = 1`, in the delay slot of the next seat call at
/// `0x801F74A4`), the row arm 0 wrote: one byte store, `+0x6D`.
pub fn capture_spawn_pokes(prot_entry: u32, record: u32) -> &'static [(u16, u16)] {
    match (prot_entry, record) {
        (944, 0x801F_81E8) => &[(0x16, 0xEE00), (0x42, 1)],
        (928, 0x801F_9260) => &[(0x6D, 1)],
        _ => &[],
    }
}

/// The emitter seed `+0xB8` PROT 0934's arms `0xF` and `0x14` store into the
/// `n`th part of their ray fans as they seat it (`sh v1,0xB8(v0)` at
/// `0x801F7C68`, `sh s0,0xB8(v0)` at `0x801F81FC`): `0x56CE`, `0x20` less per
/// part. PROT 0957's arm 3 stores the same run into its ring
/// (`sh v1,0xB8(v0)` at `0x801F7010`).
pub fn ozma_ray_seed(record: u32, n: usize) -> Option<(u16, u16)> {
    matches!(record, 0x801F_A1BC | 0x801F_A200 | 0x801F_A194)
        .then(|| (0xB8, 0x56CE - n as u16 * 0x20))
}

/// The ribbon seed `+0xB8` a module stores into the `n`th part of record
/// `record` as it seats it, over the `0x3039` the record's own `DK4_RIBBON`
/// op wrote: [`ozma_ray_seed`]'s run for PROT 0934 and 0957, PROT 0964's
/// Thunder ring (`0x801F9A34`, eight round the caster on arm `0x68`'s leaving
/// pass: `li v1,0x56CE`, `subu v1,v1,s8 << 5`, `sh v1,0xB8(v0)` at
/// `0x801F7450..0x801F7458`) and PROT 0923's arm-4 ring (`0x801F928C`, six,
/// `sh v1,0xB8(v0)` at `0x801F6F50`). The seed is the ribbon's own `rand()`
/// stream, so it shapes every segment the ribbon draws.
pub fn seated_ribbon_seed(prot_entry: u32, record: u32, n: usize) -> Option<(u16, u16)> {
    match (prot_entry, record) {
        (934 | 957, _) => ozma_ray_seed(record, n),
        (964, 0x801F_9A34) | (923, 0x801F_928C) => Some((0xB8, 0x56CE - n as u16 * 0x20)),
        _ => None,
    }
}

/// A capture arm's spawn made on a pass counted by the body's own frame
/// counter: PROT 0940's word `0x801F8650`, which arms 2, 4 and 5 read and
/// bump once a pass and arms 1 and 3 zero as they pass
/// ([`capture_arm_resets_pass_counter`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountedArmSpawns {
    /// The spawns go in on a pass whose counter, read before the bump, has
    /// none of these bits set.
    pub mask: u32,
    pub spawns: &'static [ModuleSpawn],
    /// An `efect.dat` pool spawn `FUN_801DFDF0(id, caster + 0x34, caster[+0x46])`
    /// made the same way, `(id, mask)`.
    pub effect: Option<(u8, u32)>,
}

/// The counted spawns capture-class module `prot_entry`'s arm `phase` makes
/// on every pass, held or not:
///
/// | Arm | Counter test | Calls |
/// |---:|---|---|
/// | 0940 2 | `& 3`, then `& 7` (`0x801F7440` / `0x801F7470`) | effect `3` on the caster (`0x801F7460`); `0x801F8370` |
/// | 0940 4, 5 | `& 7` (`0x801F75A4` / `0x801F7708`) | `0x801F84EC` |
///
/// The counter, its zeroing and these calls are Mystic Shield's body
/// (`0xAC`, `0x801F7240..0x801F78B8`); the image's Glare (`0x3C`) and
/// `0x50` / `0xAE` bodies run arms of the same numbers and make none of
/// them.
pub fn capture_arm_counted(prot_entry: u32, spell: u8, phase: u8) -> Option<CountedArmSpawns> {
    if prot_entry == 940 && spell != MYSTIC_SHIELD_ACTION {
        return None;
    }
    match (prot_entry, phase) {
        (940, 2) => Some(CountedArmSpawns {
            mask: 7,
            spawns: &E940_2_COUNTED,
            effect: Some((3, 3)),
        }),
        (940, 4 | 5) => Some(CountedArmSpawns {
            mask: 7,
            spawns: &E940_45_COUNTED,
            effect: None,
        }),
        _ => None,
    }
}

/// The `rand()` words capture-class module `prot_entry`'s arm `phase` draws
/// on every pass, held or not, whose results the arm stores nowhere it later
/// reads: PROT 0961's arm 2 draws one ahead of its countdown test
/// (`jal 0x80056798` at `0x801F6ED8`) into the cut's roll `sp+0x14`, which
/// the passing cut then stores `0` over (`sh zero,0x14(sp)` at
/// `0x801F7074`). Only the stream's cursor moves.
pub fn capture_arm_pass_rands(prot_entry: u32, body: Option<u32>, phase: u8) -> u8 {
    match (prot_entry, body, phase) {
        (961, Some(super::DEAD_END_CRISIS_BODY), 2) => 1,
        _ => 0,
    }
}

/// Whether capture-class module `prot_entry`'s arm `phase` zeroes the body's
/// frame counter as it passes: PROT 0940's arms 1 and 3
/// (`sw zero,-0x79B0` at `0x801F73A8` / `0x801F7568`).
pub fn capture_arm_resets_pass_counter(prot_entry: u32, spell: u8, phase: u8) -> bool {
    spell == MYSTIC_SHIELD_ACTION && matches!((prot_entry, phase), (940, 1 | 3))
}

/// Whether capture-class module `prot_entry`'s arm `phase` spawns a screen
/// fade after the last of its records on its pass, which links an actor
/// behind that record on the list the frame then walks: PROT 0961's arm 3
/// (eleven records to `0x801F728C`, then `jal 0x80024E80` at `0x801F72D8` and
/// `0x801F7320`). Its last record calls the stager for a ring pair from its
/// first step, and a recording holds that pair one step along on the pass it
/// is seated. PROT 0941's arm 2 (Stone Circle) is the same shape: its six
/// records to `0x801F8154` (`jal 0x80050ED4` at `0x801F6ECC..0x801F6F44`),
/// then two fades (`jal 0x80024E80` at `0x801F70E4` and `0x801F7120`) on the
/// same pass, so the emitter `0x801F8154`'s first stager calls (a ring and a
/// ray burst) are reached on that walk and a `--retail-parts` recording
/// first shows them one level step along. The cell's Steal body (`0x51`)
/// runs other arms under the same numbers.
///
/// PROT 0938's arm 3 (Mystic Circle) is a third: four records to the ring
/// emitter `0x801F7F10` (`jal 0x80050ED4` at `0x801F7014`), then two fades
/// (`0x801F7060`, `0x801F709C`). Its first ring stands a step ahead of the ones
/// the emitter's loop seats after it. Other modules spawn a fade behind their
/// records too; it shows only where the last record yields before its first
/// stager call. These three do; so does PROT 0958's `0x801F9164`, whose arm
/// seats a record of its own behind it.
pub fn capture_arm_fades_behind(prot_entry: u32, phase: u8, action: u8) -> bool {
    matches!(
        (prot_entry, phase, action),
        (961, 3, _) | (941, 2, 0xB9) | (938, 3, 0xB7)
    )
}

/// The action PROT 0940's counted body runs: Cort's Mystic Shield.
const MYSTIC_SHIELD_ACTION: u8 = 0xAC;

/// Whether the director of `prot_entry`'s body `body` names every record the
/// body seats, on its own arms: nothing of the module's image goes in on the
/// band's first tick. The rest of a multi-body cell's records belong to its
/// other bodies (PROT 0951's Chaos Flare under Scythe Wind drew a large pink
/// shell no retail frame of the cast holds).
pub fn capture_director_seats_all(prot_entry: u32, body: Option<u32>) -> bool {
    match prot_entry {
        935..=937 | 939 | 953 => true,
        // Chaos Breath seats its two records through its director; Mystic
        // Circle's tables are the image's own.
        938 if body == Some(super::CHAOS_BREATH_BODY) => true,
        // Rolling Flare's body (`0x801F79F8`) calls neither
        // `FUN_80021B04` nor `FUN_80050ED4`, and nothing reaches the stager:
        // a `--retail-parts` recording holds no live part until the hit's
        // burn at vsync `232`. Paged whole, the cell's Shadow Break records
        // drew a floor ring and a fire pillar from arm 1.
        950 if matches!(
            body,
            Some(super::SHADOW_BREAK_BODY | super::ROLLING_FLARE_BODY)
        ) =>
        {
            true
        }
        // The split body (`0x801F78B8`, Divide and Clone) makes no spawn call
        // at all: its eight `jal`s are a cue, two shots, the seat installer,
        // the display node, two string edits and the coin. Glare seats its
        // sphere on arm 0. Paged whole, the cell drew Mystic Shield's sphere,
        // floor ring and light shafts over the splitting monster.
        940 => matches!(
            body,
            Some(crate::cast_arm_ticks::GLARE_DIVIDE_SPLIT_TICK | super::GLARE_BODY)
        ),
        964 => true,
        963 => body == Some(super::GENOCIDAL_CANNON_BODY),
        947 | 948 => true,
        942 => matches!(body, Some(super::POWER_UP_BODY | super::DARK_TYPHOON_BODY)),
        949 => true,
        945 => matches!(
            body,
            Some(crate::cast_module_ticks::WATER_COLUMN_TICK | super::JUGGER_POWER_BODY)
        ),
        943 => matches!(
            body,
            Some(crate::cast_arm_ticks::CURSE_MP_DRAIN_TICK | super::CURSE_BODY)
        ),
        956 => matches!(
            body,
            Some(crate::cast_arm_ticks::WATER_HAZARD_TICK | super::PARALYZING_WAVE_BODY)
        ),
        951 => matches!(
            body,
            Some(super::SCYTHE_WIND_BODY | super::CHAOS_FLARE_BODY)
        ),
        952 => body == Some(super::BLOODY_HORNS_BODY),
        955 => matches!(
            body,
            Some(
                super::TERROR_SCREAM_BODY
                    | super::VOID_ACCESSORIES_BODY
                    | super::KISS_OF_DEATH_BODY
                    | super::WHITE_SHIELD_BODY
                    | super::POWER_CHARGE_BODY
                    | super::MELT_SPRAY_BODY
            )
        ),
        957 => matches!(
            body,
            Some(super::THUNDER_STORM_BODY | super::DEATH_GAME_BODY)
        ),
        941 => matches!(body, Some(super::STEAL_BODY | super::STONE_CIRCLE_BODY)),
        944 => body == Some(super::CURSE_ALL_BODY),
        _ => false,
    }
}

/// Whether the body `body` of capture-class module `prot_entry` (the
/// trampoline's pick for the queued action, [`crate::cast_module_ticks::capture_tick_body`])
/// has its spawns seated per arm. A multi-body cell keeps the pager
/// placement for the bodies whose arms are not ported: PROT 0938's Chaos
/// Breath and PROT 0962's other bodies.
pub fn capture_spawns_per_arm(prot_entry: u32, body: Option<u32>) -> bool {
    match prot_entry {
        935..=937 | 939 | 953 => true,
        964 => true,
        938 => matches!(body, Some(0x801F_69EC | super::CHAOS_BREATH_BODY)),
        950 => matches!(
            body,
            Some(super::SHADOW_BREAK_BODY | super::ROLLING_FLARE_BODY)
        ),
        940 => matches!(
            body,
            Some(0x801F_7240 | super::GLARE_BODY | crate::cast_arm_ticks::GLARE_DIVIDE_SPLIT_TICK)
        ),
        944 => matches!(body, Some(0x801F_6A04 | super::CURSE_ALL_BODY)),
        946..=949 => true,
        945 => matches!(
            body,
            Some(crate::cast_module_ticks::WATER_COLUMN_TICK | super::JUGGER_POWER_BODY)
        ),
        943 => matches!(
            body,
            Some(crate::cast_arm_ticks::CURSE_MP_DRAIN_TICK | super::CURSE_BODY)
        ),
        956 => matches!(
            body,
            Some(crate::cast_arm_ticks::WATER_HAZARD_TICK | super::PARALYZING_WAVE_BODY)
        ),
        955 => matches!(
            body,
            Some(
                super::TERROR_SCREAM_BODY
                    | super::VOID_ACCESSORIES_BODY
                    | super::KISS_OF_DEATH_BODY
                    | super::WHITE_SHIELD_BODY
                    | super::POWER_CHARGE_BODY
                    | super::MELT_SPRAY_BODY
            )
        ),
        957 => matches!(
            body,
            Some(super::THUNDER_STORM_BODY | super::DEATH_GAME_BODY)
        ),
        941 => matches!(body, Some(super::STEAL_BODY | super::STONE_CIRCLE_BODY)),
        951 => matches!(
            body,
            Some(super::SCYTHE_WIND_BODY | super::CHAOS_FLARE_BODY)
        ),
        942 => matches!(body, Some(super::POWER_UP_BODY | super::DARK_TYPHOON_BODY)),
        958 => body == Some(super::BLAZING_SLASH_BODY),
        963 => body == Some(super::GENOCIDAL_CANNON_BODY),
        959 => body == Some(super::MEGATON_PRESS_BODY),
        960 => matches!(
            body,
            Some(super::PLASMA_STRIKE_BODY | super::NEO_STAR_SLASH_BODY)
        ),
        961 => true,
        965 => body == Some(super::DOOMSDAY_BODY),
        962 => matches!(
            body,
            Some(
                0x801F_69D8
                    | super::BLADE_BREATH_BODY
                    | super::THUNDER_NEEDLE_BODY
                    | super::GIGATON_PRESS_BODY
            )
        ),
        966 => true,
        _ => false,
    }
}

/// The records a capture-class arm halts by handle (`ori 0x8` into each one's
/// flag word), leaving the rest of the pool running: PROT 0949's arm 2 walks
/// the handles at `0x801F8214..=0x801F8240` (`0x801F7024..0x801F713C`). The
/// first record (`0x801F76BC`, the backdrop) has no handle there, and
/// `0x801F7720`'s handle at `0x801F8210` is skipped.
pub fn capture_arm_halts_records(prot_entry: u32, phase: u8) -> &'static [u32] {
    match (prot_entry, phase) {
        (949, 2) => &super::water_crystals::ARM2_HALTS,
        // Kiss of Death's arm 2 walks the handles of the records arms 1 and
        // 2 seated (`0x801F9B28`, count `0x801F9D2C`) and halts each
        // (`0x801F8B14..0x801F8B60`). No other body in PROT 0955 seats the
        // record.
        // Shadow Break's arm 9 halts arm 2's first record through its handle
        // `0x801F86D0` (`0x801F74A0..0x801F74B0`).
        (950, 9) => &[super::SHADOW_BREAK_BLADES[0]],
        (955, 2) => &[super::KISS_OF_DEATH_PASS_RECORD],
        // Terio Punch's arm 6 walks the trail's handle list (`0x801F7E98`,
        // count `0x801F8098`) on its passing pass and halts each
        // (`0x801F728C..0x801F72B8`).
        (953, 6) => &[super::TERIO_TRAIL_RECORD],
        // Dark Typhoon (PROT 0942 `0xAA`); Power Up's arms stop at 3.
        (942, 4) => &super::dark_typhoon::ARM4_HALTS,
        (942, 6) => &super::dark_typhoon::ARM6_HALTS,
        _ => &[],
    }
}

/// The records a capture-class arm seats on every party seat's `+0x34` / `+0x44`
/// on its pass: PROT 0943's arm 2 (`0x801F6C9C..0x801F6D30`).
pub fn capture_arm_party_records(prot_entry: u32, phase: u8, action: u8) -> &'static [u32] {
    match (prot_entry, phase) {
        (943, 2) if action == 0xB5 => &super::LAPIS_WAVE_SEAT_RECORDS,
        _ => &[],
    }
}

/// The record a capture-class arm carries onto the victim's ground point
/// (`+0x14` / `+0x18` from its `+0x34` / `+0x38`): PROT 0949's arm 2 moves
/// `0x801F7720` through the handle at `0x801F8210` (`0x801F6F48..0x801F6F64`).
pub fn capture_arm_moves_to_victim(prot_entry: u32, phase: u8) -> Option<u32> {
    match (prot_entry, phase) {
        (949, 2) => Some(super::water_crystals::ORB_RECORD),
        _ => None,
    }
}

/// The capture-class arms that flush the part pool (`jal 0x80050E74`) on
/// their pass, ahead of their own spawns: every part the module seated
/// through `FUN_80050ED4` gets its halt bit. PROT 0938's arms 2 to 4
/// (`0x801F6DE4`, `0x801F6FA4`, `0x801F7220`), PROT 0940's arm 7 (`0x801F7870`),
/// PROT 0944's arms 2 and 4 (`0x801F6E50`, `0x801F7268`), PROT 0958's arms 4,
/// 6 and 22 (`0x801F722C`, `0x801F7464`, `0x801F8958`) and PROT 0959's
/// arms 4, `0x0B`, `0x0E` and `0x0F` (`0x801F6ECC`, `0x801F77CC`,
/// `0x801F7BE4`, `0x801F7F60`) and PROT 0960's arm 4 (`0x801F79D0`).
///
/// PROT 0946's arm 6 is the same reach by another route: it sets the halt
/// bit on every word of its handle table `0x801F7F30` (`0x801F7174..
/// 0x801F71A8`), which holds the stager's waves, the wave caller and seven of
/// arm 5's nine records ([`capture_arm_flush_spares`] names the two it misses).
pub fn capture_arm_flushes_pool(prot_entry: u32, phase: u8) -> bool {
    matches!(
        (prot_entry, phase),
        (938, 2..=4)
            | (940, 7)
            | (944, 2 | 4)
            | (946, 6)
            | (958, 4 | 6 | 22)
            | (959, 4 | 0x0B | 0x0E | 0x0F)
            | (960, 4)
            | (962, 3)
            | (965, 3 | 8 | 9 | 0x0B)
            | (961, 1 | 3 | 5)
            | (957, 3 | 6)
            | (943, 2)
            | (966, 10 | 26 | 27)
    )
}

/// The records a flushing arm's halt walk does not reach, because the module
/// never kept their handles: PROT 0946's arm 6 sets the halt bit on the 32
/// words of its handle table `0x801F7F30` only, and arm 5 stores the handles of
/// seven of its nine calls (`sw v0` into `+0x44..+0x5C` in each next call's
/// delay slot, `0x801F6FB8..0x801F7060`) - the eighth's `0x801F7AA8` is
/// overwritten by the ninth's call, whose delay slot is `li a3`, and the
/// ninth's `0x801F7B0C` is never stored. Both run on into arm 7: the floor-wide
/// water sheet `0x801F7B0C` (radius `4096` on the caster) holds through the
/// party's hit and halts on its own program (`WAIT 0x19F`, a fade, `HALT`).
///
/// A part seated straight through `FUN_80021B04` is spared by its image's
/// own calls instead
/// (`legaia_overlay_images::cast_presentation::CastPresentation::direct`).
pub fn capture_arm_flush_spares(prot_entry: u32, phase: u8) -> &'static [u32] {
    match (prot_entry, phase) {
        (946, 6) => &[0x801F_7AA8, 0x801F_7B0C],
        _ => &[],
    }
}

/// [`capture_arm_flushes_pool`] for the action the cast runs. A cell's table
/// is one body's, and the flush is that body's own `jal 0x80050E74`, so the
/// cell's other bodies take their own arms or none:
///
/// - PROT 0940's table is Mystic Shield's arm 7 (body `0x801F7240`); Glare
///   (`0x3C`) flushes on its arm 1 instead (`0x801F6DE4`, behind the
///   countdown gate), and the `0x50` / `0xAE` body `0x801F78B8` never.
/// - PROT 0938's arms 2 to 4 are Mystic Circle's (`0xB7`, body
///   `0x801F69EC`); Chaos Breath's body `0x801F726C` makes no flush.
/// - PROT 0943's arm 2 is the `0xB5` body's (`0x801F6C5C`); Curse's body
///   `0x801F6EF4` makes none.
/// - PROT 0944's arms 2 and 4 are Guilty Cross's (body `0x801F6A04`): Curse
///   All's body `0x801F7470` makes none, so arm 1's rings run on through
///   arms 3 and 4 (a `--retail-parts` recording of
///   `battle_kor_dead_bone_curse_all_mid_cast` holds them beside arm 3's
///   record).
/// - PROT 0962's arm 3 is Blade Breath's (`0x801F7E9C`) and Thunder
///   Needle's (`0x801F7828`); Gigaton Press flushes on arm 3 and on arm 4's
///   leaving pass too (`0x801F70F8`, `0x801F745C`), and Ultra Charge, whose
///   body runs arms 0 and 1, on arm 1's leaving pass (`0x801F6CB8`).
pub fn capture_arm_flushes_pool_for(prot_entry: u32, phase: u8, action: u8) -> bool {
    match prot_entry {
        940 if action == GLARE_ACTION => phase == 1,
        940 if matches!(action, 0x50 | 0xAE) => false,
        938 if action == 0x4E => false,
        943 if action == 0x40 => false,
        944 if action == CURSE_ALL_ACTION => false,
        962 if action == 0xA4 => matches!(phase, 3 | 4),
        962 if action == 0xA5 => phase == 1,
        // Arm 12's pass is Shadow Break's `FUN_80050E74` (`0x801F7920`).
        950 if action == 0xAB => phase == 12,
        _ => capture_arm_flushes_pool(prot_entry, phase),
    }
}

/// The spawn calls capture-class module `prot_entry`'s arm `phase` makes on
/// **every** pass it runs, held or not; empty for an arm that makes none.
/// PROT 0962's arm 1 (Ultra Charge's rays).
pub fn capture_arm_spawns_every(prot_entry: u32, phase: u8, action: u8) -> &'static [ModuleSpawn] {
    match (prot_entry, phase) {
        (962, 1) if action == 0xA5 => &E962_1_EVERY,
        _ => &[],
    }
}

/// Every record a capture-class module seats on **every** pass of an arm
/// ([`capture_arm_spawns_every`]'s tables).
pub const CAPTURE_PER_PASS_SPAWNS: &[&[ModuleSpawn]] = &[&E962_1_EVERY];

/// [`capture_arm_spawns`] for the action the cast runs: PROT 0946's arm 0
/// seats its stager caller on Call Wave's branch only (Big Wave's,
/// `0x801F6B08..0x801F6C34`, seats nothing), the branch
/// [`super::wave_camera`] keys on the action id.
pub fn capture_arm_spawns_for(prot_entry: u32, phase: u8, action: u8) -> &'static [ModuleSpawn] {
    match (prot_entry, phase) {
        (946, 0) if action == 0x56 => &[],
        // PROT 0938's per-arm tables are Mystic Circle's; Chaos Breath's two
        // records are its director's.
        (938, _) if action == 0x4E => &[],
        // PROT 0950's per-arm tables are Shadow Break's alone: Rolling
        // Flare's body seats nothing.
        (950, _) if action == 0x5A => &[],
        (950, 0) if action == 0xAB => &E950_AB_0,
        (950, 2) if action == 0xAB => &E950_AB_2,
        (950, 8) if action == 0xAB => &E950_AB_8,
        (950, 9) if action == 0xAB => &E950_AB_9,
        (950, 10) if action == 0xAB => &E950_AB_10,
        // PROT 0940's per-arm tables are Mystic Shield's; Glare seats its
        // sphere on arm 0 alone.
        (940, 0) if action == GLARE_ACTION => &E940_GLARE_0,
        (940, _) if action == GLARE_ACTION => &[],
        (940, _) if matches!(action, 0x50 | 0xAE) => &[],
        // PROT 0943's per-arm tables are Lapis Wave's; Curse (`0x40`) seats
        // its two records through its director.
        (943, _) if action != 0xB5 => &[],
        // PROT 0956's per-arm tables are Water Hazard's.
        (956, _) if action != 0x71 => &[],
        // PROT 0942's per-arm tables are Dark Typhoon's; Power Up seats its
        // charge through its director.
        (942, 0) if action == 0xAA => &super::dark_typhoon::ARM0_SPAWNS,
        (942, 3) if action == 0xAA => &super::dark_typhoon::ARM3_SPAWNS,
        (942, 4) if action == 0xAA => &super::dark_typhoon::ARM4_SPAWNS,
        (942, _) => &[],
        // PROT 0945's per-arm tables are Water Column's.
        (945, _) if action != 0x54 => &[],
        // PROT 0944's per-arm tables are Guilty Cross's; Curse All (`0x53`)
        // seats its two records through its director.
        (944, _) if action == CURSE_ALL_ACTION => &[],
        // PROT 0962's arms are per body: Ultra Charge (`0xA5`) seats on
        // arms 0 and 1, the three charge bodies on arm 3.
        (962, 3) if action == 0xA2 => &super::blade_breath::E962_A2_3,
        (962, 3) if action == 0xA3 => &super::blade_breath::E962_A3_3,
        (962, 3) if action == 0xA4 => &super::blade_breath::E962_A4_3,
        (962, _) if action != 0xA5 => &[],
        // PROT 0960's two bodies: Plasma Strike (`0x7B`) and Neo Star Slash
        // (`0xA6`) seat on different arms.
        (960, 2) if action == 0xA6 => &super::plasma_strike::E960_A6_2,
        (960, 4) if action == 0xA6 => &super::plasma_strike::E960_A6_4,
        (960, 5) if action == 0xA6 => &super::plasma_strike::E960_A6_5,
        (960, _) if action == 0xA6 => &[],
        _ => capture_arm_spawns(prot_entry, phase),
    }
}

/// [`capture_arm_spawns_for`] in a battle whose first formation monster is
/// `first_monster` (`0x8007BD0C`): PROT 0961's arms 2 and 3 seat level with
/// the caster outside the evolved Cort's formation.
pub fn capture_arm_spawns_in(
    prot_entry: u32,
    phase: u8,
    action: u8,
    first_monster: u8,
) -> &'static [ModuleSpawn] {
    match (prot_entry, phase) {
        (961, 2) if first_monster != E961_LOWERED_FORMATION => &E961_2_LEVEL,
        (961, 3) if first_monster != E961_LOWERED_FORMATION => &E961_3_LEVEL,
        _ => capture_arm_spawns_for(prot_entry, phase, action),
    }
}

/// The spawn calls capture-class module `prot_entry`'s arm `phase` makes on
/// its pass; empty for an arm that makes none. A call one action's branch
/// alone makes is listed ([`capture_arm_spawns_for`] filters it).
pub fn capture_arm_spawns(prot_entry: u32, phase: u8) -> &'static [ModuleSpawn] {
    match (prot_entry, phase) {
        (943, 0) => &super::lapis_wave::ARM0_SPAWNS,
        (943, 2) => &super::lapis_wave::ARM2_SPAWNS,
        (956, 0) => &super::water_hazard::ARM0_SPAWNS,
        (956, 2) => &super::water_hazard::ARM2_SPAWNS,
        (945, 1) => &super::water_column::ARM1_SPAWNS,
        (945, 4) => &super::water_column::ARM4_SPAWNS,
        (949, 0) => &super::water_crystals::ARM0_SPAWNS,
        (949, 2) => &super::water_crystals::ARM2_SPAWNS,
        (940, 1) => &E940_1,
        (940, 3) => &E940_3,
        (944, 1) => &E944_1,
        (944, 2) => &E944_2,
        (944, 3) => &E944_3,
        (946, 0) => &E946_0_CALL,
        (946, 4) => &E946_4,
        (946, 5) => &E946_5,
        (946, 6) => &E946_6,
        (938, 0) => &E938_0,
        (938, 1) => &E938_1,
        (938, 2) => &E938_2,
        (938, 3) => &E938_3,
        (961, 0) => &E961_0,
        (961, 2) => &E961_2,
        (961, 3) => &E961_3,
        (962, 0) => &E962_0,
        (965, 3) => &super::doomsday::E965_3,
        (965, 6) => &super::doomsday::E965_6,
        (965, 8) => &super::doomsday::E965_8,
        (965, 9) => &super::doomsday::E965_9,
        (965, 0x0A) => &super::doomsday::E965_A,
        (966, 2) => &E966_2,
        (966, 4) => &E966_4,
        (966, 10) => &E966_10,
        (966, 23) => &E966_23,
        (966, 26) => &E966_26,
        (958, 0) => &super::blazing_slash::E958_0,
        (958, 5) => &super::blazing_slash::E958_5,
        (958, 9) => &super::blazing_slash::E958_9,
        (958, 12) => &super::blazing_slash::E958_12,
        (958, 15) => &super::blazing_slash::E958_15,
        (958, 21) => &super::blazing_slash::E958_21,
        (959, 0) => &super::megaton_press::E959_0,
        (959, 8) => &super::megaton_press::E959_8,
        (959, 0x0B) => &super::megaton_press::E959_B,
        (959, 0x0D) => &super::megaton_press::E959_D,
        (959, 0x0E) => &super::megaton_press::E959_E,
        (960, 0) => &super::plasma_strike::E960_0,
        (960, 0x0D) => &super::plasma_strike::E960_D,
        _ => &[],
    }
}
