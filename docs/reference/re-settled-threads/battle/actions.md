# Settled threads: Battle - The action state machine and clips

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The action state machine's states and arms, the battle context bytes, and how a body's clips commit, blend and end.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Idle request while an idle plays](#idle-request-while-an-idle-plays)
- [Battle end: results timeline and victory pose](#battle-end-results-timeline-and-victory-pose)
- [Formation species limit](#formation-species-limit)
- [Callers of the on-screen test `FUN_8005126C`](#callers-of-the-on-screen-test-fun_8005126c)
- [Action state `0xFF`](#action-state-0xff)
- [The in-fight action framing and the yaw-counter ladder](#the-in-fight-action-framing-and-the-yaw-counter-ladder)
- [The fade actor's hold word](#the-fade-actors-hold-word)
- [Per-spell magic power / multiplier](#per-spell-magic-power--multiplier)
- [MP-cost ability-bit priority (half vs quarter)](#mp-cost-ability-bit-priority-half-vs-quarter)
- [Two battle-context bytes](#two-battle-context-bytes)
- [Damage of an unlearned spell](#damage-of-an-unlearned-spell)
- [Age of a monster's strike gate](#age-of-a-monsters-strike-gate)
- [The holds at `0x6E` and `0x6F`](#the-holds-at-0x6e-and-0x6f)
- [A battle target surface's replay](#a-battle-target-surfaces-replay)
- [Effect-script frame at a loop end](#effect-script-frame-at-a-loop-end)
- [Walk ring at the end of an approach](#walk-ring-at-the-end-of-an-approach)
- [The end-of-action HP wait in normal play](#the-end-of-action-hp-wait-in-normal-play)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Can the end-of-action HP wait (state `0x51`) hang in normal play? | resolved (yes: the Point Card on a living party member) | `disassembly` + `capture` | The card's discharge (`0x8004209C`) writes live HP with no readout seed, the one such writer that can name a party seat. A pad-only run on an unpoked retail state parks for the rest of the recording; the same card on a monster passes in `81` vsyncs. [Write-up](#the-end-of-action-hp-wait-in-normal-play) |
| Does the action SM's idle request restart a body's idle? | resolved (no: setup seats the phase, and the request keeps the loop) | `disassembly` + `capture` | `FUN_801D5854` writes no anim field, and battle setup seats clip `0` at `(rand() % frames) << 4` (`0x80051574`), so a request keeps the seated loop. [Write-up](#the-action-sms-idle-request-keeps-a-playing-idle) |
| Why does `battle_geremi_ogre_strike`'s replay reach its gate on the idle? | resolved (it reaches it on the walk; the film's residue was two harness seats) | `capture` | The replay gates on the walk (clip `1`). Unseated, the film's Ogre walks from cursor `72` where the state holds `96` and the replay's pick swings `09` where retail's queue holds `07 07`; the film driver seats the state's own cursor and queue at the gate, and every segment runs retail's length (`.983`; `battle_korb2_medusa_strike` `.959`). No rule changes. [cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack) |
| What does a four-slot event list read? | resolved (a byte the fight's heap placement picks, which the disc decides) | `disassembly` + `capture` | The tick reads `entry[0x10 + ((entry + 0x13) & 0xFF)]` in RAM, and the block address follows a rule: ids load upward (`0x800543EC..0x800549F0`), each block takes `block[+0x08]` bytes (`0x80054668`) from the top of the free node, and the first ends at `0x800B9A50` with one member seated, `0xA8` lower per further member. The `+0x88` relocation (`0x8005473C`) puts `0x80` under `k = 0x1A`. 145 placements and 22 reads in 86 retail states match ([monster-animation.md](../../../formats/monster-animation.md#event-frame-list-entry-0x100x13)). |
| What does `FUN_801EFE44` do at an action seed? | resolved (it moves the combatants: a formation recentre) | `disassembly` + `capture` | Called from state `0x0C` for every category but Run (`jal` at `0x801E2D44`). It squashes an axis span over `0x800`, boxes the formation - for an Attack only its target `+0x1DD` - and subtracts the box's centroid from every included slot's `+0x34` / `+0x38`, so a melee opens with its target on the stage origin (empty party seats are moved and boxed too). The Cort capture reads Vahn `(0, -812) -> (0, -1625)` and Cort `(0, 813) -> (0, 0)` across the seed pass. Port `battle_action::seed_formation_recentre` ([battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)). |
| Do a melee's bystanders move out of the attacker's lane? | resolved (yes - the make-way step) | `disassembly` + `capture` | State `0x14` (`0x801E30CC..0x801E3198`) gives each slot that is neither attacker nor target a heading a quarter turn off the attack line, on its own side, into `ctx[+0x6E6 + slot*2]`, and seeds the countdown `ctx[+0x6D6]` with the melee monster's size class; the SM's shared tail (`0x801E6824..0x801E6934`) steps them `(lut * step) >> 9` while it drains. Port `battle_action::arm_make_way` / `make_way_step` ([battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)). |
| What do the monster spell entries' `+0x04` / `+0x08` descriptors hold? | resolved (two clip-morph lanes over the monster's own mesh) | `disassembly` + `capture` | The battle draw's `FUN_800495C8` (`jal` at `0x80048A7C`) reads both lanes off the playing entry (`0x800495FC`): keys `+0x01..=+0x04` give a trapezoid weight over the clip phase (`0x80049634..0x80049704`), `+0x08` counts `[object, first_vertex, count, deltas]` records it blends in place through `FUN_8005B038` (`0x800497DC`) after saving the authored vertices; `FUN_80049858` restores them, lane `+0x08` first. All 313 disc lanes parse with every run inside its object. Both hosts draw it through `World::battle_morphed_tmd`. [`monster-animation.md`](../../../formats/monster-animation.md#clip-morphs-fun_800495c8--fun_80049858). |
| What is the loss window `0x42`? | resolved (the result window's twin) | `disassembly` | `FUN_801D8DE8` ids index the SCUS placement table `0x80076C10` (jump table `0x801CEB68` at `id - 0xA`); records `0x41` and `0x42` are byte-identical, a framed 288x42 box landing at `(16,160)`. The loss string is the defeat buffer `ctx+0x129` (`FUN_801D84C0`): the lead's name plus the suffix at `0x801F4C94`, or the team string `0x801F4C78` with its name escape patched. Both hosts draw it through `engine-battle-hud::battle_defeat_banner` ([`battle.md`](../../../subsystems/battle.md)). |
| Which keyframe does `FUN_8004998C`'s re-blend retry rewrite? | resolved (the next frame's, in a scratch journal) | `disassembly` + `capture` | The counter `gp+0xA10` is zeroed per part (`0x80049D6C`) and gated `> 0xC00` (`0x80049FD8`); the retry rebuilds the next frame's triple as `(x+0x800, -(y+0x800), z+0x800)` in the journal `0x801C9060`, never in the stream. The battle unwrap guards on `> 0x800`, the field helper on `>= 0x800`. On PROT 867, 103650 of 9448740 blended part samples take it; whole-frame samples are unchanged. Port `engine-battle-vm::battle_pose_blend`, live on both hosts. |
| Does a special battle open the result window? | resolved (no) | `disassembly` | `FUN_8004E568` skips `FUN_801D8DE8(0x41)` at `0x8004F614` and `FUN_801D8DE8(0x42)` at `0x8004F8F0` when the word is non-zero. Port `VictorySequence::window_opened`, which gates the spoils panel both hosts draw. |
| Who writes `_DAT_8007BAC0`? | resolved (eight stores; none between the formation roll and the results) | `disassembly` | A `find-gp-relative-refs.py` sweep finds eight stores, including boot `FUN_8001D424` (`0x8001D528`) and the minigame exit `FUN_80026018` (`0x80026098`). None runs between the formation roll's raise (`0x8005205C`) and `FUN_8004E568`, so the Rim Elm ambush pays nothing ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#no-writer-clears-the-word-before-the-results)); no state reaches that victory to confirm it. |
| What does the special-battle word `_DAT_8007BAC0` suppress, and who makes a fight unescapable? | resolved (spoils, absorb, spell XP and monster flee; the formation row's header byte) | `disassembly` | Whole-word readers: `FUN_8004E568` zeroes gold (`0x8004F0AC`) and EXP (`0x8004F274`) and skips the drop (`0x8004F480`); `FUN_8004AD80` skips the steal (`0x8004B48C`); `FUN_801DDB30` skips spell XP (`0x801DE450`); `FUN_801E91E8` answers an absorb as known (`0x801E9224`); `FUN_801E9FD4` drops a granted monster flee (`0x801EA994`, after the roll). Op `3E FF` writes no escape flag (`0x801E070C..0x801E0788`, PROT 0897); `ctx+0x287` is the row's `record[+0]` (via `0x8007BD60` bit 7). The Rim Elm ambush row carries `0` (escapable; engine: `rim_elm_ambush_disc`). |
| Why do three-on-one formations sit `+13` in Z? | resolved (the per-round recentre `FUN_801DB318`) | `capture` + `disassembly` | The battle flow runs `FUN_801DB318` at every round start (`0x801D0EE4`) and on the ring's first cancel (`0x801D11E0`): it squashes an axis wider than `0x800` and subtracts the centroid `((max + min) as u32) >> 1`, which is `-13` for `z = -825 ..= 800`. Balanced formations read their authored rows. Engine `World::normalize_battle_formation` ([battle.md](../../../subsystems/battle.md#stage-seats-fun_800513f0-placement-tables)). |
| What does a downed party member play? | resolved (knockdown, then entry `7`, then entry `8`) | `capture` + `disassembly` | The tag-`4` commit at HP `0` stages entry `7` for a party seat (`0x8004BEA8..0x8004BEE0`), the tag-`7` commit stages `8` (`0x8004BF18..0x8004BF24`), and the tag-`8` commit raises `+0x1DC` bit 3 (`0x8004BF34..0x8004BF4C`); entry `8` - root speed `0`, the downed kneel - re-commits at each natural end. Three states read `+0x1D9 = +0x1DA = 8` with `+0x1DC = 8`. Engine `world::battle::clip_ladder` ([battle.md](../../../subsystems/battle.md#the-commits-clip-tag-ladder)). |
| What does `FUN_8004DC68` do? | resolved (the near-camera ghost pass) | `disassembly` + `capture` | Every battle frame (`jal` at `0x80047124`) it sets `+0x8 \|= 0x83000000` (semi-transparent, blend `3`) on bodies within `dist/4` of a point on the camera's view axis and ghosts a caster's side during states `0x28..0x2E`; a RAM replica matches 277 of 279 seated slots. Engine `camera_ghost_pass`, drawn on both hosts ([battle.md](../../../subsystems/battle.md#the-near-camera-ghost-pass-fun_8004dc68)). |
| What does `FUN_801F0450`'s tail do? | resolved (the Auto command's art insertion) | `disassembly` | `0x801F0B4C..0x801F1274` walks the character's art-animation bank (`0xD0` stride) from record `rand() % 5 + 0xB` and splices learned arts' arrow strings over the end of the queue the spend loop wrote, paying from a local copy of the Spirit gauge `actor[+0x170]` that is never stored back. The per-arrow cost is halved under record `+0xF8 & 0x800` (`0x801F0D00`), the routine's only test of that bit. The pool arm and its tail run only for a slot whose `ctx[+0x266 + slot]` Auto flag is set (`0x801F0704`) ([`battle-action-helpers.md`](../../../subsystems/battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274)). |
| Does the tag-`0x67` streak ribbon have a caller outside the move-FX dispatcher? | resolved (yes, the per-clip pass of `FUN_8004CE2C`) | `disassembly` | Gala's tag-`0x67` arm (`0x8004D1E8..0x8004D248`) calls `FUN_801E1D98` with the target's seat vector `+0x3C` (`addiu a0,s1,0x3c` at `0x8004D220`) and the literal trail id `0xC` on every frame the clip cursor sits in `0xB0..=0xF0` ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What is `ctx[+0x25]`? | resolved (the round's skip count) | `disassembly` | Actors the round passes over without acting: `0x801DAB84` clears it (`sb zero,0x25` in the delay slot of `jal FUN_801DABA4`) and the dead-slot sweep bumps it (`0x801DAC2C`). Every other `sb ...,0x25(...)` in PROT 0898 stores a GPU-packet `u` / `v` byte; the round counter is `+0x28A`. The action SM's round-end bound subtracts it ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What does `0x801F696C` gate? | resolved (the strike loop's per-frame swing drift) | `disassembly` | `FUN_801EED1C` clears it at its head (`0x801EED88`); the Miracle arm (`sw` at `0x801EF5B8`, a `j` delay slot), the Super tail match (`0x801EFBD4`) and the head of `FUN_801F0450`'s auto-fill arm (`0x801F0518`, not its art tail) set it. Its one reader, `lw` at `0x801E3840`, arms the per-frame drift of the actor and its target along their facings when the committed clip carries a header byte and the latched clip is outside `0x10..=0x1A` ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What does `FUN_801DABA4`'s first loop do to a dead actor? | resolved (zero the key, clamp Spirit, count the skip, refund the Item) | `disassembly` | For a slot with `+0x14C == 0` and an unspent key: key zeroed (`0x801DABF8`), Spirit `+0x170` clamped to 100, `ctx[+0x25]` bumped, and a staged Item (`+0x1DE == 1`) refunded through `FUN_800421D4(+0x1DF, 1)` (`0x801DAC44..0x801DAC5C`). Its tie list is biased: a seat that raises the maximum is entered twice, so the first seat above 0 at the top key wins `2 / (ties + 2)` (`0x801DAC7C..0x801DAD60`). |
| What does battle state `0x5A` do? | resolved (the arts target cursor) | `disassembly` | Left / Right walk `+0x1DD` through `FUN_801D8D00` (`0x801D21D4..0x801D2268`) after the arts entry; nothing pre-picks the target ([`arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md)). |
| Does the same arm do anything else? | resolved (it returns a thief's loot) | `disassembly` | When a monster that stole dies, the item goes back to the bag with a "took" (`0x80077A38`) or "recovered" (`0x80077A4C`) caption, or "recovered all" (`0x80077A70`) when `ctx[+0x18]` already reads `0x5B`. PROT 0941 fills the stolen band at `0x801C8FE0`. |
| How many writers does `ctx[+0x28B]` have? | resolved (five) | `disassembly` | The four SCUS raises plus the tick's own clear, `sb zero, 0x28B(v0)` at `0x801E263C` in `FUN_801E2524` (PROT 0898). Only the MIRACLE raise (`0x8004B7D0`) and the side-array raise (`0x8004B840..0x8004B868`) fire the fixed cue; the HYPER default matches the art byte `actor[+0x1DF + ctx[+0x15]]` against `0x1C..0x1E` and coin-flips through `jal 0x80056798` at `0x8004B91C`. |
| What is `FUN_801F44A0`? | resolved (the floating damage-number ring push) | `disassembly` | `(value_i16, seat_u8)`: value at `ctx[+0x83C + cursor*4]`, seat at `ctx[+0x318 + cursor*2]`, `ctx[+0x85C + cursor*4] = 0`, then the cursor `ctx[+0x262]` bumps and folds `mod 8`, `ctx[+0x273]` counting pushes. `FUN_801E09F8` inlines the block at `0x801E1898..0x801E1918`; PROT 0955's Kiss of Death calls it to show its literal `1`. Not the Point Card clamp. |
| What are the battle applier's 132 selectors? | resolved (116 of them are the epilogue) | `disassembly` | Jump table `0x80014FA0` holds 132 slots over 15 distinct targets; 116 point at the shared epilogue `0x800421A8`, so no "stat-up / status-clear / queue-end / item slot" family sits above `0x0E`. The one body above `0x0E` is slot `0x82` at `0x800421A0`, the Incense window top-up `FUN_80046870` (port `top_up_cooldown`; not a brightness ramp). Decoded arms: `0x08`, `0x0A`, `0x0B..0x0D`, `0x0E`. See [`battle-formulas.md`](../../../subsystems/battle-formulas.md). |
| What does `FUN_801E09F8`'s hit arm write? | resolved | `disassembly` | The `+0x1DC` writes are **ORs**, not stores (`|= 4` at `0x801E19D8`, `|= 1` at `0x801E1A18`); the face store carries no `+0x800`, so the victim turns **toward** the attacker; and the reaction pick has three legs. Port `effect_child_hit`. |
| Which band routine allocates a battle seat? | resolved (PROT 0940's `0x50` / `0xAE`, and only that one) | `disassembly` | It claims `actor_table[ctx[+1] + 3]`, copies the monster-record pointer into `0x801C9348[seat]`, and seeds `+0x16C = 0`, `+0x1DE = 2`, `+0x1DF = 0x50`, `+0x1DD = 9` plus an HP copy. The `0xAE` arm then coin-flips one of `HP 1` / `MP 0` / `ATK 1` / `AGL 0x20` onto the clone or the caster: the "nine stores in two passes" are two mutually exclusive branches. |
| Is `FUN_801F6B24` one walk or two? | resolved (**two** dispatchers picked by one word) | `disassembly` | `beqz _DAT_8007BAC0` at `0x801F6BA8` selects between a 19-arm field-restore table at `0x801F6AD8` (`sltiu 0x13`) and a 12-arm `int.tim` panel-still table at `0x801F6AA8` (`sltiu 0xC`). Both start at phase 2; SCUS's `FUN_80025358` owns states 0 and 1. An ordinary battle teardown takes the field-restore table - four 64x256 uploads at `x = 384 / 448 / 512 / 576`, one hit each - and the panel-still table records zero (residency-gated counts: an ungated breakpoint at the same slot-B VA also fires on whatever else occupies the slot). |
| What is `FUN_8001E890`'s gate? | resolved (the load-state word `gp+0x6AC`, not the game mode) | `disassembly` | `lw v1,0x6ac(gp)` at `0x8001E900` forks three ways: `0` read the entry, decompress and register; `2` re-sum, decompress and register; `1` register only. Twelve writers keep the register-only arm away from a reused buffer - `FUN_80016230` zeroes the word on every mode step outside 2/3 (`0x800163B4`), PROT 0978's post-battle restore writes `0` then `2`, and the core reset, the minigame warp and the field overlay write `0`. Not `0x8007B83C`: that is `gp+0x524`, the game mode ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What is battle context `+0x276`? | resolved (the side-band applier's **stage** byte) | `disassembly` | Its writers are `FUN_801DABA4` (`0x801DAD6C`), `FUN_801E295C` (`0x801E49F4`) and the applier SM `FUN_801F12D0`; no tutorial routine writes it. Both CD-XA cue arms test it, and the summon modules poll it before raising their own head cue, so it is open by construction when a cast wants it. Fed from a tutorial flag, it silences the melee sting in those battles. |
| Which battle-action state owns the only arm that reaches `FUN_801F3990`? | resolved (state `0x3D`, and an **item** is the door) | `disassembly` + `capture` | One reference disc-wide, the `jal` at `0x801E3E04` in action-SM table slot `0x3D` (base `0x801CED44`, word at `0x801CEE38`): the Spirit / Item wait state, entered only from `0x3C`, whose `sb v0, 7(v1)` at `0x801E3B60` is unconditional (the one branch, `sltiu v0, v0, 3` at `0x801E3B28`, rejoins above it at `0x801E3B40`). The Magic arm `0x801E2EB0` reaches `0x3C` only for a class byte `< 0x14` **and** a spell id `< 0x65` (`sltiu` at `0x801E2EF4`), which the player Seru block cannot satisfy. [details](../../../subsystems/battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state) |
| What does `FUN_801D84C0` build? | resolved (the four **battle-result messages**, not party panel labels) | `disassembly` | Its two arms copy (`FUN_8003CA78`) and append (`FUN_8003CAC4`) pool strings at `0x801F4C38..0x801F4CC4` in PROT 0898 into `ctx+0xA9` / `+0x129` / `+0x159` / `+0x189`: a victory line with its spoils sentence, a defeat line, and the two escape outcomes. `FUN_8003CBF8(buf, 0xC1, 1)` (`0x801D86A4` and siblings) locates the `0xC1` **name escape**, not a width, and every patch writes the **first** seat's id: a lone lead is named, a party is the lead's team. [`live-audit-triage/clusters-structures-remainder.md`](../../../tooling/live-audit-triage/clusters-structures-remainder.md#result_subject-builds-the-battle-result-messages) |
| What is `FUN_801D32BC`? | resolved (the command window's **member cursor**, not a turn order) | `disassembly` | Six `jal` sites in PROT 0898: the round reset `0x801D8910`, `FUN_801D388C`'s case `0x10` (back, `0x801D4010`), `0x11` (forward, `0x801D4128`), `0x21` (back, `0x801D4750`) and its tail pair `0x801D5690` / `0x801D56A0`. Initiative orders execution; the slot scan orders commands. Port `engine-core::world::battle::member_step` (the backward step) and `engine-battle-menus::battle_input`. |
| What is `FUN_801E91E8`? | resolved (the already-learned-Seru check of the killing-blow absorb) | `disassembly` | 0898 `0x801E91E8..0x801E92D8`: the 1-based position of Seru `id` in the acting character's learned-spell list (`0x80084140 + char * 0x414 + 0x704`, compared as `id - 0x80`), answering `1` when the slot is `>= 3`, carries no Ra-Seru (`ctx[+0x25F + slot]`) or `_DAT_8007BAC0` is set. Its one caller is the absorb in `FUN_801EC3E4` ([`battle.md`](../../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4)). |
| What does `ctx[+0x269]` hold? | resolved (the Seru the killing blow absorbed) | `disassembly` | The Done band reads it at `0x801E6224` and teaches it through `FUN_801E92DC` at `0x801E6234` in the same action - the absorb's grant, not a route into the capture cinematic `0x68..0x6B` ([`battle.md`](../../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4)). |
| What is state `0x3E`'s class-5 arm? | resolved (the gauge-extension item's presentation, not a Spirit arm) | `disassembly` | `0x801E3E80..0x801E4018`, taken for committed effect class `5` (the item that extends the gauge for one battle): raises HUD elements `0x0F` / `0x52`, draws `(rand() % 2) * 2` for the camera variant (`jal 0x80056798` at `0x801E3F2C`), stages `min(0x120, base * 7 / 5 + 8)` and the actor's spirit `+8`, or `+10` with ability bit `0x200`, capped at `100`. |
| What is action tag `0x22`? | resolved (a knockout taunt) | `disassembly` | `0x801E5594..0x801E5658`: a monster whose attack left its target at zero HP stages its tag-`0x22` entry (`+0x1DC \|= 2`) while a party member still stands, so the wiping blow plays none; 166 of 186 records carry no `0x22` entry ([`battle-action-exit-gates.md`](../../../subsystems/battle-action-exit-gates.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)). |
| Which `FUN_801D5854` case-6 arm a running fight takes, and where `ctx[+0x6DA]` is seeded | resolved | `capture` + `disassembly` | [details ↓](#the-in-fight-action-framing-and-the-yaw-counter-ladder) |
| Who calls the battle on-screen test `FUN_8005126C`? | resolved - exhaustive negative | `disassembly` | [details ↓](#who-calls-the-battle-on-screen-test-fun_8005126c) |
| Why a disc-booted port fight never showed an enemy special | resolved (the boot catalog lacked the disc's monster-special ids) | `capture` | The picker rolls Gimard's `+0x21` Tail Fire (`0x27`, off the `battle_gimard_tail_fire_a` RAM) on half its turns, and `take_monster_turn` discards a spell its catalog lacks: `SpellCatalog::vanilla()` has no `0x27`, and its placeholders collide with real ids (`0x26` at 9 MP over Thunderbolt's 18). The boot catalog fills the block below `0x81` from the disc table; see [`battle-action/inner-dispatch.md`](../../../subsystems/battle-action/inner-dispatch.md#the-monsters-cast-is-only-as-real-as-the-catalog). |
| Fade-actor hold word `-1` - "no hold" or "hold until killed"? | resolved (hold until the actor is killed) | `disassembly` | [details ↓](#the-fade-actors-hold-word) |
| Per-spell magic power / multiplier | resolved (mechanism + roll ported) | `disassembly` | [details ↓](#per-spell-magic-power--multiplier) |
| MP-cost ability-bit priority (half vs quarter) | resolved (re-read against the instructions) | `disassembly` | [details ↓](#mp-cost-ability-bit-priority-half-vs-quarter) |
| Action-SM state `0xFF` treated as battle end by the port | resolved (path was live-reachable; port fixed) | `disassembly` | [details ↓](#action-sm-state-0xff-treated-as-battle-end-by-the-port) |
| What does the battle overlay's private PRNG `FUN_801D0290` feed? | resolved (nothing in the battle model - it shapes one effect ribbon) | `disassembly` | All five draws sit inside `FUN_801CFA48`, the lightning effect-ribbon emitter (the `0x2000` arm of `FUN_8001ADA4`'s multi-target case; PROT 0973's dev harness labels it `THERNDER1`): inner / outer half-widths, a 1-in-8 heading kink, the per-segment turn and the advance length. The state word `0x801F6950` is re-seeded every call at `0x801CFC18` from `param[+0x1C] >> 2`: a shape hash, not a stream. `0x801CFB94` is a branch label inside that routine, not a function (a slot-A VA collision with an entry in PROT 0970). |
| Is `0x801F6950` read across overlays (the `overlay_0897_*` dumps)? | resolved (no - three machine references on the disc, all in PROT 0898) | `disassembly` | The field overlay's content ends at `0x801F3818`, below the word. Three of the four `overlay_0897_*` hits are the address as an *instruction* address in a mis-based print; the fourth is the seed store re-keyed by `0x167E8` into `FUN_801CFA48`. |
| What calls `FUN_801E91E8`, and what reads its result? | resolved (one `jal`, and half the result is unconsumed) | `disassembly` | Its single call site is `0x801EE2C0` inside `FUN_801EC3E4` (PROT 0898), and the routine contains zero data words. The unconsumed half of what it returns is `ctx[+0x269]` - staged and never read on the capture leg. Row in [`functions/battle.md`](../../functions/battle.md). |
| What is the battle attack angle `ctx[+0x6D2]`? | resolved (a bounded framing term, zeroed after the first hit) | `disassembly` | It holds `[0, 0x800]`: term `0` frames the strike face-on and the from-behind case contributes `atk / 32`. The battle SM zeroes it at `0x801EC888` once the first hit lands, so it shapes the approach, not the exchange. |
| Which spells are `0x27` and `0x81`? | resolved (`0x27` Tail Fire, `0x81` Gimard / Burning Attack) | `disassembly` | The two ids are in different spaces. `0x27` is the enemy special *Tail Fire*; `0x81` is the first player Seru-magic id, whose loader-B call `FUN_8003EC70(0x81 - 0x79)` (`jal` at `0x801E463C`, `addiu a0,a0,-0x79` in its delay slot) pages extraction PROT 903: the loader adds raw `0x381` (`0x8003ECC4`), and `8 + 0x381` is raw `905`. |
| What is battle `ctx[+0xD]`? | resolved (a four-value ladder whose arms compose like two bits) | `disassembly` | `FUN_801D5854` compares the byte against `1`, `2` and `3` (`0x801D6510..0x801D6540`, again at `0x801D6698..0x801D66C4` and `0x801D689C`): `1` and `3` add `0x800` of camera yaw; `2` and `3` add `0x80` of pitch **and** store `TR.y = 0x400` - a literal, not a `0x100` drop (`li v1,0x400` / `sh` at `0x801D6564` / `68`). No arm tests a bit, so a value above `3` changes nothing. Nothing in any arm writes a Z angle. See [`battle-action.md`](../../../subsystems/battle-action.md#the-three-movers). |
| What are battle `ctx[+0x17]`, `ctx[+0x18]` and `ctx[+0x19]`? | resolved (a once-per-action teardown latch, a HUD element id, and a per-battle Spirit latch) | `disassembly` | `ctx[+0x17]` is the action teardown's once-per-action latch and `ctx[+0x18]` the id of the HUD element that action raised, both at `0x801E2F50`. `ctx[+0x19]` is read at exactly one site, `0x801E61CC`, which unloads HUD elements `0x0F` / `0x52` - so it latches "Spirit was used this battle" and nothing else. |
| What is battle `ctx[+0x270]`? | resolved (`FUN_801D5854`'s second camera ramp) | `disassembly` | Written over `0x801D5960..0x801D59B8` and read by one consumer, case 8's death re-frame. The clamp is `sb`-truncated, so values above a byte wrap rather than saturate: the behaviour to port. |

<a id="the-action-sms-idle-request-keeps-a-playing-idle"></a>

### Idle request while an idle plays

Grade: `disassembly` + `capture`. The port answers the action SM's `FUN_801D5854(seat, 6..9)` calls with an idle request on the body (`World::apply_battle_pose`). Retail's routine is the battle camera: across `overlay_battle_action_801d5854.txt` its stores go to its own frame and the battle context's framing words, none to the actor's `+0x1D9..+0x1DC` or the node's cursor `+0x68`, so a request never moves a body's idle.

The idle's phase is the loader's. `FUN_800513F0` draws one `rand()` per seated body and stores `(rand() % frames) << 4` into the node's `+0x68` (`jal 0x80056798` at `0x80051544`, `sh v1,0x68(s1)` at `0x80051574`; the monster twin from `0x800518D0`). `World::seat_battle_setup_idle` seats clip `0` at that draw when the loader installs the clips, and the SM's requests keep the loop; held until a body's first request, every body would sway in step and jump to its drawn phase on its first turn.

The phase also decides when a cast starts. A clip staged under neither `+0x1DC` stage bit commits only from the anim tick's natural-end path (`FUN_80047430` to `FUN_8004AD80` at `0x80047B54`), so a Spirit or Magic band waits out what is left of its caster's idle cycle; a loop restarted at keyframe `0` holds the commit for most of a cycle. Per-tick traces of the pad drives show the restart as their first divergence: it holds Noa's opening Magic (clip `0x11`, state `0x48` ending at tick `133`) eight ticks and the heals' Spirit band `0x3D` (clip `9`) two.

On the image channel `battle_uru2_nurga_heal_mid_cast` reads `.999` and `battle_rugi_puera_v2_strike` `1.000` with the seat; eleven pad-driven rows read lower on the shifted history, `battle_tunnelc_xain_bloody_horns_mid_cast` the most (`.797`).

A pinned replay opens its fight with no setup draws, so its opening turn's idle phase is its own. Retail's phase cannot be read from the capture's RAM, because the commit it depends on is far more than sixteen passes back.

On `battle_bylon_theeder_v2_thunderbolt_mid_cast` the phase moves the harness's undrift search, not the cast: a round eight units of residual nearer moves Gala's seeded ground and the box the displayed walk starts from. The search keeps a round only when it is `UNDRIFT_MIN` nearer, and the still reads `.999` ([retail-compare](../../../tooling/retail-compare/battle-walks.md#a-push-the-capture-already-holds)).

The `super_queue_replace_*` drives meet the Attack arm's seed pass on its yaw rung rather than gating it on `ctx[+0x87C]`, which counts from the acting seat's last idle re-commit (`0x8004BF50..0x8004BF78`). A caster idling in the capture band's entry `0x6E` is seated on the capture's cursor, as in `0x6F..=0x71` ([retail-compare](../../../tooling/retail-compare.md#battle-states)).

<a id="battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose"></a>

### Battle end: results timeline and victory pose

*Status:* resolved. Evidence: `disassembly` + `capture`.

`FUN_8004E568` runs every frame the battle-end signal is `0xFE`, the battle exits on
`ctx[+0x6CE] >= 0x43`, and the fighter in the **acting slot** `ctx[+0x13]` plays the victory pose.

- `FUN_80046A20` stops stepping the action SM once `DAT_8007BD71 == 0xFE` (`0x80047040`) and calls
  `FUN_8004E568` every frame (`0x800470D0..0x800470E8`); the exit test is `slti v0,v0,0x43` on
  `ctx[+0x6CE]` (`0x80046DAC`).
- `_DAT_8007BD2C` doubles as the sequencer's phase word (jump table `0x800152FC`): `0 -> 2 -> 4 -> 5`
  through two CD loads for a victory; a wipe's `5` lands on the annihilated arm directly.
- The results frame stages the pose into `+0x1DA` of the seat `ctx[+0x13]` names. The action SM's
  victory arm writes that seat last: `FUN_801E295C`'s `s5` is `ctx + 0x11` (`0x801E2994`), so its
  `sb v1,0x2(s5)` stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) are `ctx[+0x13]` stores, which a
  search for `0x13(` offsets misses.
- Timeline on `rim_elm_gimard_victory` (PCSX-Redux poll, N = 1): signal v322, results v402, exit fade
  v657, exit v723.
- The three-member `noa_levelup_banner` state reads `ctx[+0x13] == 0` with seat 0 carrying pose `0x14`
  while Noa levelled: Vahn landed that fight's last action.

Port: `world::battle::victory`. Owning page:
[battle.md](../../../subsystems/battle.md#battle-end-retails-way---the-results-sequencer).

<a id="formation-species-limit---what-the-battle-setup-does-with-3-distinct-monster-ids"></a>

### Formation species limit

*Status:* resolved. Evidence: `capture` (write watchpoints + cell readback + heap walk; the rebuild
loop also read in disassembly).

A formation `[a,b,c]` of three distinct species loads as `[c,c,a]` on half of all rolls and verbatim
(three streamed blocks) on the other half.

- **The loop.** `FUN_80055B6C` (`0x80055C80..0x80055D2C`) counts copies of `cells[0]`, holds "the
  other species" in a **single register**, and behind a coin flip (`FUN_80056798() & 1`) rebuilds the
  cells as `[other x n, first x m]`: for two species an exact multiset swap (the species-order
  shuffle). Retail authoring never exceeds two.
- **Three species.** The third overwrites the register: the middle id vanishes and the last is
  duplicated.
- **Capture.** `autorun_formation_cell_writers.lua` (write PCs `0x80055D14/18`): installs of
  `[133,151,94]` / `[94,133,151]` / `[151,133,94]` / `[32,34,14]` all read back `[c2,c2,c0]` at battle
  main, seat 1 sharing seat 0's record pointer, in both the map03 and rikuroa contexts.
- **Verbatim side.** All three blocks stream, so an over-budget trio is a probabilistic battle-load
  hang (freeze captures: the heap-budget section of [`battle.md`](../../../subsystems/battle.md)).
- **Randomizer.** The safety pass `enforce_species_limits` (`crates/patcher/src/encounter.rs`) caps
  every random formation at 2 distinct species and the disc's authored heap-cost maximum.

<a id="who-calls-the-battle-on-screen-test-fun_8005126c"></a>

### Callers of the on-screen test `FUN_8005126C`

*Status:* resolved - exhaustive negative. Evidence: `disassembly`.

Nothing calls `FUN_8005126C`, nor two of its neighbours; no draw pass consumes its verdict.

- **The sweep.** A five-form sweep of `SCUS_942.54`, all statically based overlay images and the raw
  bytes of every extracted `PROT.DAT` entry finds no reference to `0x8005126C`: no literal address
  word (so no dispatch table and no actor template), no `jal`, no `j`, no PC-relative branch, no
  `lui`+`addiu` materialisation
  ([`address-reference-scan.md`](../../../tooling/address-reference-scan.md)).
- **Same result** for the passive-name draw `FUN_80035274` and the angle tween `FUN_80050D40`. Each
  follows a clean `jr ra` epilogue whose delay slot closes the previous frame, so they are entry
  points, not interior labels; `FUN_80050D40` is a frameless leaf, the other two open frames.
- **`FUN_80025054`** is the same finding one level up: a template tick whose template record
  `0x80070614` nothing materialises. Its table was swept whole (a record reached as `base + index` is
  not a materialisation pair): the head `0x800705FC` is named once, in the field overlay, and handed
  straight to the allocator as one record.
- **Positive controls** the scan reproduces: the template word for `FUN_8004DA00` at `0x800767FC`, the
  21 `jal` sites of the billboard projector `FUN_800195A8`, an intra-function branch target inside
  `FUN_8005126C` itself, and the menu overlay's sub-screen pointer table at `0x801E4F40`.
- **Limits.** An LZS-compressed PROT entry would hide a reference (overlay *code* is stored raw, so
  the images callers live in are covered), and an address assembled in more than two instructions is
  not a `lui`+`addiu` pair.
- **The one positive.** `FUN_8004DA00`'s spawner is the battle scene-loader `FUN_800513F0`.

Port: `battle_on_screen` is inert by design. The three rows are unreachable retail code, settled
under the ignore list's `unreferenced` section
([`worklist-classification.md`](../../../tooling/worklist-classification.md#the-reachability-claim)).
Write-ups:
[`battle.md` § Unreferenced SCUS entry points](../../functions/battle.md#unreferenced-scus-entry-points).
The closed list of retail-unreachable port anchors, SCUS and overlay alike, is on
[`address-reference-scan.md`](../../../tooling/address-reference-scan.md#the-retail-unreachable-set).

<a id="action-sm-state-0xff-treated-as-battle-end-by-the-port"></a>

### Action state `0xFF`

*Status:* resolved. Evidence: `disassembly` (retail half); the port path is live-reachable and fixed.

Retail `0xFF` is the **round boundary**, not the battle's end: its only writer is the non-wipe arm of
the `0x5A` end-of-action gate (`li v0,0xff` / `sb v0,0x7(a2)` at `0x801E67DC` / `0x801E67E4`, the only
`0xFF` store to `ctx[+0x07]` in `FUN_801E295C`), and wipes signal through `DAT_8007BD71 = 0xFE`
(`sb v0,-0x428f(v1)` at `0x801E6674`) without writing a state byte. Mapping `0xFF` to
`battle_end(BattleEndCause::MonsterWipe)` grants a spurious victory (loot and XP) after one round with
both sides standing.

- **Why a live battle reaches it.** The counter is the action context's **turn cursor** `ctx[+0x1A]`
  (`BattleActionCtx::turn_cursor`), not an actor-record field; `Begin` seeds it from the
  formation-advantage byte, never from `ctx.queued_action`. The gate's non-wipe arm bumps it and
  compares against `party_alive + monsters_alive` (`0x801E679C..0x801E67CC`: `ctx[+0x1A] + 1` against
  `ctx[+0x00] + ctx[+0x01] - ctx[+0x25]`), so the threshold is reached once each living combatant has
  acted.
- **Dispatch.** The gate runs whenever a driver leaves the SM parked at `EndOfAction` across a tick
  (after a folded monster spell cast, after a Sleep / Stone skipped turn), so the first round of any
  battle that leaves both sides standing reaches the boundary.
- **Port.** `ActionState::RoundEnd` hands control back through `EndOfAction`; the retail body
  (`ctx[+0x28A]` round bump, `FUN_801F45A4` settle) runs host-side, and `battle_end(..)` fires only
  from retail's `0xFE` paths (the `0x5A` wipe arms, the escape teardown `0x66`). Regressions:
  engine-vm `full_round_with_both_sides_alive_does_not_end_the_battle`, engine-core
  `round_boundary_state_is_not_a_spurious_victory`.

Owning page:
[battle-action.md](../../../subsystems/battle-action/state-table.md#0xff-is-the-round-boundary-not-the-battles-end).

### The in-fight action framing and the yaw-counter ladder

*Status:* resolved. Evidence: `capture` + `disassembly`.

Of `FUN_801D5854` case 6's two arms, the `0x801D64C4` arm films every ordinary action - party and
monster alike - for the whole of a running fight.

- **The fork byte** `DAT_8007BD71` (`0x801D5CEC..0x801D5CF4`) is the battle-end signal and reads `0xFF`
  until a wipe or an escape. Not a party / monster split:
  [re-do-not-re-walk.md](../../re-do-not-re-walk/battle-presentation.md#the-case-6-party-arm-is-the-battle-over-framing).
- **The pose.** `pitch 0`, `yaw = (ctx[+0x6DA] − actor[+0x46]) & 0xFFF`,
  `TR = (0, 0x500, ctx[+0x6D0])` (the depth prescaled by `FUN_801D829C`), focus the negated
  `actor[+0x34/+0x38]` pair with the height left at zero; then the `ctx[+0xD]` style tweaks (`1`/`3`
  add a half turn; `2`/`3` set `TR.y = 0x400` and add `0x80` of pitch) and the character-`4` override.
- **Yaw-base seeds** (`ctx[+0x6DA]`, each read off the instruction): `sh zero,0x4(s7)` in the
  round-begin arm (`0x801E2B40`); `li 0x800` in the `0x0C` seed arm (`0x801E2CF8`); `li 0x200` beside
  the `ctx[7] = 0x14` store (`0x801E2F20`); and `FUN_8004E13C`'s `(rand() % 2) << 11 + 0x280`
  (`0x8004E288..0x8004E2B0`) under a three-way gate - argument `2`, `ctx[+0x243] != 2`,
  `ctx[+0x13] < 3` - whose argument is the committed clip's header byte `+0x87` from `FUN_8004AD80`
  (`0x8004BE18..0x8004BE2C`).
- **Per-frame advance.** The prologue adds `max(1, 4 × frame_step / 3)` (`0x801E29E4..0x801E2A24`).
  `battle_melee_hit_spark` reads `ctx[+0x6DA] = 0x298` mid-art: `0x280` plus 24 frames of it.
- **Captures.** Three PCSX-Redux `.sstate` captures in `ctx[7] == 0x19`, Gaza (seat 3) acting:
  `TR (0, 1280, 5324)` = `prescale(0xD00)` with `ctx[+0x6D0] = 0xD00` in all three; focus
  `(−433, 0, −291)` / `(785, 0, −39)` / `(0, 0, −1490)` against Gaza's `+0x34/+0x38` of `(433, 291)` /
  `(−785, 39)` / `(0, 1490)`; the `ctx[+0xD] == 2` capture at pitch `0x80` over `TR.y = 0x400`; and in
  each the live yaw eight units behind `(ctx[+0x6DA] − actor[+0x46]) & 0xFFF` (`1657` vs `1665`,
  `1412` vs `1420`, `574` vs `582`) - the per-pass re-arm chasing a counter that moves.

Port: `legaia_engine_battle_vm::battle_cam_script` - `ActionFraming::battle_over` names the fork byte,
`action_framing` drops the focus height, and `BattleCamera::observe_action_state` applies the seed
ladder on the action-state edges, the edge into `0x1E` standing in for the swing-clip commit (the
animation player does not expose the clip header byte).

### The fade actor's hold word

*Status:* resolved. Evidence: `disassembly`, re-read against the listing.

A hold of `-1` means **hold the landed colour until the actor is killed** (`FUN_80020C14`,
`80020c14.txt`).

- `a1 = actor + 0x7C`, so the start delay is `+0x98`, the hold `+0x9A` and the duration `+0x9C`.
  While the delay is positive the tick returns `-1` (`0x80020C28..0x80020C54`).
- After the duration goes negative the tick sets `actor[+0x62] |= 0x100` (`0x80020C88`), then
  `lh v0,0x1e(a1); bltz v0,0x80020cd4` (`0x80020C90..0x80020C98`): a negative hold skips the
  countdown and the tick goes on ramping and drawing.
- A non-negative hold counts down by the frame step and, once it is no longer positive
  (`bgtz` at `0x80020CB4`), sets `actor[+0x10] |= 8` (finished, `0x80020CC4`) and returns `-1`
  (draw nothing).
- So the escape white-out holds until the battle unloads, and the summon flash-in until `0x34` kills
  it.
- Port: `engine-system::fade::FadeState::step`.

### Per-spell magic power / multiplier

*Status:* resolved - mechanism decoded, kernels ported and wired

A summon's "power" derives from caster / summon battle state, not a static per-spell scalar (SCUS
spell-table `+5..+8` are zero). Damage runs the three-stage chain `FUN_801dd0ac` roll →
`FUN_801dd864` scale → `FUN_801ddb30` finish; the per-move power table at `0x801F4F5C` belongs to
monster special attacks, not to magic or party arts.

**Where the magnitude is applied**

- Each module's **tick body** applies it, not its stager: the `actor+0x14c` write is in the
  `ctx+0x279` phase machine the `0x801CF4EC` table arms. PROT 0903, 0910 and 0913 are damage modules
  (per-module classification, PROT 0909 included: [`cast-module.md`](../../../subsystems/cast-module.md)).
- Not the 7-entry jump table `FUN_801f2d68` reads (`jr *(0x801F69D8 + state*4)`): that is PROT 0900
  file offset 0, five entry points into one per-frame routine that lerps move-VM anim banks
  (`FUN_8003ce9c` / `ce64` / `ceb8`) into GPU packets at scratchpad `0x1F800314`, with no `mult` /
  `div`, `actor+0x14c` write or power read.
- Damage bodies call `FUN_801dd0ac` (`a0` = per-summon move-type const `0x10..0x12`, `a1` = a baked
  `7` on the player half, `a2` = target slot), clamp in one of
  [three shapes](../../../subsystems/cast-module/damage.md#the-three-clamp-shapes), accumulate the popup at
  `actor+0x10`, then subtract.
- Two bodies heal, each a closed form over the caster's per-magic **level** byte (a 32-slot search
  of `actor[+0x1DF]` in the id list at `+0x705`, parallel byte at `+0x729`):
  PROT 0905 (Vera) restores `record[+0x729 + slot] * 0x20 + 0xe0`, clamped to the `+0x14C` / `+0x14E`
  pair, skipped at `HP == 0` or `+0x16E & 4`, pushed to `+0x10` as a negated popup at `0x801F7D0C`;
  PROT 0911 (Orb) restores `(level << 6) + 0x1c0` over the party row. Both unlock a status cleanse
  at level `>= 3`. Neither is `(power_byte << 5) + 0xe0`.

**The roll (`FUN_801dd0ac`, `overlay_battle_action_801dd0ac.txt`)**

- Summon path (attacker slot `7`, the summon creature's seat in `DAT_801C9370`): `roll = rand %
  (INT@+0x168 + 1) + HP@+0x14c + DAT_801C9370[ctx+0x13]_INT * 2`, the `HP` and `INT` being the
  creature's and the second `INT` the caster's, minus the defender's mitigation:
  `bne a1,7` at `0x801DD104`, `lhu 0x168(s1)` + `div` + `mfhi` at `0x801DD114..0x801DD148`,
  `lhu 0x14C(s1)` unshifted at `0x801DD16C`, the caster's `lhu 0x168` doubled at
  `0x801DD170..0x801DD17C`, and a store of `2` to `0x80084448` on the way (`0x801DD178`). The
  non-summon path takes two draws: `rand % ((power >> 2) + 1) + rand % ((INT >> 1) + 1) + (HP >> 8) +
  power + INT * 2` (`0x801DD18C..0x801DD25C`).
- The non-summon path reads the 26-byte-stride move-power table at `0x801F4F5C` (static battle-overlay
  data, PROT 0898; parser `legaia_game_tables::move_power`) through the 128-byte id → index map at
  `0x801F4E63` (`param_1 = map[actor[+0x1df]]`). The record (`+0` power, `+0x0a` impact selector,
  `+0x0b` trail page, `+0x0d` sound cue, `+0x12` / `+0x16` effect-id lists, `+0x0c` an unread designer
  tag) is on [`move-power.md`](../../../formats/move-power.md).
- The map covers 44 spell-table ids: idx `0x10..=0x2b` the named monster special attacks
  (`0x25..=0x74`), idx `0x01..=0x0f` unnamed enemy-attack tiers (`0x04..=0x07` / `0x12..=0x1F`). The
  basic-attack / art bands `0x08..=0x11` and `0x16..=0x18` are unmapped (live capture: Vahn's
  Somersault `0x0F` would roll against zero-power record 0); party arts take the per-strike art-record
  power byte (`art_strike.rs`), and `apply_basic_attack` the flat `art_strike_damage_default`.

**Scale and finish**

- `FUN_801dd864`: 8x8 element-affinity matrix `0x801F53E8` (PROT 0898 file `0x26BD0`, parser
  `legaia_game_tables::element_affinity`) + status bits + the summon magic-power tail
  `roll += roll*(power-1)>>3`. Orientation is `matrix[attacker][defender]`; values are a +/-4%
  nudge (diagonal 96, opposite pairs 104, default 100), not a x0 / x2 weakness table.
- Per-character element table `0x801F5480`: Vahn = fire, Noa = wind, Gala = thunder, Terra = wind.
  The enemy element is record-direct, `lbu ...,0x1d(record)` with `record = 0x801C9348[slot-3]`
  (`MonsterRecord::element`, the record the victory spoils read `+0x44/+0x46/+0x48` from).
- Per-caster summon power-percent table `0x801F5468` (index `(char_id-1)*8 + summon_element`; PROT
  0898 file `0x26C50`, `ElementAffinity::summon_power`): own element 100, opposed 40, Gala dark 60.
- `FUN_801ddb30`: equipment elemental-resistance halving, guard halve, `rand%9+8` no-damage floor,
  summon power-% scale, 9999 cap, spirit gauge, MP drain, per-element stat debuffs.

**Port** (detail: [`battle-formulas.md` § engine-side mirror](../../../subsystems/battle-formulas.md#engine-side-mirror---engine-battle-vmbattle_formulas))

- Kernels in `legaia_engine_battle_vm::battle_formulas`: `summon_attacker_roll` / `summon_defender_roll` /
  `summon_predamage` / the `apply_*` helpers / `heal_summon_amount` / `damage_finish` /
  `spirit_gauge_fill`; the finisher's state-mutating tail is in the live battle context.
- Monster special attacks: the table loads onto `World::tables.move_power`
  (`engine-battle::move_power::MovePowerCatalog`), and `cast_spell_on_slots` takes a damaging monster
  cast's magnitude from `World::enemy_move_predamage` (`arts_physical_predamage_lazy` on the move's
  `+0` power, INT from `battle.accuracy`, defense from `battle.defense_split`), advancing the RNG by
  three or five draws in `FUN_801dd0ac`'s call order.
- Player summons: `World::player_summon_predamage` (creature record from `battle_data`, the caster's
  spell list `+0x13D` ids / `+0x161` levels, the `0x801F5468` percent); a damaged mid-battle summon
  is not modelled.
- Affinity: `World::enemy_affinity_pct` scales by `matrix[enemy_element][party_member_element]` inside
  the roll, before the bonus-arm threshold; `World::cast_affinity_pct` scales the Seru-magic path by
  `matrix[summon-creature element][target element]` post-roll (`World::summon_attacker_element`,
  `World::battle_slot_element`).
- All are gated on installed tables, so a disc-free battle is bit-identical to the no-table baseline.

**Move-FX spawn records (the `+0x12` / `+0x16` lists)** (detail: [`move-power.md` § effect-prototype records](../../../formats/move-power.md#effect-prototype-records---the-spawn-path))

- Auxiliary tables: `EffectAuxTables` for the `0x801F6324` prototype-pointer and `0x801F6418` SFX
  tables; `parse_impact_effect_table` for the `+0x0a` selector's `0x801F53D4` entries (packed `u32`
  config words, not pointers).
- Each `0x801F6324` entry is an overlay VA to a variable-length move-VM scene-graph record in the
  summon-part format (`+0x00 i16 model_sel`, `+0x04` bytecode), spawned by `FUN_80050ed4` →
  `FUN_80021B04`. List bytes with the high bit route to the 2D `efect.dat` pool instead
  (`FUN_801dfdf0` → `EffectCatalog`, `spawn_by_ui_id`).
- Model-library base `gp[0x754]` (global `0x8007BA6C`): `0` with no battle effect-model library
  resident, else **`party_count + 2`**; one per-battle value drives move-FX and summon-part spawns.
  Evidence: a PCSX-Redux exec-bp on `FUN_80021B04` (probe `autorun_summon_model_base`; chain
  `FUN_801e09f8 → FUN_80050ed4 → FUN_80021B04`, `ra = 0x80050F08`) plus `0x8007BA6C` against the
  party count `0x80084594` across the mednafen corpus; pinned by
  `crates/mednafen/tests/summon_model_base.rs`.
- Engine: `World::spawn_move_fx` (`MovePowerCatalog::fx_for_move_id`) stages a `SummonScene` at the
  library base (PROT 0871 at a fixed `DAT_8007C018[3..]`) and ticks it through the move VM
  (`tick_move_fx` / `active_move_fx_part_draws`); the part transform is the engine's reading, the
  retail one the `FUN_80021DF4` render tail. Trail texpage `+0x0b` → `0x7700 + id`
  (`World::active_move_fx_trail_texpage()`); sound cue `+0x0d` via `World::take_pending_move_fx_cue()`,
  `legaia_engine_audio::classify_cue` → `CueDispatch` (the `FUN_8004fcc8` decode) and
  `engine-session::battle_fx::spawn_pending_move_fx` on both hosts. The voice arm's third argument
  is a **read span**, not a pitch: `FUN_8003D53C` range-checks it against `0x2A31` at `0x8003D5C8`.
- SFX bank: the cue's `program` / `tone` (`DAT_8006F198`, [`sfx-table.md`](../../../formats/sfx-table.md))
  index the per-scene music VAB the BGM sequencer already has open (`FUN_80065034` reads the libsnd
  current-bank globals) - `SfxBank::play_one_shot(spu, scene_vab)`, no separate bank.
- Afterimage: the streak pass `FUN_801e1ab0` is `legaia_render_kernels::afterimage::build_afterimage_quad`;
  its corner projector `FUN_800195a8` ([detail](../../functions/renderer.md#800195a8)) is
  `legaia_render_kernels::billboard::project_billboard`, with the call shape (`+0x120` Y push,
  half-width `state+0x6c6 - 0x200`, half-height `0x100`) as `afterimage::project_streak_corners`. The
  `RotMatrix*` sin / cos LUT is `trunc(4096*sin)` (disc-gated `gte_sin_lut_real`).

Owning pages: [`battle-formulas.md`](../../../subsystems/battle-formulas.md#element-affinity-matrix-fun_801dd864-0x801f53e8),
[`move-power.md`](../../../formats/move-power.md), [`cast-module.md`](../../../subsystems/cast-module.md).

### MP-cost ability-bit priority (half vs quarter)

*Status:* resolved. Evidence: `disassembly`, re-read against the listing.

Half wins over quarter, and both subtract a right-shifted copy rather than floor-divide
(`overlay_battle_action_801e295c.txt`). The bits are the caster record's `+0xF4` word
(`lw v1,0x6bc(v0)` off `0x80084140`, `0x801E4560` / `0x801E3D04`); the shift sits in each
branch's delay slot (`srl v0,s0,0x1` at `0x801E4570`, `srl v0,s0,0x2` at `0x801E457C`), so the
no-bit path's `beq` to `0x801E4584` jumps the one `subu s0,s0,v0` at `0x801E4580`.

- The block is inlined twice, byte-identical: `0x801E4568` in state `0x28` (after that state's
  capture-archive `jal 0x8003EC70` at `0x801E44EC`) and `0x801E3D0C` in state `0x3C` (after its
  Point Card `+0x1DF == 0xFE` case at `0x801E3C4C`).
- Priority: `andi 0x20; bne <half>` then `andi 0x10; beq <none>` =
  `if (bits & 0x20) {half} else if (bits & 0x10) {quarter}`.
- Formula: half = `cost - (cost>>1)` (rounds up on odd costs); "MP-quarter" = `cost - (cost>>2)` =
  pay 3/4, not `cost/4`.
- Port: `battle_formulas::mp_cost_after_ability_bits`, shared by all three cast paths (the two SM
  blocks + `cast_spell_on_slots`); `MpCostModifier::from_ability_flags`. MP cost consumes no RNG.

<a id="two-battle-context-bytes-read-wrong"></a>

### Two battle-context bytes

*Status:* resolved. Evidence: `disassembly`

- `ctx[+0x26]` is the **level-up banner's UI element id** (`0x65`). Its reader `0x801E61B4` passes
  the byte as `FUN_801D8DE8`'s element-id argument in a run of sibling unloads with literal ids;
  writers `0x801E723C` (the only assignment) and `0x801E6D3C` (an increment); cleared at
  `0x801E2CFC`. It drives the Done band's `0x50` seed override (`0x96` for `0x3C`) and the `0x51`
  banner skip (59 unskippable frames, then a press).
- `ctx[+0xD]` is the **per-action battle-camera angle variant** `0..=3` (the `ctx[+0xD]` row's
  switch at `0x801D6510` / `0x801D6698` / `0x801D689C`), seeded `rand() % 4` at ActionSeed and
  narrowed per category from jump table `0x801CF144`.

<a id="a-spell-its-caster-has-not-learned-rolls-9999"></a>

### Damage of an unlearned spell

`disassembly` + `capture`. An injected Zenoir or Gola Gola reads `9998` / `9999` in retail. The
summon roll looks the spell up on the caster's list (`FUN_801DD864`); a spell off the list reads list
slot `0x20`, whose level is `0`, so the power's `srl` by `level - 1` wraps and the roll caps. It happens only
with an injected cast; no cast in play reaches it.

Owning page: [`battle-formulas.md`](../../../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned).

<a id="why-a-monsters-strike-gate-read-a-short-age"></a>

### Age of a monster's strike gate

Evidence: `disassembly` for the rules, `capture` for the states. Three separate faults read as one `camera` of about `.87`.

- **The replay's stream.** The strike loop stages a byte and tests the terminator at the new cursor on the same pass (`0x801E3998..0x801E39AC`), so a one-byte queue leaves for `0x1F` on its first pass. `battle_cave01_mushroom_strike` holds `06 06 00`, cursor `1`, the swing staged over the arrival's idle (`+0x1DC` bit 1); a replay that draws `05 00` leaves `0x1E` at age `0`, and `age_short` re-runs it on the state's first tick, ahead of the first case-7 arm. Such a capture takes the [stream fallback](../../../tooling/retail-compare/battle-camera-ease.md#a-swing-staged-behind-the-capture).
- **A walk-clip capture's accumulator does not date the arrival.** It counts from the walk's last loop re-commit. `battle_nilboa_warfish_strike` reads `288` at gap `1490`, increment `150`, one pass under case 7. The increments fall on a ladder from `0x700` (`ceil(gap / 0xC)`, then `gap -= inc * step`), so the increment names the pass (`strike_passes_off_table`).
- **The monster's pull-in.** `FUN_801E93C8` keeps `ctx[+0x243]` while the seat's clip has `+0x87` set (`0x801E9458..0x801E94A4`). Without that read the gate is open, the strike loop's tail clears the latch the commit stored, and case 7's glide chases the unpulled depth.

Owning pages: [`retail-compare.md`](../../../tooling/retail-compare.md), [`battle-stage-camera.md`](../../../subsystems/battle-stage-camera/camera-action-shots.md#post-strike-shots-cases-7-and-8).

<a id="how-long-0x6e-and-0x6f-hold-and-what-the-hold-moves"></a>

### The holds at `0x6E` and `0x6F`

Grade `capture` for the lengths, `disassembly` for what runs through them. `0x6E` polls the read `0x28` queued (`jal 0x8003DE7C` at `0x801E4F08`) and `0x6F` the seek to the monster's voice file `0x6E` then issues (`FUN_8003F2B8(1)`). Over the PCSX-Redux harvest-state casts they hold `14..=17` and `4..=6` vsyncs whatever the module or fight; under mednafen's drive `0x6F` holds the seek's length, `20` and `31` vsyncs left at the two states that stand in it, and the port takes that drive's rule ([audio](../../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)).
The polls are not idle, so a load the engine answers at once still costs retail's look: `0x6E` walks the framing each pass (`0x801E4F00`) and `0x6F` pulls `ctx[+0x6D0]` in. Held in the engine, the walk matches retail to the unit through `0x6E`, and the shots built on `ctx[+0x6D0]` land where retail's do.

### A battle target surface's replay

Grade `disassembly` for the states, `capture` for the frames. The command-flow dispatch tree tests eight sub-cursor values the selection band does not hold (`0x801D0D30..0x801D0DA4`): `0x5B..=0x5E` and `0x64..=0x67`, one per window and target shape, each with its own handler, confirm and cancel. `BattleFlowState` decodes all eight, the World sets the flow byte to the one the open window's session is in, and the magic window's all-target spells wait for their confirm as `0x5E` / `0x67` do. The menu drive walks the window's cursor onto the row the seat's `+0x1DF` names before it confirms.
`battle_magic_target_gaza2_retail` (`0x5C`) and `battle_item_allparty_gaza2_retail` (`0x66`) are catalogued and reached on `phase` `1.000`. On the second, the `All Allies` plate is on record `0x3E`'s seat, which `FUN_801D57E8` copies onto the target plaque (`image` `.996`); on the first, the breadcrumb's third tab reads `Magic`, spell `0`'s name, for a Seru spell (`.991`).

Owning page: [`battle-command-flow.md`](../../../subsystems/battle-command-flow.md#the-window-target-sub-cursors).

<a id="which-frame-the-effect-script-walk-reads-as-a-loop-ends"></a>

### Effect-script frame at a loop end

*Status:* resolved - the advanced cursor, on the walk ahead of the commit. Evidence: `disassembly` + `capture`

`FUN_80047430` hands `(+0x68 >> 4) & 0xFF` to `FUN_801DEA50` at `0x800478B8`, ahead of both the
`+0x1DC` cut (`0x800478F4`) and the natural-end test (`0x80047A48`). A PCSX-Redux run of
`cort_evolved_card_first_menu`, breaking on the walker's floor-part seat (`0x801DEF08`), shows the
evolved Cort's first approach fire the footstep effects at its walk entry's gates `1`, `4`, `7`, `10` and then gate `13` on
frame `12` of the 12-keyframe clip (cursor `200`), on the pass the arrival's staged idle cuts the walk.
`battle_jou_cort_181_strike` holds the same walk: three rings `12` vsyncs apart, the newest on the
ground Cort arrived on, spaced as the body pair is at keyframes `6`, `9` and `12`.

On that pass the cut commits the staged idle, so the walk is not re-committed and the new cycle's
gate `1` does not fire beside gate `13`. A walk past its clip's end without arriving re-commits the
loop and walks frame `0` on the same pass (`0x80047B54`, then the post-commit walk at `0x80047C08`);
no recording holds that pass.

Owning page: [`battle-action.md`](../../../subsystems/battle-action.md#the-per-action-effect-script-fun_801dea50).

<a id="a-walk-that-arrives-on-its-crossing-stomps-once"></a>

### Walk ring at the end of an approach

*Status:* resolved - the engine re-committed the loop ahead of the cut, and the replay crossed a pass early. Evidence: `disassembly` + `capture`

`battle_jou_cort_181_strike`'s replay drew a walk ring that retail's frame lacks, because of two faults in
the port. In `FUN_80047430` the bit-0 test comes first: `andi v0,v1,0x1` / `bne v0,zero,0x80047940` at
`0x800478F4`, the cut's displacement and the commit `jal 0x8004AD80` at `0x80047A3C`, then
`lw s3,0x4c(s5)` reloads the record the commit installed and falls into the natural-end test at
`0x80047A48` on that clip, at the zeroed cursor. A loop crossing its end on the pass a bit-0 cut is
staged is therefore never re-committed: its first walk fires the ending cycle's last record and the
post-commit walk reads the staged clip. Taking the natural end first re-commits the walk and fires the
new cycle's gate `1` beside gate `13`; the port re-commits at the natural end only with no bit-0 cut
staged (`World::tick_battle_animations_walk`, `cut_first`).

The capture's history rings date the arrival: Cort's walk cursors run `.., 164, 176, 188` and the next
slot holds the idle at `0`, so the arrival pass advanced the walk to `200` of `192` and fired gate
`13` there. A replay seated on distance alone crosses a pass short of its arrival. Seated on the
ring's phase (`CaptureApproach::arrival_walk`), with the cut ordered as retail's, it stomps once on
the arrival pass and holds the capture's two live rings with or without the snapshot's retirement;
`image` reads `.963`.

Owning pages: [`battle-action.md`](../../../subsystems/battle-action.md#the-per-action-effect-script-fun_801dea50), [`retail-compare.md`](../../../tooling/retail-compare/battle-effects.md#a-turning-effect-parts-banks-are-a-clock).

<a id="the-end-of-action-hp-wait-in-normal-play"></a>

### The end-of-action HP wait in normal play

State `0x51` counts down only while `FUN_801E7250` finds a targeted party seat's live HP `+0x14C` level with
its displayed HP `+0x172`. The displayed value moves only through the accumulator `+0x10`, so the wait hangs
when a routine changes a party seat's live HP and seeds neither.

**Writers.** A scan of `SCUS_942.54` and PROT entries 0895 to 1000 for stores at those three offsets finds
each live-HP store with no accumulator store within about fifteen instructions:

| Site | Routine | Can it leave a party seat apart? |
|---|---|---|
| `0x8004219C` | Point Card discharge, `FUN_800402F4` class `0x0E` | **yes** |
| `0x801E75EC`, `0x801E7684` | poison and venom ticks, `FUN_801E752C` | no: each copies live HP into `+0x172` |
| `0x801EEA2C`, `0x801EEA3C`, PROT 0960 `0x801F80C8` | the commit of a combo's banked total `+0x00` | no: the hits have already credited `+0x10` |
| `0x80053D94`, `0x8005517C`, `0x801EEE38` | seat setup | no: both fields are written |
| `0x80046ECC`, `0x8004F398`, `0x8004FBA4`, `0x801E5924` | a fallen member raised from 0 to 1 as the battle ends | no: the battle is over |
| `0x801E78A0`, PROT 0907 `0x801F7E58`, 0916 `0x801F7E14`, 0931 `0x801F8814`, 0940 `0x801F809C..0x801F816C`, 0957 `0x801F9364`, 0969 `0x801F6AB8` | capture takedown, summon kills, the double's seat, a caster's own death, the evolved form | no: monster seats |

Four summon heals (PROT 0905 `0x801F7D0C`, 0911 `0x801F7B90`, 0919 `0x801F8114`, 0930 `0x801F7A3C`) and the three
restore arms of `FUN_800402F4` assign the accumulator and so discard a drain in flight. Every other cast module
adds to it. An assign needs a drain still running when it lands; the Final Heal in state `0x50` is the only one that
can follow a hit inside one action, and twelve recorded revives all came after the drain had ended. That route
stays unobserved, and the answer does not rest on it.

**The run.** Scenario `battle_menu_rugi_barra_retail`: a retail executable, a card the party owns and
`1307371` points earned at shops.
[`autorun_point_card_ally_pad.lua`](../../../../scripts/pcsx-redux/autorun_point_card_ally_pad.lua)
writes nothing to guest memory. It opens a Healing Leaf's ally cursor, cancels it, picks the Point Card, presses
Left once and confirms.

| Target | State `0x51` |
|---|---|
| Vahn, the user | parked to the end of the run: live HP `0`, displayed `796`, accumulator `0`, countdown `0x3C` |
| Noa, one step along the ally cursor | parked to the end of the run: live HP `0`, displayed `1372`, accumulator `0`, countdown `0x3C` |
| the monster the cursor opens on | leaves after `81` vsyncs, and the next round opens |

**Port.** The enemy-item cursor fix and the battle freeze guard are both on by default, and either one alone lets the
fight go on. With both off, the retail-faithful setting, the action parks as retail's does
(`a_point_card_on_an_ally_ends_the_action_with_the_readout_guard`).
