//! The seat writes a slot-B module arm makes on its seated parts, as data.
//! `engine-core`'s `world::battle::cast_band::module_seat_arm` applies them.

use SeatCoord::{Keep, Lit, SeatPlus, VictimPlus};

/// One coordinate a seat arm stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatCoord {
    /// Not stored: the installer's (the caster's) stands.
    Keep,
    /// A literal (`li v0,K` / `sh zero`).
    Lit(i16),
    /// The installer's value plus a delta (`lhu` / `addiu` / `sh` on the
    /// same field).
    SeatPlus(i16),
    /// The victim's value plus a delta (PROT 0915 reads the caster's target
    /// seat, `caster[+0x1DD]`).
    VictimPlus(i16),
    /// The installer's value stepped along the seat's own facing `f` by the
    /// SCUS table entry over `div`, truncated toward zero: `sin(f) / div` on
    /// `+0x34`, `cos(f) / div` on `+0x38` (PROT 0913's `mult` by
    /// `0x2AAAAAAB`, `sra 2` and sign fix-up: a signed divide by `24`).
    AlongFacing(i16),
}

/// The stores one seat arm makes on its creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatArmWrite {
    /// `+0x34`.
    pub x: SeatCoord,
    /// `+0x36`, the height.
    pub y: SeatCoord,
    /// `+0x38`.
    pub z: SeatCoord,
    /// `+0x46`.
    pub facing: Option<u16>,
    /// `+0x21D`, the animation rate.
    pub rate: Option<u8>,
    /// `(+0x21B, +0x176)`: a loop counter and hold budget armed on the
    /// installer's clip, which the installer itself leaves unseeded.
    pub loop_hold: Option<(u8, u16)>,
    /// `+0x04`, the colour word.
    pub colour: Option<u32>,
    /// The render node's `+0x72`, the render scale.
    pub render_scale: Option<u16>,
    /// `(+0x21C, +0x0C)`: the tint state and blend word.
    pub tint: Option<(u8, u32)>,
    /// `+0x21C` alone, the tint state stored with no blend word beside it.
    pub flag: Option<u8>,
    /// `+0x1DD`, the target code the root-motion range poll reads.
    pub target: Option<u8>,
    /// The anim node's `+0x68`, the clip cursor in sixteenths of a keyframe.
    pub cursor: Option<u16>,
}

pub const fn seat(x: SeatCoord, z: SeatCoord, facing: u16) -> SeatArmWrite {
    SeatArmWrite {
        x,
        y: SeatCoord::Keep,
        z,
        facing: Some(facing),
        rate: None,
        loop_hold: None,
        colour: None,
        render_scale: None,
        tint: None,
        flag: None,
        target: None,
        cursor: None,
    }
}

/// A seat arm that leaves the seat where the installer (or the module's
/// director) puts it, for its other stores.
pub const fn in_place() -> SeatArmWrite {
    SeatArmWrite {
        y: SeatCoord::Keep,
        facing: None,
        ..seat(SeatCoord::Keep, SeatCoord::Keep, 0)
    }
}

impl SeatArmWrite {
    const fn y(mut self, y: i16) -> Self {
        self.y = SeatCoord::Lit(y);
        self
    }

    const fn rate(mut self, rate: u8) -> Self {
        self.rate = Some(rate);
        self
    }

    const fn colour(mut self, colour: u32) -> Self {
        self.colour = Some(colour);
        self
    }

    const fn render_scale(mut self, scale: u16) -> Self {
        self.render_scale = Some(scale);
        self
    }

    const fn tint(mut self, state: u8, blend: u32) -> Self {
        self.tint = Some((state, blend));
        self
    }

    const fn flag(mut self, state: u8) -> Self {
        self.flag = Some(state);
        self
    }

    const fn target(mut self, code: u8) -> Self {
        self.target = Some(code);
        self
    }
}

