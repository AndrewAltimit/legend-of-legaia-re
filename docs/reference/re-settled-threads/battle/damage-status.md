# Settled threads: Battle - Damage, status, the AI and spoils

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

Damage wrappers and clamps, status bits and cures, the AI's picks, wipes and escapes, drops and the victory pose.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Orb's Heal and the hit on the ally](#orbs-heal-and-the-hit-on-the-ally)
- [Damage timing within an attack](#damage-timing-within-an-attack)
- [Stone and Curse in the SCUS effect applier](#stone-and-curse-in-the-scus-effect-applier)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Can a fight in normal play be won with only Terra standing? | resolved (no) | `disassembly` + `capture` (disc census) | The monster that downs Noa has used its turn, so it must flee next round before Terra, whose initiative key is at least `46`. The species on her route from Snowdrift Cave to `rikuroa` `P2[48]` reach `37` at most. The faster Hornets of `map01` rows `31..36` stand in a pocket bounded by `keikoku` doors, which stay up until `0x193` is set, and first match gives the pocket outside the cave rows `9..12` ([level-up](../../../subsystems/level-up.md#xp-distribution)). |
| Why does an Orb's Heal land on other numbers? | resolved (the flight strikes, then `0x3F`'s applier heals) | `disassembly` + `capture` | The heal's flight rolls `FUN_801DD0AC` on its victim whatever the cast is (`0x801E188C`, applied at `0x801E1960`), then `0x3F` calls `FUN_800402F4(0, 0, ..)`: `+200`, no popup. A `--watch` recording reads the Killer Bee `96 -> 46 -> 246`. [Write-up](#an-orbs-heal-strikes-the-ally-it-heals). |
| Why does a measured juggle window run past `32 * beat / (speed * rate)`? | resolved (the window counts passes) | `disassembly` | The commit zeroes the cursor (`sh zero,0x68(s5)` at `0x8004B068`), so no fraction carries. The tick advances it `(step * speed * rate) >> 1` a pass (`0x80047730..0x80047764`, `step` = `DAT_1F800393`) and latches `+0x1F7` after the commit (`0x80047E1C..0x80047E54`), so the byte drops on the first pass boundary at or past the formula, and a step-`3` pass overshoots in vsyncs ([battle-formulas.md](../../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)). |
| Do party statuses survive a battle? | resolved (no, except in an arena leg) | `disassembly` | The exit's party loop clears `+0x16E` unless `_DAT_8007BAC0 & 0x100` (`0x80046E90..0x80046EB0`), and floors HP 0 to 1 on every exit. The controller node runs before the actor nodes, so the party ticks copy the cleared word to record `+0x12E` (`0x80048040` / `0x80047680`), which battle init reloads (`0x80051718`). The list walk finishes in the exit frame: its loop ends only on a null next pointer (`0x800251D0..0x800252C0`). All 38 non-battle library states read `+0x12E` as 0. Port `battle_formulas::battle_exit_party_reset`. |
| What does a special battle do at the wipe check? | resolved (the whole party counts down when the leader is fully rotted) | `disassembly` | With `_DAT_8007BAC0` non-zero, `0x801E6578..0x801E65AC` counts the whole party down when the leader's `+0x16E & 0x38 == 0x38`. The three Rot limbs accumulate: the applier ORs each new limb in at `0x801E1734..0x801E1740`. Port `battle_formulas::special_battle_wipe`. |
| What does Run do in an arena leg? | resolved (the leader acts first and the leg reports a run) | `disassembly` | Flow `0xFE`'s tail (`0x801D3228..0x801D328C`) stores `ctx+0x274 = 0` and the leg outcome `0x80084448 = 4`. First monsters `0xAF` and `0x3D..=0x3F` are exempt - exactly the two `0x200` fights. Port `special_battle_run_forfeit`, a leader-first dispatch. |
| Which stat does each damage wrapper read? | resolved (`801DD4B0` INT, `801DD6B4` ATK) | `disassembly` | `FUN_801DD4B0` reads `+0x168` (`lhu` at `0x801DD52C`, `57C`, `594`, `608`) and `FUN_801DD6B4` reads `+0x158` (`0x801DD738`). `FUN_801E7320`'s `+3` is a constant (`addiu a0,v1,0x3` at `0x801E73B8`), and its modulus is the seated monster count `ctx[+1]` (`lbu 0x1(v1)` / `div` at `0x801E7380..0x801E7388`), not the actor table's length. |
| Which routine sets battle status bit `0x400`? | resolved | `disassembly` | PROT 0955's Kiss of Death **miss** arm, `ori v0,v0,0x400` at `0x801F8CFC` followed by `sh v0,0x16e(s0)` (the status appliers are tabulated in [`battle-formulas.md`](../../../subsystems/battle-formulas.md)). The hit arm sets the victim to exactly 1 HP and clears `0x0F80` with no wrapper. |
| What does the AI companion pick read? | resolved (it watches the wrong actor by design) | `disassembly` | `FUN_801EED1C`'s character-id-4 arm (`0x801EEE40..0x801EEE48`) reads `actor_table[0]` (`+0x14C` / `+0x14E` / `+0x16E` at `0x801EEE58`, `E8C`, `EC8`) and writes `actor_table[1]` (`lw 0x4(s0)`). Its physical leg redraws `rand() % ctx[+1] + 3` until the seat is alive (`0x801EEF2C..0x801EEF98`); a monster record with `+0x1E == 2` yields a single `0x0E` (`0x801EEFC8..0x801EEFD4`, store at `0x801EF02C`), otherwise two draws of `rand() % 2 + 0x0C` (`0x801EEFD8..0x801EF024`). See [`battle-action-queue.md`](../../../subsystems/battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4). |
| Is `ctx[+0x287]` the counter-attack byte? | resolved (**no** - it is the scripted-fight flag, derived at battle init) | `disassembly` + `capture` | `FUN_800513F0` computes it as `(DAT_8007BD60 >> 5) & 4`, i.e. bit `0x80` of the per-battle flags that `FUN_801DA51C` raises for a formation row with a non-zero `record[+0]`; the counter-attack byte is `+0x288`. Its value space is `{0, 4}` (`lbu` at `0x800513F4`, `srl 5` / `andi 4` at `0x80051430` / `34`, store at `0x80051444`), and 9 of 96 battle states read `4`. All three `FUN_801E295C` reads gate on it, so two audio-duck arms and the attack-return arm are unreachable in an unscripted fight. |
| Do the two move-`0x36` / `0x37` damage wrappers differ from the shared kernel? | resolved (the respect wrapper does not, the bypass one does) | `capture` | Driving both against the same seat, `FUN_801DD4B0` (move `0x36`, the defence-respecting wrapper) reproduces the shared kernel exactly - 251 against 251 - so nothing in a capture distinguishes it; `FUN_801DD6B4` (move `0x37`, the bypass) returns 972 where the kernel returns 311. Exactly one capture-class id per wrapper class carries a move-power record. |
| Does any item reach the Point Card strike (effect class `14`)? | resolved (yes - item `0xFE`, by id rather than by descriptor) | `disassembly` | Arm `14` at `0x8004209C` takes `min(_DAT_800845B4, 9999)` off the Point Card bank and applies it as battle damage. No descriptor carries class `14`, but action state `0x3E` tests `actor[+0x1DF] == 0xFE` at `0x801E4080` and stores selector `0x0E` into `actor[+0x1E8]` at `0x801E40C0`, ahead of the state-`0x3F` applier call. [`item-effect-table.md`](../../../formats/item-effect-table.md) |
| What does the victory drop roll do? | resolved (at most one item per battle) | `disassembly` | `FUN_8004E568` `0x8004F3D8..0x8004F5A0`: for every enemy seat, `rand() % 100` against record `+0x49`, plus `30` when a living member has Items Up (`+0x6C0 & 0x20000`); the **last** winning seat's `+0x48` decides, even a zero one; a seat whose actor has `+0x227` set is skipped. `_DAT_8007BAC0 != 0` skips the loop. Unless a seat reads 100 or Items Up applies, a `rand() & 3` must then be `0` (`0x8004F584`), and nothing is granted at 99 held ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#the-victory-drop-roll)). |
| How does the victory pose pick a party slot? | resolved (a rejection loop) | `disassembly` | `0x801E66A4..0x801E6724` repeats `rand() % party_count` until the slot is eligible; a uniform pick among eligible slots would spend the same draws on a different slot. |
| What does selector 8 (Antidote) clear? | resolved (both poison bits, and it skips a dead target) | `disassembly` | `0x80041BCC` / `0x80041C04` in `FUN_800402F4`'s selector-8 arm: the status word is masked with `0xFFFC` and a target at zero HP is skipped. Port `engine-battle-vm::battle_action::effect_selector`. |
| How often does battle action state `0x00` run? | resolved (every round) | `disassembly` | Begin sets the flow word to `0xFE` (`0x801D31AC`), and that arm writes `ctx[7] = 0` (`0x801D3224`), so state `0x00` - the formation arm and `FUN_801F0450`'s pool arm with it - re-runs at each round's start. `FUN_801DB318` is flow cases 0 and 2 (`0x801D0EE4`), so it too runs per round. |
| Is a plain monster swing elemental? | resolved (yes - the melee kernel's guard ladder keys on the attacker's record element) | `disassembly` | `FUN_801EC3E4`'s inlined ladder (`0x801ED5CC..0x801EDA00`) runs for a party defender and a monster attacker and reads `0x801C9348[attacker - 3] + 0x1D` in every arm: a matching elemental guard halves the excess over Defense, All Guard takes `3/4` unless the element is `7`. So a Luminous Jewel halves Astral Slash; the port passes the attacker's element, not `7`, for every swing ([battle-formulas.md](../../../subsystems/battle-formulas.md#underdog-rewrite-chip-floor-and-cap)). |
| Enemy-ally charm battle softlock | resolved (both tracks fixed) | `disassembly` | The state-`0x5A` victory arm's party-slot assumption OOB-indexes the win-pose roster `DAT_8007BD10` (via `0x801E6770`) when a living charmed ally is the acting actor at monster-wipe victory - the `FUN_801E7320` reroll theory is falsified ([`re-do-not-re-walk.md`](../../re-do-not-re-walk.md#battle--arts--level-up)). Fixed on both tracks: engine `victory_pose_fixup` / `charm_widen`; disc-side `legaia_patcher::charm_fix`, a single-word detour at the `0x801E6690` keep-branch into a SCUS dead-space liveness guard. Full chain: [battle.md](../../../subsystems/battle.md#enemy-ally-charm-at-the-end-of-action-gate-the-charm-battle-softlock). |
| Battle-actor `+0x16E` bit `0x400` applier (guard-disabling status) | resolved - one setter, in a cast image | `disassembly` | The only setter is PROT 0955's Kiss of Death **miss** arm (`ori v0,v0,0x400` at `0x801F8CFC` over the `lhu +0x16E` at `0x801F8CF4`, stored at `0x801F8D04`) - a slot-B cast image, so a sweep of `SCUS_942.54` and the static overlays finds only clears (cure `FUN_8004CE2C`, waker `FUN_801F45A4`, item cures, the on-hit strip, battle-exit); the generic appliers `FUN_801EC3E4` / `FUN_801E09F8` never reach `0x400`. Port: `FLAG_KISS_OF_DEATH_MARK` in `kiss_of_death_tick`. Writer inventory: [battle.md](../../../subsystems/battle.md#the-0x16e-status-halfword---retail-writer-inventory). |
| "No party seated" vs "party dead" in the wipe scan | resolved (port-only state; guarded) | `disassembly` + `capture` | Retail's `0x5A` wipe scan (0898 `0x801E6510..0x801E664C`) walks the actor table for exactly the seated count at `*(0x8007BD24)`; on a zero count the `beq` at `0x801E6524` falls straight into the wipe compare. Retail has no guard, only a count that is never zero after battle load, so "no party seated" is a **port-only state** that, unguarded, reads as a wipe on the first end-of-action. `BattleActionHost::slot_seated` gates `PartyWipe` on `party_seated > 0` (`MonsterWipe` still resolves), and the pad ladders seed the retail New Game roster. Disc-free pin: `unseeded_battle_wipe_guard.rs`. [details ↓](../../../subsystems/battle.md#an-unseeded-party-reads-as-a-dead-one) |
| Attack-band damage pacing - who calls `FUN_801EC3E4`, what paces the hits, when the total lands | resolved (the anim tick calls it every frame; the clip's `+0x10..+0x13` beats fire the hits; one HP write per combo) | `disassembly` | [details ↓](#attack-band-damage-pacing---the-hit-event-model) |
| What advances the victory counter `gp[+0x9EA]` the win-pose mouth flap clocks on? | resolved (the battle tick, by the frame step) | `disassembly` | The battle tick `FUN_80046A20` adds the frame step `DAT_1F800393` on entry, every battle frame and ungated (`lhu v0,0x9EA(gp)` / `addu` / `sh` at `0x80046A60..0x80046A7C`); the win-pose stage zeroes it (`sh zero,0x9EA(gp)` at `0x8004EF18`) and the stamp pass reads it halved (`0x8004C87C..0x8004C884`). It counts vsyncs, so the halved value is a 30 Hz clock (the port's per-vsync `+1` mirror). [`battle-data-pack.md`](../../../formats/battle-data-pack.md#facial-animation-tracks-entry-0x8c--0x98) |
| Which element is each id `0..=6`? | resolved (earth, water, fire, wind, thunder, light, dark) | `disassembly` | The finisher's guard ladder tests passive bit `0x1D + attacker element`, and the retail passive table names those seven bits ([`battle-formulas.md`](../../../subsystems/battle-formulas.md)). |

<a id="an-orbs-heal-strikes-the-ally-it-heals"></a>

### Orb's Heal and the hit on the ally

Grade: `disassembly` + `capture`. A monster's heal or buff (spell record class under `0x14`) runs the action SM's Spirit / Item band, and two sites land it.

The clip's effect script seeds a homing flight whose hit arm in `FUN_801E09F8` ignores what the cast is: it rolls `FUN_801DD0AC` on the row the caster's `+0x1DF` maps to (`lbu a0,-0x1(v1)` / `jal 0x801DD0AC` at `0x801E1888..0x801E188C`) and takes the roll off the victim through the safe applier (`sh v0,0x14c(v1)` at `0x801E1960`), pushing it onto the readout ring. Heal's map entry is `0`, the table's all-zero row, so the roll is the stat terms alone.

Then `0x3F` calls `FUN_800402F4` with the spell record's pair, `(0, 0, ..)` for Heal: the static heal table's `200`, stored at `0x800408AC` with no popup.

A `--watch 0x800ED684` recording of the Orb's Heal on its Killer Bee (`ropeway_orb_pre_heal`, target seat 4) reads both stores: `96 -> 46` from `0x801E1960` (`ra 0x801E1894`) in `0x3E`, then `246` from `0x800408AC` (`ra 0x801E413C`); the frames show the `50` popup and `DAMAGE 50`, and no heal number. Port: `World::land_spirit_band_flight_hit` and the monster arm of `World::fold_battle_item_action`.

<a id="attack-band-damage-pacing---the-hit-event-model"></a>

### Damage timing within an attack

*Status:* resolved. Evidence: `disassembly` (`FUN_801EC3E4` head `0x801EC41C..0x801EC494`, apply arm
`0x801EE984..0x801EEA78`, epilogue `0x801EECDC..0x801EECE8`; `FUN_80047430` call sites `0x800478A0` /
`0x80047BF0` and the bit-1 cut `0x80047900..0x80047948`; `FUN_8004AD80` `0x8004B064`) + `capture`
(two PCSX-Redux hit-event timelines, a plain Somersault and a Tri-Somersault Super).

The anim tick calls the damage kernel every frame a battle clip plays, the clip's `+0x10..+0x13`
beats fire the hits, and live HP moves once per combo.

- **Who calls it.** The action SM's strike loop (`FUN_801E295C` state `0x1E`) only stages one byte
  into `+0x1DA` and sets `+0x1DC` bit 1; the kernel runs from the anim tick with the cursor frame in
  `a2`.
- **Head guard (is this frame a hit).** `ctx[7] != 0x5A`; the committed entry's byte 0 in
  `0x0C..=0x1F`; the per-clip hit index `+0x1F4 < 4`; `entry[+0x10 + idx] != 0`;
  `frame + 1 >= entry[+0x10 + idx]`.
- **An admitted hit** resolves with `entry[idx]` as its power byte, adds the damage to the target's
  combo word `+0x0` and its HP-bar word `+0x10` (`0x801EDB40` / `0x801EDB58`) and bumps `+0x1F4`; every
  commit zeroes the index.
- **The HP write (`s2 = 0` mode).** The hit that lands after the strike loop has parked the cursor at
  `0xFF` (`ctx[+0x15]`, `0x801EE9A4`) and is its clip's last listed beat
  (`entry[+0x11 + idx] == 0 || idx == 3`) subtracts the whole accumulator from `+0x14C` and zeroes it
  (`0x801EEA10..0x801EEA74`).
- **The other two `s2` arms** (`0x801EDEE4..0x801EE130`, monster-attacker copy
  `0x801EE790..0x801EE980`). `s2 != 0`: a look-ahead over every remaining hit of the action that finds
  none able to connect with the target's `+0x1E` size class applies the total at once. `s2 = 0xFF`: the
  War God Icon's *Attack x2* (ability bit `0x0D`) with `ctx[+0x16] < 2` withholds it so the pair lands
  as one.
- **Bit-1 cut.** The tick commits the next staged byte once `entry[+0x10] + 2 < frame` with
  `entry[+0x76] == 0`, which chains one swing into the next mid-clip; art records carry `+0x76 = 1`
  and play to their natural end.
- **Loop window.** The loop-window arm re-zeroes `+0x1F4` on every rewind for a party slot on `0x11`
  with a latched id `>= 0x2B` (`0x80047840..0x80047878`), so a windowed Hyper / Super clip re-fires its
  hits per cycle.

Captures (N = 2, `scripts/pcsx-redux/autorun_hit_event_timeline.lua` over
`party_basic_attack_vs_gobu_gobu` and `battle_vahn_tri_somersault_super`):

- **Plain three-arrow Somersault.** Swing `0F` (`p0 = 0x18, e0 = 7`, lock `0`) commits and hits at
  frame 6; swing `0E` (`p0 = 0x13`) commits 8 vsyncs later at frame 10 (the bit-1 cut) and hits at
  frame 6; the `0x19` starter (slot `0x10`, `e0 = 0`) plays with no events; `0x27` installs at slot
  `0x11` (`e0 = 5`, lock `1`) and hits at frame 4 while the SM sits in `0x20`, and the target's HP
  falls 76 -> 23 in that one frame.
- **Tri-Somersault Super.** Seven hits across `0F`, the two-hit `0x1F` (`p = [0x17, 0x17]`,
  `e = [8, 19]`), `0E` (`p0 = 0x1D`), the `0x1A` SpecialStarter (slot `0x11`, loop window
  `[13, 14] x 5`, solo byte `1`) and three `0x2B` clips; HP lands 3542 -> 2318 on the last one.
- **Probe caveat.** `*(actor + 0x22C)` alternates between two draw nodes on consecutive vsyncs, so a
  per-vsync cursor sample can read the node the tick did not advance (three frames behind); the
  in-sync stream satisfies the head guard on every hit.
- **Port timeline** (`legaia-engine play-window --battle 4`, `RUST_LOG=legaia_engine_core=debug`,
  N = 2) has the same shape: a two-swing Auto queue `0C` / `0D` accumulates and lands the total on
  the second hit; a typed `↑↓↑` (`0F 0E 1A 27`) hits both swings at their beats, parks the starter
  `[13, 14] x 5` with no hit, and lands the total once on the Somersault entry's frame-4 hit
  (`p0 = 0x18, e0 = 5`, lock `1`).

Port: `legaia_engine_battle_vm::battle_action::hit_event` (the head), `World::tick_battle_hit_events` /
`land_melee_hit` / `apply_combo_total` (`engine-core`). Owning page:
[battle-action-queue.md](../../../subsystems/battle-action-queue.md#a-tactical-art-is-an-ordinary-attack-band-action).

### Stone and Curse in the SCUS effect applier

*Status:* resolved. Evidence: `disassembly`

- `FUN_800402F4`'s first-level jump table at `0x80014FA0` (132 entries, guard `sltiu 0x84`) sends
  class `9` to the Stone arm and class `10` to Curse.
- Stone makes three stores after the accuracy roll: `+0x16E |= 4`; a refund of the target's reserved
  item through `FUN_800421D4`, gated on `+0x1DE == 1 && +0x16C != 0` (`+0x16C` is the initiative key,
  not a cooldown); then `+0x1DE = 0`. Curse sets its bit only.
- No item-effect record (`0x800752C0`, 130 records) carries class `9` or `10`; only the streamed
  capture-class modules reach either arm.
