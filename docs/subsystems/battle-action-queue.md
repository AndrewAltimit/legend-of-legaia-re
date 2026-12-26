# Battle action queue and Tactical Arts

Every battle action is a short byte string: the **action queue** at `actor[+0x1DF..+0x1F2]`. For an attack, the player's arrows go in as swing bytes, the queue builder rewrites recognised combos into art constants, and the [action state machine](battle-action.md) plays one byte per swing while the animation's hit events apply the damage. This page documents the queue's alphabet, how `FUN_801EED1C` builds it (Tactical Arts, Miracle and Super Arts, the no-input basic attack), how it is consumed, and the action validator `FUN_8003FB10`.

The port builds byte-identical queues (`legaia_art::tokenize` plus the byte appliers in `legaia_engine_battle_vm::battle_action`) and resolves damage from the animation's hit events, as retail does.

## At a glance

| Item | Value |
|---|---|
| Queue | `actor[+0x1DF..+0x1F2]`, 16-byte build window (`ACTION_QUEUE_CAP`) inside a 19-byte stream |
| Strike cursor | `ctx[+0x15]` (`0xFF` = parked) |
| Category | `actor[+0x1DE]` (`3` = Attack, which includes every Tactical Art) |
| Queue builder | `FUN_801EED1C` (PROT 0898 file `+0x20504`), called at action-seed state `0x0C` (`0x801E2C7C`) |
| Learn-on-use check | `FUN_801EFBFC` |
| Super applier | `FUN_801EF9E4` (file `+0x211CC`) |
| Saved-chain preseed / write-back | `FUN_801DA34C` / `FUN_801DA59C` |
| Damage kernel | `FUN_801EC3E4`, called from the anim tick `FUN_80047430` once per hit event |
| Staged / committed / latched clip | `actor[+0x1DA]` / `+0x1D9` / `+0x1DB` |
| Per-clip hit index | `actor[+0x1F4]` (max 4 hits per clip) |
| Resident tables (0898) | Miracle replacements `0x801F64F4` (3 x 16 B), Super `find` `0x801F6524` (15 x 13 B), Super `replace` `0x801F65E8` (15 x 16 B), starter marks `0x801F6990`, trigger flag `0x801F696C`, innate-art caps `0x801F686C` |
| Port | `crates/art` (`tokenize`, matchers), `crates/engine-battle-vm/src/battle_action/` (`queue_applier.rs`, `attack.rs`, `validator.rs`), `engine-core` `world/battle/command_flow.rs` and `loop_driver/hits.rs` |

### Queue alphabet (attack band)

| Byte | Meaning |
|---|---|
| `0x00` | Terminator (the magic band uses `0xFF`) |
| `0x0C` / `0x0D` / `0x0E` / `0x0F` | Direction swing: Left / Right / Down (low) / Up (high). Written as `0x0B + dir_code` |
| `0x19` | Art starter - the art is already known |
| `0x1A` | `SpecialStarter` - art learned on this use; the Super applier also writes this starter |
| `0x1B..0x1E` | Art constants of the Miracle Art and the three Hyper Arts (art ordinals `0..=3`) |
| `0x1F..` | Art constants of the ordinary arts. Art ordinal `n` is constant `0x1B + n`; art-animation bank record `k` is constant `0x10 + k` |
| `0x8C..0x8F` | On-disc Miracle rows only: direction bytes with bit 7 set, cleared by the builder's MSB sweep |

For a monster the bytes are action-entry indices from the AI picker, and for a cast they are the spell id followed by `(clip, shot)` pairs ([`battle-action.md`](battle-action.md)).

```mermaid
flowchart TD
    A["Player enters arrows, or a saved chain is preseeded (FUN_801DA34C)"] --> B["Swing bytes 0x0C..0x0F at actor+0x1DF"]
    B --> C["FUN_801EED1C tokenizes: starter over the last matched arrow, art constant inserted after it"]
    C --> D["Miracle replacement (if the Ra-Seru marker ctx+0x25F is set)"]
    D --> E["MSB clear and marked-starter reorder"]
    E --> F["FUN_801EF9E4: Super find -> tail replace"]
    F --> G["Strike loop 0x1E stages one byte per clip into actor+0x1DA"]
    G --> H["Anim tick calls FUN_801EC3E4 on each hit-event frame"]
    H --> I["One power byte per hit, summed into the combo word"]
    I --> J["Total lands on live HP once, on the last beat"]
```

## Arts in the attack band

<a id="a-tactical-art-is-an-ordinary-attack-band-action"></a>

There is no separate state band for Tactical Arts. An art runs through the same category-3 attack band as a plain swing, and differs only in the byte the strike loop stages. Three functions are involved: the queue builder, the strike loop and the damage kernel.

### 1. Queue building

<a id="1-the-queue-builder-writes-the-art-constant-into-the-stream"></a>

The builder keeps the player's arrows in the queue and adds bytes for each recognised art. `FUN_801EED1C` writes direction commands into `actor[+0x1DF..]` as `0x0B + dir_code`, i.e. `0x0C..0x0F` (`0x801EEDDC`, `0x801EEFF8`). The combo matcher compares `stream[i] - 0x0B` against the art record's command bytes (`0x801EF3E8`: `addiu v1,v1,-0xb`; `0x801EF3EC`: `bne v1,v0,…`). On a match, the commit at `0x801EF6E8..0x801EF7A0` writes:

```text
801ef6f0  addiu v1,t3,0x18       ; t3 = 1 (known) / 2 (newly learned)
801ef6f8  sb    v1,0x1df(v0)     ; stream[last_matched_dir] = 0x19 or 0x1A
801ef714  ...                    ; shift stream[last+1 .. 0x0E] right by one
801ef794  addiu v0,s3,0x10       ; s3 = art record index + 0x0B
801ef7a0  _sb   v0,0x1df(v1)     ; stream[last+1] = art_id + 0x1B
```

Only the last direction of the match is overwritten, by the starter marker `0x19` (art already known) or `0x1A` (art learned on this use). The art constant `art_id + 0x1B` is inserted after it, shifting the tail right by one. Every direction before it stays in the stream and still executes as its own swing, so a three-direction art is two swings plus the art.

The port builds the same stream. `World::build_arts_action_queue` (`engine-core`, `world/battle/command_flow/arts_action.rs`) runs the entered arrows through `legaia_art::tokenize`, applies the learn-on-use verdict per accepted art (`0x1A` for a newly learned one), and finishes with the Miracle / MSB-clear / Super passes (`legaia_engine_battle_vm::battle_action::finish_action_queue`).

There are two other commit paths. The one at `0x801EF5BC..0x801EF644`, gated on `ctx[+0x25F + slot] != 0`, writes `0x1A` at the start of the match and then walks the art record's `+0x0A..+0x0D` entries (`0x801EF620`: `sltiu v0,a2,0x4`) writing `(art_index + k) + 0x11`; see [Hyper Arts](#hyper-arts). The third, at `0x801EF4F0..0x801EF524`, overwrites the whole window from `0x801F64F4 + (char - 1) * 0x10` for the AI / auto-fight case.

### 2. Strike loop

<a id="2-the-strike-loop-stages-one-byte-per-swing-and-applies-no-damage"></a>

State `0x1E` stages one queue byte per swing. The stage site is `0x801E3734..0x801E3764`:

```text
801e3734  lbu v0,0x4(s5)         ; cursor  (s5 = _DAT_8007BD24 + 0x11)
801e373c  addiu v1,v0,0x1
801e3748  sb  v1,0x4(s5)         ; cursor += 1   -- post-increment, exactly 1
801e374c  lbu v1,0x1df(v0)       ; b = stream[old cursor]
801e375c  sb  v0,0x1dc(s3)       ; actor[+0x1DC] |= 2   (one-per-clip latch)
801e3764  sb  v1,0x1da(s3)       ; actor[+0x1DA] = b    (the stage)
```