/// The seat-arm stores of PROT `prot_entry`, or `None` where the arm leaves
/// the installer's seat alone (or a director places the creature).
///
/// PROT 0929 (Mule) also stores `+0x38 = -(0x80089120)`, the battle's
/// world-anchor Z, which the engine keeps no twin of; its row keeps the
/// installer's Z.
pub fn seat_arm_write(prot_entry: u32) -> Option<SeatArmWrite> {
    Some(match prot_entry {
        // `0x801F70E8..0x801F70F0`: the height only (`-0x320`); and
        // `+0x21B = 8` / `+0x176 = 0x80` (`0x801F70C8..0x801F70D4`), which
        // parks the installer's clip on its window frame `3` for eight
        // keyframes. The same pass stands the cursor on that frame
        // (`li v0,0x30` / `sh v0,0x68(v1)` at `0x801F70D8..0x801F70E4`,
        // `v1` the anim node `+0x22C`), so the clip holds there at once.
        911 => SeatArmWrite {
            x: Keep,
            y: Lit(-0x320),
            z: Keep,
            facing: None,
            rate: None,
            loop_hold: Some((8, 0x80)),
            colour: None,
            render_scale: None,
            tint: None,
            flag: None,
            target: None,
            cursor: Some(0x30),
        },
        // `0x801F6DC0..0x801F6E5C`: after the arm's two vortex records and its
        // shot, the creature steps a twenty-fourth of a unit along the
        // caster's facing it was installed with.
        913 => SeatArmWrite {
            x: SeatCoord::AlongFacing(24),
            y: Keep,
            z: SeatCoord::AlongFacing(24),
            facing: None,
            rate: None,
            loop_hold: None,
            colour: None,
            render_scale: None,
            tint: None,
            flag: None,
            target: None,
            cursor: None,
        },
        // `0x801F6C54`: the facing only.
        912 => SeatArmWrite {
            x: Keep,
            y: Keep,
            z: Keep,
            facing: Some(0),
            rate: None,
            loop_hold: None,
            colour: None,
            render_scale: None,
            tint: None,
            flag: None,
            target: None,
            cursor: None,
        },
        // `0x801F6CC0..0x801F6CE0`: `0x400` across and `0x267` back off
        // the installer's seat.
        914 => seat(SeatPlus(0x400), SeatPlus(-0x267), 0),
        // The seat itself is the director's (computed off the victim's
        // heading); the arm then lights the creature white, hidden under
        // tint state `0xFF` (`0x801F7120..0x801F7134`), which the assembly
        // sweep shows (`World::apply_aluru_seat_writes`).
        916 => in_place()
            .colour(legaia_engine_cast::cast_module_camera::ALURU_ASSEMBLY_COLOUR)
            .tint(
                0xFF,
                legaia_engine_cast::cast_module_camera::ALURU_ASSEMBLY_BLEND,
            ),
        // The seat itself is the director's (computed off the target's
        // heading); the arm then stores the creature's colour word
        // `0x3FFFFFFF`, blend `0x1000`, rate `8` and tint state `0`
        // (`0x801F72F0..0x801F7324`).
        905 => in_place().colour(0x3FFF_FFFF).tint(0, 0x1000).rate(8),
        // The seat itself is the director's (computed off the victim's
        // heading); the arm then shows the creature on the shown word
        // (`+0x21C = 0`, `+0x04 = 0x20080200` at `0x801F7098..0x801F70A4`).
        908 => in_place().colour(0x2008_0200).flag(0),
        // `0x801F6EA0..0x801F6EB8`: on the victim's line, `0xA00` toward the
        // party.
        // ... and the creature aimed at the row (`li v0,9` / `sb v0,0x1dd`
        // at `0x801F6E94..0x801F6E9C`; the caster's byte too, which the port
        // leaves, since its band resolves the victim off it); arm 9's pass
        // aims it back at the victim (`0x801F7554`).
        915 => seat(VictimPlus(0), VictimPlus(-0xA00), 0).target(9),
        // `0x801F6E48..0x801F6E50`.
        917 => seat(Lit(0), Lit(0), 0),
        // `0x801F6DB0..0x801F6DD4`: the colour word `0xFFFFF`, which the
        // idle tint arm eases to neutral; the director seats the creature.
        919 => in_place().colour(0x000F_FFFF),
        // `0x801F71EC..0x801F7204`, the node scale `+0x72 = 0` the creature
        // grows in from over arm 6.
        918 => seat(Lit(0), Lit(-0xC00), 0).y(-0x7F0).render_scale(0),
        // `0x801F6D18..0x801F6D28`: the height only, `-(scalar << 8)`.
        920 => SeatArmWrite {
            x: Keep,
            y: Lit(-((legaia_engine_cast::cast_module_camera::SPEED_SCALAR << 8) as i16)),
            z: Keep,
            facing: None,
            rate: None,
            loop_hold: None,
            colour: None,
            render_scale: None,
            tint: None,
            flag: None,
            target: None,
            cursor: None,
        },
        // `0x801F6FC0..0x801F6FCC`, the colour word zeroed with them
        // (`sw zero,0x4(s2)` at `0x801F6FCC`), which the tint pass eases back
        // up: the creature fades in.
        921 => seat(Lit(0), Lit(0), 0).colour(0),
        // `0x801F6E04..0x801F6E14`: frozen (`+0x21D = 0`) until arm 5.
        922 => seat(Lit(0), Lit(-0x80), 0).rate(0),
        // `0x801F6DC0..0x801F6DD4`; and the colour word and the render
        // node's scale zeroed (`sw zero,0x4(s6)` / `sh zero,0x72(v1)` at
        // `0x801F6DD8` / `0x801F6DDC`), which arm 4 eases and grows back: the
        // creature fades and swells in through the portal.
        923 => seat(Lit(0), Lit(-0x800), 0)
            .y(-0x100)
            .colour(0)
            .render_scale(0),
        // `0x801F6D2C..0x801F6D58`, the colour word zeroed with them
        // (`sw zero,0x4(s2)` at `0x801F6D58`), which the tint pass eases back
        // up, and the creature aimed at the row (`+0x1DD = 9` at
        // `0x801F6D4C`): the root-motion range poll `FUN_8004E2F0` answers a
        // group code out of range (`sltiu 8` at `0x8004E330`), so a walking
        // clip is never stopped short of the victim.
        924 => seat(Lit(0), Lit(0x2000), 0x800).rate(8).colour(0).target(9),
        // `0x801F6DC0..0x801F6DF4`: with the colour word `+0x04 = 0x3FFFFFFF`
        // and the render node's scale `0x300`, which arm 5 grows.
        925 => seat(Lit(0), Lit(0), 0x800)
            .rate(8)
            .colour(0x3FFF_FFFF)
            .render_scale(0x300),
        // `0x801F6DF4..0x801F6E0C`.
        927 => seat(Lit(0), Lit(0x1C0), 0x800).rate(0),
        // `0x801F746C..0x801F7474`: the origin, facing `0`. The height is
        // `0` for the arm's first spawn and `-0x40` for the next four, then
        // `+0x36 = 0x300` (`0x801F74F4`), below the floor inside the planet
        // the arm's parts draw; with it the red word `+0x04 = 0x3FF` held
        // under tint state `0xFF` at blend `0x1000`, rate `8`
        // (`0x801F74F8..0x801F7518`). Arm 5's pass lowers the state, sets
        // rate `4` and releases the clip window arm 4's restage seeded
        // (`World::apply_palma_writes`).
        928 => seat(Lit(0), Lit(0), 0)
            .y(0x300)
            .colour(0x3FF)
            .tint(0xFF, 0x1000)
            .rate(8),
        // `0x801F70A0..0x801F70CC` (Z: see above).
        929 => seat(Lit(0), Keep, 0x800),
        // `0x801F6EA0..0x801F6EB4`.
        // `0x801F6EA0..0x801F6EC0`, the hide with it: arm 4's way out shows the
        // creature, and a hidden seat holds its first frames (the walker's
        // zero-colour skip).
        930 => seat(Lit(0), Lit(0x800), 0x800).rate(2).colour(0).flag(0xFF),
        // `0x801F6E3C..0x801F6E64`: rate `4`, and seated hidden on the dim
        // word (`+0x04 = 0x401004`, `+0x21C = 0xFF` at `0x801F6E50` /
        // `0x801F6E64`), which arm 6's pass shows (`World::apply_jedo_writes`).
        931 => seat(Lit(0), Lit(-0x800), 0)
            .rate(4)
            .colour(0x0040_1004)
            .flag(0xFF),
        // `0x801F6EC4..0x801F6EE8`.
        // ... and `li v0,0x1800; sh v0,0x72(v1)` at `0x801F6EF4`: half as big
        // again.
        932 => seat(Lit(-0x96), Lit(-0x1C0), 0)
            .rate(0x10)
            .render_scale(0x1800),
        // `0x801F6D90..0x801F6DA8`, and the hide beside them (`sw zero,0x4`
        // / `sb 0xFF,0x21C` at `0x801F6DAC` / `0x801F6DB0`): the clip holds
        // its first advance until arm 4's pass shows the creature.
        933 => seat(Lit(0), Lit(0), 0).rate(4).colour(0).flag(0xFF),
        // `0x801F7048..0x801F7060`.
        934 => seat(Lit(0), Lit(-0x600), 0).rate(4),
        // `0x801F7134..0x801F7148` (`s1 = 0x800` at `0x801F710C`).
        966 => seat(Lit(0), Lit(0x1C0), 0x800).rate(0),
        _ => return None,
    })
}

