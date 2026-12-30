//! [`BarSeed`]: the HP / MP / status bars a capture shows, applied to the
//! engine's combatants, with their environment hand-off.

/// [`BarSeed::slot`] values from this base name an **empty retail pool
/// seat** (`slot - EMPTY_SEAT_SLOT_BASE`) rather than an engine actor: only
/// the ground pair is read, and it stands the seat's struct
/// (`World::seat_empty_battle_seat`). Engine slots never reach it.
pub const EMPTY_SEAT_SLOT_BASE: u8 = 0x80;

/// Swing bytes a [`BarSeed::decided_strike`] carries: the queue
/// `+0x1DF..+0x1EE` short of its terminator.
pub const STRIKE_BYTES: usize = 15;

/// One combatant's mid-fight bars as the capture read them: engine actor
/// slot, HP, MP - and, where the seed places it, the live ground pair
/// `+0x34` / `+0x38` (`RetailBattle::seeded_ground`). A slot from
/// [`EMPTY_SEAT_SLOT_BASE`] carries an empty seat's ground instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarSeed {
    pub slot: u8,
    pub hp: u16,
    pub mp: u16,
    /// A party seat's maximum `+0x14E` where the capture's own word stands
    /// off its character record's: a probe raised the seat's pool
    /// (`LEGAIA_TOUGH=2`), which the fight reads and the HUD shows but the
    /// record never saw. `None` keeps the maximum the record gave the engine.
    pub hp_max: Option<u16>,
    /// A party seat's maximum MP `+0x152` where the capture's word stands off
    /// its character record's: a battle-local write the replay never ran
    /// (Lapis Wave zeroes it). `None` keeps the maximum the record gave.
    pub mp_max: Option<u16>,
    pub ground: Option<[i16; 2]>,
    /// The heading `+0x46` that goes with [`Self::ground`].
    pub facing: Option<u16>,
    /// A body seeded inside (or past) its defeat fade: the colour lanes it
    /// holds (`RetailBattle::defeat_lanes`).
    pub defeat_lanes: Option<u32>,
    /// The ailments the capture's status word `+0x16E` carries
    /// ([`seedable_status_bits`]); `0` for none.
    pub status: u16,
    /// The initiative key `+0x16C` the seed stands this combatant on for the
    /// first round it plays, or `None` to keep the engine's own roll.
    ///
    /// `Some(0)` is a key the capture holds spent: the combatant had already
    /// dispatched in the round the capture was taken in (`sh zero,0x16c(s3)`
    /// at `0x801E2CDC`, the action SM's `0x0C`), so it sits out that round.
    /// A live key orders the replayed round as the capture's own remainder:
    /// the pick `FUN_801DABA4` takes the highest key first.
    pub init_key: Option<u16>,
    /// The strike this monster had decided when the capture was taken: its
    /// target `+0x1DD` and its swings `+0x1DF..`, zero-terminated. The round
    /// start's pick (`FUN_801DABA4`) runs the picked monster's AI before the
    /// party enters a command, so a menu capture already holds it.
    pub decided_strike: Option<(u8, [u8; STRIKE_BYTES])>,
    /// The monster's self-heal latch `DAT_801C8FE0[index + 4]` stands raised
    /// for the replay's pick (`RetailBattle::heal_gate_passed`).
    pub heal_latch: bool,
    /// The Spirit gauge `+0x170` of a body whose size follows it (Dohati's,
    /// `World::tick_dohati_growth`); `None` keeps the engine's.
    pub gauge: Option<u16>,
    /// A monster seat a split added before the capture, whose display name
    /// the fight's formation does not give
    /// ([`legaia_engine_battle_vm::battle_action::SplitName`]).
    pub split_name: legaia_engine_battle_vm::battle_action::SplitName,
}

/// The status-word bits a seed carries over: the ailments the engine tracks
/// as [`legaia_engine_battle_vm::status_effects::StatusKind`]s. The AI-delegation
/// group `0x380` is left out - it is Rage's equipment passive or a charm, not
/// an ailment the tracker models as one. A confused monster's goes with its seed
/// and stands at a film's gate alone ([`reseat_bar_status`]).
pub fn seedable_status_bits(word: u16) -> u16 {
    use legaia_engine_battle_vm::status_effects::display_flags as f;
    word & (f::AILMENT_MASK & !f::CONFUSE_MASK)
}

