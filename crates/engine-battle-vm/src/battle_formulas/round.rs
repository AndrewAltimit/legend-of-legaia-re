//! Per-round battle bookkeeping: the initiative-key seeder (`FUN_801DA780`)
//! and the agility / action-gauge reset (`FUN_801D88CC`).
//!
//! These are the two passes that run at a round boundary, and the order is
//! **reset first**: the battle-flow SM calls `FUN_801D88CC` at `801d0ed0` and
//! `FUN_801DA780` at `801d0ed8`. So each actor's spendable AGL is restored and
//! its stale action stream cleared, and only then does the seeder assign every
//! slot the key the turn-order selector (`FUN_801DABA4`, ported as
//! `World::next_combatant_by_initiative`) sorts on.
//!
//! The caller-side sweep is ported as `engine-core`'s
//! `BattleRound::boundary`, which the live battle loop runs at its
//! round boundary.

// ---------------------------------------------------------------------------
// Initiative key seeding (FUN_801DA780)
// ---------------------------------------------------------------------------
//
// Retail address caution: `battle-formulas.md` long attributed the base roll to
// `overlay_0897_801e23ec`. That is an aliased VA - PROT 0897's extraction
// over-reads into 0898 and Ghidra maps it at `0x801C0000` instead of the true
// `0x801CE818`, so every `0x801Fxxxx`/`0x801Exxxx` function it surfaces is a
// different battle-overlay routine. The battle-resident seeder is
// `FUN_801DA780`, the direct caller of `FUN_801DABA4`, and it carries four
// terms the aliased reading missed: the wounded-HP bonus, the Curse halving,
// the ability-bit fast/slow arms, and the one-side lockout.

/// One combatant's inputs to the initiative-key seed (`FUN_801DA780`).
#[derive(Clone, Copy, Debug, Default)]
pub struct InitiativeActor {
    /// Live SPD stat (actor `+0x164`).
    pub speed: u16,
    /// Current HP (actor `+0x14C`).
    pub hp: u16,
    /// Max HP (actor `+0x14E`).
    pub max_hp: u16,
    /// Party slot (`0..=2`) rather than a monster slot (`3..=6`). The wounded
    /// bonus is far more generous for the party - see [`seed_initiative`].
    pub is_party: bool,
    /// Status word `actor+0x16E == 0x1000` - the Curse bit alone (the
    /// status widget table's `0x1000` row, the bit that refuses Magic):
    /// halves the finished key.
    pub cursed: bool,
    /// The character record's ability bitfield at `+0xF4`. Only meaningful for
    /// party actors; monsters pass `0`. See [`InitiativeAbility`].
    pub ability_bits: u32,
}

/// The three `+0xF4` ability bits `FUN_801DA780` tests. Two of them force the
/// key rather than adjust it, and each arm is gated on the *other* class being
/// absent - so a character carrying both a fast and a slow bit keeps the plain
/// rolled key.
pub struct InitiativeAbility;

impl InitiativeAbility {
    /// `0x8000` - one of the two "always act last" bits.
    pub const SLOW_A: u32 = 0x0000_8000;
    /// `0x40000` - the other "always act last" bit.
    pub const SLOW_B: u32 = 0x0004_0000;
    /// `0x20000` - "always act first": adds `0x1000`, far above any rolled key.
    pub const FAST: u32 = 0x0002_0000;
    /// Either slow bit.
    pub const SLOW_MASK: u32 = Self::SLOW_A | Self::SLOW_B;
}

/// The key a forced-slow actor is pinned to - below every rolled key (which is
/// always `>= 1` and normally `>= speed`), so the actor acts last.
pub const INITIATIVE_SLOW_KEY: u16 = 1;
/// The bonus a forced-fast actor adds, above the reachable rolled range.
pub const INITIATIVE_FAST_BONUS: u16 = 0x1000;

/// Seed one actor's initiative key (actor `+0x16C`).
///
/// ```text
/// key  = speed + roll + 1                     roll = rand() % (speed/2 + 1)
/// key += wounded_bonus(actor)
/// key  = key >> 1                             if Curse alone (+0x16E == 0x1000)
/// key  = 1                                    if slow-bit && !fast-bit
/// key += 0x1000                               if fast-bit && !slow-bit
/// ```
///
/// The **wounded bonus** rewards being hurt, and the party's schedule is three
/// bands deep against the monsters' flat one:
///
/// | side | condition | bonus |
/// |---|---|---|
/// | party | `hp < max_hp/4` | `(max_hp - hp) >> 4` |
/// | party | `hp < max_hp/2` | `(max_hp - hp) >> 5` |
/// | party | otherwise | `(max_hp - hp) >> 6` |
/// | monster | always | `(max_hp - hp) >> 10` |
///
/// A near-dead party member therefore gets a real turn-order edge (a `>> 4` on
/// three-quarters of a large HP pool is worth more than the SPD roll itself),
/// while a wounded monster's `>> 10` is almost always zero. Callers supply
/// `roll` so the RNG draw order stays the caller's business - retail draws it
/// from `func_0x80056798` once per slot, in slot order.
///
/// PORT: FUN_801da780 (per-actor scoring; the slot sweep, the `ctx+0x290`
/// side lockout - [`apply_side_lockout`] - and the scripted orders stay
/// with the caller)
pub fn seed_initiative(actor: &InitiativeActor, roll: u16) -> u16 {
    let mut key = actor.speed.wrapping_add(roll).wrapping_add(1);
    key = key.wrapping_add(wounded_bonus(actor));
    if actor.cursed {
        key >>= 1;
    }
    let slow = actor.ability_bits & InitiativeAbility::SLOW_MASK != 0;
    let fast = actor.ability_bits & InitiativeAbility::FAST != 0;
    if slow && !fast {
        INITIATIVE_SLOW_KEY
    } else if fast && !slow {
        key.wrapping_add(INITIATIVE_FAST_BONUS)
    } else {
        key
    }
}