/// PROT 0922's arm 4 (`0x801F6E34..0x801F6E7C`) slides its creature along Z
/// by `2 * step * scalar` a pass while the countdown arm 3 armed
/// (`scalar << 4`) drains by `step * scalar`: `32 * scalar` in all. At the
/// battle's scalar `8` that is `0x100`, from the seat's `-0x80` to `0x80`.
pub const PUERA_SLIDE_ARM: u8 = 4;

pub const PUERA_SLIDE_END_Z: i16 = 0x80;

/// The slide per engine tick: one vsync of `2 * step * scalar` at step `2`
/// and scalar `8`.
pub const PUERA_SLIDE_PER_TICK: i16 = 16;

/// The modules whose seat arm drains a countdown and calls the installer
/// only on the pass that finds it spent (a `bgez` / `bgtz` straight ahead of
/// `jal 0x801F19EC`), so the creature appears as the arm **leaves**, not as
/// it is entered: PROT 0904 (`0x801F6E5C`), 0905 (`bgez` at `0x801F7198`,
/// ahead of the arm-4 kills, the caption and `jal 0x801F19EC` at
/// `0x801F7284`), 0907 (`0x801F76B8`), 0911
/// (`0x801F70A0`), 0915 (`0x801F6E54`), 0916 (`0x801F706C`), 0917
/// (`0x801F6E30`), 0920 (`0x801F6CEC`), 0921 (the gate at the head of the arm
/// whose spawn block ends in `0x801F6FA4`), 0923 (`0x801F6D9C`), 0931
/// (`0x801F6E1C`), 0932 (`0x801F6EA4`) and 0934 (`0x801F7028`). PROT 0928's arm 4 returns on every pass its sweep word has
/// not reached its end (`bne t0,v0` at `0x801F73B0`), and only the passing one
/// cuts the camera and calls the installer (`0x801F7444` / `0x801F744C`).
/// PROT 0929's arm 5 drains its countdown (`bgtz` at `0x801F6FFC`) ahead of
/// `jal 0x801F19EC` at `0x801F7080`. Their seat arm is
/// [`legaia_engine_cast::cast_module_camera::module_seat_arm`]; the
/// summon-hold modules already name the arm after theirs. The recorded
/// `creature.csv` of each cast reads the seat's node first on the arm after.
/// PROT 0910 (`0x801F6CDC`), 0913 (`0x801F6D14`), 0914 (`0x801F6C98`) and 0933
/// (`bne v0,zero` at `0x801F6D58`, the `jal` at `0x801F6D70`) poll the creature stream
/// (`FUN_8003F2B8(1)`, `bne` to the busy return) right ahead of the
/// installer, on the arm that is also the module's CD poll, so they seat as
/// the poll lets the arm through: seated on entry, the creature stood in the
/// open through the drive's whole modelled wait. PROT 0912's arm 2 has the
/// same gate (`0x801F6C24`) but seats its crystal records on the creature in
/// the same pass, which the host stages ahead of a seat owed to the pass, so
/// it keeps the entry seat.
/// Seated on entry, PROT 0933's creature ran its clip through the drive's
/// modelled wait and opened arm 6 four keyframes ahead of retail's.
/// PROT 0903 (`jal 0x8003F2B8` / `bne` at `0x801F6D2C..0x801F6D34`, the
/// installer at `0x801F6D3C`), 0906 (`0x801F6CF8..0x801F6D00`, installer
/// `0x801F6D10`) and 0908 (`0x801F6E20..0x801F6E28`, installer `0x801F6FC0`)
/// poll the same way. Seated on entry, their creature stood one pass early on
/// the caster's point and its node took one more advance than retail's
/// (Gimard's first rows `2`, `4` against `2` on the stage point; Zenoir's
/// `4`, `8` against `4`).
pub const SEATS_ON_PASS: [u32; 23] = [
    903, 904, 905, 906, 907, 908, 910, 911, 913, 914, 915, 916, 917, 920, 921, 923, 928, 929, 930,
    931, 932, 933, 934,
];