/// Raise the ailments `word` carries on engine slot `slot`.
pub(crate) fn seed_status(world: &mut legaia_engine_core::world::World, slot: u8, word: u16) {
    use legaia_engine_battle_vm::status_effects::{StatusKind, display_flags as f};
    let tracker = &mut world.battle.status_effects;
    for (bit, kind) in [
        (f::VENOM, StatusKind::Venom),
        (f::TOXIC, StatusKind::Toxic),
        (f::STONE, StatusKind::Stone),
        (f::NUMB, StatusKind::Numb),
        (f::SLEEP, StatusKind::Sleep),
        (f::CURSE, StatusKind::Curse),
    ] {
        if word & bit != 0 {
            tracker.apply(slot, kind);
        }
    }
    for (limb, bit) in f::ROT_LIMBS.iter().enumerate() {
        if word & bit != 0 {
            tracker.apply(slot, StatusKind::Rot);
            tracker.set_rot_limb(slot, limb as u8);
        }
    }
}

/// Stand every seeded combatant's initiative key `+0x16C` on the capture's,
/// at a film's gate. The round the replay met its gate on spent and drew its
/// own keys, and the Done band's re-pick at state `0x50` (`FUN_801DABA4`)
/// takes the highest one left: on another key it hands the turn to another
/// seat, and a monster's pick draws some `25` words where a member's draws
/// none. The acting seat's key is spent: its seed only put it first in the
/// replayed round.
pub fn reseat_bar_keys(world: &mut legaia_engine_core::world::World, seeds: &[BarSeed]) {
    let acting = world.battle_ctx.active_actor;
    for s in seeds.iter().filter(|s| s.slot < EMPTY_SEAT_SLOT_BASE) {
        if let (Some(k), Some(a)) = (s.init_key, world.actors.get_mut(usize::from(s.slot))) {
            a.battle.init_key = if s.slot == acting { 0 } else { k };
        }
    }
}

/// Stand every pool seat's initiative key `+0x16C` on the state's own word, at
/// a film's gate. [`reseat_bar_keys`] knows the seeded keys alone, and a party
/// action's seeds carry only the spent ones: `battle_tunnelc_party_vahn_2143_vs_139_m139`
/// holds Gala and Xain tied at `107`, retail's tie roll takes Gala, and on the
/// replay's rolled keys Xain's pick drew six more words.
pub fn seat_state_keys(world: &mut legaia_engine_core::world::World, keys: [u16; 7]) {
    let seats = world.battle_seat_map();
    for (r, key) in keys.into_iter().enumerate() {
        if let Some(a) = seats
            .engine(r as u8)
            .and_then(|e| world.actors.get_mut(usize::from(e)))
        {
            a.battle.init_key = key;
        }
    }
}

/// The round a film's state held, for a film that runs on past its first action
/// ([`seat_state_turns`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StateTurns {
    /// The round counter `ctx[+0x28A]`, which the monster picker forks on.
    pub round: u8,
    /// Each pool seat's live AGL `+0x154`, the gauge a monster's swings spend.
    pub agl: [u16; 7],
    /// Each party seat's command still to play: category `+0x1DE`, pool target
    /// `+0x1DD` and queue `+0x1DF..`. `None` for a seat whose turn is spent.
    pub commands: [Option<(u8, u8, [u8; 16])>; 3],
    /// Each party seat's Auto flag `ctx[+0x266 + seat]`, which has the queue
    /// builder draw for every art of the string.
    pub auto: [bool; 3],
    /// Each party seat's AP `+0x170`, a committed Spirit's charge included.
    pub ap: [u16; 3],
}

