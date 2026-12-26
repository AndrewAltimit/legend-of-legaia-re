# Do not re-walk: Battle / arts / level-up - actions, damage, arts and spoils

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers loading a battle, the action state machine, damage, arts, spoils and boss
softlocks. In this register, a *seat* is a slot of the battle actor table, and `ctx` is the battle
context structure.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [The scripted-fight stat boost](#the-scripted-fight-stat-boost)
- [`FUN_801F3D3C`](#fun_801f3d3c)
- [The dynamic-slot rewrite](#the-dynamic-slot-rewrite)
- [HP and MP at a level-up](#hp-and-mp-at-a-level-up)
- [Record `+0x9C`](#record-0x9c)
- [`FUN_801DBB8C`](#fun_801dbb8c)
- [HUD shown with the item window](#hud-shown-with-the-item-window)
- [Camera focus of a monster's strike](#camera-focus-of-a-monsters-strike)
- [Gate of the magic chip](#gate-of-the-magic-chip)
- [Op-`0x4E` sub-ops `0..9`](#op-0x4e-sub-ops-09)
- [The Gaza 2 stop at state `0x51`](#the-gaza-2-stop-at-state-0x51)
- [`0x801CFA48`](#0x801cfa48)
- [Source of the slot machine's cabinet](#source-of-the-slot-machines-cabinet)
- [The slot machine's `DAT_801d4134 * 0x10`](#the-slot-machines-dat_801d4134--0x10)
- [`ctx[+0x26]` and `ctx[+0xD]`](#ctx0x26-and-ctx0xd)
- [`0x801E3A20..0x801E3A64`](#0x801e3a200x801e3a64)
- [Source of the Miracle marker](#source-of-the-miracle-marker)
- [`DAT_8007BD10`](#dat_8007bd10)
- [The spell record's `+0x01` byte](#the-spell-records-0x01-byte)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The Begin prompt is late on `map02` because the frame cost of the passes under the formation banner is not modelled | falsified (modelling the cost moves the prompt by two vsyncs) | Plausible: the cost was missing and the passes ran at step `3`. The name timer counts vsyncs, so its length does not depend on the passes. The formation roll was already different ([the opening](../../subsystems/battle-stage-camera/camera-opening.md#the-openings-rand-order)) |
| At every battle end, the fitted cost line can leave out the routines that stop at the end signal | falsified as a default (it makes the ropeway kill worse) | Plausible: retail does not run them, and leaving them out brings a flee closer to retail. The line's offset differs between fights. In `ropeway_noa_javelin_kill` the results hold goes `255` to `257` vsyncs ([battle ends](../../subsystems/battle-stage-camera/frame-cost-fight-offset.md#battle-ends-on-a-full-party)) |
| A four-slot event list reads a byte that no disc data decides, and the byte is `0` | falsified (the disc decides it, and most fights read non-zero) | Plausible: the index is the low byte of the entry's RAM address, the block moves from fight to fight, and the first two fights measured read `0`. The heap starts empty, ids load in ascending order (`0x800543EC..0x800549F0`) and each block is taken from the top of the free node. The address therefore follows from the number of seats, the ids and the block sizes; 145 placements and 22 reads in 86 retail states match. Demon Fly's attack reads `209` ([monster-animation.md](../../formats/monster-animation.md#event-frame-list-entry-0x100x13)). |
| The juggle window is longer than `32 * beat / (speed * rate)` because the clip cursor keeps a fraction of a frame when a new clip is committed | falsified (the commit sets the cursor to zero) | Plausible: a measured window lasts 22 vsyncs against a computed 20, and a 12.4 cursor has a fraction to keep. `FUN_8004AD80` stores `sh zero,0x68(s5)` at `0x8004B068`. The extra time comes from the frame grid: the cursor advances `(step * speed * rate) >> 1` a pass (`0x80047730..0x80047764`), so the byte drops on the first pass boundary after the computed time ([battle-formulas.md](../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)). |
| The anim commit's `+0x1F7` test is a counter / guard (parry) window | falsified (it sets the start of the sound-cue cursor) | Plausible: it is in the commit next to the reaction-entry compares and reads the juggle byte. The store it controls is `sb v0,0x1f6(s1)` at `0x8004B05C`. `+0x1F6` is the cursor with which `FUN_800508DC` reads the entry's `+0x54` cue track, and no damage or guard code reads it. ([settled](../re-settled-threads/battle.md)) |
| A monster action entry's `+0x04` / `+0x08` are runtime keyframe pointers, zero on disc, sampled as per-bone curves | falsified (they are 1-based indices to two clip-morph tracks) | Plausible: the loader writes both words, and the battle draw's `FUN_800495C8` reads `entry+4` right before the pose decode. The words hold indices on 313 entries. `FUN_800495C8` reads the target as envelope keys plus `[object, first_vertex, count]` vertex-delta runs, which it blends into the mesh (`0x800497DC`). Its sibling `FUN_80049858` restores the mesh and is not a second pose copy. |
| Melt Spray takes a fifth off each stat and underflows a stat of `0` or `1` to `0xFFFF` | falsified (a tenth, floored at `1`) | Plausible: the compiler uses the `0x66666667` reciprocal for division by five as well as by ten, and `x + 9` then `x - q` look like a rounded fifth whose zero test misses a `-1`. The shift after `mfhi` is `sra 2` (`0x801F8374`), which makes it a tenth. The reduction never exceeds the stat, so nothing goes negative, and for a stat of `0` or `1` the `bnez` raises the zero result to `1`. |
| Battle status bit `0x400` has no retail setter | falsified (PROT 0955's Kiss of Death sets it when it misses) | Plausible: a word-level search of `SCUS_942.54` and every static overlay finds only code that clears it. The setter is in a cast module loaded in slot B at `0x801F69D8`, which that search did not cover: `lhu v0,0x16e(s0)` at `0x801F8CF4`, `ori v0,v0,0x400` at `0x801F8CFC`, `sh v0,0x16e(s0)` at `0x801F8D04`. |
| The loss window is a pause-menu window descriptor | falsified (a SCUS placement record) | Plausible: it opens and closes like a pause-menu window. `FUN_801D8DE8` ids index the placement table `0x80076C10`, not the menu's descriptor table, and `0x41` / `0x42` share one record shape. |
| The battle pose decoder unwraps angles as `FUN_8001D088` does | falsified (they treat an angle of exactly half a turn differently) | Battle tests `> 0x800` (`slti 0x801`) and the field helper `>= 0x800`, so the battle blend needs its own routine. |
| A second Rot replaces the first limb | falsified (limbs accumulate) | Plausible: one status word per actor looks like one slot. The code ORs each limb into `+0x16E` at `0x801E173C`. A tracker that overwrites the word makes the `0x38` test of the special-battle wipe rule unreachable. |
| Op `3E FF` makes a scripted fight impossible to flee | falsified (the formation row's header byte does) | Plausible: most scripted fights refuse Run. The op's code (`0x801E070C..0x801E0788`, PROT 0897) only writes `sys+0x8A`, `sys+0x94` and `_DAT_8007B5FC` and requests mode `0xE`. `ctx+0x287` comes from the row's `record[+0]`, and three `3E FF` rows (the Rim Elm ambush, the Tetsu spar, `deene` row 11) have `0` there. |
| `_DAT_8007BAC0` is a scripted-fight no-gold flag | falsified (it is the special-battle word) | Plausible: it sets gold to zero. It is non-zero only in an arena leg and in the two fights that forbid Ra-Seru; a boss row does not change it. It also sets EXP to zero and suppresses drops, steals, absorb, spell XP and monster flee. |
| `FUN_8004DC68` dims bodies to highlight the target, measured from the acting actor | falsified (it makes bodies near the camera semi-transparent) | Plausible: it sets semi-transparency bits on bodies near one point during actions. The point is on the camera's view axis: the focus moved back by `dist*25/128` along the yaw. Bodies within `dist/4` of it are drawn with blend `3`, which during a cast affects the caster's side. A replica that runs on RAM images matches 277 of 279 occupied slots. |
| Party entry 8 is a recover clip whose negative speed is a backstep | falsified (it is the kneel of a downed member, root speed `0`) | Plausible: it follows the knockdown, and the files have negative root speeds. Entries 7 and 8 have speed `0` in every file. The negative speeds belong to the knockdown, the block and some flinches. Three states read a dead member at `+0x1D9 = +0x1DA = 8`, and no store in the action state machine names 7 or 8. |
| `+0x1DC` bit 3 (the root-motion latch) is set by the knockdown's tag-`4` chain | falsified (the tag-`8` commit sets it) | Plausible: the latch keeps a downed body still. The tag-8 commit sets it (`0x8004BF28..0x8004BF4C`), and the knockdown's own commit clears `+0x1DC`. |
| `FUN_801E7320` picks a monster target as `rand % count + party_count` | falsified (`+ 3`) | Plausible: the engine places monsters directly after the party. Retail's pool slots are fixed: monster `k` is at slot `3 + k` for any party size, and the routine adds the literal (`addiu a0,v1,0x3` at `0x801E73B8`). |
| `+0x90` / `+0x92` / `+0x94` are the move VM's tween sources | falsified (the per-tick rates of `+0x78` / `+0x72` / `+0x7A`) | Plausible: ops `0x0D` / `0x0F` / `0x11` write them from operands, as they would the start values of a tween. The default motion block of `FUN_80021DF4` adds them into the depth-cue level, render scale and `+0x7A` (`0x80022B18..0x80022B7C`). Under dispatch 3 the same words are the HSV channels of the CLUT cell. |
| `ctx[+0x25]` is the battle's round counter | falsified (it counts the round's skipped turns; the round counter is `+0x28A`) | Plausible: a byte cleared at every round's start looks like a round counter, and a search for `sb ...,0x25` stores in PROT 0898 finds dozens. All but two store a GPU packet's `u` / `v` byte. The context byte is written by the clear at `0x801DAB84` and by the increment for dead slots at `0x801DAC2C`. |
| `ctx[+0x16]` has one writer, the War God Icon refill | falsified (two: the refill and an increment at each strike stage) | Plausible: the refill at `0x801E3A20..0x801E3A64` is the obvious writer of the Attack x2 counter. The strike-stage code also reads record `+0xF4 & 0x2000` again and increments the byte at `0x801E37AC..0x801E37BC`, but only when it is already non-zero (`beqz` at `0x801E37B4`), which raises it to `2` on the second pass ([`battle-action-queue.md`](../../subsystems/battle-action-queue.md#the-war-god-icons-per-stage-bump)). |
| The pool branch of the auto-combo halves its AP budget under record `+0xF8 & 0x800` | falsified (the halving applies to the Spirit cost of inserted arts) | Plausible: `0x800` is the AP-Used-Down passive, and the pool branch spends the AP gauge `actor[+0x154]`. The routine's only `andi 0x800` is at `0x801F0D00`, inside the code that inserts arts at the end, and it halves the Spirit cost per arrow there (`srl s1,v0,1` at `0x801F0D0C`). The pool branch never tests the bit. |
| `FUN_801F138C` puts a captured monster's item into the bag | falsified (it is the item refund for dead slots in `FUN_801DABA4`, printed at a wrong address) | Plausible: the code reads `actor[+0x1DF]` after an `actor[+0x1DE] == 1` test, and a capture is the obvious reason for a monster's slot to give an item. `0x801F138C` is a dump of PROT 0898's `recompute_battle_order` made with the wrong base. `+0x1DE == 1` is the Item category, and the refund returns a fallen fighter's committed item (`0x801DAC44..0x801DAC5C`). |
| The commit-confirm `Reselect` returns to the first party member | falsified (the last member that can act) | Plausible: "reselect" sounds like starting over. By `0x6E` the forward search has moved the cursor past the party, and `FUN_801D32BC(1)` steps one member back. The capture has `ctx[+0x13] = 1`, `ctx[+0x1F] = 1` on a one-member party. |
| Retail chooses the target of an art for the player | falsified (state `0x5A` is a target cursor) | Plausible: an art has a default target. State `0x5A` moves `+0x1DD` with Left / Right through `FUN_801D8D00` (`0x801D21D4..0x801D2268`). |
| The Begin / Reselect confirm follows each member's arts entry | falsified (one party-wide screen after the last able member) | Plausible: it follows an arts entry on screen. It appears once, after any command (Magic and Item included), when `FUN_801DB81C` equals the party count. |
| The in-battle steal is a command, or rolls on the hit | falsified (it rolls on the kill, once per strike chain) | Plausible: the steal table is per-monster like the drop table, and "steal" sounds like an action. The roll is in the branch of `FUN_8004AD80` that runs when a knockdown ends. It sets a latch before it looks at the killer, so an action's first kill uses up that action's attempt ([settled](../re-settled-threads/battle.md)). |
| The steal latch `ctx[+0x27]` is set once per battle and has one writer | falsified (the action state machine clears it at the end of every strike chain) | Plausible: a byte search for a store to `+0x27` finds exactly one `sb`. The clear is `sb zero, 0x16(s5)` at `0x801E3A84` with `s5 = ctx + 0x11`, in the delay slot of the `0x1E -> 0x1F` branch. A search for `0x27(reg)` cannot match that displacement. A write-watch sees the byte go `1 -> 0` at the end of the chain. |
| `FUN_801DD4B0` is the physical-damage wrapper and `FUN_801DD6B4` the spell one | falsified (the other way round) | Plausible: the two wrappers are nearly identical and next to each other. The stat each one loads decides it: `+0x168` (INT) in `801DD4B0`, `+0x158` (ATK) in `801DD6B4`. |
| In `battle_map01_frog_strike`, the left Lippian is dimmed by the solo-target effect and enters the ordering table at a non-zero word | falsified (it is made semi-transparent near the camera, and stays opaque until that routine reads a pose in range) | Plausible: the capture has `+0x21C = 1` on it, and the body looks dark on screen. The dark colour is Lippian's own texture, drawn plainly, and the dimming word has moved only two ease steps. RAM has it with the near-camera value `+0x08 = 0x83000000`, node word `0x87808080`. |
| `FUN_801E93C8` refills the arts gauge / `FUN_80046870` is a charge gauge | falsified (the first restores the animation rate; the second tops up a cooldown) | Plausible: both run around the art commit, where a gauge would be refilled. Neither touches the AP gauge's fields. |
| `ctx[+0x28B]` has four writers, none in the battle overlay | falsified (five; the fifth is a clear in PROT 0898) | Plausible: the four stores in `FUN_8004AD80` were found by a search of SCUS. The clear at `0x801E263C` is a `sb zero` in the overlay's banner tick, which that search never read. |
| Six records set spine flag `0x142` | falsified (two write it for the story; four are menu rows) | Plausible: all six decode as clean `51 42` / `61 42` branches in shipped records, and a list of flag writers does not distinguish a story event from a menu row. Four are rows of a **developer flag-setting menu**: rikuroa `P1[10..12]` sets nine flags in a row, with a matching set of clears, and dolk2 `P1[1]` / dolk `P1[26]` have the same shape. The story writers are rikuroa `P2[50]` and dolk2 `P1[0]`. |
| Both tests of the `0x801E6218` block jump to `0x801E6814` | falsified (they are conditional branches) | Plausible: the block's two exits do reach the same code. They are `beqz 0x801E6158` and `bnez 0x801E6168`, and that code is entered only when neither is taken. The second test reads the byte that `0x801E6210` / `0x801E6214` increment. The LATCHED verdict on the block is unchanged. |
| The battle AI's choice for the companion reads the acting actor | falsified (it reads seat 0 and writes seat 1) | Plausible: every other per-actor routine in the file takes the actor it works for. The character-id-4 branch of `FUN_801EED1C` reads `actor_table[0]` and writes `actor_table[1]`. |
| Selectors `0x10..=0x83` of the battle effect applier are a stat-up / status-clear / queue-end / item family | falsified (116 of them are the epilogue) | Plausible: only the first entries of a 132-slot jump table had been decoded, so the rest looked like undecoded effects. The table at `0x80014FA0` has 15 distinct targets, and 116 slots point at the shared epilogue `0x800421A8`. The only body above `0x0E` is slot `0x82` (`0x800421A0`), which extends the Incense window (see the Incense row under field / locomotion). |
| A learned skill is inserted at the head of the displayed list | falsified (both list writers insert in order) | Plausible: inserting at the head is the simplest implementation. The learned-Arts list of a party slot (`+0x74D`, selector `0x0B`) and the displayed-skill list (`+0x186`, code at `0x80041FB4`) both first search for the position that keeps the list ascending. |
| `FUN_80043264` scans all eight equipment slots | falsified (three) | Plausible: the block it indexes is eight slots wide. Its counter starts at `li v1,0x5` and runs while `slti v1,0x8`, so it reads only `char +0x19B..+0x19D`, the accessory ("Goods") slots. |
| The party leader always strikes the victory pose (no battle-overlay store writes a seat into `ctx[+0x13]`) | falsified (the acting slot poses) | `FUN_801E295C` addresses the context as `s5 = ctx + 0x11` (`0x801E2994`). The `sb v1,0x2(s5)` stores in its victory branch (`0x801E66EC`, `0x801E6740`, `0x801E6760`) therefore write `ctx[+0x13]`, the seat that poses in the results sequence (`0x8004E5A4`). A search for `0x13(` offsets misses them. `noa_levelup_banner` has `ctx[+0x13] == 0` because Vahn finished that fight. |
| The dispatcher for move-VM op `0x2F` exists in one copy per overlay | falsified (one copy, field overlay 0897 only) | Plausible: the call address is fixed, and every slot-A overlay loads there. Every other mapped slot-A overlay and the title overlay have unrelated bytes at that address and no jump table at `0x801CE868`. Op `0x2F` therefore runs only while 0897 is resident, and battle-side move records cannot use it. The `_801d362c` dumps made from captures (world-map / dialog / cutscene labels) are identical. The `0897` static dump contains less because Ghidra does not follow the jump table. See [move-vm-overlay-ext.md](../../subsystems/move-vm-overlay-ext.md#overlay-residency---one-copy-in-the-field-overlay-only). |
| "`FUN_801F3894` spirit/magic damage roll" (called from state `0x3D`) | falsified (VA-aliased dump) | Plausible: a dump exists at that address, and its body is a damage roll. The `overlay_0897_801f3894` dump is `FUN_801DD0AC` byte-for-byte, shifted twice. State `0x3D` calls `FUN_801F3990`, a cast **audio-cue dispatcher**; spirit damage is computed inline in state `0x3E`. Other `801Exxxx` dumps are doubtful too: `801f0348` and `801e23ec` have wrong addresses (the reading of the second drops all three initiative modifier terms); `0x801F1ED4` is correct (checked in the 0898 image); `0x801F45A4` is not verified. See [battle-formulas.md](../../subsystems/battle-formulas.md#initiative-key-seeding-fun_801da780). |
| A level-up **refills** the live HP / MP pools (the captures' "settle" phase at `+0x106` / `+0x10A`) | falsified (that write is the battle-end resync; neither current value changes) | [details ↓](#a-level-up-is-not-a-heal) |
| Navmesh / per-scene navigation data | falsified | `0x80108EA4..0x80109550` is main-heap memory, inside a different block in each scene, not a navmesh with a 24-byte stride. Pointer searches find no RAM cell pointing into the window. Per-scene region / collision / event-trigger data is in the field-file preamble (a count + `u16` offset table + records). It is not in the scene texture pack at block `+4`, which is a `container-formats::pack` of TIMs ([field-pack](../../formats/field-pack.md)). The collision grid is the `+0x4000` MAP region, and the path of the encounter record is at `actor[+0x94]`. |
| Op-`0x4E` sub-ops 4..8 "absolute jump" / "rand -> next PC" readings | falsified (all sub-ops 0..9 are the 7-byte compare-and-skip) | [details ↓](#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare) |
| `801d58f0` / `801d63b0` are two shared routines that block the port | falsified (different overlays have different code at those addresses) | Plausible: a catalog keyed by address alone adds every overlay's references together, which makes two large blockers. The two addresses have different code in different overlays (byte-verified: 80/228/124/308/1 B and 208/1036 B across 0897/baka/cutscene/debug-menu/fishing/slot/dance). They are tracked per overlay as `overlay_<label>_<addr>`; the catalog's ignore category is `va_aliased_overlay_local`. |
| The Charm battle softlock is an unbounded reroll in `FUN_801E7320` | falsified (it cannot loop forever from any reachable state) | Plausible: the reroll loops have no bound of their own. Every reachable caller state has an exit. The scheduler `FUN_801DABA4` never picks a dead actor (test `+0x14C != 0 && !(+0x16E & 0x4)`). The acting `0x380` monster can pick itself, which also ends the loop (`0x801E73E8` clears `+0x1DE`). If no member of the group is alive, the previous `0x5A` has already declared the wipe. The bug is later, in how the `0x5A` victory branch indexes the roster ([battle.md](../../subsystems/battle.md#enemy-ally-charm-at-the-end-of-action-gate-the-charm-battle-softlock)). |
| Gaza 2 `0x51` hang: the clamp asymmetry alone causes it in retail | falsified (it only enlarges an existing difference; the example was a normal state in the middle of an action) | [details ↓](#gaza-2-0x51-park---the-two-falsified-generators) |
| Gaza 2 `0x51` hang: the Final Heal revive comes "at the worst possible moment" (while the HP display is counting down) | falsified on the Gaza 2 move set (in 12/12 revives the accumulator was already empty) | [details ↓](#gaza-2-0x51-park---the-two-falsified-generators) |
| Battle `ctx[+0xD]` is two independent bits, and bit 1 lowers `TR.y` by `0x100` | falsified (it is compared with `1` / `2` / `3`, and `TR.y` is set to a literal `0x400`) | Plausible: for the values the game writes, the branches combine as two bits would, and `0x400` is `0x100` below the assumed default. `FUN_801D5854` tests for equality (`0x801D6510..0x801D6540`), so a value above `3` does nothing, and the branch stores `TR.y = 0x400` directly (`0x801D6564..0x801D6568`). |
| `_DAT_801F69D0` is the counter-attack flag, and the code that reads it gives out the round's turns | falsified (it counts the turns begun, and its one reader is cosmetic) | Plausible: it is next to the counter-attack latch `_DAT_801F6970` and changes once per turn. `FUN_801E295C` sets it to zero at `0x801E2ABC` and `0x801E2E08` and increments it when a turn starts (`0x801E2C24..0x801E2C38`). Its one read in the dumps (`0x801E2B9C`) is a zero test that picks a camera yaw step. |
| The Spirit **halving** flag is a battle-actor `+0x16E` bit | falsified (it is the character record's `+0xF8` bit `0x800`) | Every other per-battle affliction bit is in `+0x16E`. The halving is passive `0x2B` (*AP Used Down*), an accessory bit in the persistent per-character ability bitfield at record `+0xF8`. The queue builder tests it at `0x801EF364` and the status panel at `0x801D4520`. It is still set after a save, so it is not a per-battle bit. |
| `FUN_801DBF9C` (the `0x29` party trigger) applies the spell's outcome | falsified (it sets up the animation and the summon path) | No store in it reaches HP, MP or a target. It writes `+0x1E0..+0x1E2` (`9`, `0x12`, `0xFF`) for any id `>= 0x25` and copies an overlay anim-pair list below that. The streamed module applies the outcome; for a Seru id this is the summon's strike. [details](../re-settled-threads/battle/casts.md#the-party-cast-trigger-is-a-params-stager) |
| "The port never stores the art id, so `actor[+0x1DB]` reads `0x00` all fight" | falsified (it stores `0x01`, then `0x0D`, then `0x0C`) | These are the arm swings that a basic Attack rolls and queues, and a retail state in the middle of an Attack reads the same range. The per-art camera uses `0x1A..=0x2D`, which only the queue bytes of an arts chain produce. Retail therefore does not start the art camera on two arm swings either. [details](../../subsystems/battle-action/melee-sound.md#three-readings-the-port-already-satisfied) |
| "The port can stay in the Done state `0x51` without limit" | falsified (the limit is `ctx[+0x6D8] = 0x3C`, as in retail) | The 60-70 frames seen in a sample are one action's countdown plus the wait for the HP bar to settle. A sample with several actions adds up several of them. [details](../../subsystems/battle-action/melee-sound.md#three-readings-the-port-already-satisfied) |
| "The sparring tutorial reopens the command session, so the cursor cannot move" | falsified (the cursor moves through `0..5`) | The session is reopened only when the resolution is rejected. None of PROT 967's prompts stops the tick either: `ctx[+0x6B2]` is the return of the routine that slides the box, not a test for an open box ([what a prompt holds](../../subsystems/battle-command-flow.md#what-a-prompt-holds)). [details](../../subsystems/battle-action/melee-sound.md#three-readings-the-port-already-satisfied) |
| After an action, its combatants return to the formation positions stored in the data | falsified (retail leaves them where the action ended) | Plausible: the formation is defined in data. Two library states of one solo fight have the combatants in that formation, 1600 apart. Two later ones have the same pair ~300 apart, both far from it, with every actor's `+0x3C`/`+0x40` pair within ~110 units of its live `+0x34`/`+0x38`. The port stores the new position from the live pair at `DoneCleanup`. [details](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants) |
| Staged ids `0x10` and `0x1A` **alone** install at dynamic slot `0x11`, every other art-bank id at `0x10` | falsified (`0x10`, `0x1A` and every art constant `>= 0x1B` install at `0x11`; only the base ids `0x11..=0x19` take `0x10`) | [details ↓](#the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only) |
| Monster record `+0x20` is a per-monster instant-death immunity byte | falsified (it is a double-width texture-page flag) | Plausible: three summon ticks read it before an instant-death roll and force a resist when it is set. 37 of 186 records have it: bosses plus the Evil Fly / Death Wings / Demon Fly family. The code it exists for is the model upload at `0x801F1D0C`, which widens the VRAM rect from `0x20` to `0x40` through `FUN_80055468`. The ticks reuse it to mean "big model". |
| The arena starts `0x8007BAC0` at zero before it tests the story flags | falsified (it is `1`) | Plausible: the word is zero before the arena runs, and the branches that set it run only on a set story flag. `sw $s2` at `0x801CEB8C` stores `1`; `$s2` is loaded 43 instructions and three `jal`s earlier. The value means course 0 with no bans, not "no value". "Every seed has `0x100`" is true only of the three values chosen by a flag. |
| `0x8007B83C` is the word `FUN_8001E890` compares with `== 2` | falsified (that word is the game mode) | Plausible: the routine compares a word with 2, and game mode 2 is the scene-load mode, which stays in the mode word during a load. The compared word is `gp+0x6AC` = `0x8007B9C4`, the pack's own load state. `0x8007B83C` is `gp+0x524`. |
| `0x1F80037D` is a second byte that is updated every frame | falsified (it is the game-speed **rate** scalar) | Plausible: the mode-init reset reloads it together with `0x1F800393`, and at a steady 60 fps both bytes have small constant values. `0x80055FBC` writes the literal 8 to it, and nothing changes it per frame. The frame pacer writes `0x1F800393` every frame, choosing 1 to 4 from the elapsed time. Elapsed game time is the product of the two, so a countdown compared with only one of them looks like a constant multiple of it. |
| `FUN_801DD4B0` has its own damage formula | falsified (it is the non-summon branch of `FUN_801DD0AC`, term for term) | Plausible: it is a separate function with its own stack frame. Its arithmetic matches the non-summon branch of the shared routine instruction for instruction (both return 251 against one seat). `FUN_801DD6B4` is the one that differs: it uses a physical stat and bypasses defence. |
| "Move `0x36`" and "move `0x37`" are move-VM sub-opcodes | falsified (they are `actor[+0x1DF]` action ids) | Plausible: the move VM uses most of its opcode space, and both numbers fall inside it. They are entries of the battle action queue, which is a different id space. The move VM's opcodes with those numbers are unrelated. |
| `_DAT_8007B64A` has no writer | falsified (the field entity tick writes it) | Plausible: a search for the absolute address over `SCUS_942.54` and every overlay image finds nothing. Every access is `gp`-relative, which that search cannot see; the `gp`-relative search finds 14. `FUN_801DA51C` clears it at `0x801DA69C` and sets `1` at `0x801DA6A8` from system flag `0x19`, and battle stores `3` at `0x801E6D2C` ([settled](../re-settled-threads/battle.md)). |
| The code at `0x801E3DD8` sets `ctx[7] = 0x3E`, and a spell can reach it | falsified (the code **is** state `0x3D`, and only an item leads to it) | Plausible: the last store of the code names the next state, which is easily taken for its own number. The jump table decides it: base `0x801CED44`, the word with this address at `0x801CEE38`, index `0x3D`. Spells do not reach it. The Magic category sets the preceding state only for spell ids below `0x65`, which excludes the player Seru block `0x81..0x8B`, while the Item category always sets it. In fifteen injected casts the code never ran. |
| When battle code looks for selectable actors, it tests an action-state byte where `4` means removed or done | falsified (the byte is a character id) | Plausible: the loops run per seat next to the action state machine and compare a per-seat byte with a small constant, as code testing a state would. `DAT_8007BD10` holds the roster character id of each slot: `FUN_801DA34C` indexes it and subtracts one to reach a character record. `4` is the AI companion, so the test excludes a seat the player does not command ([settled](../re-settled-threads/battle.md)). |
| The three stores to `ctx[+0x28B]` are alternatives, one per kind of starter | falsified (they run in sequence; the value from the side array overwrites the seat flag's) | Plausible: three stores of three constants in three branches look like a selection. `0x8004B774` stores `3` and **falls through** to `0x8004B7D8`, which reads the queue builder's side array `0x801F6990` at `0x8004B804` and overwrites the value at `0x8004B80C`. |
| `FUN_801D32BC` decides turn order, moving through seats by initiative | falsified (it is the command window's **member cursor**) | Plausible: it steps a seat index over living actors, as code for turn order would. Its six call sites are the round reset `0x801D8910` and `FUN_801D388C`'s cases `0x10`, `0x11`, `0x21` and a pair at the end, all of which handle command input. Initiative sets the order of execution, and commands are entered in slot order. The port is `battle_cursor_pose` (both directions; the backward step drives `world::battle::member_step`). |
| Overwriting the resident PROT 0874 pack makes `FUN_8001E890`'s checksum fail | falsified (the sum covers data read back from VRAM, not RAM) | Plausible: the routine sums the container again and reloads it on a mismatch. With four words of the resident copy XOR'd, the sum is still `0x7BF74962`, because the words it adds come back from VRAM through `StoreImage` (`0x8005842C`). Only a change to VRAM at `(0x180 + 0x40i, 0)` or to the boot sum at `gp+0x6B8` can make it fail. |
| Each dead enemy drops its item at the record's chance | falsified (at most one item per battle) | Plausible: each record has its own item and chance byte. `FUN_8004E568` rolls for every seat but keeps only the **last** successful item, even if that item is zero. It then clears the drop on `rand() & 3 != 0`, unless a seat reads 100 or Items Up applies. A lone enemy with 10% drops its item 2.5% of the time ([`battle-formulas.md`](../../subsystems/battle-formulas.md#the-victory-drop-roll), [settled](../re-settled-threads/battle.md)). |
| `FUN_801E91E8` looks up the Miracle command token | falsified (it checks whether a Seru is already learned) | Plausible: it returns a 1-based position in a per-character byte list and runs only when `ctx[+0x25F + slot]` is set, as a search for a command token would. The list is the learned-spell list at `+0x704`, to which `FUN_801E92DC` prepends, compared as `id - 0x80`. The byte that enables it marks a Ra-Seru. Its one caller is the Seru absorb on a killing blow in `FUN_801EC3E4` ([settled](../re-settled-threads/battle.md)). |
| The branch of state `0x3E` at `0x801E3F2C` is for Spirit | falsified (it is for the class-5 item that extends the gauge) | Plausible: it raises the spirit gauge and is in the state the table labels "Spirit - fire". The branch runs on committed effect class `5` (`0x801E3E80..0x801E3E88`), the item class that extends the gauge for a battle. It sets `min(0x120, base * 7 / 5 + 8)` and raises the spirit value. Its `(rand() % 2) * 2` camera draw is unconditional, so a port that skips the branch puts every later random draw of the battle out of step ([settled](../re-settled-threads/battle.md)). |
| A battle `ui_element(id, 0)` call spawns an `efect.dat` script | falsified (it shows a HUD element) | Plausible: several ids are the same as effect-script ids. `FUN_801D8DE8` never reaches the effect spawner `FUN_801DFDF0`. The id indexes the placement table `0x80076C10`, so ids such as `0x43`, `0x4C`, `0x0F`, `0x52` and `0x59` are HUD elements ([`battle-action.md`](../../subsystems/battle-action.md)). |
| The Auto command replays the saved command string | falsified (the Auto flag rebuilds the queue) | Plausible: `FUN_801DA34C` reloads the record's string when Attack is confirmed, and the review screen shows it. The fighter's swings come from `FUN_801F0450`, which rebuilds the queue under `ctx[+0x266 + seat]` in state `0x00` of every round. |
| Battle action state `0x00` runs once per battle | falsified (every round) | Plausible: the formation code looks like battle setup. Begin sets flow `0xFE`, which clears `ctx[7]` at `0x801D3224`. |
| A halt opcode (`0x37` / `0x41` ...) has an encounter record in its operand bytes | falsified (the slot holds the pointer to the opcode at which the script waits) | Plausible: the halts and the encounter code store to the same `+0x94`, and a record starts with bytes the copy does not read. The tick reads a record only in state `1`, and the two stores that set that state (`0x801DA2AC`, `0x801E0740`) each write a formation row ([`encounter.md`](../../formats/encounter.md#writer-record-pointer-install)). |

<a id="the-scripted-boost-profile-is-the-international-releases-profile-for-every-fight"></a>

### The scripted-fight stat boost

**The reading.** The battle loader `FUN_80054CB0` boosts an enemy's ATK / UDF / LDF / INT when it
installs the record, and chooses between two profiles on `ctx[+0x287]`. A live Gaza capture
reproduces the profile for a set flag (`ATK x5/4, UDF/LDF x2, INT x9/8`) byte-for-byte, and the
curated bestiary matches it for 120+ enemies. It therefore looks like the US/PAL build's profile
for every fight.

**Why it is wrong.** `ctx[+0x287]` is the **scripted-fight flag** (a formation row's non-zero
header byte). Gaza is a scripted fight, and the bestiary was written from boss-profile numbers.
Every random-encounter save state has `+0x287 == 0` and the *other* profile
(`ATK x1, UDF/LDF x7/4, INT x5/4`): a world-map Gobu Gobu with record `17/15/14/10` fights as
`17/25/24/12`.

**What is true.** The profile depends on the fight. `battle_stats()` returns the block for
scripted fights and `MonsterRecord::battle_stats_random` the block for the others; see
[battle.md](../../subsystems/battle.md#monster-record-source-layout).

<a id="fun_801f3d3c-installs-a-queued-magic-follow-up-routine"></a>

### `FUN_801F3D3C`

**The reading.** `FUN_801F3C34` / `FUN_801F3D3C` handle a "queued-magic follow-up". The second
picks a record from `0x801F6870` by `[actor class][level band]` and stores its byte `0` as a
follow-up id and its word `1` as a **routine pointer** at `0x800775B4`. The first does nothing
while a follow-up is pending.

**Why it is wrong.** The table index is not a class. It is the summon record's **element** byte
(`(*0x801C9358)[+0x1D]`), which the affinity scale also reads. The word points to a **banner
string** that names the stat and the percentage, and the value `0x801CFA20` that the reader
installs is the text "No effect.". The "seven-entry jump table the dump does not cover" is a
comparison of base and record per element inside the same function.

**What is true.** Byte `0` is the **percentage** that the damage code's per-element switch takes
off the target on every hit: the element debuffs of Seru magic. Mechanism:
[battle-formulas.md](../../subsystems/battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch).

<a id="the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only"></a>

### The dynamic-slot rewrite

**The reading.** The decompiled C of `FUN_8004AD80` shows two `0x11` assignments, which were taken
for all of them.

**Why it is wrong.** The slot register `s2` is written in **delay slots**, which the C does not
show separately:

- `_li s2,0x10` under the `0x1A` test at `0x8004B720` is the default;
- `0x8004B76C` (the `0x1A` branch) and `0x8004BB58` (the `0x10` test) set `0x11`;
- the art-constant branch, entered for every staged id `>= 0x1B` at `0x8004BB5C`, sets `0x11` in
  the delay slot of its name-width call (`jal 0x80035f04 ; _li s2,0x11` at
  `0x8004BBBC..0x8004BBC0`) before the install at `0x8004BC4C`.

A live Tri-Somersault capture agrees: `+0x1D9` reads `0x11` under `0x27`, `0x1F` and `0x2B`, and
`0x10` under the `0x19` starter.

**What is true.** The rule is the one in the table row (`resolve_staged_anim`). The
`+0x1D9 == +0x1DA` equality checks compare slot numbers, so the slot chosen for an id decides
whether the state machine treats its clip as committed.

<a id="a-level-up-is-not-a-heal"></a>

### HP and MP at a level-up

**The reading.** In a set of three captures over several levels, the third frame writes the live
cells for current HP and MP (`+0x106` / `+0x10A`) right after a level-up, which looks like a
refill (`capture_observations::char_level_up`).

**Why it is wrong.**

- **Disassembly.** `FUN_801E9504` stores to exactly eleven addresses: `hp_max` / `mp_max` in the
  record, the six battle stats, the displayed-level byte and its copy in the actor table, and two
  globals. None is a live current value, and the only `jal` is the BIOS `rand`. Both dumps agree.
- **Capture.** The **single-level** `noa_levelup_*` captures read Noa at `164/182` HP and `16/16`
  MP going into the fight and `164/221` / `16/21` in the field after the L2 -> L3 level-up. Both
  maxima grow, and neither current value changes.

**What is true.** The `+0x106` / `+0x10A` write is the resync of the live values at the end of the
battle, not a refill ([level-up.md](../../subsystems/level-up.md)). A capture of a few frames
cannot tell a write that happens near an event from a write that the event causes.

<a id="record-0x9c-is-not-a-magic-rank-counter"></a>

### Record `+0x9C`

**The reading.** Between two saves on either side of a magic rank-up, record `+0x9C` goes from `9`
to `10` together with the spell's XP and level bytes, which looks like a rank counter.

**Why it is wrong.** The disassembly shows two places that increment `+0x9C`. The monster-death
branch in `FUN_8004AD80` does so (`sw 0x664` off the save block at `0x8004B1F4`) for the party
seat whose action it is, and Jedo's instant-kill code does so once per monster it kills. The
records page `FUN_801ED710` prints the word under Monsters Defeated. No rank-up code writes it.

**What is true.** The cast between the two saves killed a monster. The rank is in the spell-level
array `+0x161..` ([save-record.md](../../formats/save-record.md#the-battle-records-words)).

<a id="fun_801dbb8c-is-not-the-party-readouts-registration"></a>

### `FUN_801DBB8C`

**The reading.** `FUN_801DBB8C` registers one retained SCUS text actor through `FUN_8003541C` and
stores the handle at `_DAT_801F4E0C`. It is among the routines that build and remove the party
panels, so it looks like the registration of the party readout, the actor that the arts input
moves to `y = 230`.

**Why it is wrong.** Its one caller is `FUN_801D0748` at `0x801D1660`, on the ring's
`0x28 -> 0x50` transition, immediately after `FUN_801D388C(9)` has built the arts-entry screen.
The arguments are `(0, 0xC, 0, -146, 36, 138, 144, 3)`: a 138x144 box placed one screen to the
left.

**What is true.** It registers the arts list window that the Triangle page slides in. The party
readouts are placement records 7 and 6 / 78 / 79, which the HUD script opens through
`FUN_801D8DE8` like every other HUD element.

<a id="the-item-window-shows-the-pill"></a>

### HUD shown with the item window

**The reading.** Retail's item-use action shows the full-width status bar (`captures/tetsu_idle`),
and so does the command ring from which the item window opens. The window therefore seems to show
it too.

**Why it is wrong.** The HUD step that the `0x28 -> 0x3C` transition runs (`FUN_801D388C(5)`,
`0x801D13F0`) is `06/0 4E/0 4F/0 07/1`: the roster panels come **back** and the bar is moved off
screen.

**What is true.** The bar returns at the window's target step (`0x64`, step `0x18`), and then
shows the member under the cursor. The magic window (step 7) works the same way.

<a id="a-monster-strikes-displayed-focus-needs-another-endpoint"></a>

### Camera focus of a monster's strike

**The reading.** For `battle_korb2_aluru_strike`, stepping the camera back from the table gives
focus `(276, 320)`, while a fit of the frame gives yaw `2188` but focus `(256, 304)`. The camera
therefore seems to move to an endpoint near `(117, 107)`, which no pose of the walk clip reaches.

**Why it is wrong.** The replayed camera is never at `(276, 320)`. The alignment uses the replay's
focus plus retail's distance to its endpoint, unless the two endpoints agree, and the replay's
case 7 reads a pair of body positions one pass newer than retail does. Used directly, the
stepped-back pose reads `.999`.

**What is true.** In the strike loop the table belongs to the current pass, so stepping back gives
retail's pose (`RetailBattle::stand_on_displayed_pose`). A fit made through the alignment measures
the alignment.

<a id="the-magic-chips-gate-reads-the-weapon-byte"></a>

### Gate of the magic chip

**The reading.** `FUN_80053CB8` writes `ctx[+0x25F + member]` after an `lbu` at `+0x760` from
`0x80084140 + (char_id - 1) * 0x414`. `0x80084140 + 0x760` is the live record's `+0x198`, the
equipment byte that the save-record table calls `weapon_id`. The element chip would then be
available when a weapon is equipped.

**Why it is wrong.** `player_steal_skeleton_pre` has the byte at `1` with `+0x198 = 0` and
`+0x199 = 1`. The store at `0x80054270` is in the **second** branch, reached only for
`char_id == 2` (the `beq v0,a3` at `0x800541E4` on `DAT_8007BD10[member]`). It is Noa's byte and
not a rule about weapons.

**What is true.** The first branch (`0x800541E0..0x80054218`) reads `+0x761` = record `+0x199`,
the Ra-Seru slot. In twenty-nine states the result equals the test that this byte is non-zero.

<a id="op-0x4e-sub-op-family---every-sub-op-09-is-a-compare"></a>

### Op-`0x4E` sub-ops `0..9`

**The reading.** The decompiled C shows cases with only a `break` for sub-ops 2..9, which were
read as "absolute jump" (5..8) and "rand -> next PC" (4).

**Why it is wrong.** Ghidra has collapsed the switch. In the raw code each loader ends
`j 0x801e0b40` / `j 0x801e0b3c` and sets the operand pointer in the delay slot.

**What is true.** The raw 12-entry jump table at `0x801CEE30` (field overlay, PROT 0897 file
`+0x618`) sends **every** sub-op 0..9 to a value loader. All of them continue at the shared 7-byte
compare-and-skip code at `0x801E0B40`:

| sub | loader | state value |
|---|---|---|
| 0 / 1 | `0x801E0A40` / `0x801E0A70` | char-record HP / MP `(cur, max)` pair - the only scaled form (`max * arg >> 8`) |
| 2 | `0x801E0AC0` | char level byte `+0x130` |
| 3 | `0x801E0AEC` | party gold `_DAT_8008459C` |
| 4 | `0x801E0AFC` | **BIOS `Rand() & 0xFF`** - a random-chance branch |
| 5..8 | `0x801E0B0C` | **slot table `0x801C6460[sub - 5]`** (s16; the read side of the `4C CA/CB/CC` slot writes) |
| 9 | `0x801E0B34` | coin bank `_DAT_800845A4` |

Sub-ops 10/11 keep the 9-byte u32 gold/coin form, and 12..15 fall through (PC += 7). Ports:
`field_disasm::decode_subops` (one compare branch for 0..=9), `engine-vm` `field/step/flow.rs` and
`FieldPartyInventoryHost::char_level` / `slot_table_read`. The spawn test of cave01's `P2[12]` is
an example of sub-op 5 in the game.

<a id="gaza-2-0x51-park---the-two-falsified-generators"></a>

### The Gaza 2 stop at state `0x51`

In state `0x51` the battle waits for the HP readout to settle. Two explanations of how ordinary
play could make the readout and the HP disagree there are both wrong. What is true instead is in
[re-settled-threads.md](../re-settled-threads/battle/camera-stage.md#endless-camera-orbit---the-0x19-attack-approach-park).

**The clamp asymmetry alone.**

- *The reading:* `FUN_801EC3E4` has two overkill clamps (accumulator vs displayed bar at
  `0x801EDB70`, live HP vs itself at `0x801EEA10`), and a capture shows "live HP 266 / bar 0 /
  zero accumulator".
- *Wrong:* the clamps disagree only when the bar already lags behind live HP at the start of the
  action, and the `0x51` wait of the previous action on the party rules that out. If the two start
  equal, damage that exceeds the bar also exceeds the HP, so both stop at zero together (a
  consistent kill). The capture shows a normal intermediate state: the paired stores `0x801EDB40`
  / `0x801EDB58` add each strike to the action total and the accumulator, while live HP is written
  once at `0x801EEA10`. The difference closes with the death ~90 vsyncs later.
- *True:* the asymmetry can only enlarge an existing difference. A difference matters only if it
  lasts past the action's commit and the wait.

**The Final Heal revive "at the worst possible moment".**

- *The reading:* the store that assigns HP (`0x800410BC`) is real, and so is the arithmetic that
  discards the remainder. A revive while the readout is still counting down at state `0x50` would
  leave the readout wrong.
- *Wrong:* damage is added per strike *early* in the action. `0x50` comes after the remaining
  targets are resolved and the effects removed, and the readout, which closes a quarter of the
  difference per step, empties any accumulator within ~35 rendered frames. Three captures
  (`autorun_gaza2_acc_discard.lua`, a party wearing the Lost Grail, no harness HP / readout /
  accumulator writes, ~84k vsyncs) cover twelve retail `FUN_801E6968` revives after kills by casts
  and strikes, on one target and on the whole party. Every assignment finds `+0x10 == 0`, with
  margins of 143-280 vsyncs.

<a id="0x801cfa48-is-a-mid-function-citation-aliased-to-another-overlay"></a>

### `0x801CFA48`

*Falsified by disassembly.*

**The reading.** The `0x2000` branch of the world-map per-actor render dispatcher calls
`FUN_801CFA48`. In the menu / battle-action dumps this address is in the middle of `FUN_801CF88C`,
so it looks like another overlay's routine at the same address. Slot-A overlays share base
`0x801CE818`, and `overlay_0897` dumps do print false labels at nearby addresses.

**Why it is wrong.** `0x801CFA48` opens with `addiu sp,sp,-0x70` in
`overlay_battle_action_0898.bin` and in no other extracted overlay image, and the routine's
12-word signature occurs in exactly one image on the disc.

**What is true.** It draws the lightning effect ribbon (`THERNDER1` in PROT 0973's dev harness)
and is resident only with the battle overlay. The false label is the neighbouring name
`FUN_801CFB94`, a branch target inside this routine that has the same address as a real function (in PROT 0970). See
[`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#overlay-local-prng-fun_801d0290).

<a id="the-slot-cabinet-is-in-neither-the-art-pack-nor-any-prim-a-traced-slot-function-emits"></a>

### Source of the slot machine's cabinet

*Falsified by a second read of the container.*

**The reading.** The cabinet is not in PROT 1200, because its TIM list holds no cabinet art and no
slot function draws a large untextured quad. Both observations are true.

**Why it is wrong.** PROT 1200 has **three** descriptors, and the TIM list is only descriptor 0.

**What is true.** Descriptor 1 is a 2160-byte untextured TMD that *is* the cabinet. The slot init
spawns it as an ordinary actor and the shared TMD renderer draws it, so no slot function does. See
[`minigame-slot-machine.md`](../../subsystems/minigame-slot-machine.md).

<a id="the-slots-dat_801d4134--0x10-is-a-sub-row-landing-nudge"></a>

### The slot machine's `DAT_801d4134 * 0x10`

*Falsified by disassembly.*

**The reading.** `rand % 5` scaled by `0x10` looks like a fraction of a reel row (rows are `0x100`
apart), added so that a stop does not look mechanical.

**Why it is wrong.** The product is a row index into the table at `0x801D3630`, which has a
16-byte stride.

**What is true.** The table's words choose the payline, one of five, on which a forced stop puts
its target. There is no visual offset. See
[`minigame-slot-machine.md`](../../subsystems/minigame-slot-machine.md#reel-landing---fun_801d2114--fun_801d2440).

<a id="ctx0x26-is-a-boss-phase-counter-and-ctx0xd-is-a-dead-store"></a>

### `ctx[+0x26]` and `ctx[+0xD]`

*Falsified by disassembly.*

**The reading.** `ctx[+0x26]` is incremented in one place (`0x801E6D3C`), in the code for Cort's
form change, so it counts boss phases. `ctx[+0xD]` has "no port field and no reader".

**Why it is wrong.** The code at `0x801E61B4` that reads `ctx[+0x26]` passes it as a UI element
id, and the only constant ever stored in it besides `0` is `0x65`, the level-up banner. The
increment at `0x801E6D3C` only makes the byte non-zero, which selects the longer hold. `ctx[+0xD]` has three
readers inside `FUN_801D5854`.

**What is true.** `ctx[+0x26]` is a UI element id, and `ctx[+0xD]` selects a camera angle variant
for each action. Both are in
[`re-settled-threads.md`](../re-settled-threads/battle/actions.md#two-battle-context-bytes-read-wrong).

<a id="0x801e3a200x801e3a64-is-the-miracle-continuation"></a>

### `0x801E3A20..0x801E3A64`

*Falsified by disassembly.*

**The reading.** The block is at the end of the strike sequence and resets a counter, as the
continuation of a Miracle Art would.

**Why it is wrong.** `s5` is `ctx + 0x11`, so `0x5(s5)` is `ctx[+0x16]`. The conditions before the
store (`ctx[+0x13] < 3`, record `+0xF4 & 0x2000`, counter zero) identify the War God Icon.

**What is true.** It is the War God Icon's Attack x2 refill, one of the two writers of
`ctx[+0x16]`. The other is the increment at `0x801E37AC..0x801E37BC`.

<a id="the-miracle-marker-is-armed-by-an-input-recognizer-fun_801e91e8s-caller"></a>

### Source of the Miracle marker

*Falsified by disassembly.*

**The reading.** `ctx[+0x25F + slot]` enables the Miracle path, and `FUN_801E91E8` reads it, so
the caller of that routine must be the input recognizer that sets it.

**Why it is wrong.** `+0x25F` has one `sb` in the dumps, in `FUN_80053CB8`, which runs when the
battle actors are set up and takes the value from the Ra-Seru equipment byte.

**What is true.** No input recognizer writes it. The caller of `FUN_801E91E8` is the Seru absorb
on a killing blow. It stores the absorbed Seru in `ctx[+0x269]`, and the Done code teaches it
(port field `absorbed_seru`).

<a id="dat_8007bd10-is-a-per-slot-control-mode-byte"></a>

### `DAT_8007BD10`

*Falsified by disassembly.*

**The reading.** A per-seat byte compared with `4` to find an AI-driven member looks like a
control mode.

**Why it is wrong.** Three routines use it to index character records, as
`0x80084140 + (byte - 1) * 0x414` (`0x801EF344`, `0x80053CEC`, `0x801E39CC`).

**What is true.** It is the table from slot to roster character id. `== 4` finds character 4, the
AI companion.

<a id="the-spell-records-0x01-effect-class-byte-is-undecoded"></a>

### The spell record's `+0x01` byte

*Falsified by this repo's own source (`inference`), with the bytes confirmed against the disc
(`disassembly`).*

**The reading.** Nothing uses the spell record's `+1` byte to choose a module, and the player's
Seru-magic block "all shares `cat = 0x32 / sub = 0`".

**Why it is wrong.** `legaia_game_tables::spell_names::SpellEntry::sub_class` reads `+1` next to
`+0`, and `World::spell_table_sub_class` passes it to the battle host. In `SCUS_942.54`, `0x83`
Vera is `0x00 / 0x03` and `0x89` Orb is `0x01 / 0x04`; only the nine enemy-side spells are
`0x32 / 0x00`.

**What is true.** The byte is decoded. It is the sub-id that the capture-class dispatcher uses to
choose a module (see [`battle-casts.md`](battle-casts.md) and
[`spell-table.md`](../../formats/spell-table.md)).