/// The missing-HP term of [`seed_initiative`]. Saturating, so a corrupt
/// `hp > max_hp` yields `0` rather than wrapping into a huge bonus.
pub fn wounded_bonus(actor: &InitiativeActor) -> u16 {
    let deficit = u32::from(actor.max_hp.saturating_sub(actor.hp));
    let shift = if actor.is_party {
        if u32::from(actor.hp) < u32::from(actor.max_hp >> 2) {
            4
        } else if u32::from(actor.hp) < u32::from(actor.max_hp >> 1) {
            5
        } else {
            6
        }
    } else {
        10
    };
    (deficit >> shift).min(u32::from(u16::MAX)) as u16
}

/// The modulus of the seeder's RNG draw: `rand() % (speed/2 + 1)`. Never zero,
/// so a zero-SPD actor still rolls cleanly (the draw just contributes nothing).
pub fn initiative_roll_modulus(speed: u16) -> u32 {
    u32::from(speed / 2) + 1
}

/// The formation advantage `ctx+0x290` records - which side got the drop on
/// the other, and therefore which side loses its whole first round.
///
/// The formation roll ([`roll_formation_advantage`], `FUN_80051D84`) writes
/// this byte at battle setup; `FUN_801E295C` state `0x00` latches it into
/// `ctx+0x291` and clears the original. Two consumers read it, and they read
/// *different* copies:
///
/// - the initiative seeder ([`apply_side_lockout`]) reads `+0x290` and zeroes
///   the disadvantaged side's keys, so that side sits out round one;
/// - the escape roll reads the latched `+0x291` and, on
///   [`FormationAdvantage::Preemptive`], sets the party roll equal to the enemy
///   roll so the `roll_p < roll_e` compare cannot fail.
///
/// The shorthand for that second arm is "escape assured", and it overstates
/// what the code does. `FUN_801E791C` applies it at `801e7af0` and only *then*
/// tests the scripted no-escape flag `ctx+0x287` at `801e7b14`, so a pre-emptive
/// strike into a no-flee battle is still caught. Only the forced-flee arm
/// (`_DAT_8007bac0 & 0x100`, which sets the routine's mode word to `2`) bypasses
/// `+0x287`.
///
/// Because the escape roll reads the *latched* copy, the latch in state `0x00`
/// is load-bearing: dropping it (clearing `+0x290` without copying it first)
/// silently disables pre-emptive-strike escapes for the whole battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormationAdvantage {
    /// `ctx+0x290 == 0` - neither side surprised the other.
    None,
    /// `ctx+0x290 == 1` - **back attack**: the monsters got the drop. Party
    /// slots `0..=2` are keyed `0` and turned to face `0x800` (180°).
    BackAttack,
    /// `ctx+0x290 == 2` - **pre-emptive strike**: the party got the drop.
    /// Monster slots `3..=6` are keyed `0` and turned to face `0`.
    Preemptive,
}

/// Alias kept for the initiative-side reading of the same byte.
pub type SideLockout = FormationAdvantage;

impl FormationAdvantage {
    /// Decode the raw `ctx+0x290` / `ctx+0x291` byte. Values other than `1`/`2`
    /// are [`FormationAdvantage::None`].
    pub fn from_byte(b: u8) -> Self {
        match b {
            1 => FormationAdvantage::BackAttack,
            2 => FormationAdvantage::Preemptive,
            _ => FormationAdvantage::None,
        }
    }

    /// Raw byte for this advantage.
    pub fn to_byte(self) -> u8 {
        match self {
            FormationAdvantage::None => 0,
            FormationAdvantage::BackAttack => 1,
            FormationAdvantage::Preemptive => 2,
        }
    }

    /// True when the slot's initiative key must be zeroed. Party slots are
    /// `0..=2`, monster slots `3..=6`.
    pub fn zeroes_slot(self, slot: u8) -> bool {
        match self {
            FormationAdvantage::None => false,
            FormationAdvantage::BackAttack => slot < 3,
            FormationAdvantage::Preemptive => (3..=6).contains(&slot),
        }
    }

