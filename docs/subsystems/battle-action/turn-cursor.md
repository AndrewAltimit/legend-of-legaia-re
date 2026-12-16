# Battle action: the turn cursor, the facing store and the per-actor sub-state

Part of [the battle action state machine](../battle-action.md): how the round counts its turns, how a cast faces its target, the per-actor bytes the state machine reads and writes, and notes for the port.

## The turn cursor `ctx[+0x1A]`

The turn cursor counts how many entries of this round's battle order have been used. It is a **context** field, not a per-actor one. Every access in `FUN_801E295C` reaches it as `0x9(s5)`, through the register the prologue sets to `ctx + 0x11` (`0x801E2994`). None of the dispatcher's 4099 instructions reads or writes `+0x1A` through an actor pointer.

Four sites touch it:

| Site | What it does |
|---|---|
| `0x801E2AC0..0x801E2B24` | State `0x00` seeds it from the formation-advantage byte. |
| `0x801E36D0` | The counter-attack swap advances it past the counterer. |
| `0x801E5870` | The run arm advances it once per combatant it removes from the round. |
| `0x801E679C` | The end-of-action gate advances it and tests the round bound. |

The seed is a four-arm switch on `ctx[+0x290]`, and only three arms store. `0` puts the cursor at the head of the order, `1` at `ctx[+0x00]` (the party count) and `2` at `ctx[+0x01]` (the monster count), so an ambushed side starts its round partway down. Any other byte value jumps past all three stores and leaves the cursor where it was.

The end-of-action bound confirms the reading. `0x801E67B4..0x801E67C8` adds `ctx[+0x00]` and `ctx[+0x01]`, subtracts `ctx[+0x25]` and compares the newly incremented `+0x1A` against the result, which is a seated-combatant count less a skipped tail. A value compared against that is a position in an ordering, not a per-actor counter.

### Bytes that set the cursor bound

<a id="the-three-bytes-the-bound-is-built-from"></a>

`ctx[+0x00]` is the **seated party count**. The `0x00` seed arm reads it for a back attack (`0x801E2B0C`). The settle gate `FUN_801E7250`'s all-target arm scans slots `0 .. ctx[+0x00]` and nothing above, so an all-target cast inspects the party side only. `ctx[+0x01]` is the monster count, read by the seed arm's pre-emptive-strike branch (`0x801E2B18`).

`ctx[+0x25]` is the **round-skip count**: the number of combatants dropped from this round's order without acting. The bound shortens the round by one entry for each of them. An actor that died after its turn has already used a cursor position and does not count. The byte has two writers (every other `sb ...,0x25(...)` in PROT 0898 stores a `u`/`v` byte of a GPU packet):

- **Reset**, `0x801DAB84`: `sb zero,0x25(v0)`, in the delay slot of the `jal 0x801DABA4` that ends the initiative seeder `FUN_801DA780`. It runs once per round, immediately before the order is recomputed.
- **Increment**, `0x801DAC2C..0x801DAC38`, inside `FUN_801DABA4`'s per-slot loop over the seven actor-table entries. Two guards come first: `lhu v0,0x14c(v1); bne v0,zero,<next>` (`0x801DABD8`) skips a living actor, and `lhu v0,0x16c(v1); beq v0,zero,<next>` (`0x801DABE8`) skips one whose initiative key is already spent. The loop reaches the increment only for a combatant that died while still holding an unspent turn. It clears that key (`0x801DABF8`) and increments the byte.

**Port.** The engine ends a round when the initiative keys run out, rather than on a cursor: `World::next_combatant_by_initiative` returns `None` once no living actor holds an unspent key (`World::end_battle_round`). This agrees with retail's bound in both cases. An actor that dies after acting had its key consumed at its dispatch, as retail consumed its cursor position. One that dies before acting has its key zeroed by the pick's first loop, as retail's `0x801DABF8` clear and `+0x25` increment do.