/// Parse `<round>;<agl0>,..,<agl6>;<cmd0>,<cmd1>,<cmd2>;<ap0>,<ap1>,<ap2>`
/// (`LEGAIA_DIAG_FILM_TURNS`), a command `<category>:<target>:<32 hex digits>`
/// or `-`,
/// with `:a` behind one an Auto pick built.
pub fn parse_state_turns(v: &str) -> Option<StateTurns> {
    let mut f = v.split(';');
    let round = f.next()?.trim().parse().ok()?;
    let agl: Vec<u16> = f
        .next()?
        .split(',')
        .map_while(|s| s.trim().parse().ok())
        .collect();
    let mut commands = [None; 3];
    let mut auto = [false; 3];
    for ((cmd, held), auto) in f.next()?.split(',').zip(&mut commands).zip(&mut auto) {
        let mut c = cmd.trim().split(':');
        let (Some(cat), Some(target), Some(hex)) = (c.next(), c.next(), c.next()) else {
            continue;
        };
        let mut queue = [0u8; 16];
        for (i, b) in queue.iter_mut().enumerate() {
            *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        *auto = c.next() == Some("a");
        *held = Some((cat.parse().ok()?, target.parse().ok()?, queue));
    }
    let ap: Vec<u16> = f
        .next()?
        .split(',')
        .map_while(|s| s.trim().parse().ok())
        .collect();
    Some(StateTurns {
        ap: ap.try_into().ok()?,
        round,
        agl: agl.try_into().ok()?,
        commands,
        auto,
    })
}

/// Stand the rest of a film's round on the state's own: the round counter, the
/// AGL every seat has left, and the attacks and Spirit turns the party has
/// committed and not played. The replay's drive commits commands of its own
/// for the members it does not steer, and its earlier turns spent another
/// share of each monster's gauge: `battle_vozz_party_vahn_2143_vs_52_23_23`'s
/// Mushrin holds `78`, enough for two swings, where the replay's could afford
/// none. A harness seat.
pub fn seat_state_turns(world: &mut legaia_engine_core::world::World, turns: &StateTurns) {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction as Pending;
    let seats = world.battle_seat_map();
    world.battle.monster_ai_state.mode_flags = turns.round;
    for (r, &agl) in turns.agl.iter().enumerate() {
        if let Some(a) = seats
            .engine(r as u8)
            .and_then(|e| world.actors.get_mut(usize::from(e)))
        {
            a.battle.agl = agl;
        }
    }
    let party = usize::from(world.party.party_count.min(3));
    for (a, &ap) in world.actors.iter_mut().take(party).zip(&turns.ap) {
        a.battle.spirit_gauge = ap;
    }
    for (seat, command) in turns.commands.iter().enumerate() {
        let Some((category, target, queue)) = *command else {
            continue;
        };
        let target = seats.engine(target).unwrap_or(target);
        world.battle.round_flow.pending[seat] = match category {
            3 => {
                let len = queue.iter().position(|&b| b == 0).unwrap_or(queue.len());
                world.battle.auto_combo.queues[seat] = Some(queue[..len].to_vec());
                world.battle.auto_combo.flags[seat] = turns.auto[seat];
                Some(Pending::Attack { target })
            }
            4 => Some(Pending::Spirit),
            _ => continue,
        };
    }
}

/// Parse the sound cue ring's four `<id>:<countdown>` slots
/// (`LEGAIA_DIAG_FILM_CUE_RING`), which a film's gate stands on the ring
/// (`World::seat_sfx_ring`). A state can be saved between a cue's push and its
/// drain, which the replay reached on its own clock: retail then plays the cue
/// on the film's first vsync where the replay had played it already
/// (`battle_map02_lip_kid_strike`), or the replay still holds one retail had
/// played (`battle_map03_scale_lizard_strike`). A harness seat.
pub fn parse_cue_ring(v: &str) -> Option<[(i16, i16); 4]> {
    let slots: Vec<(i16, i16)> = v
        .split(',')
        .map_while(|s| {
            let (id, wait) = s.trim().split_once(':')?;
            Some((id.parse().ok()?, wait.parse().ok()?))
        })
        .collect();
    slots.try_into().ok()
}

/// Stand each seeded seat's ailments back on the capture's status word, with
/// no cure announced: the replay reached its gate through a fight of its own,
/// and a hit that landed on the way strips what the capture still holds (the
/// Numb a missed Kiss of Death left on `battle_map02_lip_kid_strike`'s third
/// member, whose idle retail holds frozen through the strike, went to a
/// lead-in swing) or leaves an ailment the capture never had. A film's gate
/// calls it once.
pub fn reseat_bar_status(world: &mut legaia_engine_core::world::World, seeds: &[BarSeed]) {
    use legaia_engine_battle_vm::status_effects::{StatusKind, display_flags as f};
    for s in seeds {
        if s.slot >= EMPTY_SEAT_SLOT_BASE || usize::from(s.slot) >= world.actors.len() {
            continue;
        }
        for (bit, kind) in [
            (f::VENOM, StatusKind::Venom),
            (f::TOXIC, StatusKind::Toxic),
            (f::STONE, StatusKind::Stone),
            (f::NUMB, StatusKind::Numb),
            (f::SLEEP, StatusKind::Sleep),
            (f::CURSE, StatusKind::Curse),
        ] {
            let has = world.raw_status_word(s.slot) & bit != 0;
            if s.status & bit != 0 && !has {
                world.battle.status_effects.apply(s.slot, kind);
            } else if s.status & bit == 0 && has {
                world.battle.status_effects.strip(s.slot, kind);
                world.actors[usize::from(s.slot)].battle.field_flags &= !bit;
            }
        }
        reseat_rot(world, s.slot, s.status);
        // A monster's delegation group (Nighto's Confuse): the tint and the
        // seed's retarget read it.
        if s.slot >= world.party.party_count {
            let flags = &mut world.actors[usize::from(s.slot)].battle.field_flags;
            *flags = *flags & !f::CONFUSE_GROUP | s.status & f::CONFUSE_GROUP;
        }
    }
}

/// Stand one seat's rotted limbs on the capture's status word: a lead-in blow
/// can rot a limb retail holds sound, which then draws dimmed. A film's gate
/// takes it with the other ailments ([`reseat_bar_status`]), a still alone on
/// the frame it compares (`battle_teien_berserker_strike`).
pub fn reseat_rot(world: &mut legaia_engine_core::world::World, slot: u8, word: u16) {
    use legaia_engine_battle_vm::status_effects::{StatusKind, display_flags as f};
    if (world.raw_status_word(slot) ^ word) & f::ROT_MASK == 0 {
        return;
    }
    world.battle.status_effects.strip(slot, StatusKind::Rot);
    if let Some(a) = world.actors.get_mut(usize::from(slot)) {
        a.battle.field_flags &= !f::ROT_MASK;
    }
    for (limb, bit) in f::ROT_LIMBS.iter().enumerate() {
        if word & bit != 0 {
            world.battle.status_effects.apply(slot, StatusKind::Rot);
            world.battle.status_effects.set_rot_limb(slot, limb as u8);
        }
    }
}

/// Stand the party's HP / MP on the seeds' again, and nothing else: a film
/// that opens on a granted flee (`--run-away`) plays the round's refused
/// rolls on the replay's own `rand()` stream, so the monsters' strikes
/// between the first battle tick and the grant are the replay's, not the
/// recording's. The seeds are the recording's bars on its grant, which the
/// flee carries to the field (the battle's HP is persisted to the roster at
/// teardown), so the film re-seats them on the replay's grant.
pub fn reseat_party_bars(world: &mut legaia_engine_core::world::World, seeds: &[BarSeed]) {
    let party = usize::from(world.party.party_count);
    for s in seeds {
        let slot = usize::from(s.slot);
        if slot >= party {
            continue;
        }
        let Some(a) = world.actors.get_mut(slot) else {
            continue;
        };
        land_bars(a, s);
    }
}

/// Stand up the seats the replay's lead-in felled and the capture holds
/// alive, on the capture's own HP / MP. The bars land on the first battle
/// tick, so a lead-in that takes a round of its own can bring a member to the
/// film's gate at zero, or kill a monster the state still fights
/// (`battle_taiku_approach_m112_06`'s second one). A seat alive on both sides
/// keeps the replay's bars. A member stands up as a revived one does, off its
/// kneel and with the root latch down (`World::stand_revived_party_member`):
/// the latch holds the effect-script walk (`0x801DECD0..0x801DECDC`), and the
/// summon band's `0x33` waits on that walk's cursor. A monster's knockdown and
/// defeat fade go through `World::stand_felled_monster`. A harness seat.
pub fn revive_felled_seats(world: &mut legaia_engine_core::world::World, seeds: &[BarSeed]) {
    let party = usize::from(world.party.party_count);
    let felled: Vec<&BarSeed> = seeds
        .iter()
        .filter(|s| {
            s.hp != 0
                && s.slot < EMPTY_SEAT_SLOT_BASE
                && world
                    .actors
                    .get(usize::from(s.slot))
                    .is_some_and(|a| a.battle.hp == 0)
        })
        .collect();
    for s in felled {
        let slot = usize::from(s.slot);
        land_bars(&mut world.actors[slot], s);
        if slot >= party {
            world.stand_felled_monster(slot);
        } else {
            world.stand_revived_party_member(slot);
        }
    }
}

fn land_bars(a: &mut legaia_engine_core::world::Actor, s: &BarSeed) {
    a.battle.hp = s.hp;
    a.battle.liveness = a.battle.hp;
    if a.battle.hp_display.is_some() {
        a.battle.hp_display = Some(a.battle.hp);
    }
    a.battle.mp = s.mp;
}

/// What a state's RAM holds of one monster seat past its bars
/// (`LEGAIA_DIAG_FILM_MONSTERS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterStateSeed {
    /// The seat's record copy `+0x1D`, its element: Rogue's Element Change
    /// (PROT 0964) rewrites it in the fight.
    pub element: u8,
    /// The stolen band's item `0x801C8FE0 + m*4`.
    pub stolen: u8,
    /// The band's took-from-a-monster word `0x801C8FE0 + (m + 8)*4`.
    pub took: u32,
}