    /// The facing (`actor+0x46`) the disadvantaged side is turned to. A back
    /// attack spins the **party** around to `0x800` (180° in the 4096-step
    /// angle space - they were caught looking the wrong way); a pre-emptive
    /// strike faces the **monsters** to `0`.
    pub fn loser_facing(self) -> Option<u16> {
        match self {
            FormationAdvantage::None => None,
            FormationAdvantage::BackAttack => Some(0x800),
            FormationAdvantage::Preemptive => Some(0),
        }
    }
}

/// The two `+0xF8` ability bits that bias the formation roll, and the RNG
/// moduli they swap in.
pub struct FormationAbility;

impl FormationAbility {
    /// `+0xF8` bit 18 - improves the party's odds of a pre-emptive strike:
    /// multiplies the party score by 3/2 **and** drops the pre-emptive RNG
    /// modulus from 16 to 2 (a 1-in-2 gate instead of 1-in-16).
    pub const PREEMPTIVE: u32 = 0x0004_0000;
    /// `+0xF8` bit 19 - guards against back attacks: halves the enemy score
    /// **and** raises the back-attack RNG modulus from 16 to 64.
    pub const GUARD_BACK: u32 = 0x0008_0000;
}

/// Default RNG modulus for both formation gates (a 1-in-16 chance).
pub const FORMATION_MOD_DEFAULT: u32 = 16;
/// Pre-emptive modulus with [`FormationAbility::PREEMPTIVE`] equipped.
pub const FORMATION_MOD_PREEMPTIVE: u32 = 2;
/// Back-attack modulus with [`FormationAbility::GUARD_BACK`] equipped.
pub const FORMATION_MOD_GUARD_BACK: u32 = 64;

/// Inputs to [`roll_formation_advantage`] that don't come from the stat sums.
#[derive(Clone, Copy, Debug, Default)]
pub struct FormationInputs {
    /// OR of the living party members' `+0xF8` ability words. See
    /// [`FormationAbility`].
    pub ability_bits: u32,
    /// The formation's first monster id (`DAT_8007BD0C`).
    pub monster_id: u8,
    /// The current map id (`_DAT_80084540`). Only `0x0C` and `0x15` matter -
    /// they are the two maps carrying scripted ambushes.
    pub map_id: u16,
}

/// Bit `0x200` of the special-battle word `_DAT_8007BAC0`: the Ra-Seru chip
/// is crossed out and its arm refused. The battle round driver reads it at
/// `0x801D12DC` (`FUN_801DBC30(0xF8, 0x42)`, the red X over the chip) and
/// `0x801D1448` (the arm returns without committing), both in `FUN_801D0748`
/// (PROT 0898).
pub const SPECIAL_RASERU_FORBIDDEN: u32 = 0x200;

/// Battle init's pass over the special-battle word (`FUN_800513F0`,
/// `0x800519C0..0x80051A04`):
///
/// ```text
/// if word == 0x200: word = 0          // a lone Ra-Seru bit does not outlive its battle
/// if DAT_8007BD0C == 0xAF: word |= 0x200
/// ```
///
/// `monster_id` is the formation cell's first monster (`DAT_8007BD0C`). Only
/// the exact value `0x200` is cleared; a word carrying other bits (an arena
/// leg's course restrictions) keeps them all.
///
/// PORT: FUN_800513F0 (the special-word arms, `0x800519C0..0x80051A04`)
pub fn battle_init_special_word(word: u32, monster_id: u8) -> u32 {
    let mut word = if word == SPECIAL_RASERU_FORBIDDEN {
        0
    } else {
        word
    };
    if monster_id == 0xAF {
        word |= SPECIAL_RASERU_FORBIDDEN;
    }
    word
}

/// The three Rot limb bits of `+0x16E` (`0x08` / `0x10` / `0x20`).
pub const ROT_ALL_LIMBS: u16 = 0x38;

/// Bit `0x100` of the special-battle word: the arena marker. At battle exit it
/// keeps the party's status words (`0x80046E90..0x80046EA0`) and picks the
/// arena as the next mode (`0x80046DF0` / `0x80046E38`).
pub const SPECIAL_ARENA: u32 = 0x100;

/// One party member's pass through the battle exit's party loop
/// (`FUN_80046A20`, `0x80046E88..0x80046EE4`): unless the special-battle word
/// carries [`SPECIAL_ARENA`] the actor's `+0x16E` status word is cleared
/// (`sh zero,0x16e(v0)` at `0x80046EB0`), and a member at `0` HP is raised to
/// `1` (`0x80046EBC..0x80046ECC`, unconditional). Returns `(status, hp)`.
///
/// Every battle exit reaches the loop - win, escape and wipe converge on
/// `0x80046E64` once the results phase reaches `0x43` - and the controller
/// runs it before the party's anim ticks in the same frame: the controller
/// node is spawned first (`FUN_80055B6C`, `0x80055FC0`) and the actor nodes
/// are appended behind it by battle init, which the controller itself calls
/// (`0x80046F74`); `FUN_80020454` links at the tail and `FUN_8002519C` walks
/// from the head. Each party tick then copies the cleared word into the
/// character record's `+0x12E` (`0x80048040`), and battle init seeds the next
/// fight's actor word from there (`0x80051718..0x80051720`). So an ordinary
/// battle's statuses do not outlive it; an arena leg's do.
///
/// PORT: FUN_80046A20 (the exit party loop, `0x80046E88..0x80046EE4`)
pub fn battle_exit_party_reset(word: u32, status: u16, hp: u16) -> (u16, u16) {
    let status = if word & SPECIAL_ARENA != 0 { status } else { 0 };
    (status, hp.max(1))
}