The action SM's own bound is modelled too. `BattleActionCtx::round_skip` is `ctx[+0x25]`, cleared by `World::begin_battle_round` every round and incremented by the dead-slot sweep in `World::next_combatant_by_initiative`. `end_of_action` compares the turn cursor against the seated party plus the seated monsters (a monster seat the battle loaded, `max_hp != 0`) less that skip.

The cursor is `legaia_engine_battle_vm::battle_action::BattleActionCtx::turn_cursor`. `ctx[+0x00]` / `ctx[+0x01]` are not modelled on the port's context; the host's party count and the slots above it are used in their place.

### Dead actors

<a id="a-dead-actor-never-dispatches---and-where-each-side-enforces-it"></a>

A dead actor never runs a staged action, because the turn pick removes it before dispatch. State `0x0C` has no liveness test: it copies `ctx[+0x274]` into the acting slot (`0x801E2C50`) and dispatches on the category byte. The `FUN_801DABA4` sweep keeps dead slots out of `+0x274`. It zeroes a dead slot's unspent key (`0x801DABF8`) and counts it in the round bound (`+0x25`). For a staged **Item** action it refunds the item and clears the category byte to `0` (`jal 0x800421D4` / `sb zero,0x1de(v0)` at `0x801DAC54..0x801DAC68`). Category `0` dispatches straight to the Done band (`li v0,0x50` at `0x801E2E24`), not into an attack.

**Port.** The engine's hosts can kill an actor between the pick and the seed (an external HP write, a harness force-kill), which cannot happen in retail's single-threaded flow. `action_seed` therefore tests the acting actor's liveness and routes a dead actor to `DoneCleanup` (`0x50`), the state retail's cleared-action arm uses. The turn is spent, a dead actor never strikes, and a living actor's dispatch is unchanged. An actor killed in the middle of its action still finishes it, as in retail, where the end-of-action victory fix-up handles a dead acting actor afterwards.

## The cast-begin facing store

A cast turns the acting actor to face whatever its target byte `+0x1DD` names. The code is the tail of the cast-begin arm (`0x801E4334..0x801E43A4`), which is the only caller of `FUN_801DCEAC` in this dispatcher. It has two arms:

- **`+0x1DD < 8`**, a slot. The bearing is taken from the target actor's own
  seat, and the whole store is skipped when the actor is its own target
  (`0x801E4350`).
- **`+0x1DD >= 8`**, a target-group code. `FUN_801DCEAC` averages the positions of
  the group's live seats, and the two components are negated (`0x801E438C`) back into
  a world position first.

Both arms end at `FUN_80019B28(p1z, p1x, p2z, p2x)`, which computes `p2 - p1`. The target is passed as `p1`, so the raw bearing points from target to actor, and the `+ 0x800` half-turn at `0x801E439C` reverses it. The result is masked to 12 bits and stored at `actor[+0x46]`.

The group codes come from the monster-AI target resolver `FUN_801E7320`, whose class-`8` arm writes `9` (the enemy row) and class-`7` arm writes `8` (the party). The group arm is therefore the ordinary all-target cast.

A monster seat is in the group while its colour word `+0x04` is non-zero (`0x801DCF54`), so a monster whose defeat fade has reached black is left out although its struct is still on the stage. Port: `battle_action::magic::face_cast_target`, on the same reading of the word that the camera's group aim and the separation pass use (`World::battle_body_drawn`).

For example, Noa's Spikefish Flute over two living monsters and one faded corpse faces `3237`, the bearing to the living pair's midpoint. With the corpse counted it would be `3298`, and the summon's opening glide would run `61` units of yaw off through state `0x33` (`item_spikefish_flute`: `exact` `.930` counted, `.960` not).

