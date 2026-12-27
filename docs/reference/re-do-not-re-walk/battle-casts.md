# Do not re-walk: Battle / arts / level-up - casts, summons and the slot-B band

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers the cast and summon modules: their code, spawns, damage and captures. These
modules are the overlays that load at `0x801F69D8` ("slot B"), one per spell or special attack;
the page calls the whole group the slot-B band. An *arm* is one case of a jump table, usually one
phase of a module's animation. A *seat* is a slot of the battle actor table.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [The dome victory caption](#the-dome-victory-caption)
- [The cast-module blocker](#the-cast-module-blocker)
- [A shared library tail in the slot-B modules](#a-shared-library-tail-in-the-slot-b-modules)
- [Four readings of the slot-B band](#four-readings-of-the-slot-b-band)
- [Summon draws per frame](#summon-draws-per-frame)
- [Iota's dark frame](#iotas-dark-frame)
- [Thunder Storm's bright centre](#thunder-storms-bright-centre)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| Two frames of Genocidal Cannon last longer than their frame step and need another rule than Eye Beam's | falsified (one rule; the camera counter was the port's) | Plausible: marking the two frames with `over=n` lowered the film's score to `.988`, while Eye Beam's marks left its picture unchanged. The marks were right. The first long frame runs at step `1`, and the port advanced the camera counter `ctx[+0x6DA]` on each vsync of that frame. It was then two units ahead of retail for the rest of the cast. With one step per frame the marked film scores `1.0000` ([the frames](../../subsystems/battle-stage-camera/frame-cost-summon-films.md#frames-that-outlast-their-step)). |
| Zenoir's Fire Claw damage roll diverges from retail's inside state `0x2B`, between the start of the state and the hit | falsified (the replay was seeded with the state's last random word, and the stream diverges because of the frame step) | Plausible: with `--rand-at 0x2B:0` the burst reads `97` against retail's `91`. Before **every** tick of the state, the option sets the random stream to the word retail had on the state's **last** vsync, so the hit draws from a later word. With retail's word for the hit pass (`LEGAIA_CAST_RAND_SEED=43:0:3776143791`), or played on `--retail-steps` from the start of the cast, the engine gets `91` and ends the pass on retail's word. Without a seed, the engine runs `0x2B` at step `3` where retail runs it at step `2`. |
| Ozma's arms 7..9 draw an orb dark where the port draws it orange, so the port has the orb's blend mode or CLUT wrong | falsified (a blink phase) | Plausible: the same disc shape is in the same place, in another colour. In the RAM of a retail recording the orb is the opaque `POLY_GT4` `0x3C`, CLUT `0x76C2`, page `0x0006`, and the port's packet has the same three values. The colour word `0x48000000` of record `0x801F9F2C` fades toward black, and its level steps through `4096`, `0`, `1364`, `2728`, `4092`, `4096`, one value per frame on both sides. A dark disc is an orb at level `4096`. The positions of the orbs and of the additive glows (`0x801F9E28`, page `0x0026`) come from `rand()` ([cast-module.md](../../subsystems/cast-module.md)). |
| A full-party fight's summon flash-in opens about five vsyncs late in the port because retail spawns it earlier | falsified (spawn and delay match) | Plausible: the Zenoir and Gimard films from `battle_kor_spoon_strike` lag in state `0x34`, and the films with Vahn alone do not. In both fights retail's fade actor appears on entry with delay `0x14`. `FUN_80020c14` counts the delay down by the frame step (`lbu 0x393` at `0x80020C34`), and it ends 20 vsyncs after entry (`17` at vsync `966` to `-1` at `986` in `kor`, `18` at `373` to `0` at `393` solo). The port does the same. The remaining difference is the film's display lag on fade frames: the `kor` `0x34` segment reads `.802` under `--retail-lag 0` and `.437` without it ([cast-sequence oracle](../../tooling/cast-sequence-oracle.md)). |
| `0x801F696C`'s `0x801F0518` store belongs to `FUN_801F0450`'s auto-combo tail | falsified (it is at the start of the auto-fill branch) | Plausible: the routine assembles the auto-combo, so an unexplained store near its end looks like part of the last step. The store is the first instruction after the `+0x16E & 0x404` check that skips the actor (`bnez` at `0x801F0508`), so it runs for every party slot that takes the auto-fill branch. The code that inserts arts starts at `0x801F0B4C` ([`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274)). |
| `0x801F696C`'s Miracle writer is at `0x801EF5A8` | falsified (the store is `0x801EF5B8`) | Plausible: the `li v0,1` pair of the Miracle branch is there. `0x801EF5A8` is `sb v0,0x28d(v1)`. The flag's store, `sw v0,0x696c(v1)`, is in the delay slot of the `j` at `0x801EF5B4`. The flag is cleared at `0x801EED88`, and its one reader is at `0x801E3840`. |
| The countdown of every cast arm decreases by the `scratch[0x37D] * scratch[0x393]` product | falsified (the multiplier is per arm) | Plausible: one arm does use that product, and a second arm that agrees makes it look like a rule for all modules. Each arm uses its own multiple of the frame byte at `0x1F800393`: the product, twice the byte, or the byte alone. Arms that were measured as "constant 4" and "constant 8" are `1x` and `2x` a byte that read 4 at the time. A single fight cannot tell a constant from a multiple. |
| PROT 0950's arm 6 waits for a frame count like its siblings | falsified (it has no such test; it ends when the countdown runs out) | Plausible: twelve neighbouring arms wait for a frame count, and a run that stops two ticks early looks like such a test succeeding. This arm tests nothing and lets the countdown run out. The real fault is in another arm of the image, which reads the actor table past the entries that a one-monster fight fills. |
| PROT 0905 (Vera) leaves the HP restore to the heal code shared by the cast modules | falsified (it also writes HP directly) | Plausible: every other healing module uses the shared heal code. Vera stores the restored HP in its own tick, so running both applies the heal twice per frame. In a port where only Vera's tick writes HP, `amount = 0` in the shared code is correct. |
| PROT 0952 seems to have no spawn record because its spawn sites load `$a2` from a saved register | falsified (the sites are not 0952's) | Plausible: a pointer in a saved register does defeat the `lui`/`addiu` recovery, and a parser that misses a record prints the same thing as a module that has none. Both sites are in 0952's **inherited tail** (bytes left over from another image), and their pairs resolve to `0x801F8348` / `0x801F836C`. These are two of PROT 0951's records, past the end of 0952's own image. 0952 has no records. |
| The slot-B spawn record's `+0x02` is a flags word | falsified (`reserved`) | Plausible: a halfword next to a selector in a record header is often a flags word. It is zero in all 1027 records of the slot-B modules, and nothing on the disc reads it. |
| A cast is an AP spend, so the dome pennant's AP budget pays for one | falsified (a cast costs MP) | Plausible: every other dome command costs AP, and the width of the pennant is linear in AP cost. The cast path `0x801D1408..0x801D1528` writes `+0x1DF[0]`, `+0x1DE = 2`, `+0x1E7 = 9` and phase `0x46`, and does not touch any AP field. The cost is the spell table's `+3` byte, discounted by the record's `+0xF4` bits. |
| A slot-B tick body that loops over the whole actor row always clamps damage so that it cannot kill, and only `0x801F85A8` / `0x801F8D64` loop over a row | falsified (three more loop over the row, and they can kill) | Plausible: both of the known bodies that loop over the row clamp their damage, so the two properties look like one. The tick bodies `0x801F726C`, `0x801F69EC` and `0x801F69D8` also loop over the whole row, and they use damage shape A, which can kill. |
| A tick body of a capture-class module returns `Done` when the phase index is past its `sltiu` bound | falsified (it returns **Busy**) | Plausible: an out-of-range phase index looks like a finished state. The saved register starts at `1`, and 0949's `beqz` at `0x801F6AA4` jumps *past* the `move s7,zero` that would clear it, so in retail the body stays busy. The port returns `Done` on all eleven bodies, a documented difference from retail that prevents a softlock. |
| PROT 0955's four bodies are the only slot-B code that writes the stat block | falsified (eight images write the block) | Plausible: everything 0955 does is a buff. These also write `+0x150..+0x16D`: 0940 (`0x801F78B8`), 0942 (`0x801F7D34`), 0943 (`0x801F69D8`), 0945 (`0x801F69F8`), 0954 (`0x801F6A58`), and 0925 / 0956 at `+0x16C` only. |
| `0x801E6218` is multi-cast code that has not been ported | falsified (it is disabled by a latch, and already ported) | Plausible: a sentence in the docs named the address as remaining work. It is a latched branch that the port implements in `battle_action::done`. A search for references in five forms over 84 images finds nothing that reaches the address. |
| The eleven player-Seru arms reached from `0x801CF4EC` set up data | falsified (they are tick bodies) | Plausible: the verdicts on the cast-module page say "data" for PROT 0903..0913, but those verdicts describe each module's **stager** (the routine that sets the cast up). The arms of the `0x801CF4EC` table are a different routine in the same image. They are phase machines on `ctx+0x279`, 3396..7260 bytes long, with damage wrappers, and are ported in `seru_magic_ticks`. |
| `0x801F7D34` is a body of PROT 0943 (`cast_curse`) | falsified (PROT **0942**, `cast_power_up`) | Plausible: the dump is named `overlay_cast_curse_0943_801f7d34`. The bytes belong to 0942: an 876-byte tick with four arms, for action `0x52`, which writes the caster's `+0x156` AGL base as `record[+0x0E] * 3/2`. The prefix of a dump's filename does not prove which image it came from. |
| SCUS's `jal 0x801F7B88` runs only when a battle ends mid-cast | falsified (it runs on ordinary in-battle frames) | Plausible: the surrounding code looks like a teardown, and in no saved state is the call's condition true. The branch requires `_DAT_8007BD71 == 0xFF`, which means the battle is **running**; `0xFE` is the ending state. It runs each frame while PROT 0920's effect budget is non-zero (123 hits on one victory ladder, all *before* the end signal). |
| A streamed signature-attack cast module cannot run from a party slot because "a party actor has no monster block" | falsified (party actors have an equivalent table) | `FUN_8004AD80` resolves the staged raw anim index through one of two tables, and the party table (`DAT_801C9360[slot]`) has the indices PROT 960 stages. The module's only access to a monster block is a hardcoded **seat-0** write that has nothing to do with the caster. [details ↓](#wrongly-named-cast-module-blocker) |
| Muscle Dome awards a **Seru** on a win | falsified (a leg pays nothing; a contest pays casino coins) | [details ↓](#the-dome-victory-caption-is-not-a-prize) |
| The battle per-actor draw `FUN_80048A08` runs **35-64x per frame** during a summon | falsified (once per live actor per rendered frame) | [details ↓](#the-summon-draw-runs-35-64-times-a-frame) |
| All slot-B cast modules apply damage in **one** way, hardcoded to seat 0 | falsified (true of PROT 0958 / 0959 / 0960 only) | Plausible: in the three Delilas modules the seat-0 write is the whole damage path. Other modules differ. The capture-class ticks read the caster's own `+0x1DF` through the `0x801CF56C` trampoline and clamp per victim, and two images apply damage to a **row** of seats. Check each module separately ([cast-module.md](../../subsystems/cast-module/anatomy.md#the-seat-0-hardcode-and-where-it-does-not-hold)). |
| PROT 0927 can never kill, so it needs no death path | falsified (its row loop cannot; its tick does) | Plausible: the loop over the row, `FUN_801F85A8`, caps each roll at `HP - 1` (`slt` at `0x801F8790`), so every seat survives it. The tick `0x801F6A84` in the same image clamps with `sltu` against live HP (`0x801F7E38`), like every other capture-class tick, and can kill ([cast-module.md](../../subsystems/cast-module/damage.md#the-two-aoe-sweeps)). |
| The two slot-B loops over an actor row (PROT 0927, 0966) subtract no HP and only stage clips for a tick | falsified (both subtract, capped at `HP - 1`) | Plausible: they are called stagers, they run from the move script instead of the phase machine, and "never kills" is easily read as "never damages". `FUN_801F85A8` stores `+0x14C -= roll` at `0x801F87C0..0x801F87C4` and `FUN_801F8D64` at `0x801F8F68..0x801F8F6C`, each after a wrapper `jal` (`0x801F8758`, `0x801F8F08`). PROT 0966's loop runs `ctx[+0]` times from `actor_table[0]` (`0x801F8FB4..0x801F8FC0`), which covers the party and not the whole table. |
| Actor `+0x1DC` is never incremented in the slot-B modules, so it is purely a bitfield | falsified (the caster's byte is incremented) | Plausible: all writes to a victim's byte are `ori` or literal stores. For the caster, the code runs `lbu` / `addiu 1` / `sb` next to the `+0x1DA` store: `0x801F7364..0x801F7374` (PROT 0903), `0x801F71AC..0x801F71C0` (0904), `0x801F6F50..0x801F6F60` (0906), `0x801F77D8..0x801F77F4` (0908). The byte holds flag bits on an actor that reacts to a hit, and a counter that restarts the clip on an actor that casts. |
| `battle_gimard_tail_fire_a/_b` are frames of a **party** Seru summon | falsified (the enemy Gimard's Tail Fire) | The name plate of the acting actor, top left, reads `Gimard`. The status box shows Vahn at 154/180 after `DAMAGE 16`. The states' loader-B id is `5` (PROT 0900, the move-FX module), which is not a summon module. A party summon draws no name plate, and no status box while its party is hidden. Its frames are the `*_summon_mid_cast` states. |
| `FUN_801DC0A0(actor, id)` stages the cast clip | falsified (it is the cast-effect driver) | The summon code calls it with `0x12` every frame of `0x33` / `0x34` while the caster's `+0x1D9` reads `9` (`gimard_summon_start`). The cast clip is staged by the state machine's own `+0x1DA` store at `0x29` / `0x2A`. |
| PROT 0910 writes no HP, because its tick body contains no damage wrapper | falsified (the wrapper is in its callee) | Plausible: the tick has no `jal` into the damage family and no `+0x14C` store. The damage is applied in `FUN_801F81DC`, which the tick calls from three places: the wrapper call is `li a0,0x12` / `li a1,7` / `jal 0x801DD0AC` at `0x801F8874`, and the HP store is at `0x801F8910`. |
| A module's phase stores are its `sb` writes at a literal `0x279` displacement | falsified (most store through a formed pointer) | Plausible: the phase byte is `ctx + 0x279`, and a search by displacement finds every store whose base is the incoming argument. Most modules compute the address of the byte once, keep it in a saved register and store through that. PROT 0908 shows no phase stores in such a search and has six. Counting both forms, the eleven player-Seru bodies have 3..10 stores each. |
| The cast modules use two damage-clamp shapes, and every tick body uses the one that can kill | falsified (three shapes; seven tick sites use the third) | Plausible: a search in a fixed window around each `jal` finds two shapes, which differ in whether the clamp comes before or after the store. A third caps at `HP - 1` with an *unsigned* compare, so it neither kills nor heals, and all seven of its sites are in tick bodies. Two of them keep the roll in a saved register for more than a hundred instructions before applying it, which is outside any such window. |
| The wrapper's return is the damage a module applies | falsified for PROT 0910 (it is shifted first) | Plausible: every other body stores the wrapper's return through its clamp unchanged. In 0910, `srl s1,s1,2` at `0x801F8898` rewrites the register that the clamp and the stores use, so the applied figure is `wrapper_return >> 2`. A live capture reads 427 from the wrapper and 106 at the victim. |
| Nighto's resist roll decides which phase the module enters next | falsified (only the kill roll does) | Plausible: the arm rolls twice and can end in two phases, so it is natural to pair the second roll with the second phase. The `beqz` at `0x801F7E04` tests the **kill** roll `0x801F8534`. In the confuse branch, `sb 0xF,0x279(...)` at `0x801F7E28` is unconditional. The resist roll `0x801F853C` only suppresses the writes to the victim, so a resisted cast still advances to phase 15. Two captures show `13 -> 15`. |
| PROT 0941's `0x51` Steal deals damage like the modules next to it | falsified (zero damage wrappers) | Plausible: most arms in these modules deal damage. This one removes an item from an inventory through `FUN_80042310`. Against a party member it samples the 256-slot bag at `0x80085958` until it finds an item. Against a monster it compares `rand() % 100` with `0x80077828 + id*2`, the table the player's Steal uses. |
| The routine at `0x801F69D8` writes PROT 0943's MP pair | falsified (that VA is the body's head table) | Plausible: `0x801F69D8` is the slot-B load base, six other images have a tick body there, and a table of code pointers can be disassembled as if it were code. In 0943 the base has the **head table** (jump table) of the `0xB5` body, and the writer is the body at `0x801F6A04`. Head tables are not always at the base: 0943's `0x40` and 0944's `0x53` read `0x801F69F0`, and 0950's `0x5A` reads `0x801F6A10`. |
| PROT 0940's `0xAC` arm blanks the caster's `+0x0C` | falsified (it blanks seat 3's action queue) | Plausible: `s0` holds the caster on entry, and the stores are a short run of zeros. At `0x801F7648`, `s0` is reassigned to `0x801C9370`, so the cleared bytes are `actor_table[3]`'s `+0x1EF..+0x1F3`. A scan that only looks backward for the base misses this. |
| The player-Seru calls to the damage wrapper pass the caster seat in `a1` | falsified for the player half (`a1` is a baked `7`) | Plausible: the capture-class modules do load it, with `lbu a1,0x13(...)`. The player-Seru modules use a literal: `addiu a1,zero,7` at `0x801F74A8` and `0x801F8880`. In retail a player's summon is always in seat 7, so the literal and the field agree. They differ if a port puts a summon in another seat. |
| PROT 0941's Steal applies a lower limit to its bag draw while the battle context's `+0x11` reads 4 | falsified (the gate is `DAT_8007BD10[1]`) | Plausible: `$s5` is the battle-context pointer in most of these modules, so `lbu v1, 1($s5)` looks like a context field. In this module `$s5` is set at `0x801F77B0` to `0x8007BD10`, the list of present party members. The test at `0x801F77E8` is therefore `DAT_8007BD10[1] == 4`: battle seat 1 has roster character 4, the split-bag condition. PROT 0941 makes no access at `+0x11`; its context pointer is `*(0x8007BD24)`. |
| PROT 0943's `0x40` and PROT 0944's `0x53` fault before their first tick | falsified (the body ticks; the fault comes later, in other code) | Plausible: in every post-turn state in the library, the emulator pauses on an unmapped read with no module frame on the stack. Both arms stage clip `0x0B`, and the anim commit in SCUS uses it as an index into the caster's spell-entry array, so for a caster with ten entries it reads name text as a pointer. When the access is logged instead of pausing, both bodies run through all five arms. |
| Battle context `+0x276` is a flag that each module tests for itself | falsified (it is the stage of the routine that installs the side-band sound bank) | Plausible: the summon modules test it before their first cue. Its writers are the installer's state machine and two battle routines; the modules only wait for it, and it is always clear when a cast tests it. Nothing on the disc writes it from a tutorial flag, and a port that does so silences the melee sting in those battles. |
| The SPU's slow cast-voice release is an envelope defect | falsified (it is the reverb tail) | Plausible: a one-second decay after key-off is what a wrong ADSR shift sounds like. The envelope is correct to the tick: shift `0` linear is `-0x4000` per tick, checked against an independent model for shifts 0, 15 and exponential. Without reverb the SPU is silent four samples after key-off. The decay comes from the retail reverb preset, which the resampler applies to every voice. |
| `0x801F90DC` is retail-unreachable, so its port does not need a caller | falsified (five slot-B images reference it) | Plausible: it is listed among rows for code that retail cannot reach. Two `lui` pairs and three branches reach it across PROT `0913` / `0927` / `0928` / `0934` / `0951`. The port is blocked because it is not known which module the code belongs to, not because the code is unreachable. |
| A set `ctx[+0x269]` sends the Done state to the capture cinematic `0x68..0x6B` | falsified (it is the absorbed Seru, taught in the same action) | Plausible: the byte is set only when a Seru is involved, and the capture states are the next ones in the table. The Done code reads it at `0x801E6224` and calls `FUN_801E92DC` at `0x801E6234` to teach the Seru; nothing branches to `0x68` on it. The absorb roll reads record `+0x3E` / `+0x3F`. The port's field is `absorbed_seru` ([settled](../re-settled-threads/battle.md)). |
| The steal's second strike commits its hit pass a frame early | falsified (the port gave the hit's frame too low a cost, so the frames after it start a vsync early) | Plausible: from the second strike's hit, every cue keys two vsyncs early, although both strikes enter their states on retail's vsyncs. A Mednafen film of the voices shows that each cue is keyed one vsync after it leaves the queue at step `2` and two vsyncs after at step `3`. The hit is committed on time, and the port's following frames ran ahead ([settled](../re-settled-threads/battle/timing.md#threads)). |
| A cue from the sound ring should key on the vsync the queue is emptied, rounded up, with the port's own frame costs | falsified (more cast channels get worse than better) | Plausible: retail keys a cue on the first vertical blank after it leaves the queue. With rounding up (`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`), the core score of `battle_melee_hit_spark` falls `.998` to `.953` and the channels of the cast states lose `0.27` net. The rule is right. The keys differed because the port's frame costs were wrong. |
| Zenoir's arm 7 has retail's rays, and the remaining difference is at their edges | falsified (the port took the creature's centre one pass early, which displaced the ray groups) | Plausible: paired frames show the same creature and the same fan of rays, differing along the edges of the rays. In a RAM image each ray's radii, spin and phase equal the port's, and the groups are one to two units off in height and depth. The stager reads the display position that the previous pass drew with ([settled](../re-settled-threads/battle/casts.md#threads)). |
| Eye Beam's opening frame lacks an effect part that retail spawns on it | falsified (the opening matches retail; the first spawn is `42` vsyncs in) | Plausible: the film's score dipped, and the cast opens on a flare. In a spawn trace of the recording (`--fx-spawns`), the first call into the effect pool comes on vsync `42`. Through the opening, the pool's children have the same slots, cursors and positions on both sides. With retail's frame steps and random words, the film matches retail from its first frame. |

<a id="the-dome-victory-caption-is-not-a-prize"></a>

### The dome victory caption

**The reading.** `FUN_801D8DE8` case `0x59` builds a victory line from a per-character label
(table `0x801F4DFC`) and a spell name. The name comes from the shared spell-name table at
`ctx[+0x269] + 0x80`, the player's Seru-magic block. The line looks like an award, as if winning a
dome leg grants a Seru.

**Why it is wrong.**

- `0x801F4DFC` is the shared battle label table. It is byte-identical in the battle-action,
  magic-capture, magic-level-up and dome overlays (as are the `0x801F4D34` / `0x801F4B8C` tables
  next to it), and the code is the ordinary caption builder that any cast can reach.
- Nothing in the arena overlay writes a capture: it has no equivalent of `record_capture`.

**What is true.** The whole reward path in PROT 0977 is `FUN_801D0F60`. It settles the score tally
and, once per save on the final fight of the Master course, gives item `0xCD`. The *shared*
minigame-exit routine `FUN_80026018` pays the tally into the casino coin bank `0x800845A4`, up to
9,999,999. To find out what a win pays, look for the code that writes the reward, not for the
message. See
[minigame-muscle-dome.md](../../subsystems/minigame-muscle-dome.md#contest-settlement--the-one-shot-prize).

<a id="the-cast-module-blocker-was-named-wrong"></a>
<a id="wrongly-named-cast-module-blocker"></a>

### The cast-module blocker

**The reading.** A streamed signature-attack module "stages the caster's monster-block entries
by raw index, and a party actor has no monster block", so it cannot run from a party slot.

**Why it is wrong.** `FUN_8004AD80` resolves `actor+0x1DA` through one of two tables:
`DAT_801C9348[slot-3]+0x4C` for monster seats and `DAT_801C9360[slot]` for party seats. The
indices that PROT 960 stages resolve in both. The module's one access to a monster block is a
hardcoded seat-0 write to the root-motion field of a single clip.

**What is true.** Three other things block it:

- That seat-0 read goes past `magic_count` into words the loader never fixed up. With a seat-0
  monster of `magic_count <= 13` (Che Delilas has 12) the pointer is a bare offset, and the
  following store writes a halfword into PSX kernel RAM. Retail reaches the module only with Lu
  (16 entries) in seat 0.
- Battle state `0x70` re-enters the module every frame and advances only when it returns zero,
  with no timer or other exit. One phase waits for a clip of at least 23 keyframes, and Gala's
  party index `0x0D` is too short at 17 of 19 equippable section-2 ids.
- The damage call and both HP writes are hardcoded to actor slot 0 instead of the chosen target.

Full account in
[`randomizer/added-mechanics.md`](../../tooling/randomizer/added-mechanics.md#casting-a-sibling-signature-attack-from-a-party-slot).

<a id="the-slot-b-module-band-shares-a-library-tail"></a>

### A shared library tail in the slot-B modules

*Falsified by disassembly and byte comparison.*

**The reading.** PROT 0958 and 0959 have the same words past file `~+0x2A00`, which looks like a
library object linked into several modules.

**Why it is wrong.** Every one of the 64 module images ends in a run of bytes identical to those
at the same file offset in *another* extracted image, and the run ends at the shorter image's
length. In nine of them the run comes from **PROT 0899**, a slot-A overlay that loads at a
different base. Linked code could not come from an image with another base.

**What is true.** The tails are left over from mastering. The routine that four 12288-byte images
have at printed VA `0x801F9458` is the menu overlay's routine at `0x801D1298`. See
[`cast-module.md`](../../subsystems/cast-module/anatomy.md#a-module-image-ends-in-another-images-bytes).

<a id="the-slot-b-band-four-readings-the-whole-band-dump-overturned"></a>
<a id="four-slot-b-band-readings-disproved-by-the-whole-band-dump"></a>

### Four readings of the slot-B band

*Falsified by disassembly.*

| Reading | What is true |
|---|---|
| "No hard-coded `jal` into the capture-class band was found" | The sweep looked for a table keyed `id - 0x81`; the capture-class dispatcher `FUN_801F2160` keys on the spell record's `+1` sub-id and jumps through `0x801CF56C` |
| "0957's trampoline `0x801F9BA8` is reached by nothing" | It is arm 22 of the `0x801CF56C` table, at `0x801F233C` |
| "A slot-B module is two functions and has no internal `jal`" | The 64 images contain 196 functions with a stack frame, and 25 of them have internal calls. The two-function layout is true only of the first thirteen |
| "PROT 0965 is a shifted sibling of 0967" | The comparison read past the end of the entry. 0965 is the Doomsday module |

Function extents in these modules come from matching stack frames, not from counting prologues
against `jr ra` words. A leaf without a frame, an early `jr ra`, or a `jr ra` word in a data tail
breaks such a count. See [`cast-module.md`](../../subsystems/cast-module.md).

<a id="the-summon-draw-runs-35-64-times-a-frame"></a>

### Summon draws per frame

*Falsified by capture.*

**The reading.** A run with an execution breakpoint counts 35-64 calls per frame to the battle
per-actor draw `FUN_80048A08` during a player Seru-magic summon. A summon has many mesh groups, so
the routine looks like a per-part driver that loops over them.

**Why it is wrong.** On the same saved state
(`scripts/pcsx-redux/autorun_enemy_move_render_path.lua`, `gimard_burning_attack`, 400 vsyncs) the
draw never exceeds **2** calls per rendered frame, with Vahn alone against one monster. The same
probe reads 6 in a 3-vs-3 and 2 in a 1-vs-1.

**What is true.** The routine is called once per live actor per rendered frame, and the loop over
mesh groups is inside it. The hypothesis that the move VM or `FUN_801F7088` drives it is
withdrawn. See [`effect-vm.md`](../../subsystems/effect-vm.md).

<a id="iotas-dark-frame-as-a-plane-fight"></a>

### Iota's dark frame

**The reading.** Two records on one camera-relative plane compete in the depth buffer, and this
darkens the frame.

**Why it is wrong.** `ot-raster.py` on a retail ordering table reproduces the screen with both
layers in chain order, two buckets apart, so the depth order is not the cause.

**What is true.** The frame is dark because the layers' textures scroll at three times retail's
speed and because a part that the arm removes is still on the screen. Before blaming depth order
for a frame's colour, compare the scroll of the texture pages with a retail VRAM.

<a id="thunder-storms-bright-centre-as-a-ribbon-drawn-several-times"></a>

### Thunder Storm's bright centre

**The reading.** The render dispatcher stores the built ribbon into every slot of the node's model
list (`0x8001B08C..0x8001B0B4`). A longer list would draw each ray several times, which would
explain why retail's centre is about `40` of luma brighter than the engine's through PROT 0957's
arms 4 to 6.

**Why it is wrong.** In a RAM image of arm 4 (`LEGAIA_RAM_AT`,
`battle_noaru_gilium_lv2_thunder_storm_mid_cast`), the count word is `1` in the `+0x44` lists of
all six `0x801FA194` nodes, which is one slot each.

**What is true.** The brightness comes from the arm's wash (a full-screen blend that replaces the
normal clear). Arm 4 enables it every pass, so each frame is drawn over the last and the ribbons
add up to white. A frame that is cleared first shows only one pass's ribbons ([Thunder
Storm](../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm)). A retail
ordering table of the arm drawn on black looks like the cleared engine frame, not like the screen.