/// The action SM's wipe rule for a special battle (`FUN_801E295C`,
/// `0x801E6578..0x801E65AC`): after the ordinary party scan (every seated
/// member dead or Stone), a non-zero special-battle word counts the **whole
/// party** down when the leader - actor-table slot `0`, `0x801C9370[0]` -
/// has all three limbs rotted:
///
/// ```text
/// 801e6578  lw   v0,-0x4540(v0)        ; _DAT_8007BAC0
/// 801e6580  beqz v0,0x801e65b0
/// 801e6590  lhu  v0,0x16e(leader)
/// 801e6598  andi v0,v0,0x38
/// 801e659c  bne  v0,0x38,0x801e65b4
/// 801e65ac  lbu  s0,0(ctx)             ; s0 = party count -> the wipe compare
/// ```
///
/// A fighter who cannot swing an arm or kick is out of an arena leg (or a
/// Ra-Seru-forbidden fight) even while standing. The leader's liveness is not
/// read. Returns `true` when the rule forces the wipe.
///
/// PORT: FUN_801E295C (the special-battle wipe rule, `0x801E6578..0x801E65AC`)
pub fn special_battle_wipe(word: u32, leader_status: u16) -> bool {
    word != 0 && leader_status & ROT_ALL_LIMBS == ROT_ALL_LIMBS
}

/// The round driver's run arm for a special battle (`FUN_801D0748` flow state
/// `0xFE`, `0x801D3228..0x801D328C`): once the Run commit has stamped
/// category `5` on the party, a non-zero special-battle word whose leader
/// (`0x801C9370[0]`) carries category `5` hands the round's first turn to
/// the leader (`ctx[+0x274] = 0`) and records the leg outcome
/// `_DAT_80084448 = 4` - "ran" - unless the formation's first monster
/// (`DAT_8007BD0C`) is `0xAF` or `0x3D..=0x3F`:
///
/// ```text
/// 801d322c  lw   v0,-0x4540(v0)        ; _DAT_8007BAC0
/// 801d3234  beqz v0,exit
/// 801d3244  lbu  v1,0x1de(leader)
/// 801d324c  bne  v1,5,exit
/// 801d3254  lbu  v1,-0x42f4(v0)        ; DAT_8007BD0C
/// 801d325c  beq  v1,0xAF / 0x3D / 0x3E / 0x3F, exit
/// 801d3284  sb   zero,0x274(ctx)
/// 801d328c  sw   4,0x4448(0x80080000)
/// ```
///
/// The four exempt ids are exactly the first monsters of the two fights
/// whose `0x200` Ra-Seru bit makes the word non-zero outside the arena
/// ([`battle_init_special_word`], [`formation_roll_special_word`]), so the
/// arm is the arena's: running from a leg gives the contest up.
///
/// PORT: FUN_801D0748 (the special-battle run arm, `0x801D3228..0x801D328C`)
pub fn special_battle_run_forfeit(word: u32, leader_category: u8, first_monster: u8) -> bool {
    word != 0 && leader_category == 5 && !matches!(first_monster, 0xAF | 0x3D..=0x3F)
}

/// The formation roll's side-write on the special-battle word
/// (`FUN_80051D84`, `0x8005200C..0x8005205C`): the Rim Elm ambush - monster
/// ids `0x3D..=0x3F` on maps `0x0C` / `0x15` - raises
/// [`SPECIAL_RASERU_FORBIDDEN`].
///
/// The test sits at the tail of the back-attack arm (`0x80051FD0`), which
/// every path into it reaches: the score gate, the map-gated force and the
/// `0xA7` force. The map-gated force is exactly this condition, so the bit
/// rises whenever the roll runs on such a formation; a roll the caller skips
/// (the scripted no-escape flag `ctx+0x287`, or `DAT_8007B64A`) raises
/// nothing.
///
/// PORT: FUN_80051D84 (the `_DAT_8007BAC0 |= 0x200` side-write, `0x8005200C..0x8005205C`)
pub fn formation_roll_special_word(word: u32, inputs: &FormationInputs) -> u32 {
    if matches!(inputs.map_id, 0x0C | 0x15) && (0x3D..=0x3F).contains(&inputs.monster_id) {
        word | SPECIAL_RASERU_FORBIDDEN
    } else {
        word
    }
}