/// Parse `<element>:<stolen>:<took>` per monster seat, comma separated.
pub fn parse_monster_states(v: &str) -> Vec<MonsterStateSeed> {
    v.split(',')
        .map_while(|m| {
            let mut f = m.trim().split(':');
            Some(MonsterStateSeed {
                element: f.next()?.parse().ok()?,
                stolen: f.next()?.parse().ok()?,
                took: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// Stand each monster seat on the element and the stolen item the state's RAM
/// holds, at a film's gate. The replay enters a fight of its own, where no
/// Element Change was cast and nothing was stolen: Noa's strikes on Rogue
/// (`battle_rugi_party_noa_1243_vs_168_m168`) then roll at 100 percent
/// affinity where the state's record gives 96, and a felled thief
/// (`battle_geremi_party_gala_2143_vs_107_67_m107`) returns no loot. A harness
/// seat.
pub fn seat_monster_states(
    world: &mut legaia_engine_core::world::World,
    states: &[MonsterStateSeed],
) {
    let party = usize::from(world.party.party_count);
    for (m, s) in states.iter().enumerate() {
        let Some(a) = world.actors.get_mut(party + m) else {
            break;
        };
        if a.battle_monster_id.is_none() {
            continue;
        }
        a.battle_element = Some(s.element);
        world.battle.steal.stolen[m] = s.stolen;
        world.battle.steal.took[m] = s.took;
        if s.stolen != 0 {
            world.battle.monster_ai_state.dat[m] = i32::from(s.stolen);
        }
    }
}

/// Seed the capture's HP / MP onto the engine actors (the engine enters a
/// fight on full bars). Run on the first battle tick by the headless seed and
/// by the `play-window` image child alike: the monster AI's picks and every
/// kill read these bars, so a child on full bars plays a different fight
/// from the one its seed scored.
///
/// A seed that places ground also holds the action seed's formation
/// recentre (`BattleState::seed_recentre_held`): the captured ground
/// already carries it.
pub fn apply_bar_seeds(world: &mut legaia_engine_core::world::World, seeds: &[BarSeed]) {
    if seeds.iter().any(|s| s.ground.is_some()) {
        world.battle.seed_recentre_held = true;
    }
    // A round start that already picked did so on the engine's own keys.
    if seeds.iter().any(|s| s.init_key.is_some()) {
        // The seeder runs at the round start, behind the opening's passes
        // (`WorldToggles::battle_opening_rand_order`), so a seed that lands
        // ahead of the first round's start finds no key rolled: roll them
        // now, as the capture's round had, so the keys it stands down stay
        // spent instead of the round start re-rolling every key (one that
        // had already acted then acts again ahead of the capture's seat).
        // Only a seed that leaves some combatant's key to the roll needs it:
        // one that stands every combatant on a key of its own (a monster's
        // action) would only draw words the round start then draws again.
        let leaves_a_key = seeds
            .iter()
            .any(|s| s.init_key.is_none() && s.slot < EMPTY_SEAT_SLOT_BASE);
        if leaves_a_key && !world.any_living_initiative_key() {
            world.seed_battle_initiative();
        }
        world.forget_parked_turn();
    }
    for s in seeds {
        if let Some(pool) = s.slot.checked_sub(EMPTY_SEAT_SLOT_BASE) {
            if let Some([x, z]) = s.ground {
                world.seat_empty_battle_seat(pool, x, z);
            }
            continue;
        }
        let Some(a) = world.actors.get_mut(usize::from(s.slot)) else {
            continue;
        };
        if let Some(m) = s.hp_max {
            a.battle.max_hp = m;
        }
        if let Some(m) = s.mp_max {
            a.battle.mp_max = m;
        }
        a.battle.hp = s.hp;
        a.battle.liveness = a.battle.hp;
        if a.battle.hp_display.is_some() {
            a.battle.hp_display = Some(a.battle.hp);
        }
        a.battle.mp = s.mp;
        if let Some([x, z]) = s.ground {
            a.move_state.world_x = x;
            a.move_state.world_z = z;
            if a.battle.seat.is_some() {
                a.battle.seat = Some((x, z));
            }
        }
        if let Some(f) = s.facing {
            a.battle.facing_angle = f;
        }
        if let Some(lanes) = s.defeat_lanes
            && a.battle.hp == 0
        {
            a.battle.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE;
            a.battle.render_color = lanes;
        }
        if let Some(k) = s.init_key {
            a.battle.init_key = k;
        }
        a.battle.split_name = s.split_name;
        if let Some(g) = s.gauge {
            a.battle.spirit_gauge = g;
        }
        if s.heal_latch {
            let index = usize::from(s.slot).saturating_sub(usize::from(world.party.party_count));
            if let Some(l) = world.battle.monster_ai_state.dat.get_mut(index + 4) {
                *l = 1;
            }
        }
        // A party member seeded down kneels, as the capture's does: the
        // seat skips the fall that leads there.
        if s.hp == 0 && s.defeat_lanes.is_none() {
            world.seat_downed_kneel(usize::from(s.slot));
        }
        if s.status != 0 {
            seed_status(world, s.slot, s.status);
        }
    }
    for s in seeds {
        if let Some((target, swings)) = s.decided_strike {
            let n = swings.iter().position(|&b| b == 0).unwrap_or(swings.len());
            world.seat_decided_strike(s.slot, target, &swings[..n]);
        }
    }
}

/// `slot:hp:mp[:x:z[:facing]][:d<lanes>][:s<status>][:k[<key>]][:a<target>/<swings>][:m<max>][:g<gauge>][:v][:p|:l],...` for
/// `LEGAIA_BATTLE_BARS`.
pub fn bar_seeds_to_env(seeds: &[BarSeed]) -> String {
    use legaia_engine_battle_vm::battle_action::SplitName;
    seeds
        .iter()
        .map(|s| {
            let head = match (s.ground, s.facing) {
                (Some([x, z]), Some(f)) => format!("{}:{}:{}:{x}:{z}:{f}", s.slot, s.hp, s.mp),
                (Some([x, z]), None) => format!("{}:{}:{}:{x}:{z}", s.slot, s.hp, s.mp),
                _ => format!("{}:{}:{}", s.slot, s.hp, s.mp),
            };
            let head = match s.defeat_lanes {
                Some(l) => format!("{head}:d{l:x}"),
                None => head,
            };
            let head = match s.status {
                0 => head,
                w => format!("{head}:s{w:x}"),
            };
            let head = match s.init_key {
                Some(0) => format!("{head}:k"),
                Some(k) => format!("{head}:k{k}"),
                None => head,
            };
            let head = match s.decided_strike {
                Some((t, swings)) => {
                    let n = swings.iter().position(|&b| b == 0).unwrap_or(swings.len());
                    let hex: String = swings[..n].iter().map(|b| format!("{b:02x}")).collect();
                    format!("{head}:a{t}/{hex}")
                }
                None => head,
            };
            let head = match s.hp_max {
                Some(m) => format!("{head}:m{m}"),
                None => head,
            };
            let head = match s.mp_max {
                Some(m) => format!("{head}:n{m}"),
                None => head,
            };
            let head = match s.gauge {
                Some(g) => format!("{head}:g{g}"),
                None => head,
            };
            let head = if s.heal_latch {
                format!("{head}:v")
            } else {
                head
            };
            match s.split_name {
                SplitName::Formation => head,
                SplitName::Cloned => format!("{head}:p"),
                SplitName::Divided => format!("{head}:l"),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The inverse of [`bar_seeds_to_env`]; malformed entries are skipped.
pub fn bar_seeds_from_env(v: &str) -> Vec<BarSeed> {
    use legaia_engine_battle_vm::battle_action::SplitName;
    v.split(',')
        .filter_map(|e| {
            let e = e.trim();
            let (e, split_name) = match (e.strip_suffix(":p"), e.strip_suffix(":l")) {
                (Some(head), _) => (head, SplitName::Cloned),
                (_, Some(head)) => (head, SplitName::Divided),
                _ => (e, SplitName::Formation),
            };
            let (e, heal_latch) = match e.strip_suffix(":v") {
                Some(head) => (head, true),
                None => (e, false),
            };
            let (e, gauge) = match e.rsplit_once(":g") {
                Some((head, g)) => (head, Some(g.parse().ok()?)),
                None => (e, None),
            };
            let (e, mp_max) = match e.rsplit_once(":n") {
                Some((head, m)) => (head, Some(m.parse().ok()?)),
                None => (e, None),
            };
            let (e, hp_max) = match e.rsplit_once(":m") {
                Some((head, m)) => (head, Some(m.parse().ok()?)),
                None => (e, None),
            };
            let (e, decided_strike) = match e.rsplit_once(":a") {
                Some((head, a)) => {
                    let (t, hex) = a.split_once('/')?;
                    let mut swings = [0u8; STRIKE_BYTES];
                    for (i, b) in swings.iter_mut().enumerate().take(hex.len() / 2) {
                        *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
                    }
                    (head, Some((t.parse().ok()?, swings)))
                }
                None => (e, None),
            };
            let (e, init_key) = match e.rsplit_once(":k") {
                Some((head, "")) => (head, Some(0)),
                Some((head, k)) => (head, Some(k.parse().ok()?)),
                None => (e, None),
            };
            let (e, status) = match e.rsplit_once(":s") {
                Some((head, w)) => (head, u16::from_str_radix(w, 16).ok()?),
                None => (e, 0),
            };
            let (e, defeat_lanes) = match e.rsplit_once(":d") {
                Some((head, l)) => (head, Some(u32::from_str_radix(l, 16).ok()?)),
                None => (e.trim(), None),
            };
            let mut it = e.split(':');
            let slot = it.next()?.parse().ok()?;
            let hp = it.next()?.parse().ok()?;
            let mp = it.next()?.parse().ok()?;
            let ground = match (it.next(), it.next()) {
                (Some(x), Some(z)) => Some([x.parse().ok()?, z.parse().ok()?]),
                _ => None,
            };
            let facing = match it.next() {
                Some(f) => Some(f.parse().ok()?),
                None => None,
            };
            Some(BarSeed {
                slot,
                hp,
                mp,
                hp_max,
                mp_max,
                ground,
                facing,
                defeat_lanes,
                status,
                init_key,
                decided_strike,
                heal_latch,
                gauge,
                split_name,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;

/// Arm the re-seat of a driven action capture
/// ([`legaia_engine_battle_loop::battle_state::BattleState::capture_reseat`]): each time
/// engine slot `seat`'s action seeds, every combatant whose seed places
/// ground stands back on it. Both the headless seed and the image child
/// call it beside [`apply_bar_seeds`].
///
/// `approach_yaw` is a monster-melee capture's arrival
/// ([`legaia_engine_battle_loop::battle_state::BattleState::capture_approach_yaw`]): the
/// attacker's walk onto its target then starts where retail's did.
pub fn arm_capture_reseat(
    world: &mut legaia_engine_core::world::World,
    seat: u8,
    seeds: &[BarSeed],
    approach_yaw: Option<legaia_engine_battle_loop::battle_state::CaptureApproach>,
) {
    let ground: Vec<(u8, i16, i16)> = seeds
        .iter()
        .filter(|s| s.slot < EMPTY_SEAT_SLOT_BASE)
        .filter_map(|s| s.ground.map(|[x, z]| (s.slot, x, z)))
        .collect();
    if !ground.is_empty() {
        world.battle.capture_reseat = Some((seat, ground));
        world.battle.capture_approach_yaw = approach_yaw;
        world.battle.capture_reseat_bars = seeds
            .iter()
            .filter(|s| s.slot < EMPTY_SEAT_SLOT_BASE)
            .map(
                |s| legaia_engine_battle_loop::battle_state::CaptureReseatBars {
                    slot: s.slot,
                    hp: s.hp,
                    mp: s.mp,
                    status: seedable_status_bits(s.status),
                    gauge: s.gauge,
                },
            )
            .collect();
    }
}