The cursor is a **battle-controller** byte (`_DAT_8007BD24[+0x15]`, reached as `0x4(s5)`), not an actor byte. The port models it per actor, which is equivalent because one actor acts at a time. The terminator is tested at the new cursor (`0x801E3998..0x801E39AC`), with `0x00` routing to state `0x1F` (`0x801E3A7C`).

The strike loop does not apply damage. `jal 0x801ec3e4` does not appear anywhere in the 4099 instructions of `FUN_801E295C`; case `0x1E`'s only calls are `FUN_801D8DE8`, `FUN_801EED1C`, `FUN_801D5854` and the atan2 `FUN_80019B28`.

#### Second pass of Attack x2

The War God Icon's Attack x2 replays the whole action stream once. The refill loop at `0x801E3A20..0x801E3A64` runs when three conditions hold:

- the acting slot is a party one (`sltiu v0,v0,0x3` on `0x2(s5)` = `ctx[+0x13]` at `0x801E39BC`);
- the acting character's record `+0xF4` carries bit `0x2000` (`0x801E39FC..0x801E3A08`);
- the pass counter `0x5(s5)` = `ctx[+0x16]` still reads zero (`0x801E3A18`).

It then rewinds the strike cursor (`sb zero,0x4(s5)` = `ctx[+0x15]`), increments `ctx[+0x16]`, and rewrites to `0x19` every queue slot whose mark in the builder's side array `0x801F6990` reads `1`. The newly-learned starters are therefore demoted, and the learn verdict applies on the first pass only. `ctx[+0x16]` is also the counter that the damage kernel's carry arm reads (`s2 = 0xFF` while it is `< 2`).

The mark has to equal `1` exactly (`bne v0,a1,0x801E3A58` with `a1 = 1`). The build loop writes `1` at each art it accepts (`0x801EF788`). The Super tail-replace `FUN_801EF9E4` writes `4` at each `0x1A` it stamps (`0x801EFBA8`), after the reorder. The second pass therefore leaves a Super Art's starter alone and performs the Super again rather than a plain swing. The marks cannot be reconstructed from the finished queue bytes, because both starters read `0x1A`.

Port: `legaia_engine_battle_vm::battle_action`'s `attack_chain` (`attack_x2_refill`), with the counter on `BattleActionCtx::attack_x2_pass` and the marks carried from the builder on `BattleActor::starter_marks` (`BUILD_STARTER_MARK` / `SUPER_STARTER_MARK`).

#### Per-frame drift and the `0x801F696C` flag

<a id="the-per-frame-drift-and-the-0x801f696c-flag"></a>

During a special attack, or any attack with the War God Icon, the acting actor and its target drift a little on every frame of the strike loop. Both the stage path and the in-flight hold (`bne v1,zero,0x801E37C0` at `0x801E3718`) reach one block at `0x801E37C0`, which runs for a party actor (`ctx[+0x13] < 3`). It moves the acting actor's live pair by `trig(facing) * -3 * frame_dt * rate >> 15` and the target's by `trig(target facing) * +3 * frame_dt * rate >> 15`. Both are scaled by the acting actor's rate byte `+0x21D` (`0x801E386C..0x801E3994`; `frame_dt` is the scratchpad byte `0x1F800393`). The condition depends on the committed clip's header byte `ctx[+0x243]`:

- `ctx[+0x243] == 0`: the character record's `+0xF4` (`+0x6BC` off the
  record base) carries the War God Icon bit `0x2000`;