/// Whether the formation is one of the two scripted back attacks
/// [`roll_formation_advantage`] takes regardless of the scores: monster ids
/// `0x3D..=0x3F` on maps `0x0C` / `0x15`, or monster id `0xA7` (Lapis)
/// anywhere. Every such fight opens on the monsters' round.
///
/// PORT: FUN_80051D84 (the two override arms)
pub fn formation_ambush_scripted(inputs: &FormationInputs) -> bool {
    (matches!(inputs.map_id, 0x0C | 0x15) && (0x3D..=0x3F).contains(&inputs.monster_id))
        || inputs.monster_id == 0xA7
}

/// Roll the battle's formation advantage (`FUN_80051D84`).
///
/// Both sides' **average** SPD is compared, each blurred by a random spread, and
/// the winner still has to pass a rarity gate:
///
/// ```text
/// p = mean(party SPD);  e = mean(enemy SPD)
/// a = p + rand() % (2*|p - e|)          // party score
/// b = e + rand() % (2*|a - e|)          // enemy score, spread about the *party* score
/// a += a >> 1        if PREEMPTIVE bit  // 3/2
/// b -= b >> 1        if GUARD_BACK bit  // 1/2
/// back attack   if a < b && rand() % mod_back == 0
/// pre-emptive   if b < a && rand() % mod_pre  == 0
/// ```
///
/// Note `b`'s spread is taken about `|a - e|`, i.e. the *already-rolled* party
/// score - not about `|p - e|`. The two draws are therefore correlated, and a
/// party that rolls high widens the enemy's spread as well.
///
/// Two scripted overrides force a back attack regardless of the scores: the
/// monster ids `0x3D..=0x3F` on maps `0x0C` / `0x15`, and the monster id `0xA7`
/// anywhere. The map-gated arm additionally sets `_DAT_8007BAC0 |= 0x200`,
/// which stays with the caller.
///
/// Retail skips the whole roll when the battle carries the scripted no-escape
/// flag (`ctx+0x287`) or `DAT_8007B64A` is set; callers gate on that before
/// calling. Draws are taken in retail order, so `rand` must be the same
/// generator the rest of the battle shares.
///
/// PORT: FUN_80051d84
pub fn roll_formation_advantage(
    party_spd: &[u16],
    enemy_spd: &[u16],
    inputs: &FormationInputs,
    rand: &mut dyn FnMut() -> u32,
) -> FormationAdvantage {
    // Scripted back attacks bypass the score comparison entirely.
    let scripted_ambush = formation_ambush_scripted(inputs);

    if party_spd.is_empty() || enemy_spd.is_empty() {
        return if scripted_ambush {
            FormationAdvantage::BackAttack
        } else {
            FormationAdvantage::None
        };
    }

    let mean = |v: &[u16]| -> u32 { v.iter().map(|&s| u32::from(s)).sum::<u32>() / v.len() as u32 };
    let p = mean(party_spd);
    let e = mean(enemy_spd);

    // The two spread divides at `0x80051F04` / `0x80051F28` are bare `div v0,v1`
    // with no divisor test and no `break`, unlike the escape roll's divides. Level
    // sides divide by zero, which on the R3000 leaves `HI` = the dividend: the raw
    // `rand()` is the spread, and the draw is taken either way.
    let spread = |lo: u32, hi: u32, rand: &mut dyn FnMut() -> u32| -> u32 {
        let span = lo.abs_diff(hi) * 2;
        let r = rand();
        if span == 0 { r } else { r % span }
    };

    let mut a = p + spread(p, e, rand);
    let mut b = e + spread(a, e, rand);

    let pre_bit = inputs.ability_bits & FormationAbility::PREEMPTIVE != 0;
    let back_bit = inputs.ability_bits & FormationAbility::GUARD_BACK != 0;
    if pre_bit {
        a += a >> 1;
    }
    if back_bit {
        b -= b >> 1;
    }
    let mod_pre = if pre_bit {
        FORMATION_MOD_PREEMPTIVE
    } else {
        FORMATION_MOD_DEFAULT
    };
    let mod_back = if back_bit {
        FORMATION_MOD_GUARD_BACK
    } else {
        FORMATION_MOD_DEFAULT
    };

    if (a < b && rand().is_multiple_of(mod_back)) || scripted_ambush {
        FormationAdvantage::BackAttack
    } else if b < a && rand().is_multiple_of(mod_pre) {
        FormationAdvantage::Preemptive
    } else {
        FormationAdvantage::None
    }
}

