# Do not re-walk: Battle / arts / level-up - casts, summons and the slot-B band

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Cast and summon modules in the slot-B band, their arms, spawns, damage shapes and captures.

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
| Genocidal Cannon's two frames that outlast their step need another rule than Eye Beam's | falsified (one rule; the camera counter was the port's) | Plausible: marking them with `over=n` lowered the film to `.988` while Eye Beam kept its picture. The marks were right. Its first long frame runs at step `1`, and there the port stepped the camera counter `ctx[+0x6DA]` on each vsync of the frame, two units ahead of retail for the rest of the cast. With one step a frame the marked film reads `1.0000` ([the frames](../../subsystems/battle-stage-camera/frame-cost-summon-films.md#frames-that-outlast-their-step)). |
| Zenoir's Fire Claw roll parts from retail's inside `0x2B`, between the band's entry and the hit | falsified (the seat was the band's last word, and the stream parts on the frame step) | Plausible: on `--rand-at 0x2B:0` the burst reads `97` against retail's `91`. The option seats the stream on the word retail held on the key's **last** vsync before **every** tick under the key, so every pass of `0x2B`, the hit's included, draws from a word past the hit. Seated on retail's word for the hit pass (`LEGAIA_CAST_RAND_SEED=43:0:3776143791`), or played on `--retail-steps` from the cast-begin seat, the engine lands `91` and ends the pass on retail's word. Unseated, the engine's `0x2B` runs step `3` where retail's runs `2`. |
| Ozma's arms 7..9 draw an orb dark where the port draws it orange, so the port has the orb's blend mode or CLUT wrong | falsified (a blink phase) | Plausible: same disc, same seat, another colour. In a retail recording's RAM the orb is the opaque `POLY_GT4` `0x3C`, CLUT `0x76C2`, page `0x0006`, and the port's packet carries the same three. Record `0x801F9F2C`'s colour word `0x48000000` cues toward black, and its level walks `4096`, `0`, `1364`, `2728`, `4092`, `4096` a frame at a time on both sides. The dark disc is an orb on `4096`. Where the orbs and the additive glows (`0x801F9E28`, page `0x0026`) stand is the arms' `rand()` scatter ([cast-module.md](../../subsystems/cast-module.md)). |
| A full-party fight's summon flash-in opens about five vsyncs late in the port because retail spawns it earlier | falsified (spawn and delay match) | Plausible: the Zenoir and Gimard films from `battle_kor_spoon_strike` lag in `0x34` while the solo-Vahn films do not. Retail's fade actor appears on the `0x34` entry pass in both fights with delay `0x14`, which `FUN_80020c14` drains by the frame step (`lbu 0x393` at `0x80020C34`), ending 20 vsyncs after entry (`17` at vsync `966` to `-1` at `986` in `kor`, `18` at `373` to `0` at `393` solo), as the port's does. The residual is the film's display lag on fade frames: the `kor` `0x34` segment reads `.802` under `--retail-lag 0` and `.437` without it ([cast-sequence oracle](../../tooling/cast-sequence-oracle.md)). |
| `0x801F696C`'s `0x801F0518` store belongs to `FUN_801F0450`'s auto-combo tail | falsified (it heads the auto-fill arm) | Plausible: the routine is the auto-combo assembler, so an unread store near its end looks like its tail. The store is the first instruction past the `+0x16E & 0x404` veto (`bnez` at `0x801F0508`), so it runs for every party slot the auto-fill arm takes; the art insertion tail starts at `0x801F0B4C` ([`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274)). |
| `0x801F696C`'s Miracle writer is at `0x801EF5A8` | falsified (the store is `0x801EF5B8`) | Plausible: the Miracle arm's `li v0,1` pair sits there. `0x801EF5A8` is `sb v0,0x28d(v1)`; the flag's `sw v0,0x696c(v1)` is the delay slot of the `j` at `0x801EF5B4`. The head clear is `0x801EED88` and the one reader `0x801E3840`. |
| The cast-arm countdown drains by the `scratch[0x37D] * scratch[0x393]` product | falsified (the multiplier is per arm) | Plausible: one arm does drain by that product, and a second that agrees makes it look like the band's rule. Each arm carries its own multiplier of the frame byte at `0x1F800393` - the product, twice it, or once it - so arms measured as "constant 4" and "constant 8" are `1x` and `2x` a byte that read 4; a single fight cannot tell the two apart. |
| PROT 0950's arm 6 is frame-gated like its siblings | falsified (it has no gate; it ends on countdown expiry) | Plausible: twelve neighbouring arms gate on a frame count, and a run that stops two ticks short of expiry looks like a gate firing. The arm tests nothing; the countdown runs out. The image's real fault is another arm walking the actor table past a one-monster seat fill. |
| PROT 0905 (Vera) leaves the HP restore to the band's shared heal fold | falsified (it writes HP itself, as a second owner) | Plausible: every other healing module routes through the band's one heal fold. Vera also stores the restored HP in its own tick, so running both applies the heal twice per frame; with a single owner, `amount = 0` on the fold's side is correct. |
| PROT 0952 carries no spawn record because its spawn sites load `$a2` from a saved register | falsified (the sites are not 0952's) | Plausible: a pointer in a saved register does defeat the `lui`/`addiu` recovery, and "the parser cannot see it" and "there is nothing to see" predict the same output. Both sites sit in 0952's **inherited tail** and their pairs resolve to `0x801F8348` / `0x801F836C` - two of PROT 0951's records, past 0952's own image end. 0952 has no band because it has no records. |
| The slot-B spawn record's `+0x02` is a flags word | falsified (`reserved`) | Plausible: a halfword beside a selector in a record header reads as flags. It is zero in all 1027 of the band's records and nothing on the disc reads it. |
| A cast is an AP spend, so the dome pennant's AP budget pays for one | falsified (a cast costs MP) | Plausible: every other dome command is an AP spend, and the pennant geometry is linear in AP cost. The cast path `0x801D1408..0x801D1528` writes `+0x1DF[0]`, `+0x1DE = 2`, `+0x1E7 = 9` and phase `0x46` and touches no AP field; the cost is the spell table's `+3` byte discounted by the record's `+0xF4` bits. |
| A slot-B tick body that sweeps the whole actor row is a never-kill clamp, and only `0x801F85A8` / `0x801F8D64` sweep one | falsified (three more sweep it, and they can kill) | Plausible: the two known whole-row bodies both clamp, so "whole row" and "clamped" look like one property. Three tick bodies - `0x801F726C`, `0x801F69EC` and `0x801F69D8` - sweep the whole row with the kill-capable shape A. |
| Past its `sltiu` bound, a capture-class tick body returns `Done` | falsified (it returns **Busy**) | Plausible: an out-of-range phase index looks like a terminal state. The saved register is seeded `1`, and 0949's `beqz` at `0x801F6AA4` lands *past* the `move s7,zero` that would clear it, so retail leaves the body busy. The port returns `Done` on all eleven bodies as a disclosed anti-softlock divergence. |
| PROT 0955's four bodies are the band's only stat-block writers | falsified (eight images write the block) | Plausible: 0955's whole choreography is buffs. Also writing `+0x150..+0x16D`: 0940 (`0x801F78B8`), 0942 (`0x801F7D34`), 0943 (`0x801F69D8`), 0945 (`0x801F69F8`), 0954 (`0x801F6A58`), and 0925 / 0956 at `+0x16C` only. |
| `0x801E6218` is an unported multi-cast sweep | falsified (it is latched, and already ported) | Plausible: a doc sentence named the address as remaining work. It is a latched arm the port implements in `battle_action::done`, and a five-form reference sweep over 84 images finds nothing that reaches the address. |
| The eleven player-Seru arms off `0x801CF4EC` are data stagers | falsified (they are tick bodies) | Plausible: the cast-module page's per-entry verdicts say "data" for PROT 0903..0913 - but those verdicts describe each module's **stager**, and the `0x801CF4EC` table's arms are a different routine in the same image. They are 3396..7260-byte `ctx+0x279` phase machines with damage wrappers, ported in `seru_magic_ticks`. |
| `0x801F7D34` is a body of PROT 0943 (`cast_curse`) | falsified (PROT **0942**, `cast_power_up`) | Plausible: the dump is named `overlay_cast_curse_0943_801f7d34`. The bytes are 0942's: an 876-byte four-arm tick for action `0x52` that writes the caster's `+0x156` AGL base as `record[+0x0E] * 3/2`. A dump's filename prefix does not name its image. |
| SCUS's `jal 0x801F7B88` runs only when a battle ends mid-cast | falsified (it runs on ordinary in-battle frames) | Plausible: the call sits in a teardown-shaped neighbourhood, and no corpus state has its gate up. The arm requires `_DAT_8007BD71 == 0xFF` - battle **running**; `0xFE` is the ending state - and fires per frame while PROT 0920's effect budget is non-zero (123 hits on one victory ladder, all *before* the end signal). |
| A streamed signature-attack cast module cannot run from a party slot because "a party actor has no monster block" | falsified (it has a first-class equivalent) | `FUN_8004AD80` resolves the staged raw anim index down two arms, and the party one (`DAT_801C9360[slot]`) carries the indices PROT 960 stages. The module's only monster-block touch is a hardcoded **seat-0** write unrelated to the caster. [details ↓](#wrongly-named-cast-module-blocker) |
| Muscle Dome awards a **Seru** on a win | falsified (a leg pays nothing; a contest pays casino coins) | [details ↓](#the-dome-victory-caption-is-not-a-prize) |
| The battle per-actor draw `FUN_80048A08` runs **35-64x per frame** during a summon | falsified (once per live actor per rendered frame) | [details ↓](#the-summon-draw-runs-35-64-times-a-frame) |
| The slot-B cast band applies damage with **one** shape, seat-0 hardcoded | falsified (true of PROT 0958 / 0959 / 0960 only) | Plausible: the seat-0 write is the whole damage path in the three Delilas modules. The band splits: the capture-class ticks read the caster's own `+0x1DF` through the `0x801CF56C` trampoline and clamp per victim, and two images apply damage to a **row** of seats. The rule is per-module, not per-band - [cast-module.md](../../subsystems/cast-module/anatomy.md#the-seat-0-hardcode-and-where-it-does-not-hold). |
| PROT 0927 can never kill, so it needs no death path | falsified (its sweep cannot; its tick does) | Plausible: the sweep `FUN_801F85A8` caps each roll at `HP - 1` (`slt` at `0x801F8790`), so it leaves every seat alive. The same image's tick `0x801F6A84` clamps with `sltu` against live HP (`0x801F7E38`), like every other capture-class tick, and kills - [cast-module.md](../../subsystems/cast-module/damage.md#the-two-aoe-sweeps). |
| The two slot-B row sweeps (PROT 0927, 0966) subtract no HP and only stage clips for a tick | falsified (both subtract, capped at `HP - 1`) | Plausible: they are called stagers, they run from the move script rather than the phase machine, and "never kills" reads as "never damages". `FUN_801F85A8` stores `+0x14C -= roll` at `0x801F87C0..0x801F87C4` and `FUN_801F8D64` at `0x801F8F68..0x801F8F6C`, each behind a wrapper `jal` (`0x801F8758`, `0x801F8F08`). PROT 0966's loop is bounded by `ctx[+0]` from `actor_table[0]` (`0x801F8FB4..0x801F8FC0`): the party row, not the whole table. |
| Actor `+0x1DC` is never incremented in the cast band, so it is purely a bitfield | falsified (the caster's is bumped) | Plausible: the victim-side writes are all `ori` or literal stores. The caster-side stage is `lbu` / `addiu 1` / `sb` beside the `+0x1DA` store - `0x801F7364..0x801F7374` (PROT 0903), `0x801F71AC..0x801F71C0` (0904), `0x801F6F50..0x801F6F60` (0906), `0x801F77D8..0x801F77F4` (0908). The byte carries flag bits on a reacting seat and a restage bump on a casting one. |
| `battle_gimard_tail_fire_a/_b` are frames of a **party** Seru summon | falsified (the enemy Gimard's Tail Fire) | The acting-actor plaque top-left reads `Gimard`, the pill readout is Vahn at 154/180 after `DAMAGE 16`, and the states' loader-B id is `5` (PROT 0900, the move-FX module), not a stager. A party summon draws no label (and no readout while its seats are hidden); its frames are the `*_summon_mid_cast` states. |
| `FUN_801DC0A0(actor, id)` stages the cast clip | falsified (it is the cast-effect driver) | The summon band calls it with `0x12` every frame of `0x33` / `0x34` while the caster's `+0x1D9` reads `9` (`gimard_summon_start`); the clip stage is the SM's own `+0x1DA` store at `0x29` / `0x2A`. |
| PROT 0910 writes no HP, because its tick body carries no damage wrapper | falsified (the wrapper is in its callee) | Plausible: the tick's own extent holds no `jal` into the damage family and no `+0x14C` store. `FUN_801F81DC` is the applier - three `jal` sites in the tick, the wrapper call `li a0,0x12` / `li a1,7` / `jal 0x801DD0AC` at `0x801F8874`, and the HP store at `0x801F8910`. |
| A module's phase stores are its `sb` writes at a literal `0x279` displacement | falsified (most store through a formed pointer) | Plausible: the phase byte is `ctx + 0x279`, and a displacement census is exact wherever the base is the incoming argument. Most modules form the context pointer once into a saved register and store through that: PROT 0908 reads as zero phase stores this way and has six. Counting both forms, the eleven player-Seru bodies run 3..10 stores each. |
| The cast band uses two damage-clamp shapes, and every tick body takes the kill-capable one | falsified (three shapes; seven tick sites take the third) | Plausible: a census that windows each `jal` finds two shapes, differing in whether the clamp precedes or follows the store. A third caps at `HP - 1` with an *unsigned* compare - neither killing nor healing - and all seven of its sites are tick bodies. Two of them park the roll in a saved register more than a hundred instructions before the apply, outside any window. |
| The wrapper's return is the damage a module applies | falsified for PROT 0910 (it is shifted first) | Plausible: every other body in the band stores the wrapper's return through its clamp unchanged. `srl s1,s1,2` at `0x801F8898` rewrites the register the clamp and the stores use, so the applied figure is `wrapper_return >> 2` - a live capture reads 427 from the wrapper and 106 into the victim. |
| Nighto's resist roll forks the module's phase | falsified (only the kill roll does) | Plausible: the arm rolls twice and ends in two phases, so pairing the second roll with the second phase is economical. The `beqz` at `0x801F7E04` tests the **kill** roll `0x801F8534`; the confuse leg's `sb 0xF,0x279(...)` at `0x801F7E28` is unconditional. `0x801F853C` only suppresses the victim writes, so a resisted cast still advances to phase 15 - captured twice as `13 -> 15`. |
| PROT 0941's `0x51` Steal deals damage like its band neighbours | falsified (zero damage wrappers) | Plausible: the band's arms are overwhelmingly damage bodies. Its outcome is an inventory consume through `FUN_80042310` - against a party victim by rejection sampling over the 256-slot bag at `0x80085958`, against a monster victim by `rand() % 100` versus `0x80077828 + id*2`, the table the player's Steal rolls on. |
| PROT 0943's MP-pair writer is the routine at `0x801F69D8` | falsified (that VA is the body's head table) | Plausible: `0x801F69D8` is the slot-B load base, six other images put a tick body there, and a table of code pointers disassembles. In 0943 the base holds the `0xB5` body's **head table**; the writer is the body at `0x801F6A04`. Head tables are not pinned to the base either - 0943's `0x40` and 0944's `0x53` read `0x801F69F0`, 0950's `0x5A` reads `0x801F6A10`. |
| PROT 0940's `0xAC` arm blanks the caster's `+0x0C` | falsified (it blanks seat 3's action queue) | Plausible: `s0` holds the caster on entry and the stores are a short run of zeros. `s0` is reassigned to `0x801C9370` at `0x801F7648`; the blanked bytes are `actor_table[3]`'s `+0x1EF..+0x1F3`, which a backward-only scan for the base misses. |
| The player-Seru wrapper sites pass the caster seat in `a1` | falsified for the player half (`a1` is a baked `7`) | Plausible: the capture half does load it - `lbu a1,0x13(...)`. The player-half sites bake the literal: `addiu a1,zero,7` at `0x801F74A8` and `0x801F8880`. The summon always occupies seat 7 on that half, so constant and field agree in retail and disagree once a port seats a summon elsewhere. |
| PROT 0941's Steal floors its bag draw while the battle context's `+0x11` reads 4 | falsified (the gate is `DAT_8007BD10[1]`) | Plausible: `$s5` is the battle-context pointer in most of the band, so `lbu v1, 1($s5)` reads as a context field. In this module `$s5` is formed at `0x801F77B0` as `0x8007BD10`, the present-party list, so the gate at `0x801F77E8` is `DAT_8007BD10[1] == 4` - battle seat 1 holding roster character 4, the split-bag condition. PROT 0941 makes no access at `+0x11`; its context pointer is `*(0x8007BD24)`. |
| PROT 0943's `0x40` and PROT 0944's `0x53` fault before their first tick | falsified (the body ticks; the fault is downstream) | Plausible: the emulator pauses on an unmapped read with no module frame on the stack, in every post-turn state of the corpus. Both arms stage clip `0x0B`, and SCUS's anim commit indexes the caster's spell-entry array with it, so a caster with ten entries reads its own name text as a pointer. Logging the access instead of pausing shows both bodies walking all five arms. |
| Battle context `+0x276` is a per-module gate | falsified (it is the side-band applier's stage) | Plausible: the summon modules test it before their head cue. Its writers are the applier SM and two battle routines; the modules only poll it, so it is open by construction when a cast wants it. Nothing on the disc writes it from a tutorial flag; doing so silences the melee sting in those battles. |
| The SPU's slow cast-voice release is an envelope defect | falsified (it is the reverb tail) | Plausible: a one-second decay after key-off is what a wrong ADSR shift sounds like. The envelope is tick-exact - shift `0` linear is `-0x4000` per tick, pinned against an independent model for shifts 0, 15 and exponential - and the dry SPU is silent four samples after key-off. The tail is the retail reverb preset the resampler routes every voice through. |
| `0x801F90DC` is retail-unreachable, so its port owes no host | falsified (five slot-B images reference it) | Plausible: it sits among retail-unreachable wiring rows. Two `lui` materialisations and three branches reach it across PROT `0913` / `0927` / `0928` / `0934` / `0951`. What blocks the port is image **ownership** - which module the code belongs to - not reachability. |
| A set `ctx[+0x269]` routes the Done band into the capture cinematic `0x68..0x6B` | falsified (it is the absorbed Seru, taught in the same action) | Plausible: the byte is set only when a Seru is involved, and the capture states sit next door. The Done band reads it at `0x801E6224` and calls `FUN_801E92DC` at `0x801E6234` to teach it; nothing branches to `0x68` on it. The absorb roll reads record `+0x3E` / `+0x3F`; the port's field is `absorbed_seru` ([settled](../re-settled-threads/battle.md)). |
| The steal's second strike commits its hit pass a frame early | falsified (the frames behind an under-priced commit pass open a vsync ahead) | Plausible: from the second strike's hit every cue keys two vsyncs early while both strikes enter their states on retail's vsyncs. A Mednafen film of the voices keys each cue a vsync after its drain on step `2` and two on step `3`; the commit is on time and the port's frames ran ahead ([settled](../re-settled-threads/battle/timing.md#threads)). |
| A ring cue should key at the drain's vsync rounded up on the port's own prices | falsified (it loses more cast channels than it gains) | Plausible: retail keys on the first blank after the drain. Rounded up (`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`), `battle_melee_hit_spark`'s core falls `.998` to `.953` and the cast states' channels lose `0.27` net: the rule is right and the port's frame prices were what parted the keys. |
| Zenoir's arm 7 holds retail's rays, and its residual is their edges | falsified (the ray groups stood a pass ahead on the creature's centroid) | Plausible: paired frames show the same creature and the same fan of rays, parting along the rays' edges. A RAM image reads each ray's radii, spin and phase equal to the port's and the groups one to two units off in height and depth: the stager reads the display trio the pass before drew with ([settled](../re-settled-threads/battle/casts.md#threads)). |
| Eye Beam's opening frame lacks an effect part retail spawns on it | falsified (the opening is retail's; the first spawn is `42` vsyncs in) | Plausible: the film's score dipped and the cast opens on a flare. A spawn trace of the recording (`--fx-spawns`) makes its first call into the effect pool on vsync `42`, and the pool's children carry the same slots, cursors and positions on both sides through the opening. On retail's steps and words the film is retail's from its first frame. |

<a id="the-dome-victory-caption-is-not-a-prize"></a>

### The dome victory caption

**The reading.** `FUN_801D8DE8` case `0x59` composes a victory line from a per-character
label (table `0x801F4DFC`) and a spell name from the shared spell-name table at
`ctx[+0x269] + 0x80` - the player Seru-magic block - which reads as an award: a won dome leg grants
a Seru.

**Why it is wrong.**

- `0x801F4DFC` is the shared battle-family label table, byte-identical across the battle-action,
  magic-capture, magic-level-up and dome overlays (as are the `0x801F4D34` / `0x801F4B8C` siblings),
  and the composer is the ordinary cast-caption builder any cast reaches.
- The arena has no capture writer: no `record_capture` analogue anywhere in the overlay.

**What is true.** The whole reward path in PROT 0977 is `FUN_801D0F60`: it settles the score tally
and, once per save on the Master-course final fight, hands over item `0xCD`. The tally is paid by the
*shared* minigame-exit routine `FUN_80026018` into the casino coin bank `0x800845A4`, saturating at
9,999,999. Find the writer of the thing credited, not the message. See
[minigame-muscle-dome.md](../../subsystems/minigame-muscle-dome.md#contest-settlement--the-one-shot-prize).

<a id="the-cast-module-blocker-was-named-wrong"></a>
<a id="wrongly-named-cast-module-blocker"></a>

### The cast-module blocker

**The reading.** A streamed signature-attack module "stages the caster's monster-block entries
by raw index, and a party actor has no monster block", so it cannot run from a party slot.

**Why it is wrong.** `FUN_8004AD80` resolves `actor+0x1DA` down two arms - monster seats through
`DAT_801C9348[slot-3]+0x4C`, party seats through `DAT_801C9360[slot]` - and the indices PROT 960
stages resolve on both. The module's one monster-block access is a hardcoded seat-0 write to a
single clip's root-motion field.

**What is true.** Three other things block it:

- That seat-0 read walks past `magic_count` into words the loader never fixed up, so with a seat-0
  monster of `magic_count <= 13` (Che Delilas has 12) the pointer becomes a bare offset and the
  following store lands a halfword in PSX kernel RAM; retail reaches the module only with Lu
  (16 entries) in seat 0.
- Battle state `0x70` re-enters the module every frame and advances only on a zero return, with no
  timer or bail-out; one phase gate needs a clip of at least 23 keyframes, which Gala's party index
  `0x0D` fails at 17 of 19 equippable section-2 ids.
- The damage call and both HP writes are hardcoded to actor slot 0, not the chosen target.

Full account in
[`randomizer/added-mechanics.md`](../../tooling/randomizer/added-mechanics.md#casting-a-sibling-signature-attack-from-a-party-slot).

<a id="the-slot-b-module-band-shares-a-library-tail"></a>

### A shared library tail in the slot-B modules

*Falsified by disassembly and byte comparison.*

**The reading.** PROT 0958 and 0959 hold the same words past file `~+0x2A00`, which reads as a
library object linked into several modules.

**Why it is wrong.** Every one of the 64 module images ends in a byte-identical, same-file-offset
run of *another* extracted image, ending exactly at the shorter image's length - and nine of them end
in **PROT 0899's** bytes, a slot-A overlay at a different base. Linked code could not come from an
image at another base.

**What is true.** The tails are mastering residue: the routine four 12288-byte images carry at
printed VA `0x801F9458` is the menu overlay's at `0x801D1298`. See
[`cast-module.md`](../../subsystems/cast-module/anatomy.md#a-module-image-ends-in-another-images-bytes).

<a id="the-slot-b-band-four-readings-the-whole-band-dump-overturned"></a>
<a id="four-slot-b-band-readings-disproved-by-the-whole-band-dump"></a>

### Four readings of the slot-B band

*Falsified by disassembly.*

| Reading | What is true |
|---|---|
| "No hard-coded `jal` into the capture-class band was found" | The sweep looked for a table keyed `id - 0x81`; the capture-class dispatcher `FUN_801F2160` keys on the spell record's `+1` sub-id and jumps through `0x801CF56C` |
| "0957's trampoline `0x801F9BA8` is reached by nothing" | It is arm 22 of `0x801CF56C`, at `0x801F233C` |
| "A slot-B module is two functions and has no internal `jal`" | 196 framed functions across the 64 images, 25 of them with internal calls; the two-function shape holds for the first thirteen only |
| "PROT 0965 is a shifted sibling of 0967" | An over-read past the entry's real size; 0965 is the Doomsday module |

Function extents in the slot-B band come from frame matching, not from counting prologues against `jr ra`
words. A frameless leaf, an early `jr ra`, or a `jr ra` word in a data tail breaks the count. See
[`cast-module.md`](../../subsystems/cast-module.md).

<a id="the-summon-draw-runs-35-64-times-a-frame"></a>

### Summon draws per frame

*Falsified by capture.*

**The reading.** An exec-breakpoint run counts the battle per-actor draw `FUN_80048A08` at
35-64 calls per frame during a player Seru-magic summon, and a summon has many mesh groups, so it
reads as a per-part driver walking them.

**Why it is wrong.** On the same catalogued state
(`scripts/pcsx-redux/autorun_enemy_move_render_path.lua`, `gimard_burning_attack`, 400 vsyncs) the
draw never exceeds **2** per rendered frame - Vahn solo against one monster. The same probe reads 6
in a 3-vs-3 and 2 in a 1-vs-1.

**What is true.** One call per live actor per rendered frame; the group walk is inside the call,
and the move-VM / `FUN_801F7088` driver hypothesis is retired. See
[`effect-vm.md`](../../subsystems/effect-vm.md).

<a id="iotas-dark-frame-as-a-plane-fight"></a>

### Iota's dark frame

Reading: two records on one camera-relative plane fight in the depth buffer and darken the frame. `ot-raster.py` on a retail table reproduces the screen with both layers in chain order, two buckets apart, and the depth order is not the cause: the dark frame comes from the layers' textures scrolling at three times retail's speed and from a part the arm kills still standing on the screen. Measure the pages' shift against a retail VRAM before reading a depth order into a frame's colour.

<a id="thunder-storms-bright-centre-as-a-ribbon-drawn-several-times"></a>

### Thunder Storm's bright centre

Reading: the render dispatcher stores the built ribbon into every slot of the node's model list (`0x8001B08C..0x8001B0B4`), so a longer list would draw each ray several times and explain retail's centre standing about `40` of luma above the engine's through PROT 0957's arms 4 to 6. A RAM image of arm 4 (`LEGAIA_RAM_AT`, `battle_noaru_gilium_lv2_thunder_storm_mid_cast`) holds a count word of `1` in all six `0x801FA194` nodes' `+0x44` lists, one slot each.
The centre is the arm's wash: arm 4 arms it every pass, so frames build on each other and each pass's ribbons pile up to white, where a cleared frame holds one pass's ribbons ([Thunder Storm](../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm)). A retail ordering table of the arm rasterised on black looks like the cleared engine frame, not like the screen.
