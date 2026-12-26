# Settled threads: Battle - Damage, status, the AI and spoils

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers damage wrappers and limits, status bits and cures, the AI's choice of target,
wipes and escapes, item drops and the victory pose. A *seat* is a slot of the battle actor table:
`0` to `2` for the party, `3` and up for monsters. An *arm* is one case of a jump table.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Orb's Heal and the hit on the ally](#orbs-heal-and-the-hit-on-the-ally)
- [Damage timing within an attack](#damage-timing-within-an-attack)
- [Stone and Curse in the SCUS effect applier](#stone-and-curse-in-the-scus-effect-applier)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| In normal play, can a fight be won with only Terra standing? | resolved (no) | `disassembly` + `capture` (disc census) | The monster that defeats Noa has used its turn, so it would have to flee in the next round before Terra acts, and her initiative key is at least `46`. The species on her route from Snowdrift Cave to `rikuroa` `P2[48]` reach `37` at most. The faster Hornets of `map01` rows `31..36` are in an area closed off by `keikoku` doors, which stay up until `0x193` is set. There the first matching row wins, which outside the cave gives rows `9..12` ([level-up](../../../subsystems/level-up.md#xp-distribution)). |
| Why does an Orb's Heal change the target's HP by an unexpected amount? | resolved (the projectile does damage first, then `0x3F` heals) | `disassembly` + `capture` | The heal's projectile rolls `FUN_801DD0AC` on its target whatever the spell is (`0x801E188C`, applied at `0x801E1960`). Then `0x3F` calls `FUN_800402F4(0, 0, ..)`, which adds `200` and shows no number. A `--watch` recording has the Killer Bee at `96 -> 46 -> 246`. [Write-up](#an-orbs-heal-strikes-the-ally-it-heals). |
| Why is a measured juggle window longer than `32 * beat / (speed * rate)`? | resolved (the window is counted in whole passes) | `disassembly` | Starting the clip sets the cursor to zero (`sh zero,0x68(s5)` at `0x8004B068`), so no fraction is kept. The tick advances it `(step * speed * rate) >> 1` a pass (`0x80047730..0x80047764`, `step` = `DAT_1F800393`) and updates `+0x1F7` after that (`0x80047E1C..0x80047E54`). The byte therefore drops at the first pass at or after the time in the formula, and with step `3` the difference in vsyncs is larger ([battle-formulas.md](../../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)). |
| Do the party's statuses survive a battle? | resolved (no, except in an arena match) | `disassembly` | At the exit, the loop over the party clears `+0x16E` unless `_DAT_8007BAC0 & 0x100` (`0x80046E90..0x80046EB0`), and raises HP 0 to 1. The controller runs before the actors, so the party's ticks copy the cleared word to record `+0x12E` (`0x80048040` / `0x80047680`), which the next battle loads (`0x80051718`). All actors still run in the exit frame, because the loop over the list ends only on a null next pointer (`0x800251D0..0x800252C0`). All 38 non-battle library states have `+0x12E` 0. Port `battle_formulas::battle_exit_party_reset`. |
| How does the test for a wiped party differ in a special battle? | resolved (the whole party counts as down when the leader has all three Rot bits) | `disassembly` | With `_DAT_8007BAC0` non-zero, `0x801E6578..0x801E65AC` counts the whole party as down when the leader's `+0x16E & 0x38 == 0x38`. The three Rot limbs add up: each new one is ORed in at `0x801E1734..0x801E1740`. Port `battle_formulas::special_battle_wipe`. |
| What does Run do in an arena match? | resolved (the leader acts first and the match is reported as a run) | `disassembly` | The end of flow `0xFE` (`0x801D3228..0x801D328C`) stores `ctx+0x274 = 0` and the match outcome `0x80084448 = 4`. It does not when the first monster is `0xAF` or `0x3D..=0x3F`, which are exactly the two `0x200` fights. Port `special_battle_run_forfeit`, with the leader acting first. |
| Which stat does each damage wrapper read? | resolved (`801DD4B0` INT, `801DD6B4` ATK) | `disassembly` | `FUN_801DD4B0` reads `+0x168` (`lhu` at `0x801DD52C`, `57C`, `594`, `608`) and `FUN_801DD6B4` reads `+0x158` (`0x801DD738`). In `FUN_801E7320` the `+3` is a constant (`addiu a0,v1,0x3` at `0x801E73B8`), and the modulus is the number of monsters in the fight, `ctx[+1]` (`lbu 0x1(v1)` / `div` at `0x801E7380..0x801E7388`), not the length of the actor table. |
| Which routine sets battle status bit `0x400`? | resolved (Kiss of Death, when it misses) | `disassembly` | In PROT 0955, a **miss** of Kiss of Death runs `ori v0,v0,0x400` at `0x801F8CFC` and `sh v0,0x16e(s0)`. A hit sets the target to exactly 1 HP and clears `0x0F80`, without a damage wrapper. All code that sets statuses is listed in [`battle-formulas.md`](../../../subsystems/battle-formulas.md). |
| Which actor does the AI companion's choice look at? | resolved (the first party slot, although it acts for the second; retail works this way) | `disassembly` | The code for character id 4 in `FUN_801EED1C` (`0x801EEE40..0x801EEE48`) reads `actor_table[0]` (`+0x14C` / `+0x14E` / `+0x16E` at `0x801EEE58`, `E8C`, `EC8`) and writes `actor_table[1]` (`lw 0x4(s0)`). For a physical attack it repeats `rand() % ctx[+1] + 3` until that seat is alive (`0x801EEF2C..0x801EEF98`). A monster record with `+0x1E == 2` gives a single `0x0E` (`0x801EEFC8..0x801EEFD4`, store at `0x801EF02C`), any other two draws of `rand() % 2 + 0x0C` (`0x801EEFD8..0x801EF024`). See [`battle-action-queue.md`](../../../subsystems/battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4). |
| Is `ctx[+0x287]` the counter-attack byte? | resolved (**no**: it marks a scripted fight and is set at battle init) | `disassembly` + `capture` | `FUN_800513F0` computes it as `(DAT_8007BD60 >> 5) & 4` (`lbu` at `0x800513F4`, `srl 5` / `andi 4` at `0x80051430` / `34`, store at `0x80051444`). That is bit `0x80` of the flags that `FUN_801DA51C` sets for a formation row with a non-zero `record[+0]`. The byte is `0` or `4`, and 9 of 96 battle states have `4`. The counter-attack byte is `+0x288`. All three reads in `FUN_801E295C` are conditions, so two pieces of code that lower the music and the one that returns an attack never run in an unscripted fight. |
| Do the damage wrappers of moves `0x36` / `0x37` give the same result as the shared damage routine? | resolved (the one that respects defence does, the one that bypasses it does not) | `capture` | Both were run against the same seat. `FUN_801DD4B0` (move `0x36`, respects defence) gives exactly the shared routine's result, 251 against 251, so a capture cannot tell them apart. `FUN_801DD6B4` (move `0x37`, bypasses it) returns 972 where the shared routine returns 311. Exactly one capture-class id per wrapper class has a move-power record. |
| Does any item reach the Point Card strike (effect class `14`)? | resolved (yes: item `0xFE`, by its id and not by a descriptor) | `disassembly` | Class `14` at `0x8004209C` takes `min(_DAT_800845B4, 9999)` from the Point Card's bank and applies it as battle damage. No descriptor has class `14`, but action state `0x3E` tests `actor[+0x1DF] == 0xFE` at `0x801E4080` and stores selector `0x0E` into `actor[+0x1E8]` at `0x801E40C0`, before state `0x3F` calls the applier. [`item-effect-table.md`](../../../formats/item-effect-table.md) |
| How is the item drop after a victory chosen? | resolved (at most one item per battle) | `disassembly` | `FUN_8004E568` (`0x8004F3D8..0x8004F5A0`) rolls `rand() % 100` for every enemy seat against record `+0x49`, plus `30` when a living member has Items Up (`+0x6C0 & 0x20000`). The `+0x48` of the **last** seat that wins is the item, even if it is zero. A seat whose actor has `+0x227` set is skipped, and `_DAT_8007BAC0 != 0` skips the loop. Unless a seat reads 100 or Items Up applies, a `rand() & 3` must then be `0` (`0x8004F584`). Nothing is given when 99 are held ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#the-victory-drop-roll)). |
| How is the party member for the victory pose chosen? | resolved (at random, repeated until the member is eligible) | `disassembly` | `0x801E66A4..0x801E6724` repeats `rand() % party_count` until the slot is eligible. Choosing once among the eligible slots would use the random words differently and pick another slot. |
| What does selector 8 (Antidote) clear? | resolved (both poison bits; a dead target is skipped) | `disassembly` | At `0x80041BCC` / `0x80041C04`, selector 8 of `FUN_800402F4` masks the status word with `0xFFFC` and skips a target at zero HP. Port `engine-battle-vm::battle_action::effect_selector`. |
| How often does battle action state `0x00` run? | resolved (once every round) | `disassembly` | Begin sets the flow word to `0xFE` (`0x801D31AC`), and that state writes `ctx[7] = 0` (`0x801D3224`). State `0x00`, with the formation code and the part of `FUN_801F0450` that handles the pool, therefore runs again at the start of each round. `FUN_801DB318` is flow cases 0 and 2 (`0x801D0EE4`), so it also runs per round. |
| Does a monster's plain attack have an element? | resolved (yes, that of the attacker's record) | `disassembly` | The guard tests inside `FUN_801EC3E4` (`0x801ED5CC..0x801EDA00`) run when a monster attacks a party member, and each reads `0x801C9348[attacker - 3] + 0x1D`. A guard for that element halves the damage above Defense, and All Guard reduces it to `3/4` unless the element is `7`. A Luminous Jewel therefore halves Astral Slash. The port passes the attacker's element, not `7`, for every swing ([battle-formulas.md](../../../subsystems/battle-formulas.md#underdog-rewrite-chip-floor-and-cap)). |
| Why does a battle with a charmed enemy as ally stop responding? | resolved (fixed in the engine and in the patcher) | `disassembly` | The victory code of state `0x5A` assumes that a party member acted last. When a living charmed ally acts as the last monster falls, it reads the win-pose roster `DAT_8007BD10` out of bounds (at `0x801E6770`). The theory about the reroll in `FUN_801E7320` is falsified ([`re-do-not-re-walk.md`](../../re-do-not-re-walk.md#battle--arts--level-up)). The engine's fix is `victory_pose_fixup` / `charm_widen`. On the disc, `legaia_patcher::charm_fix` changes one word at the `0x801E6690` branch to jump to a test in unused SCUS space. Full chain: [battle.md](../../../subsystems/battle.md#enemy-ally-charm-at-the-end-of-action-gate-the-charm-battle-softlock). |
| What sets bit `0x400` of battle-actor `+0x16E`, the status that disables guarding? | resolved (one place, in a cast module) | `disassembly` | Only a **miss** of Kiss of Death in PROT 0955 sets it (`ori v0,v0,0x400` at `0x801F8CFC` after the `lhu +0x16E` at `0x801F8CF4`, stored at `0x801F8D04`). This is a slot-B cast image, so a search of `SCUS_942.54` and the static overlays finds only code that clears the bit (cure `FUN_8004CE2C`, waker `FUN_801F45A4`, item cures, the clear on a hit, the battle exit). The general routines `FUN_801EC3E4` / `FUN_801E09F8` never set `0x400`. Port: `FLAG_KISS_OF_DEATH_MARK` in `kiss_of_death_tick`. All writers: [battle.md](../../../subsystems/battle.md#the-0x16e-status-halfword---retail-writer-inventory). |
| Does the wipe test distinguish "no party in the fight" from "party dead"? | resolved (no; only the port can have the first case) | `disassembly` + `capture` | Retail's `0x5A` wipe test (0898 `0x801E6510..0x801E664C`) goes through the actor table for the number of members at `*(0x8007BD24)`. With zero, the `beq` at `0x801E6524` goes straight to the wipe comparison. Retail never has zero after a battle load. In the port an empty party therefore counted as a wipe at the first end of an action. `BattleActionHost::slot_seated` now allows `PartyWipe` only with `party_seated > 0` (`MonsterWipe` still works), and the pad playthroughs start with retail's roster. Test: `unseeded_battle_wipe_guard.rs`. [details ↓](../../../subsystems/battle.md#an-unseeded-party-reads-as-a-dead-one) |
| Within an attack, what calls `FUN_801EC3E4`, what times the hits, and when is the total subtracted? | resolved (the anim tick calls it every frame; frames `+0x10..+0x13` of the clip record time the hits; HP is written once per combo) | `disassembly` | [details ↓](#attack-band-damage-pacing---the-hit-event-model) |
| What advances the victory counter `gp[+0x9EA]`, which times the mouths in the win pose? | resolved (the battle tick, by the frame step) | `disassembly` | `FUN_80046A20` adds the frame step `DAT_1F800393` on entry, on every battle frame without a condition (`lhu v0,0x9EA(gp)` / `addu` / `sh` at `0x80046A60..0x80046A7C`). The win pose sets it to zero (`sh zero,0x9EA(gp)` at `0x8004EF18`), and the code that draws the mouths reads half of it (`0x8004C87C..0x8004C884`). It counts vsyncs, so the halved value is a 30 Hz clock (the port adds `1` per vsync). [`battle-data-pack.md`](../../../formats/battle-data-pack.md#facial-animation-tracks-entry-0x8c--0x98) |
| Which element is each id `0..=6`? | resolved (earth, water, fire, wind, thunder, light, dark) | `disassembly` | The guard tests at the end of the damage calculation test passive bit `0x1D + attacker element`, and the retail passive table names those seven bits ([`battle-formulas.md`](../../../subsystems/battle-formulas.md)). |

<a id="an-orbs-heal-strikes-the-ally-it-heals"></a>

### Orb's Heal and the hit on the ally

Grade: `disassembly` + `capture`. A monster's heal or buff (spell record class under `0x14`) uses
the Spirit / Item states of the action state machine, and two places change the target's HP.

First, the clip's effect script starts a homing projectile. Its hit code in `FUN_801E09F8` does
not look at what the spell is. It rolls `FUN_801DD0AC` on the row that the caster's `+0x1DF` maps
to (`lbu a0,-0x1(v1)` / `jal 0x801DD0AC` at `0x801E1888..0x801E188C`), subtracts the roll from the target through the safe applier (`sh v0,0x14c(v1)` at `0x801E1960`), and queues the
number for display. Heal maps to `0`, the table's all-zero row, so the roll consists of the stat
terms alone.

Then `0x3F` calls `FUN_800402F4` with the spell record's pair, `(0, 0, ..)` for Heal. This adds
the `200` of the static heal table, stored at `0x800408AC`, and shows no number.

A `--watch 0x800ED684` recording of the Orb's Heal on its Killer Bee (`ropeway_orb_pre_heal`,
target seat 4) shows both stores: `96 -> 46` from `0x801E1960` (`ra 0x801E1894`) in `0x3E`, then
`246` from `0x800408AC` (`ra 0x801E413C`). The frames show the number `50` and `DAMAGE 50`, and no
heal number. Port: `World::land_spirit_band_flight_hit` and the monster arm of
`World::fold_battle_item_action`.

<a id="attack-band-damage-pacing---the-hit-event-model"></a>

### Damage timing within an attack

*Status:* resolved. Evidence: `disassembly` (`FUN_801EC3E4` head `0x801EC41C..0x801EC494`, apply
arm `0x801EE984..0x801EEA78`, epilogue `0x801EECDC..0x801EECE8`; `FUN_80047430` call sites
`0x800478A0` / `0x80047BF0` and the bit-1 cut `0x80047900..0x80047948`; `FUN_8004AD80`
`0x8004B064`) + `capture` (two PCSX-Redux hit-event timelines, a plain Somersault and a
Tri-Somersault Super).

The anim tick calls the damage routine on every frame that a battle clip plays. Bytes
`+0x10..+0x13` of the clip record name the frames on which it hits, and HP changes once per combo.

- **What calls it.** The strike loop of the action state machine (`FUN_801E295C` state `0x1E`)
  only stores one byte in `+0x1DA` and sets `+0x1DC` bit 1. The anim tick calls the damage routine
  with the cursor's frame in `a2`.
- **Test at the start (is this frame a hit).** `ctx[7] != 0x5A`; byte 0 of the current entry in
  `0x0C..=0x1F`; the hit index of the clip `+0x1F4 < 4`; `entry[+0x10 + idx] != 0`;
  `frame + 1 >= entry[+0x10 + idx]`.
- **A hit** uses `entry[idx]` as its power byte, adds the damage to the target's combo word `+0x0`
  and its HP-bar word `+0x10` (`0x801EDB40` / `0x801EDB58`) and increments `+0x1F4`. Starting a
  clip sets the index to zero.
- **The HP write (`s2 = 0` mode).** Two conditions have to hold for a hit: the strike loop has
  finished, which sets the cursor `ctx[+0x15]` to `0xFF` (`0x801EE9A4`), and the hit is the last
  one listed for its clip (`entry[+0x11 + idx] == 0 || idx == 3`). That hit subtracts the whole
  accumulator from `+0x14C` and sets it to zero (`0x801EEA10..0x801EEA74`).
- **The other two `s2` modes** (`0x801EDEE4..0x801EE130`, copy for monster attackers
  `0x801EE790..0x801EE980`). With `s2 != 0`, the routine checks all remaining hits of the action.
  If none can reach a target of its `+0x1E` size class, it applies the total at once. `s2 = 0xFF`
  is the War God Icon's *Attack x2* (ability bit `0x0D`): while `ctx[+0x16] < 2` the total is held
  back, so that both attacks are subtracted together.
- **Bit-1 cut.** The tick starts the next stored byte once `entry[+0x10] + 2 < frame` with
  `entry[+0x76] == 0`, so one swing goes into the next before its clip ends. Art records have
  `+0x76 = 1` and play to their end.
- **Loop window.** For a party member on `0x11` with a latched id `>= 0x2B`, `+0x1F4` is set to
  zero each time the clip loops back (`0x80047840..0x80047878`). A Hyper / Super clip with a loop
  therefore hits again in each cycle.

Captures (N = 2, `scripts/pcsx-redux/autorun_hit_event_timeline.lua` over
`party_basic_attack_vs_gobu_gobu` and `battle_vahn_tri_somersault_super`):

- **Plain three-arrow Somersault.** Swing `0F` (`p0 = 0x18, e0 = 7`, lock `0`) starts and hits at
  frame 6. Swing `0E` (`p0 = 0x13`) starts 8 vsyncs later at frame 10 (the bit-1 cut) and hits at
  frame 6. The `0x19` starter (slot `0x10`, `e0 = 0`) plays without hits. `0x27` is installed at
  slot `0x11` (`e0 = 5`, lock `1`) and hits at frame 4 while the state machine is in `0x20`, and
  the target's HP falls 76 -> 23 in that one frame.
- **Tri-Somersault Super.** Seven hits: `0F`, the two-hit `0x1F` (`p = [0x17, 0x17]`,
  `e = [8, 19]`), `0E` (`p0 = 0x1D`), the `0x1A` SpecialStarter (slot `0x11`, loop window
  `[13, 14] x 5`, solo byte `1`) and three `0x2B` clips. HP falls 3542 -> 2318 on the last one.
- **Limit of the probe.** `*(actor + 0x22C)` alternates between two draw nodes on consecutive
  vsyncs, so a cursor sampled per vsync can come from the node that the tick did not advance
  (three frames behind). The samples from the right node satisfy the test on every hit.
- **Port timeline** (`legaia-engine play-window --battle 4`, `RUST_LOG=legaia_engine_core=debug`,
  N = 2) has the same shape. An Auto queue of two swings, `0C` / `0D`, accumulates and subtracts
  the total on the second hit. A typed `↑↓↑` (`0F 0E 1A 27`) hits with both swings on their
  frames, loops the starter `[13, 14] x 5` with no hit, and subtracts the total once, on the
  frame-4 hit of the Somersault entry (`p0 = 0x18, e0 = 5`, lock `1`).

Port: `legaia_engine_battle_vm::battle_action::hit_event` (the head), `World::tick_battle_hit_events` /
`land_melee_hit` / `apply_combo_total` (`engine-core`). Owning page:
[battle-action-queue.md](../../../subsystems/battle-action-queue.md#a-tactical-art-is-an-ordinary-attack-band-action).

### Stone and Curse in the SCUS effect applier

*Status:* resolved. Evidence: `disassembly`

- The first jump table of `FUN_800402F4`, at `0x80014FA0` (132 entries, bounds test `sltiu 0x84`),
  sends class `9` to the code for Stone and class `10` to that for Curse.
- After the accuracy roll, Stone sets `+0x16E |= 4`, gives back the target's reserved item through
  `FUN_800421D4` if `+0x1DE == 1 && +0x16C != 0` (`+0x16C` is the initiative key, not a cooldown),
  and stores `+0x1DE = 0`. Curse only sets its bit.
- No item-effect record (`0x800752C0`, 130 records) has class `9` or `10`. Only the streamed
  capture-class modules reach this code.