**Port.** `magic_cast_begin` in `legaia_engine_battle_vm::battle_action`, over the
`BattleActionHost::actor_position` accessor (`+0x34` / `+0x38`);
`engine-core`'s `BattleHostImpl` answers it from the seat
`World::enter_battle` stamps out of the retail stage tables. Covered by
`crates/engine-battle-vm/tests/battle_cast_facing.rs` and
`crates/engine-core/tests/battle_cast_facing_chain.rs`.

## Per-actor sub-state surface

Beyond `actor[+0x1DE]` (category), these per-actor bytes are read or written by `FUN_801E295C`:

| Offset | Type | Use |
|---|---|---|
| `+0x14C` | u16 | **Live HP** (`+0x14E` is max HP). Doubles as the liveness flag - every state's "is target valid" check is `+0x14C != 0`. Paired with the displayed-HP mirror `+0x172`; see [the `0x51` exit gate](../battle-action-exit-gates.md#the-0x51-exit-gate-and-the-hp-bar-settle-invariant). |
| `+0x16E` | u16 | Per-actor flag bank. Bit `0x4` = "non-targetable", bit `0x380` = "AI-controlled", bit `0x404` = "AI + non-targetable". Read at state-`0x0C` to decide between `FUN_801EED1C` and `FUN_801E7320`. |
| `+0x10` | i32 | **Pending HP-bar delta** - how much `+0x172` still has to move. Ramped into the bar a quarter at a time by `FUN_80047430`, and only while it is non-zero. |
| `+0x172`/`+0x174` | u16 | **Displayed** HP / MP - the values the HUD bars draw, lagging live HP `+0x14C` and live MP `+0x150`. `FUN_80047430` ramps `+0x172` by the `+0x10` accumulator and `+0x174` by `+0x178`, in the same quarter-step shape. |
| `+0x178` | i16 | **Pending MP-bar delta** - the MP twin of `+0x10`, seeded at each cast and MP item and moved onto `+0x174` a quarter at a time on a party seat. |
| `+0x1D9` | u8 | **Current** anim ID (read-only here; written by the animation system). |
| `+0x1DA` | u8 | **Queued** next anim ID. The state machine writes this; the animation system reads `+0x1D9` toward `+0x1DA`. |
| `+0x1DC` | u8 | Per-actor flag bits. `0x01` = "windup done", `0x02` = "advance done", `0x04` = "exit". Set by the strike/spell loops. |
| `+0x1DD` | u8 | Active-target slot index (used by Magic / Item to retarget mid-chain). |
| `+0x1DE` | u8 | **Action category** (the inner-dispatch key - see above). |
| `+0x1DF..+0x1F2` | u8 × N | Per-action parameter byte stream (item ID / spell ID / strike-anim list). The **attack band terminates on `0x00`**, the magic band on `0xFF` (`-1`). Read sequentially via `actor[+0x1DF + actor[+0x15]]`. For a party attack the bytes are direction-command swings `0x0C..0x0F`, art starters `0x19`/`0x1A`, and art action constants `0x1B+` (seeded by `FUN_801EED1C`); for a monster they are entry indices from the AI picker. |
| `+0x1E8` | u8 | **Effect class** of the committed action, seeded once at state `0x3C` (item-effect descriptor `+0` for an Item, spell record `+0` otherwise). Selects the applier's jump-table arm at `0x80014FA0`, the arm's [cue-group site](../battle-action-exit-gates.md#fun_800402f4s-cue-group-sites), and the [cast-audio cue](state-table.md#state-table). |
| `+0x1E9` | u8 | **Tier / sub-index** within that class, from `+1` of the same record. The `param_2` the applier's cue-group sites turn into a group id for classes `0`, `1`, `2` and `7`. |
| `+0x1F5` | u8 | Anim-cue flag (read at state `0x33` for fade-in trigger). |
| `+0x1F7` | u8 | **Juggle window** - `1` while the actor's current clip is still before its first event frame (`record[+0x10]`), re-derived every tick by the anim tick `FUN_80047430` (`0x80047E1C..0x80047E54`, its only writers). The damage kernel grows `ctx[+0x0A]` while the *defender's* byte is up; see [battle-formulas.md](../battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable). |
| `+0x1F9` | u8 | "Spirit shield" flag - gates spirit-arts variant path. Written by `FUN_800402F4` case 5 (set) / case 4 (cleanse clears), selected by `actor[+0x1E8]` seeded from the spell-table class byte (`DAT_800754C8 +0`, `5` = shield / `4` = cleanse). |
| `+0x1FA` | u8 | Spell-cast iteration counter. |
| `+0x21B` | u8 | Hit-count bound (script-defined; loop exits at `ctx[+0x24C] >= +0x21B`). |
| `+0x21C` | u8 | Per-actor render flag - `0xFF` while hidden by summon fade, `0x02` while captured, `0` otherwise. |
| `+0x21D` | u8 | **Animation-rate scalar** (normal `8`; an art's arms drop it to `4`/`2`/`0`). The strike loop also multiplies it into the per-frame X/Z impact drift - that is one consumer, not the field. |
| `+0x224` | u8 | "Action recoil" magnitude - written by `0x50`. |
| `+0x225` | u8 | Capture state byte - `2` while captured. |
| `+0x46` | u16 | Facing angle (i12 in 0xFFF range; written from bearing checks). |
| `+0x6D6` (ctx) | u16 | The state machine's "PC offset" cursor - `_DAT_8007BD24 + 0x6D6` is the per-action ramp target. |
| `+0x6D8`/`+0x6D9` (ctx) | i16 | Frame countdown timer. Decremented by `DAT_1F800393` (frame dt) every state that needs to wait. |
| `+0x6DA`/`+0x6DB` (ctx) | i16 | Combo / sub-timer (separate from `+0x6D8`). |
| `+0x6DC`/`+0x6DE` (ctx) | i16 × 2 | Targets of the arts bar (`+0x6DC`) and of the AP gauge (`+0x6DE`) for the ramps in `0x47` and `0x40`. |
| `+0x6E6 + i*2` (ctx) | u16 × 8 | Per-actor facing offsets (one per slot 0..7). Written by `0x14` for AI bookkeeping. |
| `+0x890..+0x893` (ctx) | u8 × 4 | 4-byte fade-back sentinel `84 10 42 08`. Written by the summon `0x37` and capture `0x71` paths. |
| `+0x102C`/`+0x1080`/`+0x1074` (ctx) | int* | Scratch pointers to live UI widgets (fade primitive, HP-bar, damage-popup). |

### Tint word `+0x4`

<a id="0x4-is-a-tint-not-a-flag---and-it-has-a-per-frame-driver"></a>

`+0x4` is a **packed RGB tint**, although five separate routines test it as a visibility bit. `FUN_8004A908` loads it (`0x8004A998`), strips the mesh colour and returns when it is zero (`0x8004A9A0`), and otherwise ORs it under `+0x8`'s top byte into the render node's `+0x74` (`0x8004ABA0`). `0x20080200` is neutral grey; `0` draws black.

Two routines maintain it:

- **Seating.** `FUN_800513F0` writes `0x20080200` on each occupied party slot
  (`0x800515F4`) and `0x10040100` on each occupied monster slot (`0x80051874`).
  An unoccupied monster seat is never written and keeps the allocator's zero, so
  `+0x4 == 0` also means that the seat has no monster.
- **Per-frame tint tween.** `FUN_80050120` walks all eight slots each frame and
  skips any with no model (`+0x22C == 0`). It holds `+0x4` frozen while
  `+0x21C >= 0x0B` (`0x8005017C`), and otherwise moves it back toward neutral
  through `FUN_80050F30`, storing at `0x8005059C`.

The summon sweep's `+0x4 = 0` / `+0x21C = 0xFF` pair at `0x801E4B50` is therefore a hold. The `0xFF` freezes the tween until state `0x36`'s `+0x21C = 0` (`0x801E4CFC`) releases it, and the tint then returns to neutral in about 32 frames. The `+0x8 = 0x81000000` write beside it runs because `+0x4` is still black at that moment.

**Port.** The engine carries `+0x21C` and clears its `render_color` with it, but it reads a zero word as neutral once the flag is down, so the hide releases at once rather than tweening back. The draw gate tests both (`World::battle_body_hidden`), because a module that raises `0xFF` over a lit word keeps the body drawn (PROT 0912's re-forming creature and frozen monsters).

The target-group walk reads the `+0x21C` field instead of `+0x4`. The two are not interchangeable. An empty seat reads `+0x21C == 0` where retail rejects it on `+0x4`, and a monster that dies mid-fade keeps `0xFF` forever because the `0x36` clear is gated on liveness. The cast's facing therefore rejects an empty seat on its own test, a monster seat with no max HP. If an empty seat were counted, it would sit at the origin and pull a three-monster centroid a quarter of the way there. `gizam_summon_mid_cast` and `terra_summon_mid_cast` hold Noa's group cast at `3859`, the bearing to the three seated monsters.

`engine-vm`'s `battle_target_group` module doc carries the full comparison, and explains why seeding `+0x4` without also porting the tween would be worse than reading `+0x21C`.

**Defeat fade.** The port does model the zero that a defeat leaves. The monster-death arm of the commit (`0x8004B66C`, `sb v1,0x21c(s1)` with `v1 = 2`) puts a fallen monster into arm 2 of `FUN_80050120`. That arm steps each lane `8` per frame to black while the body holds its knockdown (after the get-up, when a Seru is staged) and ORs `0x81000000` into `+0x8`. A body whose word reaches zero is not drawn, and case 8's node test `actor_table[t][+4] & 0xFFFFFF` reads that zero. In `rim_elm_gimard_seru_capture_after`, Vahn is framed on the stand-off arm at `0x52` because the absorbed Gimard has faded out.

The port sets `render_flag = 2` from the neutral word in the same arm (`World::finish_battle_reaction`), and `battle_post_action_target` reports `node_gone` for a body in that state whose lanes have reached zero.

## Notes for the engine port

- The state graph is flat within each band: `0x14 → 0x15 → 0x16 → 0x17 → 0x18 → 0x1E` is the attack-strike chain. The only backward jump is from `0x5A`, which restarts at `0x0A` for the next actor.
- `ctx[+0x6D8]` is a 16-bit signed countdown. Most states that wait do `*(short*)(ctx + 0x6D8) -= DAT_1F800393` and check for a sign flip. In the port it is an `i16` ticks-per-frame counter.
- The state machine does not play animations itself. It writes `actor[+0x1DA]` (queued anim) and waits for `actor[+0x1D9]` (current anim) to match. Three SCUS routines do the work. The per-frame anim-node tick `FUN_80047430` (cursor advance + end-of-clip detect) calls the commit `FUN_8004AD80` (id → action-record install, `+0x1D9 = +0x1DA` snap, reaction/end chains), and the decoder `FUN_8004998C` cross-blends the last frame toward the queued clip's frame 0. `FUN_801D5854` never touches the anim fields (see [pose driver](../battle-action-helpers.md#fun_801d5854---per-actor-pose-driver)).
- Actions are interruptible only at `0x1E` (counterattack). Every other transition is unconditional once its condition is met.
- Battle end (`DAT_8007BD71 = 0xFE`) is set from `0x5A` (post-cleanup count of survivors, with `_DAT_8007BD2C` carrying the wipe cause) or `0x66` (the successful-escape teardown, with no wipe cause byte). The mode state machine then unloads the battle overlay.
- The `0x5A` monster-wipe victory arm stages the win pose off the acting actor's party slot, and picks another living party member only when the acting actor is dead (the alive-skip at `0x801E6690`). This is safe in retail because the wipe scan and the scheduler share the `+0x14C != 0 && !(+0x16E & 0x4)` predicate, so an acting actor that is alive is always a party member. `0x4` is Stone's own bit, so a petrified side is down. The port reads the whole word through `BattleActionHost::status_word`, because its Stone is held in the typed status tracker and not in the actor view's `field_flags`.
- The randomizer's enemy-ally charm breaks that assumption by widening the mask to `0x384`. The full chain and the disc-side fix (`legaia_patcher::charm_fix`, a single-word `0x801E6690` detour widening the keep-condition to a living party slot) are in [battle.md](../battle-round-loop.md#enemy-ally-charm-at-the-end-of-action-gate-the-charm-battle-softlock).

## Decompiler artifacts

<a id="decompile-quirks-worth-knowing"></a>

- The decompile shows `_DAT_8007BD24` typed as `int*`. `_DAT_8007BD24[N]` is therefore byte N of the pointed-to struct, because Ghidra resolves the pointer dereference as part of the indexing. It is not byte N of the pointer itself. See [battle.md](../battle.md#battle-context-struct).
- `ctx[+0x6DA]` and `ctx[+0x6DB]` look like u8 fields but are read as a u16 pair (the `0x6DA` access at line 4147 of the dump uses `*(short *)(_DAT_8007bd24 + 0x6da)`). Treat them as packed `(timer_lo, timer_hi)` or `i16`.
- Several states share an exit edge into `0x5A` via fall-through (e.g. `0x6B` → `0x5A`). The C decompile shows this as an explicit assignment; the MIPS source sometimes uses `j 0x801E6814` (function epilogue) directly without a state write.
- `func_0x80056798()` returns the PSX `rand` BIOS call, used for combat RNG (combo timing, capture chance, run angle). Its veneer reads `li t2,0xA0; jr t2; li t1,0x2F`, so the vector is A0 `0x2F`. Vector `0x2E` is `memchr` and belongs to the separate veneer at `FUN_80057014`.
- Signed-vs-unsigned comparisons appear throughout (`(int)((uVar10 - uVar16) * 0x10000) < 0` is the idiom for "i16 went negative this frame"). The casts come from the decompiler; the underlying MIPS is a `bgez`/`bltz` on a sign-extended halfword.

### Interior addresses

<a id="interior-addresses-cited-as-if-they-were-entries"></a>

The corpus stores mid-function citations as their own `<addr>.txt` files, whose whole body is a pointer at the enclosing dump. Three of them fall in this overlay's documented functions. None is a basic-block head: each is a single instruction in the middle of an expression, so no prologue or `jr ra` appears near it.

| Address | Inside | The instruction |
|---|---|---|
| `0x801EA5C4` | `FUN_801E9FD4` (the [enemy AGL action budget](../battle-action-helpers.md#enemy-agl-action-budget-fun_801e9fd4)) | One arm of the four-way `andi 0x60` classification of the spell record's byte `+2`: `beq a0,v0,0x801EA7E8` selecting the `0x20` class. |
| `0x801EC784` | `FUN_801EC3E4` (the [physical-attack damage kernel](../battle-formulas.md#physical-attack-damage---overlay_battle_action_801ec3e4)) | `addiu a0,a0,0x4140` - the low half of the `lui/addiu` pair forming the character-record base `0x80084140`, immediately before the `slot * 0x414` stride multiply. |
| `0x801EF228` | `FUN_801EED1C` (the [arts queue-builder](../battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4)) | `addu v0,v0,v1` - the second step of that same `x*0x414` stride idiom (`((x<<6)+x)<<2 + x)<<2`), here indexing `+0x6BC` of the resolved record. |

A dump that opens inside `sll/addu/sll/addu` over a small integer, followed by an add of `0x80084140`, is in the middle of a character-record lookup and is not a function.