/// The modules whose seat arm polls ahead of the installer but whose seat the
/// host stands on entry (see [`SEATS_ON_PASS`], PROT 0912): until the arm lets
/// through, retail has no node on seat 7, so the stood creature neither ticks
/// nor draws. The `0x8A` recording's first creature row reads cursor `1` on
/// the pass that leaves arm 2, four passes after the arm is entered; ticked
/// from entry, the clip ran four sixteenths ahead through arms 8 to 10.
pub const ENTRY_SEATED_BEHIND_POLL: [u32; 1] = [912];

/// Whether PROT `prot_entry`'s creature, stood on entry of seat arm `arm`,
/// is still behind the arm's poll at module phase `phase`.
pub fn seat_behind_poll(prot_entry: Option<u32>, arm: u8, phase: u8) -> bool {
    prot_entry.is_some_and(|e| ENTRY_SEATED_BEHIND_POLL.contains(&e)) && phase == arm
}

/// Whether PROT `prot_entry`'s owed seat is due at module phase `phase`,
/// given its seat arm `arm`.
pub fn seat_due(prot_entry: Option<u32>, arm: u8, phase: u8) -> bool {
    if prot_entry.is_some_and(|e| SEATS_ON_PASS.contains(&e)) {
        phase > arm
    } else {
        phase >= arm
    }
}