/// Apply the `ctx+0x290` side lockout over a seeded 7-slot key table, in place.
///
/// This is the **retail-layout reference**, deliberately without a production
/// caller - and calling it would be wrong, which is a statement about the
/// engine's seating rather than about a missing consumer. It hardcodes
/// retail's **fixed** boundary (party `0..=2`, monsters `3..=6`), because
/// retail reserves three party slots whatever the party size. `engine-core`
/// compacts instead - `enter_battle` seats the first monster at `party_count`,
/// so slot 1 can be a monster - and the address's live port,
/// `World::reseed_initiative` in `engine-core/src/world/battle/initiative.rs`
/// (which carries the `PORT: FUN_801DA780` tag), therefore applies the same
/// rule against its own `party_count` boundary. Calling this copy instead
/// would lock out the wrong side for any party smaller than three.
///
/// It carries a `REF` rather than a second `PORT` tag so the anchor stays
/// attributed to the live implementation (the `first_live_monster_slot`
/// precedent in `battle_action::pool_ops`); the sweep stays here, exercised by
/// `battle_formulas/tests.rs`, as the fixed-slot oracle the engine's seating
/// adapter is checked against.
///
/// REF: FUN_801da780 (the lockout sweep that runs after the per-slot scoring)
pub fn apply_side_lockout(keys: &mut [u16; 7], lockout: SideLockout) {
    for (slot, key) in keys.iter_mut().enumerate() {
        if lockout.zeroes_slot(slot as u8) {
            *key = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Per-round agility reset (FUN_801D88CC)
// ---------------------------------------------------------------------------

/// Cap on a spirit-charged actor's restored AGL (`0x120`) - the same ceiling
/// the spirit-damage formula uses.
pub const SPIRIT_AGL_CAP: u16 = 0x120;

/// Per-round AGL / action-gauge restore (`FUN_801D88CC`, loop A).
///
/// Each round every actor's spendable AGL (`+0x154`) is restored from its base
/// (`+0x156`) - but the arm that fires depends on the actor's action state:
///
/// - **spirit-charged** (`+0x1DE == 4`, or the `+0x1F9` charge byte non-zero):
///   restore to `(base * 7) / 5 + 8`, capped at [`SPIRIT_AGL_CAP`] - a ~40%
///   over-restore, the same shape as the spirit-damage formula.
/// - **plain reset** (`+0x1DE == 3`, or any monster slot `>= 3`): restore to
///   `base`.
/// - **otherwise**: *no reset at all* - a party actor in action state `< 3`
///   carries its remaining AGL into the next round rather than refilling.
///
/// That last arm is easy to miss and is the reason a party member who has been
/// spending AGL mid-combo does not silently refill.
///
/// The caller side - the slot sweep, the `+0x1DF..+0x1EE` action-stream clear
/// and loop B's dead-target re-pick (see [`needs_retarget`]) - is
/// `engine-core`'s `BattleRound::boundary`, which the live battle loop runs
/// when a round ends. The gauge it writes is the battle actor's `+0x154`, and
/// the enemy swing-budget loop spends it.
///
/// The ctx header writes stay with retail's own caller; the engine's boundary
/// hook sits before its active-actor cursor advances, so it has nothing to
/// reset there.
///
/// PORT: FUN_801d88cc (loop A's AGL arm)
pub fn round_reset_agility(cur: u16, base: u16, spirit_charged: bool, plain_reset: bool) -> u16 {
    if spirit_charged {
        let boosted = (u32::from(base) * 7) / 5 + 8;
        boosted.min(u32::from(SPIRIT_AGL_CAP)) as u16
    } else if plain_reset {
        base
    } else {
        cur
    }
}

/// Loop B's re-target predicate (`FUN_801D88CC`): a party actor re-picks its
/// target when the stored slot byte (`+0x1DD`) is out of the `0..=6` slot range
/// or the actor it names is dead (`+0x14C == 0`).
///
/// This predicate is only the "is the stored target still usable" half; the
/// re-pick is `FUN_801DB8B4`. That routine is **not** an RNG-backed picker -
/// an earlier reading here said it was, and the disassembly falsifies it. All
/// 16 of its instructions are a linear scan:
///
/// ```text
/// 801db8b4  li    v1,0x3            ; start at the first monster slot
/// 801db8bc  addiu v0,v0,-0x6c90     ; &DAT_801C9370
/// 801db8c0  addiu a0,v0,0xc         ; ... + 3 pointers
/// 801db8cc  lhu   v0,0x14c(v0)      ; candidate's liveness
/// 801db8d4  bne   v0,zero,0x801db8ec; first living slot wins
/// 801db8e0  sltiu v0,v1,0x7         ; while slot < 7
/// 801db8f0  _move v0,v1             ; returns 7 when the band is wiped
/// ```
///
/// So a party actor whose target died re-points at the **lowest** living
/// monster slot deterministically, and the routine draws nothing from the RNG.
///
/// Wired through `engine-core`'s `BattleRound::boundary` (loop B), which walks
/// the party band only - retail's loop bound is `s1+0xc`, three pointers.
pub fn needs_retarget(target_slot: u8, target_hp: u16) -> bool {
    target_slot > 6 || target_hp == 0
}

/// The `+0x1DF..+0x1EE` window loop A zeroes for every actor each round - the
/// per-action parameter stream (16 bytes). `+0x1DF` is the action id the
/// move-power table is indexed by, so this clear is what makes a stale action
/// unreadable after the round ends.
pub const ACTION_STREAM_RANGE: std::ops::Range<usize> = 0x1DF..0x1EF;

// ---------------------------------------------------------------------------
// Per-round status-0x400 RNG waker (FUN_801F45A4)
// ---------------------------------------------------------------------------

/// The status halfword bit the per-round waker services (battle actor
/// `+0x16E` bit `0x400`, Numb on the icon ladder; its one retail setter is
/// the missed Kiss of Death in PROT 0955, see
/// `docs/subsystems/battle-round-loop.md`).
pub const STATUS_BIT_0X400: u16 = 0x400;

/// Per-round RNG waker for status bit `0x400`, one actor slot's step.
///
/// Retail loops the 7 battle-actor slots (`&DAT_801C9370`); for each live
/// actor (`+0x14C != 0`) whose `+0x16E` status halfword carries bit `0x400`
/// it rolls the shared RNG (`FUN_80056798`) and, when `rng & 7 == 0`, clears
/// exactly that bit (`andi 0xFBFF` at `0x801F4610`, `sh` at `0x801F4614`).
/// The RNG is consumed **only** for live afflicted actors - callers must not
/// pre-roll for empty slots or the stream desyncs.
///
/// Returns the new status halfword, or `None` when nothing changes (dead /
/// empty slot, bit clear, or the 1-in-8 roll misses).
///
/// PORT: FUN_801F45A4
pub fn status_0x400_wakes(status: u16, alive: bool, mut roll: impl FnMut() -> u16) -> Option<u16> {
    if !alive || status & STATUS_BIT_0X400 == 0 {
        return None;
    }
    if roll() & 7 == 0 {
        Some(status & !STATUS_BIT_0X400)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Target framing (FUN_801F0348)
// ---------------------------------------------------------------------------

/// Battle camera height / distance derived from a monster's size class
/// (monster record `+0x1F`), written to `ctx+0x6D0`.
///
/// `clamp(size_class << 7, 0x0C00, 0x1400)`: the default `0x0C00` is also the
/// floor, so only monsters with a size class above `0x18` pull the camera back
/// at all, and everything from `0x28` up saturates at `0x1400`.
///
/// Retail resolves the size byte from the acting actor's target slot
/// (`+0x1DD`), then *overwrites* it with the acting actor's own size when the
/// actor is itself a monster - so a monster's attack frames on the attacker's
/// bulk, not the target's. That second store really does clobber the first; it
/// is not a decompiler artifact.
///
/// This is only the arithmetic; [`camera_height_for_frame`] is the whole
/// routine including the slot gating, and calls this for each of its two
/// lookups.
///
/// PORT: FUN_801f0348 (the `<< 7` + clamp arithmetic)
pub fn camera_height_from_size_class(size_class: u8) -> i16 {
    (i16::from(size_class) << 7).clamp(CAMERA_HEIGHT_MIN, CAMERA_HEIGHT_MAX)
}

/// Floor for `ctx+0x6D0`, and also the value the routine seeds it with before
/// any lookup runs.
pub const CAMERA_HEIGHT_MIN: i16 = 0x0C00;
/// Ceiling for `ctx+0x6D0`.
pub const CAMERA_HEIGHT_MAX: i16 = 0x1400;

/// The whole of `FUN_801F0348`: resolve the battle camera's height/distance
/// (`ctx+0x6D0`) from the acting actor's slot and its target slot.
///
/// ```text
/// 801f0358  sh   v0,0x6d0(a1)        ; seed 0x0C00 unconditionally
/// 801f0374  lbu  v1,0x1dd(a0)        ; target slot
/// 801f037c  sltiu v0,v1,0x8
/// 801f0380  beq  v0,zero,0x801f0404  ; target >= 8 -> straight to the clamp
/// 801f0384  _sltiu v0,v1,0x3
/// 801f0388  bne  v0,zero,0x801f03bc  ; target < 3 (party) -> skip target arm
/// ...       ctx+0x6D0 = monster[target-3].size << 7
/// 801f03cc  sltiu v0,v0,0x3
/// 801f03d0  bne  v0,zero,0x801f0404  ; attacker < 3 (party) -> clamp
/// ...       ctx+0x6D0 = monster[attacker-3].size << 7   (clobbers the above)
/// ```
///
/// The `< 8` test is the routine's **outer gate**, and it is wider than it
/// looks: its branch target is the clamp, so a target slot of `8` or above
/// skips the attacker-side lookup as well. A monster attacking with a
/// nonsense target byte therefore frames at the bare `0x0C00` default rather
/// than on its own bulk - the one path where the attacker's size is ignored.
/// Slot bytes are only ever `0..=6` in a live battle, so the gate is a
/// robustness guard against a stale or uninitialised `+0x1DD`; it is modelled
/// here because "unmodelled" and "unreachable" are different claims and only
/// the disassembly settles which one this is.
///
/// `size_of(slot)` returns the monster record's `+0x1F` size byte
/// ([`legaia_actor_formats::monster_archive::MonsterRecord::size_class`]) for a monster
/// slot; it is never called for a party slot.
///
/// `monster_slot_base` is the first slot of the monster band - the value the
/// disassembly hardcodes as `3` ([`RETAIL_MONSTER_SLOT_BASE`], because retail
/// reserves three party slots whatever the party size). `engine-core` compacts
/// its seating instead and seats the first monster at `party_count`, so it
/// passes its own boundary; this is the same split
/// [`apply_side_lockout`] documents from the other side. Both readings agree
/// whenever the party is three, which is every retail battle beyond the
/// prologue.
///
/// Called at [`ActionSeed`](crate::battle_action::ActionState), which is where
/// `FUN_801E295C` calls it (`801e2d2c`, unconditionally, just ahead of the
/// gated `jal 0x801efe44`, the formation recentre the engine's
/// `BattleActionHost::seed_formation_recentre`
/// hook runs).
///
/// PORT: FUN_801f0348
pub fn camera_height_for_frame(
    attacker_slot: u8,
    target_slot: u8,
    monster_slot_base: u8,
    size_of: impl Fn(u8) -> u8,
) -> i16 {
    let mut h = CAMERA_HEIGHT_MIN;
    // Outer gate: an out-of-range target byte skips both lookups entirely.
    //
    // Retail stores the raw `size << 7` and clamps once at the exit; each
    // lookup here goes through `camera_height_from_size_class`, which clamps
    // in place. The two agree: an intermediate value is either overwritten by
    // the attacker-side store or is itself the value the exit clamp sees, and
    // the clamp is idempotent.
    if target_slot < 8 {
        if target_slot >= monster_slot_base {
            h = camera_height_from_size_class(size_of(target_slot));
        }
        if attacker_slot >= monster_slot_base {
            // Retail re-reads the acting slot and overwrites the target-derived
            // value - a monster frames on its own bulk.
            h = camera_height_from_size_class(size_of(attacker_slot));
        }
    }
    h.clamp(CAMERA_HEIGHT_MIN, CAMERA_HEIGHT_MAX)
}

/// The monster-band base slot the disassembly hardcodes (`sltiu v0,v1,0x3` at
/// `801f0384` / `801f03cc`). Retail reserves party slots `0..=2` unconditionally.
pub const RETAIL_MONSTER_SLOT_BASE: u8 = 3;

#[cfg(test)]
mod special_word_tests {
    use super::*;

    #[test]
    fn the_exit_clears_statuses_unless_the_arena_bit_and_floors_hp() {
        assert_eq!(battle_exit_party_reset(0, 0x38, 0), (0, 1));
        assert_eq!(battle_exit_party_reset(0x200, 0x1001, 50), (0, 50));
        assert_eq!(battle_exit_party_reset(0x100, 0x1001, 0), (0x1001, 1));
    }

    #[test]
    fn the_special_wipe_needs_the_word_and_all_three_rotted_limbs() {
        assert!(special_battle_wipe(0x100, 0x38));
        assert!(special_battle_wipe(0x200, 0x3C));
        // An ordinary battle never takes the rule.
        assert!(!special_battle_wipe(0, 0x38));
        // Two limbs, or the unused 0x40 group bit, are not enough.
        assert!(!special_battle_wipe(0x100, 0x30));
        assert!(!special_battle_wipe(0x100, 0x58));
    }

    #[test]
    fn the_run_forfeit_skips_the_two_raseru_fights() {
        assert!(special_battle_run_forfeit(0x100, 5, 0x10));
        assert!(!special_battle_run_forfeit(0, 5, 0x10));
        assert!(!special_battle_run_forfeit(0x100, 3, 0x10));
        for id in [0xAF, 0x3D, 0x3E, 0x3F] {
            assert!(!special_battle_run_forfeit(0x200, 5, id), "{id:#x}");
        }
        assert!(special_battle_run_forfeit(0x200, 5, 0x40));
    }

    #[test]
    fn battle_init_clears_a_lone_raseru_bit_and_raises_it_for_0xaf() {
        assert_eq!(battle_init_special_word(0x200, 0x10), 0);
        assert_eq!(battle_init_special_word(0x200, 0xAF), 0x200);
        assert_eq!(battle_init_special_word(0, 0xAF), 0x200);
        // A word with other bits keeps them all, the 0x200 included.
        assert_eq!(battle_init_special_word(0x321, 0x10), 0x321);
        assert_eq!(battle_init_special_word(0x101, 0xAF), 0x301);
    }

    #[test]
    fn the_rim_elm_ambush_raises_the_raseru_bit() {
        let at = |map_id: u16, monster_id: u8| FormationInputs {
            ability_bits: 0,
            monster_id,
            map_id,
        };
        for m in 0x3D..=0x3F {
            assert_eq!(formation_roll_special_word(0, &at(0x0C, m)), 0x200);
            assert_eq!(formation_roll_special_word(0, &at(0x15, m)), 0x200);
        }
        assert_eq!(formation_roll_special_word(0, &at(0x0C, 0x40)), 0);
        assert_eq!(formation_roll_special_word(0, &at(0x03, 0x3D)), 0);
        assert_eq!(
            formation_roll_special_word(0, &at(0x0C, 0xA7)),
            0,
            "the 0xA7 force raises nothing"
        );
    }
}