- `ctx[+0x243] != 0`: the global `0x801F696C` is non-zero (`lw` at
  `0x801E3840`, the flag's one reader) and the latched clip id `+0x1DB` is
  outside `0x10..=0x1A`.

`0x801F696C` is the queue builder's special-trigger flag. `FUN_801EED1C` clears it at its head (`sw zero,0x696c` at `0x801EED88`) and three sites set it to `1`: the Miracle arm (`0x801EF5B8`), the Super tail match (`0x801EFBD4`) and the auto-combo assembler `FUN_801F0450` (`0x801F0518`). The last store is at the start of that routine's auto-fill arm, just after the `+0x16E & 0x404` test. The flag is therefore set for every party slot that arm takes, and a delegated member never runs `FUN_801EED1C` to clear it again.

Port: `swing_drift_armed` / `swing_drift` in `attack_chain`, with the flag on `BattleActionCtx::super_trigger` (set by `finish_action_queue_with_trigger`; the basic-attack build clears it; the auto-fill arm in `battle_action::dispatch` raises it).

#### War God Icon counter per stage

<a id="the-war-god-icons-per-stage-bump"></a>

With the War God Icon, the pass counter goes `0`, `1`, `2` over the action, and `2` is the value that lets the total land. The stage site's tail (`0x801E3768..0x801E37BC`) reads the acting character's record `+0xF4` again and, when it carries `0x2000`, increments `ctx[+0x16]`, but only while the counter is already non-zero (`beq v0,zero,0x801E37C0` at `0x801E37B4`).

1. The counter is `0` at the first stage if an attacker has passed the state `0x19` exit since the last manual command entry. (The gauge build at `0x801D3B3C` leaves the Low command's AP cost in the same byte.) The first pass then stages with the counter at `0`.
2. The end-of-stream refill raises it to `1` while the first pass's last clip is still in flight. That clip's hits read `1` and still carry.
3. The second pass's first stage raises it to `2`, which ends the damage kernel's carry arm (`s2 = 0xFF` only while `ctx[+0x16] < 2`). Each further second-pass stage increments it once more.

The refill's own `== 0` test limits the attack to two passes. Port: `attack_x2_stage_bump` in `attack_chain`.

### 3. Damage per hit event

<a id="3-damage-is-one-power-byte-per-animation-hit-event"></a>

Damage is applied once per hit event of the playing clip. The animation tick `FUN_80047430` calls `FUN_801EC3E4` (`0x800478A0`, `0x80047BF0`) with the hit-event frame in `a2`; the state machine does not call it. Each call uses one power byte, indexed by the actor's own counter `+0x1F4`:

```text
801ec45c  lbu v1,0x1f4(v0)       ; strike index
801ec464  addu a1,a1,v1
801ec480  _sltiu v0,v1,0x4       ; BOUND, not a loop back edge
801ec494  lbu a0,0x0(a1)         ; the single power byte
...
801eecdc  lbu v0,0x1f4(v1)
801eece8  sb  v0,0x1f4(v1)       ; +0x1F4 += 1, once, in the epilogue
```

One staged art constant therefore applies damage up to four times as the animation steps through the art's power list. Every commit zeroes `+0x1F4` (`FUN_8004AD80`, `0x8004B064`). The tick's loop-window arm zeroes it again on every rewind (`0x80047840..0x80047878`: reached only from the `+0x176` window test, for a party slot whose committed id is `0x11` and whose latched id is `>= 0x2B`), so a Hyper / Super clip that replays its window repeats its hits each cycle.

#### Applying the total

Hits add up, and one of them subtracts the total from live HP. Every admitted hit adds its damage to the target's combo word `+0x0` and its HP-bar word `+0x10` (`0x801EDB40` / `0x801EDB58`). Live HP `+0x14C` is written by one arm, `0x801EEA10..0x801EEA3C` (`hp - total`, floored at zero, then `sw zero,0x0` at `0x801EEA74`), selected by a mode register `s2` that the kernel computes after the roll:

- **`s2 = 0`**, the ordinary case. Apply only when the strike cursor is parked
  (`ctx[+0x15] == 0xFF`, `0x801EE9A4`) and this is the clip's last listed
  beat (`entry[0x11 + idx] == 0 || idx == 3`, `0x801EE9DC..0x801EE9EC`).
- **`s2 != 0`**, no later hit can connect. A look-ahead over every remaining hit of
  the action found none whose class bits match the target's `+0x1E` size class
  (`0x801EE060..0x801EE0B4`, the limb-vs-height "Miss" law), so the total lands now.
- **`s2 = 0xFF`**, the first action of an Attack x2 pair. The attacker's ability
  bitfield (`char +0xF4`) carries bit `0x0D` (the War God Icon's *Attack x2*) and
  `ctx[+0x16] < 2` (`0x801EE0C0..0x801EE120`). This action never applies, and its
  total carries into the second.

The look-ahead covers the rest of this entry's power run, then every remaining stream byte's entry. The class bits are `0x1` for a power byte in `0x01..=0x10`, `0x2` for one in `0x11..=0x15`, and both (ending the scan) for `>= 0x16`. A class-`2` target needs bit `0x1` present and a class-`3` target bit `0x2`. In the stream half of the walk, a byte `>= 0x10` (an art starter or art constant) sets both bits and ends the scan, while a direction swing has its entry's whole power run folded.

The code has two copies: `0x801EDEE4..0x801EE130` on a hit that lands, and `0x801EE720..0x801EE980` on one the defender blocks (the block arm, which increments the attacker's `+0x1F6` at `0x801EE6EC`). Both compute `s2` only for a party attacker on a monster (`0x801EDEB8..0x801EDED0`, `0x801EE724..0x801EE734`). The test is `sltiu` on the target slot against `3` at `0x801EDEB8` and `0x801EE724`, each branching past the look-ahead and the War God arm. A monster attacker or a party target therefore keeps `s2 = 0`, and the direct read of `0x801C9348[target - 3]` is always valid.

The blocked copy also skips its whole look-ahead, the War God arm included, while the action state `ctx[+0x07]` is in `0x6E..=0x77` (`addiu v0,v0,-0x6e; sltiu v0,v0,0xa; bne` at `0x801EE710..0x801EE718`). A blocked hit there lands the total only under the ordinary conditions (`World::melee_hit_plan`).

A swing entry's power byte 0 depends on the equipped item, not on the command. The swing clips are per-item (`swing_battle_animations`), and the same `0x0E` reads `0x13` on one save and `0x1D` on another (N = 2 captures).

### 4. Attack-camera latch

<a id="4-the-latch-is-what-makes-the-attack-camera-reachable"></a>

The per-art attack camera reads the same staged byte. `FUN_8004AD80` ends with an unconditional byte copy (`0x8004AEB0`: `lbu v0,0x1da(s1)`; `0x8004AEB8`: `sb v0,0x1db(s1)`) that every path reaches, so an art constant staged into `+0x1DA` reaches `+0x1DB` unchanged. The camera dispatches on `+0x1DB` (`0x1A..=0x2D`, see [battle-attack-camera-table.md](../formats/battle-attack-camera-table.md)), so it is not used for an action whose stream has only direction swings.

## Building the queue

<a id="action-queue-and-tactical-arts-trigger-ordering"></a>

### Trigger ordering

Before `FUN_801E295C` starts the attack band, the battle code turns the player's command input into a flat **action queue** of [`ActionConstant`](../formats/art-data.md#action-constants) bytes. Once the player commits, two trigger passes run in order, both inside the queue builder `FUN_801EED1C` ([below](#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4)):

1. **Miracle Art match.** If the input command sequence equals the character's Miracle Art command string, the entire queue is replaced with the Miracle Art's replacement string (`L`/`R`/`D`/`U` × 4 → `SpecialStarter` → `art1, art2, ...`). The first 4 directional bytes have their MSB set on disc and are masked to `0x0C..=0x0F`.
2. **Super Art find/replace at the tail.** The runtime walks the character's Super Art `find` patterns and replaces a matched tail with a `replace` tail ending in the Super Art's finisher constant. The last art of `find` must be the last action in the queue, and all participating arts must have paid AP.

In the port, `legaia_art::MiracleMatcher` / `legaia_art::SuperMatcher` model both passes, applied together by `legaia_engine_battle_vm::battle_action::resolve_action_queue`. `BattleActionHost` exposes an `art_record(char_id, art_id)` callback so the SM can fetch the [art record](../formats/art-data.md) for power-byte resolution, hit timing and status-effect application during the `0x14..0x20` attack chain.

### Queue builder (`FUN_801EED1C`) and Super applier (`FUN_801EF9E4`)

<a id="the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4"></a>

**`FUN_801EED1C`** in the battle overlay turns the player's committed directions into the final token stream at `actor[+0x1DF..]`: it writes the art constants over the raw arrows and applies both trigger passes (PROT 0898, file `+0x20504`; `see ghidra/scripts/funcs/overlay_battle_action_801eed1c.txt`). The ActionSeed state `0x0C` of `FUN_801E295C` calls it for the acting party slot (`jal 0x801EED1C` at `0x801E2C7C`, slot from `ctx[+0x274]`). A second site at `0x801E369C` calls it again for the next queued actor of a multi-actor turn. The full chain has five steps.

#### 1. Preseed from the saved chain

The queue starts as a copy of one of the character's two saved 16-byte arts-input strings. `FUN_801DA34C` (leaf, no frame; called from the round driver `FUN_801D0748` at `0x801D15C8`/`0x801D1734`) copies char record `+0x76F` or `+0x77F` off `0x80084140 + (id-1)*0x414` (`lbu v0,0x76f(v1)` `0x801DA3F8`, `lbu v0,0x77f(v0)` `0x801DA4F8`) byte for byte into `actor[+0x1DF..+0x1EE]` (`sb v0,0x1df(v1)` at `0x801DA404` / `0x801DA454` / `0x801DA504`). It zero-fills the queue when the selected slot is empty (`sb zero,0x1df` at `0x801DA490`/`0x801DA540`/`0x801DA584`), or when the stage byte `DAT_8007BD04` is zero (`0x801DA378`). Live pad edits during the Arts gauge then change the same bytes in place.

The u16 pair `actor[+0x154]`/`[+0x156]` selects the slot (`sltu` at `0x801DA3A4`), and the two legs are asymmetric. The `[+0x156] < [+0x154]` leg prefers the first string and falls back to the second when its head byte is zero. The other leg reads only the second string and zero-fills on an empty head with no fallback (`beq` at `0x801DA4CC` lands on the `0x801DA51C` zero-fill, never on a `+0x76F` copy). Port: `legaia_engine_battle_vm::battle_action::preseed_action_queue`.

`FUN_801DA59C` writes the queue back after an arts action (category `+0x1DE == 3`, live actor), which is what the next preseed replays. It copies `actor[+0x1DF..+0x1EF]` into the char record's chain slot. The same `[+0x156] < [+0x154]` predicate picks `+0x76F` vs `+0x77F` (`sb` loops at `0x801DA638`/`0x801DA69C`), with no head-byte fallback, so one slot is overwritten. Port: `legaia_engine_battle_vm::battle_action::save_action_queue`.

Both slots are record-relative `+0x1A7` / `+0x1B7`: the character record base `0x80084708 + slot*0x414` sits `0x5C8` bytes into the live-state window these two address off, so `+0x76F - 0x5C8 = +0x1A7`. `legaia_save` exposes them as `CharacterRecord::auto_command_string` over an `AutoCommandBand` the gauge pair selects. `engine-core` drives both leaves: the write-back on the arts commit and the read at the Attack dispatch, where a replayed string is used in place of the no-input swing roll and an empty one falls back to that roll. See [save-record.md](../formats/save-record.md).

#### 2. Arrows to art constants

The builder's player path walks the queue and matches each token run against the character's art command table (token compare via `addiu v1,v1,-0xb` at `0x801EF3E8`: the queue's `0x0C..0x0F` arrows against the table's `0x01..0x04` direction bytes). On a full match it:

- writes the starter over the run's last arrow: `addiu v1,t3,0x18; sb v1,0x1df(v0)` at `0x801EF6F0`/`0x801EF6F8` (`t3` = `FUN_801EFBFC`'s verdict, `1` known → `0x19`, `2` newly learned → `0x1A`);
- opens the next slot with the shift-up loop `0x801EF708..0x801EF750`, shifting the 16-entry per-token side array at `0x801F6990` with it (`0x801EF730..0x801EF744`);
- writes the art constant there: `addiu v0,s3,0x10; sb v0,0x1df(v1)` at `0x801EF794`/`0x801EF7A0` (grid index + `0x10` → the `0x1B..` constant band).

The run's leading arrows stay in the queue. The walk is tail-first (`s8` from 15 down, `0x801EF848`) and restarts at `s8 + 1` after each match, so runs overlap: `↑↓↑` alone becomes `0F 0E 19 27`, and Tri-Somersault's whole input is seven arrows. Port, with the Super-input derivation: [`legaia_art::tokenize`](../../crates/art/src/tokenize.rs) (see [art-data.md](../formats/art-data.md#super-arts)).

#### Learning an art on use

An art the character does not know yet can be learned the first time it is performed. `FUN_801EFBFC` validates each accepted art against the character's learned list (`jal` at `0x801EF44C`; count at char record `+0x74D`, ids at `+0x74E..`). The builder then pays its AP (`lhu/subu/sh +0x170` at `0x801EF490..0x801EF49C`) and adds to the spent counter `+0x224` (`0x801EF4B4`).

The routine returns `1` when the art is already known and `0` when it is unknown and not learnable. When the id is absent and learnable, it makes an ascending-sorted insert into `+0x74E..` (shift loop `0x801EFD64..0x801EFDB0`, count increment `0x801EFE24`) and returns `2`. Two conditions make an art learnable:

- The id is above the per-character innate cap at `0x801F686C + char_id - 1` (`sltu` at `0x801EFD14`; the zero id passes the gate as an edge case). The innate caps are `[3, 5, 3]` on the USA disc, each character's Hyper block, so a Hyper Art's string is dropped until its book has taught it (`legaia_game_tables::move_power::innate_art_caps`, installed with the rest of PROT 0898 on scene entry).
- The learn gate opens: `actor[+0x266] == 0`, or a 1/512 roll (`FUN_80056798() & 0x1FF == 0` at `0x801EFCC4`), or the debug byte `DAT_8007BD0C == 'O'` (`0x801EFCD4`).

Port: `legaia_engine_battle_vm::battle_action::check_and_learn_art`. `engine-core`'s `TacticalArtsTracker` holds the `+0x74D` count and the `+0x74E..` ascending id list per character. The queue builder `World::build_arts_action_queue` calls `World::notify_art_used` once per accepted art and rewrites that art's starter to `0x1A` when the call has just learned it, at the same point as retail (`jal 0x801efbfc` at `0x801EF44C`, verdict `+ 0x18` at `0x801EF6F0`).

The tail-first order matters when the same art is entered twice. The last occurrence is the one the check sees unknown, so it gets the `0x1A`, and step 4's reorder moves that result to the art's first performance. The learn banner therefore shows once, on the first performance.

#### 3. Miracle replacement

When the slot's Miracle marker `ctx[+0x25F + slot]` is set (`lbu v0,0x25f(v0)` at `0x801EF4C8`), the builder overwrites the whole 16-byte queue from the character's Miracle replacement string. The loop at `0x801EF4E8..0x801EF524` copies from `0x801F64F4 + (char_id-1)*0x10` (`addiu a1,v0,0x64f4` at `0x801EF4EC`; `sb v0,0x1df(v1)` at `0x801EF518`), the three resident strings at `0x801F64F4/0x6504/0x6514`. It then sets `ctx[+0x28D + slot] = 1` and the shared trigger flag `0x801F696C = 1` (`0x801EF5A8`/`0x801EF5B4`).

#### 4. MSB clear and starter reorder

After the build loop the builder clears bit 7 of every byte in the 16-byte queue window (`0x801EF85C..0x801EF898`), which turns the Miracle row's leading `0x8C..0x8F` direction bytes back into `0x0C..0x0F`. It runs after the Miracle copy of step 3 and before the Super applier of step 5. The code uses a signed load and an add, not an AND: `lb v0,0x1df(a0)` / `lbu v1,0x1df(a0)` / `bgez v0, skip` / `addiu v0,v1,0x80` / `sb v0,0x1df(a0)`. Adding `0x80` to a byte that already has bit 7 set wraps it off, so the effect is `& 0x7F`.

A second pass at `0x801EF8A0..0x801EF968` moves the newly-learned starter to the first performance of an art that appears more than once. It walks the side array `0x801F6990` and, for each marked index `i > 0` whose queue byte is a `SpecialStarter` (`0x1A`), scans `j < i` and swaps `queue[j]` with `queue[i]` wherever `queue[j + 1] == queue[i + 1]`. The inner scan never exits early, so a queue with three same-art slots swaps twice and the last match decides what index `i` keeps. The outer bound is `0xF`, not `0x10` (`sltiu v0,v0,0xf` at `0x801EF960`), because index `i` always reads `queue[i + 1]`, and the inner loop loads both compared bytes again every iteration.

The marks come from the build loop, not from the Super applier, which runs later. Each accepted art writes `1` at the index its starter lands on (`li v0,0x1` / `sw v0,0x0(v1)` at `0x801EF788..0x801EF78C`), the array is zeroed at the builder's head (`0x801EED5C..0x801EED74`), and every insert shift moves a mark with its byte (`0x801EF69C..0x801EF6B0`, `0x801EF730..0x801EF744`).

Ports: `legaia_engine_battle_vm::battle_action::clear_queue_msb` and `reorder_marked_starters` over `build_starter_marks`, both run by `finish_action_queue` between the Miracle copy and the Super applier.

#### 5. Super replacement

At its end (`jal 0x801EF9E4` at `0x801EF9AC`) the builder calls **`FUN_801EF9E4`** (file `+0x211CC`; `see ghidra/scripts/funcs/overlay_battle_action_801ef9e4.txt`). It measures the queue (zero-terminator scan over `+0x1DF..` at `0x801EFA14..0x801EFA30`), then compares the `find` pattern of each of the character's five Super rows against the queue tail:

- **Find.** `0x801F6524 + row*13 + char*65` (`addiu t6,v0,0x6524` at `0x801EFA3C`; 13-byte `[len][bytes...]` entries), against `queue[len - find_len + j]` (the `subu v0,t4,a3` indexing at `0x801EFAC8`).
- **Replace.** On a full match it overwrites that tail from `0x801F65E8 + row*16 + char*80` (`addiu t8,v0,0x65e8` at `0x801EFA5C`; `sb a1,0x1df(v0)` at `0x801EFB7C`), marks the side array `0x801F6990[pos] = 4` for each written `0x1A` SpecialStarter (`0x801EFB84..0x801EFBA8`) and sets `0x801F696C = 1` (`0x801EFBD4`).

A byte-exact copy also needs these details:

- Rows are scanned in table order and the first full match is used (the match path exits the row loop by forcing the counter to 5), so at most one replace applies per builder call.
- The replace copy stops at the replace string's own terminator without re-terminating the queue. A replace longer than its find can therefore spill past byte 16 of the 19-byte stream.
- The applier is called unconditionally, including after a Miracle replacement. The Miracle row's tail matches no `find` row, so the two do not interact.

Port: `legaia_engine_battle_vm::battle_action::apply_super_tail_replace` (a test asserts equivalence with the structural `SuperMatcher` over the shipped tables).

#### Engine entry point

`engine-core` calls `legaia_engine_battle_vm::battle_action::resolve_action_queue` once per committed arts input. It runs steps 3, 4 and 5 in that order on a raw `ACTION_QUEUE_CAP`-wide byte window, so the live path uses the byte applier and not the structural `legaia_art` matchers. As in retail, the Super scan takes the first matching row in table order, even if a longer `find` also matches.

#### The Miracle marker

A character needs a bonded Ra-Seru to perform a Miracle or Hyper Art. The per-slot marker `ctx[+0x25F + slot]` has one writer in the corpus, the party battle-actor seeding routine `FUN_80053CB8` (`sb v1,0x25f(v0)` at `0x80054270`). It sets the marker when one equipment byte of the acting character's record is occupied: `+0x761` (record-relative `+0x199`) for every roster char id except `2`, and `+0x760` (`+0x198`) for id `2` (`beq v0,a3,0x80054228` with `a3 = 2` at `0x800541E4`).

That byte is the Ra-Seru slot. `crates/save/src/character.rs` records the per-character weapon index `_DAT_8007B42C` as `2, 3, 2`, so the gate reads in every case the other member of the pair, the slot the equip screen's row map never exposes. Real memory-card saves agree. The gate byte is small and per-character-banded (Vahn `1` early, `7`/`9` at the end; Noa `15`/`17`; Gala `23`/`25`) while the paired weapon byte carries the ordinary shop ids, and it reads zero for a member who has not bonded with a Ra-Seru yet.

Retail's Miracle gate has two halves, and the port runs both. The marker is `legaia_engine_battle_vm::battle_action::miracle_marker_armed`, read at queue-build time by `World::miracle_marker_armed_for` (the byte cannot change between battle entry and an arts commit). The second half is the builder's own combo compare against the ordinal-`0` art record, for which the engine keeps its whole-string match against the character's Miracle command table.

The builder routes every special record, ordinal `0` (Miracle) and ordinals `1..=3` (the three Hyper Arts), through the same `+0x25F` test at `0x801EF4C8`. With the marker clear that arm writes nothing (`bne t5,zero,0x801EF7B4` at `0x801EF6E0`), so a party member without a Ra-Seru who enters a Hyper or Miracle string gets an ordinary chain out of it.

### Hyper Arts

<a id="the-hyper-art-arm"></a>

A Hyper Art (ordinal `1..=3`) is the one match that replaces its whole run of arrows, when the Miracle marker is set (`0x801EF5BC..0x801EF6CC`):

- `0x1A` goes over the run's first arrow (`li v1,0x1a` at `0x801EF5C8`, `sb v1,0x1e0(v0)` at
  `0x801EF5D0`, `a0 = pos - len`), whatever `FUN_801EFBFC` answered;
- the art's constant follows it (`addiu v0,s3,0x10` at `0x801EF63C`). A record whose `+0x0B` is
  non-zero instead writes one constant per non-zero byte of `+0x0A..+0x0D`, `s3 + 0x11 + i`
  (`0x801EF5D4..0x801EF628`), and steps `s3` past them;
- the queue after the run moves down behind the constants, side-array marks with it
  (`0x801EF648..0x801EF6C4`). The bytes the move vacates keep what they held, and no mark is
  written for the starter.

Gala's Lightning Storm (`R R U L`) reads `1A 1D` (`koru_pre_*`: Gala's committed queue at the
Done band). The walk then restarts at `start + 1`, as after a normal match.

Ordinals count record groups, not records. The ordinal `0x40(sp)` is zeroed per start position (`0x801EF300`) and incremented once per record group (`0x801EF838`), while `s3` steps past the group: each non-zero `+0x0B..+0x0D` read along the chain moves it one record on, and a chain found skips one more (`0x801EF7C8..0x801EF828`).

Only Noa's bank carries a chain (record `0x1C`, `+0x0A..+0x0B = 04 05`: Hurricane Kick plays records `0x1D` and `0x1E`, queue `1A 1D 1E`). Her ordinals `2` and `3` are therefore records `0x1F` and `0x20`, Vulture Blade and Frost Breath, which the walkthroughs list as Hyper Arts at the special arm's `10` AP per arrow (`li t4,0xa` at `0x801EF32C`; `6` per arrow for a normal art, `0xB` for the Miracle).

Port: `legaia_art::tokenize_bank` (both arms over the whole bank), driven by `World::build_arts_action_queue` with the slot's marker. The walk's side array is passed to the finish (`finish_action_queue_with_marks`) instead of being reconstructed from the window, and each collapsed Hyper Art takes the learn check on its own record. The bank's chain bytes reach the engine through `ArtAnimRecord::chain_sources` and `ArtRecord::anim_extra`.

The consuming side is the same as for other arts: the strike loop reads `actor[+0x1DF + +0x15]`, and the round driver's queue clear runs the `sb zero,0x1df(v0)` loop at `0x801D89D8` inside `FUN_801D88CC` (called from `FUN_801D0748` at `0x801D0E84`/`0x801D0ED0`). `FUN_801EED1C`'s non-player heads (the Tetsu-tutorial forced chain `0E 0F 0E 0F` at `0x801EEDE0..0x801EEE04`, the no-directional-input arm below) share the same emission sites.

### Attack queue without directional input

<a id="the-no-directional-input-attack-queue"></a>

An Attack with no directional input gets a queue of random swings, and `FUN_801EED1C` has one arm that writes it. The arm is taken for the character seated as roster id 4, the AI-driven guest: its head tests `(&DAT_8007BD10)[slot] == 4` at `0x801EEE40..0x801EEE48`, and the `!= 4` fall-through is the ordinary player path that normalizes recorded arrows. `DAT_8007BD10` is the slot -> roster character id table. Three routines index the character records with it as `0x80084140 + (byte - 1)*0x414` (`0x801EF344..0x801EF360` here, `0x80053CEC..0x80053D10` in the actor seeding, and `0x801E39CC..0x801E39F8` in the strike loop).

Every store in the arm's body is a queue store:

```text
801eef0c  jal   0x80056798        ; rand()
801eef18  beq   v0,zero,801ef030  ; (rand & 1) == 0 -> actor[+0x1DE] = 0, no action
801eef28  sb    v0,0x1de(v1)      ; else category 3 = Attack
801eef2c  jal   0x80056798        ; rand()
801eef3c  lbu   v1,0x1(v1)        ; ctx[+0x01] = seated monster count
801eef6c  mfhi  v1                ;   rand % count
801eef78  sb    v1,0x1dd(v0)      ; target = 3 + that, re-rolled while +0x14C == 0
801eefb0  addiu v1,v1,-0x6cb8     ; 0x801C9348, the monster record-pointer table
801eefc8  lbu   v1,0x1e(v0)       ; target record +0x1E
801eefd0  beq   v1,v0,801ef028    ;   == 2 -> single low swing
801eefd4  _li   v0,0xe
801ef02c  _sb   v0,0x1df(a0)      ;            queue[0] = 0x0E
801eefd8  jal   0x80056798        ; else rand()
801eeff8  addiu v0,v0,0xc         ;   0x0C + (rand % 2)
801ef000  _sb   v0,0x1df(v1)      ;            queue[0] = 0x0C | 0x0D
801eeffc  jal   0x80056798        ; rand()
801ef01c  addiu v0,v0,0xc         ;   0x0C + (rand % 2)
801ef024  _sb   v0,0x1e0(v1)      ;            queue[1] = 0x0C | 0x0D
```

The result is two arm swings against an ordinary target, each independently rolled Left (`0x0C`) or Right (`0x0D`), or one low swing (`0x0E`) against a target whose record `+0x1E` reads `2`. The `% 2` is retail's signed-safe `v0 - (v0/2)*2` idiom at `0x801EEFE0..0x801EEFF0`. No terminator is written: the window is already zeroed by the round-boundary clear, and `0x00` is what the attack band stops on.

Record byte `+0x1E` is the target's height class. It sits between the element byte `+0x1D` and the size class `+0x1F`, and is parsed as `legaia_actor_formats::monster_archive::MonsterRecord::swing_class`. Across the 186 decodable records of the archive it reads `0` for 127, `1` for one, `2` for 52 and `3` for six, so both arms occur in normal play. A class-`2` target connects only with power bytes in `0x01..=0x10` and a class-`3` target only with `0x11..=0x15`. The disassembly confirms these effects; the name "height class" is a reading of them.

Two kernels read the byte, both record-direct through `0x801C9348` and never off the actor: this arm, and the damage kernel. The damage kernel reads it in its head, where a party hit whose power byte is of the wrong class misses (`0x801EC488..0x801EC554`, [battle-formulas.md](battle-formulas.md#the-limb-vs-height-miss)), and in its apply-mode look-ahead (§3, `0x801EE080`), which tests the hits still to come.

**Port.** `legaia_engine_battle_vm::battle_action::basic_attack_queue`, byte-for-byte including the two-draws / no-draws RNG split. `engine-core`'s `World::seed_basic_attack_queue` calls it from both party paths: the command menu's Attack confirm (and its no-valid-target fallback) and the auto / confused party turn `arm_party_physical`. The engine's Attack command resolves a target and carries no direction input, so this is the retail kernel that applies.

The `+0x1E` class reaches it through `World::attack_swing_class_of` (the seated monster id resolved through `MonsterDef::swing_class`), so a class-`2` disc target takes the single low swing. A party target, an empty slot or a synthetic catalog reads `0` and takes the two-arm-swing shape, as in retail for every target that is not class `2`.

#### Strikes per staged swing

<a id="one-strike-per-staged-swing"></a>

The port applies one strike per swing byte the chain stages, because `FUN_801EC3E4` resolves one hit per **committed arms command** (SCUS calls it at `0x800478A0`). A strike is keyed on the staged byte being a direction swing (`0x0C..=0x0F`), and the byte also picks the defence half and the command power scalar for its own strike.

The stream has to be seeded before the band starts. With `actor[+0x1DF..]` empty, state `0x1E` would read the `0x00` terminator on byte 0 and drop to recovery on the first frame: nothing staged into `+0x1DA`, no swing clip committed, no effect script installed, and no move-power record for the weapon-trail streak (its key is the stream's first byte, read at `engine-core`'s `step_actor_effect_script`). The live loop's edge-triggered `apply_basic_attack` runs only when the chain consumed zero bytes, which is the monster band, whose swing count is the AGL budget (`FUN_801E9FD4`) rather than a queue.

**Art strikes.** When the active actor's `chosen_art` is set and `art_record` returns a record, `attack_chain` (state `0x1A`) calls a second host hook `apply_art_strike(ArtStrikeInfo)` alongside `apply_damage`. `ArtStrikeInfo` carries the strike-indexed power byte, dmg_timing, hit cue, and the art's flat status effect. Engines drive HP deduction, status application, sound-effect scheduling and visual hit-cue dispatch off this struct. Tests feed synthetic `ArtRecord` instances and assert the per-strike `(power, timing, effect, cue)` resolution, not `apply_damage`'s older `(icon, page, target, slot)` parameters.

The translator at `crates/engine-battle/src/art_strike.rs` (`apply_art_strike(attack, defense, info) -> ArtStrikeOutcome`) folds an `ArtStrikeInfo` into an HP delta, a status flag and scheduled SFX cues, using the `art_strike_damage` formula in `legaia_engine_battle_vm::battle_formulas`. The world's `BattleActionHost::apply_art_strike` impl resolves the per-slot weapon attack from `World::battle.attack` and the right defense (UDF or LDF, picked from `World::battle.defense_split`) before calling it, then emits a `BattleEvent::ApplyArtStrike` with the resolved `ArtStrikeOutcome`. Engines apply each strike's `damage` / `enemy_effect` / `cues` through their own HP, status and SFX code.

`World::fold_battle_event` folds the `ApplyArtStrike` outcome. HP and status go into the target, and the outcome's sound cues (`cue.is_sound()`, the `HitCue::kind` SfxBank ids, distinct from the move-power `+0x0d` `FUN_8004fcc8` namespace) go into a per-frame `BattleSfxCue` queue that the host drains via `World::drain_battle_sfx_cues`, as `drain_battle_hit_fx` does for hit effects. The host plays each through `SfxBank::play_one_shot` at the cue's `timing_frames` delay. The SFX bank is decoded from the user's executable at boot and the cues key on through the per-scene VAB (see [`battle.md`](battle-round-loop.md#sfx-bank--scheduler)).

### Miracle and Super Arts in the Arts submenu

<a id="miracle--super-in-the-live-player-driven-arts-submenu"></a>

Both triggers work on a flat directional command string with no connector bytes. The live path produces that string two ways. The retail per-press [Arts command input](battle-round-loop.md#arts-command-input) passes `World::build_arts_action_queue` the buffer the player typed. The legacy saved-chain list (`legaia_engine_battle::battle_arts`, behind `WorldToggles::arts_saved_list`) passes the same builder a stored `legaia_save::SavedChainRecord`'s directional string (`ArtRow::sequence`). Below, "the chain" is whichever string reached the matcher.

**Miracle Arts** trigger on an exact match of the directional string (`MiracleMatcher::find`). `battle_arts::miracle_for_chain` recognises a saved chain whose command string equals the caster's Miracle Art and flags the menu row (`ArtRow::miracle = Some(name)`). `World::build_battle_arts_rows` then resolves the row's per-strike profile from the Miracle's finisher-replacement queue via `resolve_action_queue`. Each art constant in the replacement contributes its staged [`ArtRecord`](../formats/art-data.md) power bytes and status effect, or one tier-0 (`x12`) synthetic strike when that art's record isn't loaded, the same fallback as the no-disc-data path. The native `play-window` HUD shows the Miracle name on the row.

**Super Arts** trigger when the player chains several named arts ending on a known combination. `SuperMatcher`'s `find` patterns match the tail of a queue with the interleaved shape `Starter Art <dir> Starter Art <dir> Starter Art`. Vahn's Tri-Somersault, for example, has `find` = `19 27 0F 19 1F 0E 19 27` = `Starter Somersault Up Starter Cyclone Down Starter Somersault` ([art-data.md](../formats/art-data.md#super-arts) § Super Arts). The live submenu reaches that match in two steps:

1. **Recognize the named arts.** `legaia_art::recognize_art_sequence` tokenizes a saved chain's flat directional `Command` string into the ordered named arts it performs, identifying each by its own `ArtRecord::commands` (greedy longest-match). `battle_arts::super_for_chain` runs this over the caster's loaded art catalog.
2. **Match the tail of that ordering.** `SuperMatcher::trigger_by_art_sequence` compares it against each Super's `SuperArt::art_sequence()`, the `find` pattern projected to its art constants only (`[0x27, 0x1F, 0x27]` for Tri-Somersault), without the `0x19` starters and the connector directions. A match flags the menu row (`ArtRow::super_art = Some(name)`), and `World::build_battle_arts_rows` resolves the per-strike profile from `SuperArt::replace` through the same `art_actions_strike_profile` helper the Miracle path uses. The `play-window` HUD shows the Super name on the row. Super is checked after Miracle, in retail's order.

The match ignores connectors because a saved chain carries none. The connector direction after each art depends on the combination: Vahn's `0x27` is followed by `0F` in Tri-Somersault but `0E` in Power Slash. It is left over from the physical input, not typed between arts. The retail tokenizer keeps a matched art's leading arrows and lets arts overlap, so the connector is whatever arrow the previous match left standing (`legaia_art::tokenize`; see [art-data.md](../formats/art-data.md#super-arts)). The byte-exact queue is derivable from the input, and every Super's input from its pattern.

#### Evidence for the Super and Miracle strings

The queue location and all the trigger strings are confirmed by capture. The queue is the per-actor action-parameter byte stream at `actor[+0x1DF..+0x1F2]`; `ctx[+0x274]` is the turn-order active-actor index written by `recompute_battle_order` (`FUN_801DABA4`: `lbu v0,0x11(v1); sb v0,0x274`). Direction and connector bytes encode as `0x0C/0x0D/0x0E/0x0F` = Left/Right/Down/Up, and `0x1A` = `SpecialStarter`.

- A Noa Miracle Art capture read that stream, and it matched the engine's modeled replacement string byte-exact (probe `autorun_super_art_action_queue.lua`; runbook [`super-art-queue-capture.md`](../tooling/super-art-queue-capture.md)).
- A Vahn **Tri-Somersault** capture confirmed the Super path. Its resident queue tail `19 27 0F 19 1F 0E 1A 2B 2B 2B` is byte-identical to `super_art.rs`'s `Tri-Somersault` `replace`, which validates the combo-specific connectors (`0x27 → 0F`, `0x1F → 0E`) and the finisher tail. The dequeue site is pc `0x801D89D8`.

The battle overlay keeps the whole trigger table resident. Read out of live battle RAM (static-recomp endgame battle state, scene `jou ene`, mode `0x15`) it is:

- `0x801F64F4` / `0x801F6504` / `0x801F6514`: the three Miracle-Art replacement strings ([art-data.md](../formats/art-data.md#miracle-arts)'s pinned trigger-entry VAs), leading `0x8C/0x8D/0x8E/0x8F` masked-direction bytes intact, byte-exact against `miracle.rs`;
- `0x801F6524`: the 15 Super `find` entries, fixed 13-byte stride (`[len u8][bytes][zero pad]`), in `super_art.rs` table order (Vahn ×5, Noa ×5, Gala ×5);
- `0x801F65E8`: the 15 Super `replace` strings, 16-byte stride, zero-padded, word-aligned, same order.

Every resident string is byte-identical to `super_art.rs`'s modeled `find` / `replace` fields. Every resident replace preserves its find minus the final `[19, art]` pair, then appends `[1A, finisher…]`; `super_art.rs`'s `replace_preserves_find_prefix_and_finisher_tail` test locks this.

The runtime effect on the queue is live-executed for all 15 too, by the Noa Miracle and Vahn Tri-Somersault captures above plus a per-Super applier-injection sweep (probe `autorun_super_art_queue_inject.lua`). Each post-`FUN_801EF9E4` queue at `actor[+0x1DF]` is byte-identical to `super_art.rs`'s `replace`. It can be checked again via the `super_queue_replace_*` library states + `crates/parity/tests/super_art_queue_replace.rs` (see [`super-art-queue-capture.md`](../tooling/super-art-queue-capture.md#result---all-15-supers-live-executed-injection-probe)).

The modeled tables feed the live path through `miracle_row_for` / `super_rows_for`, which project them into the resident row shapes. The queue arithmetic itself is the byte applier's, not `SuperMatcher`'s (see [the retail queue-builder](#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4)).

## Port

### Port behaviour

<a id="what-the-port-does"></a>

The port has the same three parts as retail, called from the same points:

- **Queue.** It is byte-exact with retail. `World::build_arts_action_queue` tokenizes the
  entered arrows (§1), runs the learn-on-use verdict per accepted art and the
  Miracle / MSB-clear / Super finish, and `arm_battle_art_action` copies the
  window verbatim into the actor's action-parameter stream under category `3`.
  A saved-chain row goes from its directional string through the same
  builder, so there is one arts path.
- **Strike loop.** `attack_chain` (`engine-vm`,
  `battle_action/attack.rs`) stages one byte per clip behind the `+0x1DC`
  bit-1 latch, tests the terminator at the new cursor, and never changes HP.
  `attack_recovery` waits for the last clip's commit, stages idle over it and
  parks the cursor at `0xFF` (`STRIKE_CURSOR_PARKED`).
- **Damage.** The animation tick applies it. `World::tick_battle_hit_events`
  (`world/battle/loop_driver/hits.rs`) corresponds to the per-frame
  `FUN_801EC3E4` call.

For every actor whose committed clip is in flight, `tick_battle_hit_events`:

1. runs the kernel's head guard chain against the playing clip's own head bytes (`MonsterAnimPlayer::hit_source`): `legaia_engine_battle_vm::battle_action::hit_event_admits`, i.e. `ctx[7] != 0x5A`, `entry[0]` in `0x0C..=0x1F`, `+0x1F4 < 4`, `entry[0x10 + idx] != 0`, `frame + 1 >= entry[0x10 + idx]`;
2. resolves an admitted hit with the entry's power byte at that index (`land_melee_hit`: the weapon fold, the melee roll, the accumulate into the target's combo word `+0x0` and its HP bar) and increments `+0x1F4`;
3. subtracts the accumulated total from live HP once, on the hit that is its clip's last listed beat while the cursor is parked (`apply_combo_total`, retail's `0x801EE9A4..0x801EEA78` arm);
4. runs the tick's event-path commit (`event_commit_due`: `entry[0x10] + 2 < frame` with `entry[+0x76] == 0`), which chains one swing into the next mid-clip.

Each resolved hit is surfaced as a `BattleHitEvent` (`engine-battle::battle_events`) carrying its index, power byte, damage and running total for the impact-FX and HIT / TOTAL layers.

A direction swing's entry carries its own power byte at `+0x00` (Vahn's high swing reads `0x18`, his low swing `0x1D`) and one beat, so a swing is one hit, resolved from the clip. An art record's embedded entry carries up to four. The art record is consulted only for what the entry does not carry, the status effect and the per-hit sound cue. The art is identified from the latched staged id (`staged_art_constant`), party slots only, so a monster's `0x1B+` clip indices never read as art constants.

Two fallbacks keep clip-less hosts and the synthetic catalog playable, both noted in the code. A staged byte whose clip has no entry head resolves its hits at stage time (`resolve_zero_length_clip_hits`). A monster whose catalog carries no attack entries keeps the AGL-budget immediate swings (`apply_basic_attack`, still accumulate-then-apply). Neither is reachable with disc data, where every entry carries its head.

All three apply modes of §3 are wired. `World::hit_apply_mode` runs the look-ahead and the mode decision on every admitted hit (`legaia_engine_battle_vm::battle_action::remaining_hit_class_bits` + `apply_mode`), and `resolve_hit_event` routes on the result: `APPLY_MODE_EARLY` lands the total on this hit, `APPLY_MODE_CARRY` lands nothing, and anything else keeps the ordinary test. The loop-window reset of `+0x1F4` is `MonsterAnimPlayer::take_loop_rewound`, read by `tick_battle_hit_events` under the same party / slot `0x11` / latched `>= 0x2B` gate.

The class byte that the early arm needs is `legaia_actor_formats::monster_archive::MonsterRecord::swing_class` (record `+0x1E`), projected into the catalog as `MonsterDef::swing_class`, which also fills the no-input attack queue's class input (`World::attack_swing_class_of`). A synthetic catalog leaves it `0`, the class that every swing can hit, so a disc-free session never takes the early arm.

The `ctx[+0x16]` pair counter that the carry arm reads is also the Low command's AP-cost byte. The arts-entry gauge build writes it at `0x801D3B3C` on every manual command entry, and only the state `0x19` exit clears it (`0x801E35B4`). Inside the action state machine it is written by the strike loop's Attack x2 refill and by the stage site's per-stage increment, both described in §2.

**Art records.** The records retail's inner loop walks are the character's art-animation bank records (`record[0] +0x58`, [battle-data-pack.md](../formats/battle-data-pack.md#art-animation-bank-record0-0x58)). Record `k` is constant `0x10 + k`, and its `+0x00` combo is the arrow string compared against the queue (`0x801EF3BC..0x801EF3EC`). Both hosts install those records at battle entry, next to the bank's clips (`World::install_art_bank_records`), so the live arts input matches the disc's arts.

Two kinds of record never rewrite the queue and are left out of the port's catalog:

- The Miracle Art and the three Hyper Arts (ordinals `0..=3`, constants `0x1B..0x1E`) take the loop's other arm (`sltiu a1,a0,0x4` at `0x801EF330`), which writes nothing while the slot's `+0x25F` marker is clear.
- A fully matched one-arrow combo takes the `s1 == 1` exit (`0x801EF420..0x801EF434`) with no rewrite. On the disc that is the Miracle finisher's record, and admitting it would take an arrow from every art that contains one.

Two differences from retail remain:

- **Art clips without events** cause no damage through the driver. The Miracle
  entry (Vahn's Craze, `0x1B`: 50 frames, `+0x10..+0x13 = 0`) has no hit
  events, so its damage path (the effect script or a chained clip) is
  unpinned. The typed path never reaches it (above); the Miracle replacement
  does.
- **Starter rate.** The `0x1A` SpecialStarter sets `ctx[+0x243]` through its solo
  byte, and the art-constant commit arm halves every actor's `+0x21D` while it is
  set (`0x8004BB78..0x8004BBB0`). The SM clears it at `0x38` and `0x50`
  (`0x801E4E94`, `0x801E5234`) and sets it itself at `0x3C`. The port mirrors the
  arm through `gauge_rearm_latch` and the Done clear; the two SM writes are not
  modelled.

### Spirit / Run in the live command menu

The player-driven command menu (`legaia_engine_battle_menus::battle_input::BattleCommand`) carries all six commands: Attack (target cursor and physical strike), Arts / Magic / Item (which open host submenus), **Spirit** and **Run**.

Spirit resolves without a target. The turn runs the Spirit band `0x46..0x48` and the Done band, where the caster's AP gauge `+0x170` gains 32 ([the gauge's writers](battle-formulas.md#battle-ap-gauge)). The live loop also adds `5` to the turn's arts command budget (`ApGauge::charge_spirit`). That budget is the port's approximation of the AGL-based command pool, and the `5` is a port constant with no retail counterpart ([arts command gauge](arts-command-gauge.md)). The loop then raises a per-slot guard stance that lasts until that actor's next turn starts. The stance models the retail pending-action byte `+0x1DE == 4` that the damage finisher's guard-halve stage reads (`DamageFinish::defender_guarding`, `over >>= 1`).

Run starts the ported run band (`Begin` -> category 5 -> `RunBegin`/`RunWait`/`RunEscape`) with the roll outcome staged on `absorbed_seru`. A success ends the battle as `Escaped` (no loot, downed members raised to 1 HP), and a failure uses up the turn through the Done band. The probability is the retail [`FUN_801E791C` roll](battle-action-helpers.md#the-escape-roll-fun_801e791c), party against enemy speed and missing-HP scores plus the two Chicken accessory bits, ported as `battle_formulas::escape_roll` and rolled by `World::roll_battle_escape`.

## Action validator (`FUN_8003FB10`)

The menu and battle UI call this 18-arm gate (`0x00..=0x0D` plus `0x80..=0x83`) against a candidate slot before committing the player's action. The outer `param_1` arm selects the validation rule (jump table at `0x80014D70`, bound `< 0x84`; unhandled slots return invalid), and arm 6 takes a sub-case `param_2` through a second 7-entry table at `0x80014F80`.

The rules read HP / MP / status / stat caps from the active record. The setup loop caches per-slot `(hp, hp_max, mp, mp_max)` pointer quads from the battle-actor table `DAT_801C9370` (`+0x14C/+0x14E/+0x150/+0x152`, 7 slots) when `_DAT_8007B83C == 0x15`, else from the character records `0x80084708 + slot*0x414` (`+0x106/+0x104/+0x10A/+0x108`, 3 slots). The routine writes a per-slot validity bit at `gp + 0x9A8`. Source: `ghidra/scripts/funcs/8003fb10.txt`.

The whole routine is ported as `legaia_engine_battle_vm::battle_action::validate_action` over the `ActionValidatorHost` trait, with the `gp + 0x9A8` byte modelled as an explicit `validity_bits` parameter. The target-relevance arms are also implemented where they are consumed: liveness and kind gating in `legaia-engine-core`'s `target_picker`, item-benefit arms in `inventory_use::effect_benefits_target`. The arms are:

| arm | meaning |
|---|---|
| `0x00` | Alive AND `hp < hp_max` (heal target). |
| `0x01` | Walk party - set bit per slot that's alive-and-not-full. |
| `0x02` | Alive AND `mp < mp_max` (restore-MP target). |
| `0x03` | Status-flag presence. Battle: `actor[+0x16E] != 0`, returned **without touching the validity byte**; field: record `+0x12E != 0` with the usual clear-then-set bit write. |
| `0x04` | Dead target (Revive item validator). |
| `0x05` | Alive (any-action target). |
| `0x06` | Stat-cap walker - alive slot AND sub-case-picked effective record stat(s) still below cap (strict `<`; character records regardless of mode): 0 = HP max (`+0x104` < 9999), 1 = ATK (`+0x112` < 999), 2 = UDF/LDF pair (`+0x114`/`+0x116` < 999), 3 = SPD (`+0x118` < 999), 4 = INT (`+0x11A` < 999), 5 = MP max (`+0x108` < 999), 6 = all of those plus AGL (`+0x110` < `0x118`). Sub-case ≥ 7 is invalid. |
| `0x07` | Alive (synonym of arm 5; separate code path with no upper bound). |
| `0x08` | Alive AND `(status & 3) != 0` ("can apply paralysis / sleep"). Battle branch skips the validity-byte write; the field branch reads the record status word **signed** and tests `& 0xFFFF0003`, so a status word with bit 15 set validates even with bits 0-1 clear (sign-extension quirk, kept by the port). |
| `0x09` / `0x0A` | Always valid; force the bitmask to the literal `0x07`. |
| `0x0B` / `0x0C` / `0x0D` | Per-slot exact match; only valid when `slot == arm - 0x0B`. |
| `0x80` | Out-of-battle; story flag `0x100000` clear AND system flag 5 clear. |
| `0x81` | Out-of-battle; story flag `0x200000` clear AND system flag 6 clear. |
| `0x82` | Out-of-battle; calls the external item-count validator (`FUN_80046898`). |
| `0x83` | Always valid. |

**Validity byte.** The arms write `gp + 0x9A8` in different ways. Most clear their slot's bit before testing and set it on success. Arm `0x01` zeroes the whole byte before its walk, arms `0x09`/`0x0A` force the byte to `7`, and `0x0B..=0x0D` overwrite it with the matched slot's mask. The battle branches of `0x03`/`0x08` and all of `0x80..=0x83` never write it. `validate_action` follows the same rules via its `validity_bits` parameter; the consuming menu paths (`target_picker` for battle-target cursors, `inventory_use` for item-menu greying) also surface the signal where it is read.

**Callees.** The dump's only real callees are the system-flag test `FUN_8003CE64` (arms `0x80`/`0x81`, flags 5/6 in the `DAT_80085758` bank, alongside `_DAT_1F800394` bits `0x100000`/`0x200000`) and the arm-`0x82` gate `FUN_80046898`. The gate is a 3-instruction leaf returning `*(int *)(gp + 0x2E8) < 0xE0` (signed compare; `see ghidra/scripts/funcs/80046898.txt`), ported as `battle_action::item_count_gate` over `ActionValidatorHost::inventory_count`. The validator does not call the ability bit-test `FUN_800431D0`.

### Incense window (arm `0x82`)

Arm `0x82` tests whether another Incense may be used. `gp + 0x2E8` is `_DAT_8007B600`, the **Incense window**, and another Incense is allowed once it is below `0xE0`. `gp` is `0x8007B318` (`80026ca8` `lui gp,0x8008` + `80026cac` `addiu gp,gp,-0x4ce8`, cross-checked against the camera pitch at `gp+0x478` = `_DAT_8007B790` and the tile-board install pointer at `gp+0x138` = `_DAT_8007B450`).

The compare is not an inventory-room test against a 224-slot cap, although the symbol names `item_count_gate` / `inventory_count` still suggest that. The word is in the `0x8007Bxxx` scratch band, not the `0x80084xxx` save-state window that holds an inventory length.

Its one writer, `FUN_80046870` (`incense_window::top_up_cooldown`), is the whole of the applier's selector-`0x82` arm (class `0x82` is Incense, item `0x8A`). It adds `0x40`, capped at `0x100`. Two overlay sites reach the word by absolute address and count it in field **walk-regen ticks**, not frames:

- The walk tick `FUN_801D0B90` (PROT 0897, `0x801D0CD4..0x801D0CE8`) decrements it once per running tick and, on the transition to zero, raises a "wore off" event in the field (`_DAT_8007B450 = 0x801F2278`).
- The region encounter roll `FUN_801D9E1C` skips its whole roll while it is non-zero (`0x801DA174`).

An Incense therefore stops encounters for its whole window. A host should return `0` ("no window outstanding") from `inventory_count`, not an inventory length.