#[cfg(test)]
mod seat_due_tests {
    use super::*;

    /// PROT 0930's seat arm hides the creature it stands (`0x801F6EB8..
    /// 0x801F6EC0`), behind its CD poll (`0x801F6D90`).
    #[test]
    fn horn_seats_on_its_pass_and_hidden() {
        assert!(!seat_due(Some(930), 3, 3));
        let w = seat_arm_write(930).expect("seat row");
        assert_eq!(w.colour, Some(0));
        // The tint state alone: the arm stores no blend word `+0x0C`.
        assert_eq!((w.flag, w.tint), (Some(0xFF), None));
    }

    /// PROT 0912's creature stands from arm 2's entry and is no node until
    /// the arm's poll lets through.
    #[test]
    fn freed_stands_behind_its_poll_through_arm_two() {
        assert!(seat_behind_poll(Some(912), 2, 2));
        assert!(!seat_behind_poll(Some(912), 2, 3));
        assert!(!seat_behind_poll(Some(910), 2, 2));
        assert!(!seat_behind_poll(None, 2, 2));
    }

    /// A gate ahead of the installer holds the seat to the arm's pass (PROT
    /// 0934's countdown, PROT 0903's stream poll); an arm with none seats as
    /// it is entered.
    #[test]
    fn a_gated_seat_arm_seats_on_its_way_out() {
        assert!(!seat_due(Some(934), 5, 5));
        assert!(seat_due(Some(934), 5, 6));
        assert!(!seat_due(Some(903), 3, 3));
        assert!(seat_due(Some(903), 3, 4));
        assert!(seat_due(Some(922), 3, 3));
        assert!(seat_due(None, 3, 3));
    }

    /// PROT 0905's arm 5 drains its countdown (`bgez` at `0x801F7198`)
    /// before `jal 0x801F19EC` at `0x801F7284`, and its pass jumps the phase
    /// by three: the creature is first seated at arm 8, as
    /// `party_basic_attack_vs_gobu_gobu`'s `0x83` recording reads it.
    #[test]
    fn vera_seats_as_arm_five_jumps_to_eight() {
        assert!(!seat_due(Some(905), 5, 5));
        assert!(seat_due(Some(905), 5, 8));
    }

    /// PROT 0910's arm 2 is its CD poll and its seat: `FUN_8003F2B8(1)`
    /// returns busy (`bne` at `0x801F6CE4`) ahead of `jal 0x801F19EC` at
    /// `0x801F6D10`, so the creature waits out the modelled drive.
    #[test]
    fn swordie_seats_as_its_poll_lets_arm_two_through() {
        assert!(!seat_due(Some(910), 2, 2));
        assert!(seat_due(Some(910), 2, 3));
    }

    /// PROT 0933's arm 2 polls the stream (`bne v0,zero` at `0x801F6D58`)
    /// ahead of `jal 0x801F19EC` at `0x801F6D70` and hides what it seats.
    #[test]
    fn terra_seats_hidden_as_its_poll_lets_arm_two_through() {
        assert!(!seat_due(Some(933), 2, 2));
        assert!(seat_due(Some(933), 2, 3));
        let w = seat_arm_write(933).expect("seat row");
        assert_eq!(w.colour, Some(0));
        // The tint state alone: the arm stores no blend word `+0x0C`.
        assert_eq!((w.flag, w.tint), (Some(0xFF), None));
        assert_eq!(w.rate, Some(4));
    }
}
