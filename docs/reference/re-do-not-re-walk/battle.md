# Do not re-walk: Battle / arts / level-up - actions, damage, arts and spoils

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Battle load, the action state machine, damage, the HUD, Muscle Dome, boss softlocks.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [The scripted boost profile is "the international release's" profile for every fight](#the-scripted-boost-profile-is-the-international-releases-profile-for-every-fight)
- [`FUN_801F3D3C` installs a queued-magic follow-up routine](#fun_801f3d3c-installs-a-queued-magic-follow-up-routine)
- [The dynamic-slot rewrite was never "`0x10` and `0x1A` only"](#the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only)
- [A level-up is not a heal](#a-level-up-is-not-a-heal)
- [Record `+0x9C` is not a magic-rank counter](#record-0x9c-is-not-a-magic-rank-counter)
- [`FUN_801DBB8C` is not the party readout's registration](#fun_801dbb8c-is-not-the-party-readouts-registration)
- [The item window shows the pill](#the-item-window-shows-the-pill)
- [A monster strike's displayed focus needs another endpoint](#a-monster-strikes-displayed-focus-needs-another-endpoint)
- [The magic chip's gate reads the weapon byte](#the-magic-chips-gate-reads-the-weapon-byte)
- [Op-0x4E sub-op family - every sub-op 0..9 is a compare](#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare)
- [Gaza 2 0x51 park - the two falsified generators](#gaza-2-0x51-park---the-two-falsified-generators)
- [`0x801CFA48` is a mid-function citation aliased to another overlay](#0x801cfa48-is-a-mid-function-citation-aliased-to-another-overlay)
- [The slot cabinet is in neither the art pack nor any prim a traced slot function emits](#the-slot-cabinet-is-in-neither-the-art-pack-nor-any-prim-a-traced-slot-function-emits)
- [The slot's `DAT_801d4134 * 0x10` is a sub-row landing nudge](#the-slots-dat_801d4134--0x10-is-a-sub-row-landing-nudge)
- [`ctx[+0x26]` is a boss phase counter and `ctx[+0xD]` is a dead store](#ctx0x26-is-a-boss-phase-counter-and-ctx0xd-is-a-dead-store)
- [`0x801E3A20..0x801E3A64` is the Miracle continuation](#0x801e3a200x801e3a64-is-the-miracle-continuation)
- [The Miracle marker is armed by an input recognizer (`FUN_801E91E8`'s caller)](#the-miracle-marker-is-armed-by-an-input-recognizer-fun_801e91e8s-caller)
- [`DAT_8007BD10` is a per-slot control-mode byte](#dat_8007bd10-is-a-per-slot-control-mode-byte)
- [The spell record's `+0x01` effect-class byte is undecoded](#the-spell-records-0x01-effect-class-byte-is-undecoded)

## Threads

Function extents in the band come from frame matching, not from counting prologues against `jr ra`
words - a frameless leaf, an early `jr ra`, or a `jr ra` word in a data tail breaks the count. See
[`cast-module.md`](../../subsystems/cast-module.md).

| Thread | Verdict | Why |
|---|---|---|
| A four-slot event list reads a byte no disc data decides, and it reads `0` | falsified (the disc decides it, and most fights read non-zero) | Plausible: the index is the low byte of the entry's RAM address, the block "moves with the fight", and the first two fights measured read `0`. The heap starts empty, ids load in ascending order (`0x800543EC..0x800549F0`) and each block is carved from the top of the free node, so the address is fixed by the seated count, the ids and the block sizes; 145 placements and 22 reads in 86 retail states match. Demon Fly's attack reads `209` ([monster-animation.md](../../formats/monster-animation.md#event-frame-list-entry-0x100x13)). |
| The juggle window overruns `32 * beat / (speed * rate)` because the clip cursor carries a sub-frame fraction across the commit | falsified (the commit zeroes the cursor) | Plausible: a measured window ran 22 vsyncs against a computed 20, and a 12.4 cursor has a fraction to carry. `FUN_8004AD80` stores `sh zero,0x68(s5)` at `0x8004B068`; the overrun is the pass grid - the cursor advances `(step * speed * rate) >> 1` a pass (`0x80047730..0x80047764`), so the byte drops on the first pass boundary past the formula ([battle-formulas.md](../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)). |
| The anim commit's `+0x1F7` test is a counter / guard (parry) window | falsified (it seeds the sound-cue cursor) | Plausible: it sits in the commit beside the reaction-entry compares and reads the juggle byte, so it read as a timing window for a counter. The store it gates is `sb v0,0x1f6(s1)` at `0x8004B05C`, and `+0x1F6` is the cursor `FUN_800508DC` walks the entry's `+0x54` cue track with; no damage or guard path reads it. ([settled](../re-settled-threads/battle.md)) |
| A monster action entry's `+0x04` / `+0x08` are runtime keyframe pointers, zero on disc, sampled as per-bone curves | falsified (1-based indices to two clip-morph lanes) | Plausible: the loader writes both words, and the battle draw's `FUN_800495C8` reads `entry+4` right before the pose decode. The words hold indices on 313 entries, and `FUN_800495C8` walks the target as envelope keys plus `[object, first_vertex, count]` vertex-delta runs it blends into the mesh (`0x800497DC`); its sibling `FUN_80049858` is the restore, not a second pose copy. |
| Melt Spray takes a fifth off each stat and underflows a stat of `0` or `1` to `0xFFFF` | falsified (a tenth, floored at `1`) | Plausible: the `0x66666667` reciprocal is the compiler's divide-by-five as well as by-ten, and `x + 9` then `x - q` read as a rounded fifth whose zero test misses a `-1`. The shift after `mfhi` is `sra 2` (`0x801F8374`), a tenth; the cut never exceeds the stat, so nothing goes negative, and the `bnez` floors the zero of `0` and `1` at `1`. A differential of the arm against retail disagreed on every seat until the kernel read `/ 10`. |
| Battle status bit `0x400` has no retail setter | falsified (PROT 0955's Kiss of Death miss arm sets it) | Plausible: a word-level sweep of `SCUS_942.54` and every static overlay found only clears. The setter lives in a slot-B cast image loaded at `0x801F69D8`, which that sweep never covered: `lhu v0,0x16e(s0)` at `0x801F8CF4`, `ori v0,v0,0x400` at `0x801F8CFC`, `sh v0,0x16e(s0)` at `0x801F8D04`. A negative over code images says nothing about the images it did not decode. |
| The loss window is a pause-menu window descriptor | falsified (a SCUS placement record) | Plausible: it opens and closes like a pause-menu window. `FUN_801D8DE8` ids index the placement table `0x80076C10`, not the menu's descriptor table, and `0x41` / `0x42` share one record shape. |
| The battle pose decoder unwraps angles as `FUN_8001D088` does | falsified (the guards differ at half a turn) | Battle tests `> 0x800` (`slti 0x801`), the field helper `>= 0x800`, so the battle blend has its own kernel. |
| A second Rot replaces the first limb | falsified (limbs accumulate) | Plausible: one status word per actor reads as one slot. The applier ORs into `+0x16E` at `0x801E173C`; a tracker that overwrites makes the special-battle wipe rule's `0x38` test unreachable. |
| Op `3E FF` makes a scripted fight unescapable | falsified (the formation row's header byte does) | Plausible: most scripted fights refuse Run. The arm (`0x801E070C..0x801E0788`, PROT 0897) writes `sys+0x8A`, `sys+0x94` and `_DAT_8007B5FC` and requests mode `0xE`, nothing else; `ctx+0x287` comes from the row's `record[+0]`, and three `3E FF` rows (the Rim Elm ambush, the Tetsu spar, `deene` row 11) carry `0`. |
| `_DAT_8007BAC0` is a scripted-fight no-gold flag | falsified (it is the special-battle word) | Plausible: it zeroes gold. It is non-zero only in an arena leg and the two Ra-Seru-forbidden fights - a boss row leaves it alone - and it also zeroes EXP and suppresses drops, steals, absorb, spell XP and monster flee. |
| `FUN_8004DC68` is a target-highlight dim measured from the acting actor | falsified (a near-camera ghost pass) | Plausible: it sets semi-transparency bits on bodies near one point during actions. The point is on the camera's view axis - the focus pulled back by `dist*25/128` along the yaw - and bodies within `dist/4` go to blend `3`; during a cast it ghosts the caster's side. A RAM replica matches 277 of 279 seated slots. |
| Party entry 8 is a recover clip whose negative speed is a backstep | falsified (the downed kneel, root speed `0`) | Plausible: it follows the knockdown and the files carry negative root speeds. Entries 7 and 8 have speed `0` in every file; the negative speeds are the knockdown's, the block's and some flinches'. Three states read a dead member at `+0x1D9 = +0x1DA = 8`, and no action-SM store names 7 or 8. |
| `+0x1DC` bit 3 (the root-motion latch) is set by the knockdown's tag-`4` chain | falsified (by the tag-`8` commit) | Plausible: the latch holds a downed body still. The tag-8 commit raises it (`0x8004BF28..0x8004BF4C`); the knockdown's own commit clears `+0x1DC`. |
| `FUN_801E7320` picks a monster target as `rand % count + party_count` | falsified (`+ 3`) | Plausible: the engine compacts monsters after the party. Retail's pool slots are fixed - monster `k` sits at slot `3 + k` whatever the party size - and the resolver adds the literal (`addiu a0,v1,0x3` at `0x801E73B8`). |
| `+0x90` / `+0x92` / `+0x94` are the move VM's tween sources | falsified (the per-tick rates of `+0x78` / `+0x72` / `+0x7A`) | Plausible: ops `0x0D` / `0x0F` / `0x11` write them from operands like a tween seed. `FUN_80021DF4`'s default motion block adds them into the depth-cue level, render scale and `+0x7A` (`0x80022B18..0x80022B7C`); under dispatch 3 the same words are the CLUT-cell HSV channels. |
| `ctx[+0x25]` is the battle's round counter | falsified (it is the round's skip count; the round counter is `+0x28A`) | Plausible: a byte cleared at every round's start reads like a counter of rounds, and a census of `sb ...,0x25` stores in PROT 0898 finds dozens. All but two store a GPU packet's `u` / `v` byte; the context byte's writers are the clear at `0x801DAB84` and the dead-slot sweep's bump at `0x801DAC2C`. |
| `ctx[+0x16]` has one writer, the War God Icon refill | falsified (two: the refill and a per-stage bump) | Plausible: the refill at `0x801E3A20..0x801E3A64` is the obvious Attack x2 counter write and sits by itself at the end of the stream. The stage site's tail also re-reads record `+0xF4 & 0x2000` and increments the byte at `0x801E37AC..0x801E37BC`, but only when it is already non-zero (`beqz` at `0x801E37B4`), which is what lifts it to `2` on the second pass ([`battle-action.md`](../../subsystems/battle-action.md#the-war-god-icons-per-stage-bump)). |
| The auto-combo pool arm halves its AP budget under record `+0xF8 & 0x800` | falsified (the halving is the art tail's Spirit cost) | Plausible: `0x800` is the AP-Used-Down passive, and the pool arm spends the AP gauge `actor[+0x154]`. The routine's only `andi 0x800` is at `0x801F0D00`, inside the art insertion tail, and halves that tail's per-arrow Spirit cost (`srl s1,v0,1` at `0x801F0D0C`); the pool arm never tests the bit. |
| `FUN_801F138C` pays a captured monster's item into the bag | falsified (it is `FUN_801DABA4`'s dead-slot Item refund, at a phantom VA) | Plausible: the credit reads `actor[+0x1DF]` behind an `actor[+0x1DE] == 1` test, and a capture is the obvious reason a monster's slot would hand over an item. `0x801F138C` is a mis-based print of PROT 0898's `recompute_battle_order`; `+0x1DE == 1` is the Item category, and the refund returns a fallen fighter's committed item (`0x801DAC44..0x801DAC5C`). |
| The commit-confirm `Reselect` returns to the first party member | falsified (the last member that can act) | Plausible: "reselect" reads as starting over. By `0x6E` the forward walk has moved the cursor past the party, and `FUN_801D32BC(1)` steps one member back - the capture holds `ctx[+0x13] = 1`, `ctx[+0x1F] = 1` on a one-member party. |
| Retail pre-picks the arts target | falsified (state `0x5A` is a target cursor) | Plausible: the port committed an art straight to its default target. `0x5A` walks `+0x1DD` with Left / Right through `FUN_801D8D00` (`0x801D21D4..0x801D2268`). |
| The Begin / Reselect confirm follows each member's arts entry | falsified (one party-wide screen after the last able member) | Plausible: the port drew it after every arts entry. It is raised once, from any command, when `FUN_801DB81C` equals the party count - so it followed no one's Magic or Item in the port. |
| The in-battle steal is a command, or rolls on the hit | falsified (it rolls on the kill, once per strike chain) | Plausible: the steal table is per-monster like the drop table, and "steal" reads as an action a character takes. The roll lives in `FUN_8004AD80`'s knockdown-end arm, and the latch it sets before looking at the killer means an action's first kill spends that action's attempt ([settled](../re-settled-threads/battle.md)). |
| The steal latch `ctx[+0x27]` is set once per battle and has one writer | falsified (the action SM clears it at every strike chain's exit) | Plausible: a byte scan for a store to `+0x27` finds exactly one `sb`. The clear is `sb zero, 0x16(s5)` at `0x801E3A84` with `s5 = ctx + 0x11`, in the delay slot of the `0x1E -> 0x1F` arm - a displacement no `0x27(reg)` scan matches. A write-watch caught it going `1 -> 0` at the chain's end. |
| `FUN_801DD4B0` is the physical-damage wrapper and `FUN_801DD6B4` the spell one | falsified (the other way round) | Plausible: the two wrappers are near-identical and sit next to each other. The stat each loads decides it: `+0x168` (INT) in `801DD4B0`, `+0x158` (ATK) in `801DD6B4`. |
| `battle_map01_frog_strike`'s left Lippian is a body dimmed by the solo sweep, and leaves the ordering table at a non-zero word | falsified (near-camera ghost: opaque until the pass reads a pose in range) | Plausible: the capture holds `+0x21C = 1` on it and the body reads dark on screen. It is Lippian's own dark texture, drawn plainly, and the sweep's word has moved only two ease steps. The RAM holds it under the ghost's `+0x08 = 0x83000000`, node word `0x87808080`. |
| `FUN_801E93C8` re-arms the arts gauge / `FUN_80046870` is a charge gauge | falsified (an anim-rate restore; a cooldown top-up) | Plausible: both run around the art commit, where a gauge would be re-armed. Neither touches the AP gauge's fields. |
| `ctx[+0x28B]` has four writers, none in the battle overlay | falsified (five; the fifth is the tick's own clear in PROT 0898) | Plausible: the four raises in `FUN_8004AD80` were found by a SCUS scan; the clear at `0x801E263C` is a `sb zero` inside the overlay's banner tick, which that scan never read. |
| Spine flag `0x142` is set by six records | falsified (two are story writers; four are menu rows) | Plausible: all six decode as clean `51 42` / `61 42` arms in shipped carriers, and a flag-writer census cannot tell a story beat from a menu row - same opcode, same operand. Four are rows of a **developer flag-setting menu**: rikuroa `P1[10..12]` is a nine-flag Set ladder with its mirrored Clear ladder, and dolk2 `P1[1]` / dolk `P1[26]` have the same shape. The story writers are rikuroa `P2[50]` and dolk2 `P1[0]`. |
| Both gates of the `0x801E6218` block jump to `0x801E6814` | falsified (they are conditional branches) | Plausible: the block's two exits do reach the same tail. They are `beqz 0x801E6158` and `bnez 0x801E6168`, and their **not-taken** edges are the tail's only entry - which matters because the second gate reads the byte `0x801E6210` / `0x801E6214` increments. The LATCHED verdict on the block stands. |
| The battle AI's companion pick reads the acting actor | falsified (it reads seat 0 and writes seat 1) | Plausible: every other per-actor routine in the file takes the actor it acts for. `FUN_801EED1C`'s character-id-4 arm reads `actor_table[0]` and writes `actor_table[1]`, so a table built around the acting actor describes the wrong seat's stats. |
| Selectors `0x10..=0x83` of the battle applier are a stat-up / status-clear / queue-end / item family | falsified (116 of them are the epilogue) | Plausible: a 132-slot jump table with decoded arms at the bottom reads as a large opcode space with an undecoded upper half. The table at `0x80014FA0` has 15 distinct targets, and 116 slots point at the shared epilogue `0x800421A8`. The only body above `0x0E` is slot `0x82` (`0x800421A0`), the Incense window top-up (see the Incense row under field / locomotion). |
| A learned skill is inserted at the head of the displayed list | falsified (both list writers insert in order) | Plausible: a head insert is the cheap implementation and would explain "newest first" in a menu. The party-slot learned-Arts list (`+0x74D`, selector `0x0B`) and the displayed-skill list (`+0x186`, arm `0x80041FB4`) both walk to an ascending position first. |
| `FUN_80043264` scans all eight equipment slots | falsified (three) | Plausible: the routine sits beside the equip helpers and the block it indexes is eight slots wide. Its counter starts at `li v1,0x5` and runs while `slti v1,0x8`, so it reads `char +0x19B..+0x19D` - the accessory ("Goods") slots only. |
| The party leader always strikes the victory pose (no battle-overlay store writes a seat into `ctx[+0x13]`) | falsified (the acting slot poses) | `FUN_801E295C` addresses the context as `s5 = ctx + 0x11` (`0x801E2994`), so its victory arm's `sb v1,0x2(s5)` stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) write `ctx[+0x13]`, the seat the results sequencer poses (`0x8004E5A4`). A search for `0x13(` offsets misses them. `noa_levelup_banner`'s `ctx[+0x13] == 0` is a fight Vahn finished. |
| Move-VM op `0x2F` extension dispatcher - per-overlay copies? | falsified (one copy, field overlay 0897 only) | Plausible: the call VA is fixed, and every slot-A overlay loads there. Every other mapped slot-A overlay and the title overlay carry unrelated bytes at the call VA and no JT at `0x801CE868`, so op `0x2F` runs only while 0897 is resident and battle-side move records cannot use it. The capture-derived `_801d362c` dumps (world-map / dialog / cutscene labels) are identical to each other; the `0897` static dump is a strict subset of them (Ghidra does not follow the JT flow). See [move-vm-overlay-ext.md](../../subsystems/move-vm-overlay-ext.md#overlay-residency---one-copy-in-the-field-overlay-only). |
| "`FUN_801F3894` spirit/magic damage roll" (state-`0x3D` chain caller) | falsified (VA-aliased dump) | Plausible: a dump exists at that entry and its body is a damage roll. The `overlay_0897_801f3894` dump is `FUN_801DD0AC` byte-for-byte under a double VA shift. The real state-`0x3D` callee `FUN_801F3990` is a cast **audio-cue dispatcher**; spirit damage is state `0x3E`'s inline formula. `801Exxxx` dumps are suspect too, not just the `0x801F` band: `801f0348` and `801e23ec` are aliased (the latter's reading drops all three initiative modifier terms); `0x801F1ED4` holds (verified from the 0898 image); `0x801F45A4` is unverified. See [battle-formulas.md](../../subsystems/battle-formulas.md#initiative-key-seeding-fun_801da780). |
| A level-up **refills** the live HP / MP pools (the captures' "settle" phase at `+0x106` / `+0x10A`) | falsified (the settle write is the battle-end resync; both currents stand still) | [details ↓](#a-level-up-is-not-a-heal) |
| Navmesh / per-scene navigation data | falsified | `0x80108EA4..0x80109550` is per-scene GPU primitive scratch, not a 24-byte stride navmesh. Pointer hunts find zero RAM cells pointing into the window. Real per-scene region / collision / event-trigger data lives in the field-file preamble (a count + `u16` offset table + records - **not** the scene texture pack at block `+4` (the former "field-pack schema", which is a `container-formats::pack` of TIMs); see [field-pack](../../formats/field-pack.md)); the collision grid is the `+0x4000` MAP region; the encounter-record path lives at `actor[+0x94]`. |
| Op-`0x4E` sub-ops 4..8 "absolute jump" / "rand -> next PC" readings | falsified (all sub-ops 0..9 are the 7-byte compare-and-skip) | [details ↓](#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare) |
| `801d58f0` / `801d63b0` as single shared port blockers | falsified (VA-aliasing artifact) | Plausible: a bare-VA catalog key aggregates every overlay's references into two top blockers. The two addresses host different code in different overlays (byte-verified: 80/228/124/308/1 B and 208/1036 B across 0897/baka/cutscene/debug-menu/fishing/slot/dance). They are tracked per overlay as `overlay_<label>_<addr>` identities; catalog ignore category `va_aliased_overlay_local`. |
| Charm battle softlock = unbounded reroll in `FUN_801E7320` | falsified (cannot spin from any reachable state) | Plausible: the reroll loops are unbounded in isolation. Every reachable caller state has an exit: the scheduler `FUN_801DABA4` never seeds a dead actor (predicate `+0x14C != 0 && !(+0x16E & 0x4)`), the acting `0x380` monster is itself an in-band self-pick exit (`0x801E73E8` clears `+0x1DE`), and a band with zero living members means the previous `0x5A` already fired the wipe. The defect is downstream, in the `0x5A` victory arm's roster indexing ([battle.md](../../subsystems/battle.md#enemy-ally-charm-at-the-end-of-action-gate-the-charm-battle-softlock)). |
| Gaza 2 `0x51` park: clamp asymmetry as a standalone retail generator | falsified (amplifier only; its exhibit was a phased mid-action state) | [details ↓](#gaza-2-0x51-park---the-two-falsified-generators) |
| Gaza 2 `0x51` park: the Final Heal revive lands "at the worst possible moment" (mid-drain) | falsified on the Gaza 2 move set (12/12 revives found the accumulator already drained) | [details ↓](#gaza-2-0x51-park---the-two-falsified-generators) |
| Battle `ctx[+0xD]` is two independent bits, and bit 1 drops `TR.y` by `0x100` | falsified (a compare ladder over `1` / `2` / `3`, and a literal `0x400`) | Plausible: the arms compose exactly as two bits would for the values the game writes, and `0x400` is `0x100` below the default the reading assumed. `FUN_801D5854` tests equality (`0x801D6510..0x801D6540`), so a value above `3` does nothing, and the arm stores `TR.y = 0x400` outright (`0x801D6564..0x801D6568`). |
| `_DAT_801F69D0` is the counter-attack flag, and its reader hands out the round's turns | falsified (a turns-begun counter with one cosmetic reader) | Plausible: it sits beside the counter latch `_DAT_801F6970` and moves once per turn. `FUN_801E295C` zeroes it at `0x801E2ABC` and `0x801E2E08` and increments it in the turn-seed arm (`0x801E2C24..0x801E2C38`); its one read in the dumped corpus (`0x801E2B9C`) is a zero test that picks a camera yaw step. |
| The Spirit **halving** flag is a battle-actor `+0x16E` bit | falsified (it is the character record's `+0xF8` bit `0x800`) | `+0x16E` is where every other per-battle affliction bit lives, so a "Spirit is halved" bit reads as belonging there. It does not: the halving is passive `0x2B` (*AP Used Down*), an accessory bit in the persistent per-character ability bitfield at record `+0xF8`, tested at `0x801EF364` in the queue builder and again by the status panel at `0x801D4520`. A per-battle bit could not survive the save, and this one does. |
| `FUN_801DBF9C` (the `0x29` party trigger) applies the spell's outcome | falsified (it stages the anim stream and the summon sub-route) | No store in it reaches HP, MP or a target; it writes `+0x1E0..+0x1E2` (`9`, `0x12`, `0xFF`) for any id `>= 0x25` and copies an overlay anim-pair list below that. The outcome is the streamed module's - the summon stager's strike for a Seru id. [details](../re-settled-threads/battle/casts.md#the-party-cast-trigger-is-a-params-stager) |
| "The port never latches the art id, so `actor[+0x1DB]` reads `0x00` all fight" | falsified (it latches `0x01`, then `0x0D`, then `0x0C`) | Those are the rolled arm swings a basic Attack queues, and a retail mid-swing Attack state reads the same band. `0x1A..=0x2D` - the per-art camera's band - is reached by action-constant queue bytes, i.e. an arts chain, so the camera not arming on two arm swings is retail. [details](../../subsystems/battle-action.md#three-readings-the-port-already-satisfied) |
| "The port's `0x51` Done-band residency is unbounded" | falsified (bounded at `ctx[+0x6D8] = 0x3C`, as retail) | The 60-70 frames a sample shows is **one** action's countdown plus the HP-bar settle freeze; a multi-action sample sums several of them. Counting frames in a band without splitting them by action reads a per-action budget as a park. [details](../../subsystems/battle-action.md#three-readings-the-port-already-satisfied) |
| "The sparring tutorial reopens the command session, so the cursor cannot move" | falsified (the cursor walks `0..5`) | The session is reopened only on a rejected resolution. No 967 prompt parks the tick either: `ctx[+0x6B2]` is the glide stepper's return, not a box guard ([what a prompt holds](../../subsystems/battle-command-flow.md#what-a-prompt-holds)). [details](../../subsystems/battle-action.md#three-readings-the-port-already-satisfied) |
| An action returns its combatants to their authored formation seats | falsified (retail leaves them on the ground the action ended on) | Plausible: the formation is authored, so a home seat reads as the rest position. Two library states of one solo fight read the authored formation 1600 apart; two later ones read the same pair ~300 apart and both far off it, with every actor's `+0x3C`/`+0x40` pair within ~110 units of its live `+0x34`/`+0x38`. The port commits the seat from the live pair at `DoneCleanup`. [details](../../subsystems/battle-action.md#where-an-action-leaves-its-combatants) |
| Staged ids `0x10` and `0x1A` **alone** install at dynamic slot `0x11`, every other art-bank id at `0x10` | falsified (`0x10`, `0x1A` and every art constant `>= 0x1B` install at `0x11`; only the base ids `0x11..=0x19` take `0x10`) | [details ↓](#the-dynamic-slot-rewrite-was-never-0x10-and-0x1a-only) |
| Monster record `+0x20` is a per-monster instant-death immunity byte | falsified (it is a double-width texture-page flag) | Plausible: three summon ticks read it before an instant-death roll and force the resist when it is set, and 37 of 186 records carry it - bosses plus the Evil Fly / Death Wings / Demon Fly family. Its primary reader is the model upload at `0x801F1D0C`, which widens the VRAM rect from `0x20` to `0x40` through `FUN_80055468`; the ticks borrow it as a "big model" proxy. A field's meaning is its primary reader's, not its most interesting reader's. |
| The arena's pre-test seed of `0x8007BAC0` is zero | falsified (it is `1`) | Plausible: the word is zero before the arena runs and the seeding arms fire only on a set story flag, so the unflagged path reads as "leave it alone". `sw $s2` at `0x801CEB8C` stores `1`, with `$s2` loaded 43 instructions and three `jal`s earlier. That is course 0 with no bans, not "no seed"; "every seed carries `0x100`" holds for the three flagged seeds only. |
| `0x8007B83C` is `FUN_8001E890`'s `== 2` gate | falsified (that word is the game mode) | Plausible: the routine does compare a word against 2, game mode 2 is the scene-load mode, and the mode word takes that value across a load at the right moment. The compared word is `gp+0x6AC` = `0x8007B9C4`, the pack's own load-state; `0x8007B83C` is `gp+0x524`. The three-state reading of the arm depends on which word it is. |
| `0x1F80037D` is a second per-frame byte | falsified (it is the game-speed **rate** scalar) | Plausible: the mode-INIT core reset reloads it in the same breath as `0x1F800393`, and at a steady 60 fps both bytes sit at small constants. `0x80055FBC` writes it the literal 8 and nothing touches it per frame; `0x1F800393` is written every frame by the pacer, which picks 1 to 4 off elapsed time. Elapsed time is their **product**, so a countdown read against either byte alone reads as a constant multiple of the other. |
| `FUN_801DD4B0` is a damage path of its own | falsified (it is `FUN_801DD0AC`'s non-summon arm, term for term) | Plausible: it is a separate entry with its own frame. Its arithmetic matches the shared kernel's non-summon arm instruction for instruction - driving both against one seat returns 251 against 251, so no capture separates them. `FUN_801DD6B4` is the one that differs: a physical-stat kernel that bypasses defence. |
| "Move `0x36`" and "move `0x37`" are move-VM sub-opcodes | falsified (they are `actor[+0x1DF]` action ids) | Plausible: the move VM has a dense opcode space and both numbers fall inside it. They are entries in the battle action queue, a different id space with a different dispatcher; the move VM's arms at those numbers are unrelated. |
| `_DAT_8007B64A` has no writer | falsified (the field entity tick writes it) | Plausible: an absolute-address sweep over `SCUS_942.54` and every overlay image really does find nothing, and that sweep is the instrument these questions are usually settled with. Every access to the byte is `gp`-relative, a form the word scan cannot see; the `gp`-relative sibling finds 14. `FUN_801DA51C` clears it at `0x801DA69C` and raises `1` at `0x801DA6A8` off system flag `0x19`, and battle latches `3` at `0x801E6D2C` ([settled](../re-settled-threads/battle.md)). |
| The arm at `0x801E3DD8` sets `ctx[7] = 0x3E`, and a spell can reach it | falsified (the arm **is** state `0x3D`, and only an item opens it) | Plausible: the arm's own exit store is the next state, so reading the store as the arm's identity is off by one. The jump table settles it: base `0x801CED44`, the word holding the arm at `0x801CEE38`, index `0x3D`. The band is not spell-reachable: the Magic category arm sets the predecessor state only for spell ids below `0x65`, which the player Seru block `0x81..0x8B` fails, while the Item arm sets it unconditionally. Fifteen injected casts reach the arm zero times. |
| The battle selectable scans test an action-state byte where `4` means removed or done | falsified (it is a seat index) | Plausible: the scans sit beside the action state machine, run per seat, and compare a per-seat byte against a small constant - a state enum by shape, with `4 = removed / done` a state nothing writes. `DAT_8007BD10` holds the per-slot roster character id: `FUN_801DA34C` indexes it and subtracts one to reach a character record. `4` is the AI-companion seat, so the term excludes a seat the player does not command ([settled](../re-settled-threads/battle.md)). |
| The three `ctx[+0x28B]` raises are alternatives - one per starter kind | falsified (they run in sequence; the side-array pick overwrites the seat flag's write) | Plausible: three stores of three constants in three arms of one routine read as a selection. `0x8004B774` stores `3` and **falls through** to `0x8004B7D8`, which reads the queue-builder side array `0x801F6990` at `0x8004B804` and stores over it at `0x8004B80C`. |
| `FUN_801D32BC` is a turn-order choice - retail's cursor order over initiative | falsified (it is the command window's **member cursor**) | Plausible: it steps a seat index over living actors, which is what a turn order does. Its six call sites are the round reset `0x801D8910` and `FUN_801D388C`'s cases `0x10`, `0x11`, `0x21` and a tail pair - command input. Initiative is the execution order; the command order is the slot scan. Port `battle_cursor_pose` (both directions; the backward step drives `world::battle::member_step`). |
| A clobber of the resident PROT 0874 pack trips `FUN_8001E890`'s checksum | falsified (the sum is over a VRAM read-back, not RAM) | Plausible: the routine re-sums the container and reloads on a mismatch, so corrupting the container looks like the way to fire it. Four XOR'd words of the resident copy left the sum byte-identical (`0x7BF74962`): the words summed come back from VRAM through `StoreImage` (`0x8005842C`). Only VRAM at `(0x180 + 0x40i, 0)` or the boot sum at `gp+0x6B8` can break it. |
| A monster drop is granted per dead enemy at the record's chance | falsified (at most one item per battle) | Plausible: each record carries its own item and chance byte, so a per-record roll is the natural reading. `FUN_8004E568` rolls every seat but keeps only the **last** winner's item, a zero one included, and then clears the drop on `rand() & 3 != 0` unless a seat reads 100 or Items Up applies - a lone 10% enemy drops 2.5% of the time ([`battle-formulas.md`](../../subsystems/battle-formulas.md#the-victory-drop-roll), [settled](../re-settled-threads/battle.md)). |
| `FUN_801E91E8` is the Miracle-command token lookup | falsified (it is the already-learned-Seru check) | Plausible: it returns a 1-based position in a per-character byte list gated on `ctx[+0x25F + slot]`, which is what a command-token search looks like. The list it scans is the learned-spell list at `+0x704` that `FUN_801E92DC` prepends to, compared as `id - 0x80`; the gate byte is the Ra-Seru marker; and its one caller is the killing-blow Seru absorb in `FUN_801EC3E4` ([settled](../re-settled-threads/battle.md)). |
| State `0x3E`'s arm at `0x801E3F2C` is a Spirit arm | falsified (it is the class-5 gauge-extension item's arm) | Plausible: it bumps the spirit gauge and sits in the state the table labels "Spirit - fire". The arm is taken on committed effect class `5` (`0x801E3E80..0x801E3E88`), the item class that extends the gauge for a battle, and what it stages is `min(0x120, base * 7 / 5 + 8)` plus a spirit bump; its `(rand() % 2) * 2` camera draw is unconditional, so a port without the arm desynchronises every later battle draw ([settled](../re-settled-threads/battle.md)). |
| A battle `ui_element(id, 0)` raise is an `efect.dat` script spawn | falsified (it is a HUD screen element) | Plausible: several ids coincide with effect-script ids. `FUN_801D8DE8` never reaches the pool spawner `FUN_801DFDF0`; the id indexes the placement table `0x80076C10`, so raises such as `0x43`, `0x4C`, `0x0F`, `0x52` and `0x59` are HUD elements, not spawns ([`battle-action.md`](../../subsystems/battle-action.md)). |
| The Auto command replays the saved command string | falsified (the Auto flag rebuilds the queue) | Plausible: `FUN_801DA34C` reloads the record's string on the Attack confirm, and the review screen shows it. The fighter's swings come from `FUN_801F0450`'s rebuild under `ctx[+0x266 + seat]` at every round's state `0x00`. |
| Battle action state `0x00` runs once per battle | falsified (every round) | Plausible: the formation arm reads like battle setup. Begin sets flow `0xFE`, whose arm clears `ctx[7]` at `0x801D3224`. |

### The scripted boost profile is "the international release's" profile for every fight

**Tempting reading.** The battle loader `FUN_80054CB0` boosts an enemy's ATK / UDF / LDF / INT as it
installs the record, choosing between two profiles on `ctx[+0x287]`. A live Gaza capture reproduces
the flag-set profile (`ATK x5/4, UDF/LDF x2, INT x9/8`) byte-for-byte and the curated bestiary
matches it for 120+ enemies, so it reads as "the profile the US/PAL build uses" for every fight.

**Why it is wrong.** `ctx[+0x287]` is the **scripted-fight flag** (a formation row's non-zero header
byte). Gaza is a scripted fight, and the bestiary is authored from boss-profile numbers. Every
random-encounter save state carries `+0x287 == 0` and the *other* profile (`ATK x1, UDF/LDF x7/4,
INT x5/4`): a world-map Gobu Gobu with record `17/15/14/10` fights as `17/25/24/12`.

**What is true.** The profile is per fight. `battle_stats()` is the flag-set (scripted) block and
`MonsterRecord::battle_stats_random` the flag-clear one; see
[battle.md](../../subsystems/battle.md#monster-record-source-layout).

### `FUN_801F3D3C` installs a queued-magic follow-up routine

**Tempting reading.** `FUN_801F3C34` / `FUN_801F3D3C` are a "queued-magic follow-up" latch: the
installer picks a record out of `0x801F6870` by `[actor class][level band]`, stores its byte `0` as a
follow-up id and its word `1` as a **routine pointer** at `0x800775B4`, and the reader stays silent
while a follow-up is pending.

**Why it is wrong.** The table index is not a class - it is the summon record's **element** byte
(`(*0x801C9358)[+0x1D]`), the byte the affinity scale reads. The word is a **banner string** pointer:
the table's strings name the stat and the percent, and the reader's own install value `0x801CFA20` is
the text "No effect.". The "seven-entry jump table the dump does not cover" is the per-element
base-vs-record compare inside the same function.

**What is true.** Byte `0` is the **percent** the damage finisher's per-element switch shaves off the
target on every hit - the Seru-magic element debuffs. Mechanism:
[battle-formulas.md](../../subsystems/battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch).

### The dynamic-slot rewrite was never "`0x10` and `0x1A` only"

**Tempting reading.** The decompiled C of `FUN_8004AD80` shows two `0x11` assignments, which read as
the whole set: staged ids `0x10` and `0x1A` install at dynamic slot `0x11`, every other art-bank id
at `0x10`.

**Why it is wrong.** The slot register `s2` is written in **delay slots**, which the C folds away:

- `_li s2,0x10` under the `0x1A` test at `0x8004B720` is the default;
- `0x8004B76C` (the `0x1A` arm) and `0x8004BB58` (the `0x10` test) set `0x11`;
- the art-constant arm - entered for every staged id `>= 0x1B` at `0x8004BB5C` - sets `0x11` in the
  delay slot of its name-width call (`jal 0x80035f04 ; _li s2,0x11` at `0x8004BBBC..0x8004BBC0`)
  before the install at `0x8004BC4C`.

A live Tri-Somersault capture agrees: `+0x1D9` reads `0x11` under `0x27`, `0x1F` and `0x2B`, and
`0x10` under the `0x19` starter.

**What is true.** `0x10`, `0x1A` and every art constant `>= 0x1B` install at `0x11`; only the base
ids `0x11..=0x19` take `0x10` (`resolve_staged_anim`). The `+0x1D9 == +0x1DA` equality checks compare
slot numbers, so the slot an id lands on decides whether the SM sees its clip as committed.

### A level-up is not a heal

**Tempting reading.** A *multi-level* capture triplet's third frame writes the live current-pool
cells (`+0x106` / `+0x10A`) right after a level-up, which reads as a refill
(`capture_observations::char_level_up`) - every level-up a free full heal.

**Why it is wrong.**

- **Disassembly.** `FUN_801E9504` stores to exactly eleven addresses: the record window's `hp_max` /
  `mp_max`, its six battle stats, the displayed-level byte and its actor-table mirror, and two
  globals. No live-window cell is among them, and the routine's only `jal` is the BIOS `rand`.
  Identical in both dumps of the routine.
- **Capture.** The **single-level** `noa_levelup_*` triplet reads Noa at `164/182` HP and `16/16` MP
  going into the fight and `164/221` / `16/21` once the L2 -> L3 level-up has settled in the field.
  Both maxima move by the growth amount; neither current moves.

**What is true.** The `+0x106` / `+0x10A` write is the battle-end resync of the live pools, not a
grant ([level-up.md](../../subsystems/level-up.md)). A write that lands *near* an event is not a write
*by* it; a frame-window capture cannot separate the two, only the routine's store set can.

### Record `+0x9C` is not a magic-rank counter

**Tempting reading.** A save pair taken across a magic rank-up moves record `+0x9C` from `9` to
`10` beside the spell's XP and level bytes, which reads as a rank counter.

**Why it is wrong.**

- **Disassembly.** A monster's death arm in `FUN_8004AD80` bumps `+0x9C` (`sw 0x664` off the save
  block at `0x8004B1F4`) for the party seat holding the action, and Jedo's instant-kill arm bumps it
  once per monster it fells. The records page `FUN_801ED710` prints the word under Monsters Defeated.
  No rank-up path writes it.

**What is true.** The pair's cast felled a monster. The rank lives in the spell-level array
`+0x161..` ([save-record.md](../../formats/save-record.md#the-battle-records-words)).

### `FUN_801DBB8C` is not the party readout's registration

**Tempting reading.** The battle overlay's `FUN_801DBB8C` registers one retained SCUS text actor
through `FUN_8003541C`, stashes the handle at `_DAT_801F4E0C`, and sits among the party-panel build
and teardown leaves - so it reads as the readout's own registration, the actor the arts input parks
at `y = 230`.

**Why it is wrong.** Its one caller is `FUN_801D0748` at `0x801D1660`, on the ring's `0x28 -> 0x50`
arm, immediately after `FUN_801D388C(9)` has built the arts-entry screen. The arguments are
`(0, 0xC, 0, -146, 36, 138, 144, 3)`: a 138x144 box parked one screen to the left.

**What is true.** It registers the arts list window the Triangle page slides in. The party readouts
are placement records 7 and 6 / 78 / 79, opened by the sub-draw script through `FUN_801D8DE8` like
every other chrome element. A registration is identified by the rect it registers and the transition
that calls it, not by the leaves it is compiled beside.

### The item window shows the pill

**Tempting reading.** Retail's item-use *action* shows the full-width pill (`captures/tetsu_idle`),
and so does the ring the window opens from, so "pill while the item window is up" is the obvious
interpolation.

**Why it is wrong.** The sub-draw step the `0x28 -> 0x3C` arm runs (`FUN_801D388C(5)`, `0x801D13F0`)
is `06/0 4E/0 4F/0 07/1`: the roster panels come **back up** and the bar parks.

**What is true.** The bar returns at the window's target step (`0x64`, step `0x18`), re-pointed at
the member the cursor names. The magic window (step 7) has the same shape. A menu state's surfaces
are a table row, not a neighbour's: read the step, not the frames either side of it.

### A monster strike's displayed focus needs another endpoint

**Tempting reading.** `battle_korb2_aluru_strike` walks back from the table to focus `(276, 320)`, and the frame scored `.946` on it. A fit of the frame gave yaw `2188` but focus `(256, 304)`, which reads as an arm on an endpoint near `(117, 107)` that no walk-clip pose reaches.

**Why it is wrong.** The child never stood on `(276, 320)`. The alignment keeps the replay's focus plus retail's gap to its endpoint unless the two endpoints agree, and the replay's case 7 read a body pair a pass newer than the arm did. Stood on outright, the walked-back pose reads `.999`.

**What is true.** The table is the pass's own in the strike loop, so the walk back is retail's pose (`RetailBattle::stand_on_displayed_pose`). A fit that runs through the alignment measures the alignment.

### The magic chip's gate reads the weapon byte

**Tempting reading.** `FUN_80053CB8` writes `ctx[+0x25F + member]` after an `lbu` at `+0x760` off
`0x80084140 + (char_id - 1) * 0x414`, and `0x80084140 + 0x760` is the live record's `+0x198` - the
equipment byte the save-record table names `weapon_id`. So "the element chip is live when a weapon is
equipped".

**Why it is wrong.** `player_steal_skeleton_pre` has the gate at `1` with `+0x198 = 0` and
`+0x199 = 1`. The store at `0x80054270` is the **second** arm, reached only for `char_id == 2` (the
`beq v0,a3` at `0x800541E4` on `DAT_8007BD10[member]`) - Noa's byte, not the weapon rule.

**What is true.** The first arm (`0x800541E0..0x80054218`) reads `+0x761` = record `+0x199`, the
Ra-Seru slot, and in twenty-nine states the gate equals that byte's non-zero test. One `lbu` in a
two-arm predicate is not the predicate; check a reading against a state whose bytes disagree with it.

### Op-0x4E sub-op family - every sub-op 0..9 is a compare

**Tempting reading.** The decompiled C shows bare-`break` arms for sub-ops 2..9, which read as
"absolute jump" (5..8) and "rand -> next PC" (4).

**Why it is wrong.** Those arms are Ghidra's collapsed switch: each raw loader ends `j 0x801e0b40` /
`j 0x801e0b3c` with the operand pointer staged in the delay slot (the same class of trap as the
label-call idiom).

**What is true.** The raw 12-entry jump table at `0x801CEE30` (field overlay, PROT 0897 file
`+0x618`) routes **every** sub-op 0..9 to a value loader that joins the shared 7-byte
compare-and-skip continuation at `0x801E0B40`:

| sub | loader | state value |
|---|---|---|
| 0 / 1 | `0x801E0A40` / `0x801E0A70` | char-record HP / MP `(cur, max)` pair - the only scaled form (`max * arg >> 8`) |
| 2 | `0x801E0AC0` | char level byte `+0x130` |
| 3 | `0x801E0AEC` | party gold `_DAT_8008459C` |
| 4 | `0x801E0AFC` | **BIOS `Rand() & 0xFF`** - a random-chance branch |
| 5..8 | `0x801E0B0C` | **slot table `0x801C6460[sub - 5]`** (s16; the read side of the `4C CA/CB/CC` slot writes) |
| 9 | `0x801E0B34` | coin bank `_DAT_800845A4` |

Sub-ops 10/11 keep the 9-byte u32 gold/coin form; 12..15 fall through (PC += 7). Ports:
`field_disasm::decode_subops` (single 0..=9 compare arm), `engine-vm` `field/step/flow.rs` and
`FieldPartyInventoryHost::char_level` / `slot_table_read`. cave01's `P2[12]` spawn gate is the live sub-5
exemplar.

### Gaza 2 0x51 park - the two falsified generators

Two "ordinary play" generators of the `0x51` HP-readout desync, both falsified. What is true instead
is in
[re-settled-threads.md](../re-settled-threads/battle/camera-stage.md#endless-camera-orbit---the-0x19-attack-approach-park).

**Clamp asymmetry as a standalone generator.**

- *Tempting:* `FUN_801EC3E4` has two overkill clamps (accumulator vs displayed bar at `0x801EDB70`,
  live HP vs itself at `0x801EEA10`), and a plain capture shows "live HP 266 / bar 0 / zero
  accumulator".
- *Wrong:* the clamps can only disagree when the bar already lags live HP **at action start**, and
  the previous party-targeted action's own `0x51` settle wait guarantees it does not. From a synced
  start, credits exceeding the starting bar also exceed starting HP, so both sides floor together (a
  consistent kill). The exhibit is per-strike **phased crediting** - paired stores `0x801EDB40` /
  `0x801EDB58` credit the action total and the accumulator per strike while live HP commits once at
  `0x801EEA10` - a transient that closes with a death commit ~90 vsyncs later.
- *True:* the asymmetry is an amplifier only. A per-frame watchpoint cannot tell an absorbing desync
  from the inside of a healthy multi-strike resolution; only survival past the action's commit and
  settle wait counts.

**The Final Heal revive "at the worst possible moment".**

- *Tempting:* the assigning seed (`0x800410BC`) is real and the discard arithmetic stands, so a
  revive landing mid-drain - the killing hit credits the whole bar, the readout is mid-drop at state
  `0x50` - would strand the readout.
- *Wrong:* credits land per strike *early* in the resolution; `0x50` arrives after the remaining
  targets resolve and effects tear down; and the quarter-step drain empties any accumulator within
  ~35 rendered frames. Three captures (`autorun_gaza2_acc_discard.lua`, Lost-Grail-armed party, no
  harness HP / readout / accumulator writes, ~84k vsyncs) drive twelve retail `FUN_801E6968` revives
  across cast-path, kernel-path, single-target and party-wide kills: every assign hits `+0x10 == 0`,
  with margins of 143-280 vsyncs.

### `0x801CFA48` is a mid-function citation aliased to another overlay

*Falsified by disassembly.*

**Tempting reading.** The world-map per-actor render dispatcher's `0x2000` arm targets
`FUN_801CFA48`, a mid-function address inside `FUN_801CF88C` in the menu / battle-action dumps -
VA-aliased to some other overlay's routine, so no clean dump exists to port from. Slot-A overlays
share base `0x801CE818`, and `overlay_0897` dumps do print bodies at nearby VAs that are label
artifacts.

**Why it is wrong.** `0x801CFA48` opens with `addiu sp,sp,-0x70` in
`overlay_battle_action_0898.bin` and in no other extracted overlay image, and the routine's 12-word
signature occurs in exactly one image on the disc.

**What is true.** It is the lightning effect-ribbon emitter (`THERNDER1` in PROT 0973's dev harness),
resident only with the battle overlay. The artifact is the neighbouring name `FUN_801CFB94` - a
branch label inside this routine colliding with a real entry in PROT 0970. See
[`battle-action.md`](../../subsystems/battle-action.md#overlay-local-prng-fun_801d0290).

### The slot cabinet is in neither the art pack nor any prim a traced slot function emits

*Falsified by a second read of the container.*

**Tempting reading.** PROT 1200's TIM list holds no cabinet art, and no slot function emits a large
untextured quad - both true.

**Why it is wrong.** PROT 1200 has **three** descriptors; the TIM list is only descriptor 0.

**What is true.** Descriptor 1 is a 2160-byte untextured TMD that *is* the cabinet, spawned as an
ordinary actor by the slot init and drawn by the shared TMD renderer - which is why no slot function
emits it. See [`minigame-slot-machine.md`](../../subsystems/minigame-slot-machine.md).

### The slot's `DAT_801d4134 * 0x10` is a sub-row landing nudge

*Falsified by disassembly.*

**Tempting reading.** `rand % 5` scaled by `0x10` reads like a fraction of a reel row (rows are
`0x100` apart), added so a stop does not look mechanical.

**Why it is wrong.** The product is a row index into the 16-byte-stride table at `0x801D3630`.

**What is true.** The table's words choose which of the five paylines a forced stop lands its target
on; a forced target is not always on the middle row, and there is no visual offset. See
[`minigame-slot-machine.md`](../../subsystems/minigame-slot-machine.md#reel-landing---fun_801d2114--fun_801d2440).

### `ctx[+0x26]` is a boss phase counter and `ctx[+0xD]` is a dead store

*Falsified by disassembly.*

**Tempting reading.** `ctx[+0x26]` has one increment site (`0x801E6D3C`) in the Cort form-change
arm, so it counts boss phases; `ctx[+0xD]` has "no port field and no reader".

**Why it is wrong.** `ctx[+0x26]`'s unload reader `0x801E61B4` passes it as a UI element id, and its
only assignment anywhere is `0x65`, the level-up banner. `ctx[+0xD]` has three readers inside
`FUN_801D5854`.

**What is true.** `ctx[+0x26]` is a UI element id; `ctx[+0xD]` is the per-action camera angle
variant. Both in
[`re-settled-threads.md`](../re-settled-threads/battle/actions.md#two-battle-context-bytes-read-wrong).

### `0x801E3A20..0x801E3A64` is the Miracle continuation

*Falsified by disassembly.*

**Tempting reading.** The block sits at the end of the strike stream and re-arms a counter, the
shape of a Miracle Art's continuation.

**Why it is wrong.** `s5` is `ctx + 0x11`, so `0x5(s5)` is `ctx[+0x16]`, and the guard chain
(`ctx[+0x13] < 3`, record `+0xF4 & 0x2000`, counter zero) names the War God Icon.

**What is true.** It is the Attack x2 second pass - the refill that lifts `ctx[+0x16]` from `0` to
`1`. It is one of that byte's two writers; the stage site's bump at `0x801E37AC..0x801E37BC` is the
other.

### The Miracle marker is armed by an input recognizer (`FUN_801E91E8`'s caller)

*Falsified by disassembly.*

**Tempting reading.** `ctx[+0x25F + slot]` gates the Miracle path, and `FUN_801E91E8` reads it, so
that routine's caller is the recognizer that arms it.

**Why it is wrong.** `+0x25F` has one `sb` in the corpus, in `FUN_80053CB8` at battle-actor seeding,
from the Ra-Seru equipment byte.

**What is true.** No input recognizer writes it. `FUN_801E91E8`'s caller is the killing-blow Seru
absorb; it stages the absorbed Seru into `ctx[+0x269]`, which the Done band teaches (port field
`absorbed_seru`).

### `DAT_8007BD10` is a per-slot control-mode byte

*Falsified by disassembly.*

**Tempting reading.** A per-seat byte compared against `4` to pick out an AI-driven member reads as a
control mode.

**Why it is wrong.** Three routines index character records with it as
`0x80084140 + (byte - 1) * 0x414` (`0x801EF344`, `0x80053CEC`, `0x801E39CC`).

**What is true.** It is the slot -> roster character id table. "`== 4` = an AI-driven member" is
right in effect - character 4 is the AI companion - and wrong about the mechanism.

### The spell record's `+0x01` effect-class byte is undecoded

*Falsified by this repo's own source (`inference`), with the bytes confirmed against the disc
(`disassembly`).*

**Tempting reading.** Nothing turns the spell record's `+1` byte into a module, so it reads as
undecoded; and the player Seru-magic block "all shares `cat = 0x32 / sub = 0`".

**Why it is wrong.** `legaia_game_tables::spell_names::SpellEntry::sub_class` reads `+1` beside `+0`, and
`World::spell_table_sub_class` serves it to the battle host. By `SCUS_942.54`, `0x83` Vera is
`0x00 / 0x03` and `0x89` Orb is `0x01 / 0x04`; only the nine enemy-side spells are `0x32 / 0x00`.

**What is true.** The byte is decoded; it is the sub-id the capture-class dispatcher keys on (see the
slot-B readings below and [`spell-table.md`](../../formats/spell-table.md)).
