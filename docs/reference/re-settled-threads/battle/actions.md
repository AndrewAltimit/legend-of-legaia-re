# Settled threads: Battle - The action state machine and clips

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers the code that runs battle actions, the bytes of the battle's main memory block
`ctx`, and how fighters' animation clips start, blend and end. The action code `FUN_801E295C` is a
state machine; its *states* are the numbers `0x0C`, `0x14`, `0x50` and so on, and `0x50` / `0x51`
end an action (the *Done* states). `FUN_801D5854` sets the battle camera; its numbered *cases* are
its framings. A *seat* is a fighter's place in the battle (0..2 party, 3 and up enemies, 7 the
summoned creature). A clip is *committed* when it becomes the running clip. The *accumulator* of a
fighter holds the damage or healing that the displayed HP still has to show. An *overlay* is a
code file loaded from PROT.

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
| Can the game hang in normal play while it waits for HP at the end of an action (state `0x51`)? | resolved (yes, if the Point Card is used on a living party member) | `disassembly` + `capture` | The effect of the card (`0x8004209C`) changes the current HP and does not start the displayed HP moving. It is the only such writer that can affect a party member. A run using only the pad, on an unmodified retail state, hangs to the end of the recording. The same card on a monster passes in `81` vsyncs. [Write-up](#the-end-of-action-hp-wait-in-normal-play) |
| Does the idle animation of a fighter start again when the action code asks for idle? | resolved (no; battle setup chooses the starting point, and later requests let the loop run on) | `disassembly` + `capture` | `FUN_801D5854` writes no animation field. Battle setup starts clip `0` at `(rand() % frames) << 4` (`0x80051574`), and a request does not change that loop. [Write-up](#the-action-sms-idle-request-keeps-a-playing-idle) |
| Why did the replay of `battle_geremi_ogre_strike` reach the test for the strike in the idle clip? | resolved (it reaches it in the walk clip; the film differed because the test harness started with two wrong values) | `capture` | The replay tests in the walk (clip `1`). Without the right start, the Ogre in the film walks from cursor `72` where the state has `96`, and the replay chooses swing `09` where retail's queue has `07 07`. The film driver now starts with the cursor and queue of the state, and every segment has retail's length (`.983`; `battle_korb2_medusa_strike` `.959`). No rule of the port changed. [cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack) |
| What does the game read past the end of an event list with four entries? | resolved (a byte that depends on where the fight's data is in memory, which follows from the disc) | `disassembly` + `capture` | The tick reads `entry[0x10 + ((entry + 0x13) & 0xFF)]` in RAM. The address of the block follows a rule. Monsters are loaded in rising order of their ids (`0x800543EC..0x800549F0`), each block takes `block[+0x08]` bytes (`0x80054668`) from the top of the free memory, and the first ends at `0x800B9A50` with one party member, `0xA8` lower for each further one. The relocation at `+0x88` (`0x8005473C`) puts `0x80` below `k = 0x1A`. 145 placements and 22 reads in 86 retail states agree ([monster-animation.md](../../../formats/monster-animation.md#event-frame-list-entry-0x100x13)). |
| What does `FUN_801EFE44` do when an action is prepared? | resolved (it moves the fighters so that the formation is centred again) | `disassembly` + `capture` | State `0x0C` calls it for every category except Run (`jal` at `0x801E2D44`). It compresses an axis longer than `0x800`, takes the bounding box of the formation (for an Attack only of the target `+0x1DD`) and subtracts its centre from `+0x34` / `+0x38` of every slot included. A melee attack so starts with its target at the stage's origin. Empty party seats count too. In the Cort capture this moves Vahn `(0, -812) -> (0, -1625)` and Cort `(0, 813) -> (0, 0)`. Port `battle_action::seed_formation_recentre` ([battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)). |
| Do the other fighters move out of the way of a melee attack? | resolved (yes) | `disassembly` + `capture` | State `0x14` (`0x801E30CC..0x801E3198`) gives each slot that is neither attacker nor target a heading a quarter turn away from the line of attack, toward its own side, in `ctx[+0x6E6 + slot*2]`, and starts the countdown `ctx[+0x6D6]` with the size class of the attacking monster. The code shared by all states (`0x801E6824..0x801E6934`) moves them by `(lut * step) >> 9` until the countdown ends. Port `battle_action::arm_make_way` / `make_way_step` ([battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)). |
| What do `+0x04` / `+0x08` of a monster's spell entry point at? | resolved (two lists that deform the monster's own mesh during a clip) | `disassembly` + `capture` | `FUN_800495C8` in the battle draw (`jal` at `0x80048A7C`) reads both from the running entry (`0x800495FC`). The keys `+0x01..=+0x04` give a weight that rises, stays and falls (`0x80049634..0x80049704`). `+0x08` counts records `[object, first_vertex, count, deltas]`, which `FUN_8005B038` blends in (`0x800497DC`) after the original vertices are saved. `FUN_80049858` restores them, list `+0x08` first. The 313 lists parse, with ranges inside their object. Both players draw this through `World::battle_morphed_tmd`. [`monster-animation.md`](../../../formats/monster-animation.md#clip-morphs-fun_800495c8--fun_80049858). |
| What is window `0x42`, shown when a battle is lost? | resolved (the same window as the one for results) | `disassembly` | The ids of `FUN_801D8DE8` index the table `0x80076C10` in SCUS (jump table `0x801CEB68` at `id - 0xA`). Records `0x41` and `0x42` are byte-identical: a framed box of 288x42 that stops at `(16,160)`. The text is in the buffer `ctx+0x129` (`FUN_801D84C0`): the leader's name plus the ending at `0x801F4C94`, or the text for a team at `0x801F4C78` with the name filled in. Both players draw it through `engine-battle-hud::battle_defeat_banner` ([`battle.md`](../../../subsystems/battle.md)). |
| Which keyframe does `FUN_8004998C` change when it blends a second time? | resolved (a scratch copy of the next frame) | `disassembly` + `capture` | The counter `gp+0xA10` is cleared for each part (`0x80049D6C`), and the second attempt happens if it is `> 0xC00` (`0x80049FD8`). It then writes the angles of the next frame as `(x+0x800, -(y+0x800), z+0x800)` to the scratch buffer `0x801C9060` and never to the animation data. The battle code unwraps angles `> 0x800`, the similar field routine `>= 0x800`. In PROT 867, 103650 of 9448740 blended samples of a part take this path; samples on whole frames do not change. Port `engine-battle-vm::battle_pose_blend`, used by both players. |
| Does a special battle show the results window? | resolved (no) | `disassembly` | `FUN_8004E568` skips `FUN_801D8DE8(0x41)` at `0x8004F614` and `FUN_801D8DE8(0x42)` at `0x8004F8F0` when the special-battle word is not zero. Port `VictorySequence::window_opened`, which decides whether both players draw the panel with the spoils. |
| What writes the special-battle word `_DAT_8007BAC0`? | resolved (eight stores, none of them between the choice of the formation and the results) | `disassembly` | A search with `find-gp-relative-refs.py` finds eight stores, among them `FUN_8001D424` at boot (`0x8001D528`) and `FUN_80026018` at the end of a minigame (`0x80026098`). None runs between `0x8005205C`, where the formation is chosen and the word set, and `FUN_8004E568`, so the ambush in Rim Elm gives no reward ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#no-writer-clears-the-word-before-the-results)). No saved state reaches that victory to confirm it. |
| What does the special-battle word `_DAT_8007BAC0` prevent, and what makes escape impossible? | resolved (spoils, absorbing Seru, spell XP and the flight of monsters; escape depends on the formation row) | `disassembly` | Code that tests the whole word: `FUN_8004E568` sets gold (`0x8004F0AC`) and EXP (`0x8004F274`) to zero and skips the drop (`0x8004F480`). `FUN_8004AD80` skips the steal (`0x8004B48C`), `FUN_801DDB30` XP (`0x801DE450`). `FUN_801E91E8` treats a Seru as known (`0x801E9224`), `FUN_801E9FD4` cancels a monster's flight (`0x801EA994`, after the roll). Op `3E FF` sets no escape flag (`0x801E070C..0x801E0788`, PROT 0897). `ctx+0x287` is `record[+0]` of the row (through bit 7 of `0x8007BD60`). For the Rim Elm ambush it is `0`, so escape is possible (`rim_elm_ambush_disc`). |
| Why are formations of three against one shifted by `+13` in Z? | resolved (`FUN_801DB318` centres the formation again in each round) | `capture` + `disassembly` | The battle runs `FUN_801DB318` at the start of every round (`0x801D0EE4`) and when the command ring is first cancelled (`0x801D11E0`). It compresses an axis longer than `0x800` and subtracts the centre `((max + min) as u32) >> 1`, which is `-13` for `z = -825 ..= 800`. Balanced formations keep the positions of their rows. Engine `World::normalize_battle_formation` ([battle.md](../../../subsystems/battle.md#stage-seats-fun_800513f0-placement-tables)). |
| Which animations does a party member play when knocked out? | resolved (the knockdown, then entry `7`, then entry `8`) | `capture` + `disassembly` | When a clip with tag `4` ends at HP `0`, a party member gets entry `7` (`0x8004BEA8..0x8004BEE0`). When tag `7` ends, `8` follows (`0x8004BF18..0x8004BF24`), and tag `8` sets bit 3 of `+0x1DC` (`0x8004BF34..0x8004BF4C`). Entry `8`, kneeling without movement (root speed `0`), starts again each time it ends. Three states have `+0x1D9 = +0x1DA = 8` with `+0x1DC = 8`. Engine `world::battle::clip_ladder` ([battle.md](../../../subsystems/battle.md#the-commits-clip-tag-ladder)). |
| What does `FUN_8004DC68` do? | resolved (it makes fighters near the camera see-through) | `disassembly` + `capture` | In every battle frame (`jal` at `0x80047124`) it sets `+0x8 \|= 0x83000000` (semi-transparent, blend `3`) on bodies within `dist/4` of a point on the camera's line of sight. During states `0x28..0x2E` it does so for the whole side of the caster. A copy of the routine run on RAM images agrees for 277 of 279 occupied slots. Engine `camera_ghost_pass`, drawn by both players ([battle.md](../../../subsystems/battle.md#the-near-camera-ghost-pass-fun_8004dc68)). |
| What does the last part of `FUN_801F0450` do? | resolved (it adds arts to the queue of the Auto command) | `disassembly` | `0x801F0B4C..0x801F1274` goes through the character's arts (`0xD0` bytes each) from record `rand() % 5 + 0xB` and writes the arrows of learned arts over the end of the queue. It pays from a local copy of the Spirit gauge `actor[+0x170]`, which it never stores back. The cost per arrow is halved if record `+0xF8 & 0x800` (`0x801F0D00`), the only test of that bit in the routine. All of this runs only for a slot whose Auto flag `ctx[+0x266 + slot]` is set (`0x801F0704`) ([`battle-action-helpers.md`](../../../subsystems/battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274)). |
| Is the ribbon of light with tag `0x67` also called from code other than the move-effect dispatcher? | resolved (yes, from `FUN_8004CE2C`, which adds effects per clip) | `disassembly` | Its code for Gala's tag `0x67` (`0x8004D1E8..0x8004D248`) calls `FUN_801E1D98` with the position `+0x3C` of the target (`addiu a0,s1,0x3c` at `0x8004D220`) and the constant trail id `0xC`, in every frame in which the clip cursor is in `0xB0..=0xF0` ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What is `ctx[+0x25]`? | resolved (the number of fighters skipped in this round) | `disassembly` | It counts fighters that the round passes over without an action. `0x801DAB84` clears it (`sb zero,0x25` in the delay slot of `jal FUN_801DABA4`), and the loop over dead fighters increments it (`0x801DAC2C`). Every other `sb ...,0x25(...)` in PROT 0898 stores a `u` / `v` byte of a GPU packet. The round counter is `+0x28A`. The test for the end of a round subtracts `+0x25` ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What does the word `0x801F696C` turn on? | resolved (a small movement per frame during a strike) | `disassembly` | `FUN_801EED1C` clears it at its start (`0x801EED88`). It is set for a Miracle Art (`sw` at `0x801EF5B8`, in the delay slot of a `j`), for a matching Super Art (`0x801EFBD4`) and at the start of the Auto code in `FUN_801F0450` (`0x801F0518`, not in its last part). The only reader, `lw` at `0x801E3840`, lets the actor and its target move along their headings in each frame, if the running clip has a header byte and the stored clip is outside `0x10..=0x1A` ([`battle-action.md`](../../../subsystems/battle-action.md)). |
| What does the first loop of `FUN_801DABA4` do to a dead fighter? | resolved (it clears the order key, limits Spirit, counts the skip and returns the item) | `disassembly` | For a slot with `+0x14C == 0` whose order key is still unused, it clears the key (`0x801DABF8`), limits Spirit `+0x170` to 100, increments `ctx[+0x25]` and returns a planned Item (`+0x1DE == 1`) through `FUN_800421D4(+0x1DF, 1)` (`0x801DAC44..0x801DAC5C`). Its list of ties is not fair: a seat that raises the maximum is entered twice, so the first seat above 0 with the highest key wins with `2 / (ties + 2)` (`0x801DAC7C..0x801DAD60`). |
| What does battle state `0x5A` do? | resolved (it moves the target cursor for arts) | `disassembly` | After the arts entry, Left / Right change `+0x1DD` through `FUN_801D8D00` (`0x801D21D4..0x801D2268`). No target is chosen in advance ([`arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md)). |
| What happens to stolen items when the thief dies? | resolved (they are returned) | `disassembly` | When a monster that has stolen dies, the item goes back to the bag with the caption "took" (`0x80077A38`) or "recovered" (`0x80077A4C`), or "recovered all" (`0x80077A70`) if `ctx[+0x18]` is already `0x5B`. PROT 0941 fills the list of stolen items at `0x801C8FE0`. |
| How many places write `ctx[+0x28B]`, the kind of art banner? | resolved (five) | `disassembly` | There are the four that set it in SCUS and one in the tick that clears it, `sb zero, 0x28B(v0)` at `0x801E263C` in `FUN_801E2524` (PROT 0898). Only the one for MIRACLE (`0x8004B7D0`) and the one that reads the side array (`0x8004B840..0x8004B868`) play the fixed cue. The default, HYPER, compares the art byte `actor[+0x1DF + ctx[+0x15]]` with `0x1C..0x1E` and chooses one of two through `jal 0x80056798` at `0x8004B91C`. |
| What is `FUN_801F44A0`? | resolved (it adds a floating damage number to a list of eight) | `disassembly` | It takes `(value_i16, seat_u8)`. It stores the value at `ctx[+0x83C + cursor*4]`, the seat at `ctx[+0x318 + cursor*2]` and `ctx[+0x85C + cursor*4] = 0`, then advances the cursor `ctx[+0x262]` `mod 8`; `ctx[+0x273]` counts the calls. `FUN_801E09F8` contains a copy of this code at `0x801E1898..0x801E1918`. Kiss of Death in PROT 0955 calls it to show its constant `1`. It is not the damage limit of the Point Card. |
| What do the 132 cases of the routine that applies battle effects do? | resolved (116 of them do nothing) | `disassembly` | The jump table `0x80014FA0` has 132 slots and 15 different targets. 116 slots point at the common exit `0x800421A8`, so there is no group for "stat up", "clear status", "end of queue" or "item slot" above `0x0E`. The only code above `0x0E` is slot `0x82` at `0x800421A0`, which extends the effect of Incense through `FUN_80046870` (port `top_up_cooldown`; it is not a brightness fade). Decoded: `0x08`, `0x0A`, `0x0B..0x0D`, `0x0E`. See [`battle-formulas.md`](../../../subsystems/battle-formulas.md). |
| What does the code for a hit in `FUN_801E09F8` write? | resolved | `disassembly` | It **sets bits** in `+0x1DC` and does not overwrite it (`ori` 4 at `0x801E19D8`, 1 at `0x801E1A18`). The heading is stored without `+0x800`, so the victim turns **toward** the attacker. The choice of the reaction has three cases. Port `effect_child_hit`. |
| Which cast routine creates a new fighter in a free seat? | resolved (`0x50` / `0xAE` in PROT 0940, and no other) | `disassembly` | It takes `actor_table[ctx[+1] + 3]`, copies the pointer to the monster record into `0x801C9348[seat]` and sets `+0x16C = 0`, `+0x1DE = 2`, `+0x1DF = 0x50`, `+0x1DD = 9` and a copy of the HP. The code for `0xAE` then chooses at random between the clone and the caster and sets one of `HP 1` / `MP 0` / `ATK 1` / `AGL 0x20` on it. The "nine stores in two passes" are two branches, of which only one runs. |
| Is `FUN_801F6B24` one sequence of steps or two? | resolved (**two**, selected by one word) | `disassembly` | `beqz _DAT_8007BAC0` at `0x801F6BA8` selects between a table of 19 steps that restores the field (`0x801F6AD8`, `sltiu 0x13`) and one of 12 steps for the `int.tim` picture (`0x801F6AA8`, `sltiu 0xC`). Both start at step 2; steps 0 and 1 are in `FUN_80025358` in SCUS. The end of an ordinary battle uses the first: four uploads of 64x256 at `x = 384 / 448 / 512 / 576`, reached once each, and the second not at all. The counts were taken only while this overlay was loaded, because a breakpoint at a slot-B address also stops for any other overlay there. |
| Which word does `FUN_8001E890` test? | resolved (the load state `gp+0x6AC`, not the game mode) | `disassembly` | `lw v1,0x6ac(gp)` at `0x8001E900` has three cases: `0` reads the entry, decompresses and registers it; `2` computes the sum again, decompresses and registers; `1` only registers. Twelve writers make sure that `1` is not used with a buffer that was overwritten. `FUN_80016230` clears the word on every mode change outside 2/3 (`0x800163B4`). PROT 0978 writes `0` and then `2` when it restores the field after a battle. The reset, the warp to a minigame and the field overlay write `0`. It is not `0x8007B83C`, which is `gp+0x524`, the game mode ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What is battle context `+0x276`? | resolved (the **stage** of loading data from the disc during battle) | `disassembly` | Its writers are `FUN_801DABA4` (`0x801DAD6C`), `FUN_801E295C` (`0x801E49F4`) and the loader `FUN_801F12D0`; no tutorial routine writes it. Both places that play CD-XA cues test it, and the summon modules wait for it before they play their first cue, so it never blocks a cast. A port that sets it from a tutorial flag loses the sound of melee hits in those battles. |
| In which action state is the only code that calls `FUN_801F3990`? | resolved (state `0x3D`, which an **item** reaches) | `disassembly` + `capture` | The only reference on the disc is the `jal` at `0x801E3E04`, in slot `0x3D` of the action table (base `0x801CED44`, word at `0x801CEE38`), where Spirit and Item wait. The state is entered only from `0x3C`, whose `sb v0, 7(v1)` at `0x801E3B60` is always reached (its one branch, `sltiu v0, v0, 3` at `0x801E3B28`, comes back above it at `0x801E3B40`). Magic (`0x801E2EB0`) gets to `0x3C` only with a class byte `< 0x14` **and** a spell id `< 0x65` (`sltiu` at `0x801E2EF4`), which no player Seru has. [details](../../../subsystems/battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state) |
| Which texts does `FUN_801D84C0` build? | resolved (the four **messages about the result of a battle**, not labels of the party panel) | `disassembly` | It copies (`FUN_8003CA78`) and appends (`FUN_8003CAC4`) strings from `0x801F4C38..0x801F4CC4` in PROT 0898 into `ctx+0xA9` / `+0x129` / `+0x159` / `+0x189`: a victory with its spoils, a defeat, and the two results of an escape. `FUN_8003CBF8(buf, 0xC1, 1)` (`0x801D86A4` and similar places) finds the `0xC1` **escape code for a name**, not a width. The id of the **first** seat is always filled in: a single character is named, a party is called the leader's team. [`live-audit-triage/clusters-structures-remainder.md`](../../../tooling/live-audit-triage/clusters-structures-remainder.md#result_subject-builds-the-battle-result-messages) |
| What is `FUN_801D32BC`? | resolved (it moves the command window **from member to member** and does not decide the order of turns) | `disassembly` | It is called from six places in PROT 0898: the start of a round `0x801D8910`, `FUN_801D388C`'s cases `0x10` (back, `0x801D4010`), `0x11` (forward, `0x801D4128`) and `0x21` (back, `0x801D4750`), and its last two at `0x801D5690` / `0x801D56A0`. Initiative decides the order in which actions run; this scan over the slots decides the order in which commands are entered. Port `engine-core::world::battle::member_step` (the step back) and `engine-battle-menus::battle_input`. |
| What is `FUN_801E91E8`? | resolved (it tests whether a Seru absorbed by a killing blow is already known) | `disassembly` | 0898 `0x801E91E8..0x801E92D8` returns the position, from 1, of Seru `id` in the character's list of learned spells (`0x80084140 + char * 0x414 + 0x704`, compared as `id - 0x80`). It returns `1` if the slot is `>= 3`, has no Ra-Seru (`ctx[+0x25F + slot]`) or `_DAT_8007BAC0` is set. The only caller is the absorb in `FUN_801EC3E4` ([`battle.md`](../../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4)). |
| What is in `ctx[+0x269]`? | resolved (the Seru the killing blow absorbed) | `disassembly` | The end of the action reads it at `0x801E6224` and teaches the Seru through `FUN_801E92DC` at `0x801E6234`. It does not lead to the capture scene in states `0x68..0x6B` ([`battle.md`](../../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4)). |
| What does state `0x3E` do for an item of class 5? | resolved (it shows the item that extends the gauge; it is not code for Spirit) | `disassembly` | `0x801E3E80..0x801E4018` runs for effect class `5`, the item that extends the gauge for one battle. It opens HUD elements `0x0F` / `0x52`, chooses the camera variant with `(rand() % 2) * 2` (`jal 0x80056798` at `0x801E3F2C`) and sets the gauge to `min(0x120, base * 7 / 5 + 8)`. The actor's Spirit rises by `8`, or by `10` with ability bit `0x200`, up to `100`. |
| What is action tag `0x22`? | resolved (a taunt after a knockout) | `disassembly` | `0x801E5594..0x801E5658`: a monster whose attack left its target at zero HP plays its entry with tag `0x22` (`+0x1DC \|= 2`) if another party member is still standing. The blow that defeats the whole party therefore has no taunt. 166 of 186 records have no `0x22` entry ([`battle-action-exit-gates.md`](../../../subsystems/battle-action-exit-gates.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)). |
| Which of the two versions of case 6 in `FUN_801D5854` does a running fight use, and where does `ctx[+0x6DA]` get its start values? | resolved | `capture` + `disassembly` | [details ↓](#the-in-fight-action-framing-and-the-yaw-counter-ladder) |
| What calls `FUN_8005126C`, which tests whether a point is on the screen? | resolved (nothing; the search was exhaustive) | `disassembly` | [details ↓](#who-calls-the-battle-on-screen-test-fun_8005126c) |
| Why did a battle in the port, started from the disc, never show an enemy's special attack? | resolved (the port's list of spells lacked the ids of the monster specials) | `capture` | The enemy chooses Gimard's `+0x21` Tail Fire (`0x27`, read from the RAM of `battle_gimard_tail_fire_a`) in half of its turns, but `take_monster_turn` drops a spell that is not in its catalog. `SpellCatalog::vanilla()` has no `0x27`, and its placeholders use ids of other real spells (`0x26` at 9 MP instead of Thunderbolt's 18). The catalog built at start now takes all ids below `0x81` from the table on the disc; see [`battle-action/inner-dispatch.md`](../../../subsystems/battle-action/inner-dispatch.md#the-monsters-cast-is-only-as-real-as-the-catalog). |
| Does a hold time of `-1` in a fade mean "no hold" or "hold until killed"? | resolved (hold until the fade's actor is killed) | `disassembly` | [details ↓](#the-fade-actors-hold-word) |
| What determines the power of a spell? | resolved (the mechanism is known, and the roll is ported) | `disassembly` | [details ↓](#per-spell-magic-power--multiplier) |
| Which ability bit wins when a character has both the half and the quarter MP discount? | resolved (half; read again from the instructions) | `disassembly` | [details ↓](#mp-cost-ability-bit-priority-half-vs-quarter) |
| Is action state `0xFF` the end of the battle, as the port treated it? | resolved (no; a running game could reach this path, and the port is fixed) | `disassembly` | [details ↓](#action-sm-state-0xff-treated-as-battle-end-by-the-port) |
| What uses the battle overlay's own random numbers, `FUN_801D0290`? | resolved (one lightning effect; nothing in the battle rules) | `disassembly` | All five calls are in `FUN_801CFA48`, which draws lightning (used by `FUN_8001ADA4` for several targets, flag `0x2000`; the test program in PROT 0973 calls it `THERNDER1`). They choose the inner and outer width, a kink in 1 of 8 cases, the turn of each segment and its length. The seed `0x801F6950` is set again in every call at `0x801CFC18` from `param[+0x1C] >> 2`, so the numbers depend only on that parameter and not on earlier calls. `0x801CFB94` is a branch label in that routine and not a function (PROT 0970 has an entry at the same slot-A address). |
| Do other overlays read `0x801F6950`, as the `overlay_0897_*` dumps suggest? | resolved (no; there are three references on the disc, all in PROT 0898) | `disassembly` | The field overlay ends at `0x801F3818`, below the word. In three of the four hits in `overlay_0897_*` the number is the address of an *instruction* in a dump with a wrong base. The fourth is the store of the seed, shifted by `0x167E8`, in `FUN_801CFA48`. |
| What calls `FUN_801E91E8`, and what uses its result? | resolved (one `jal`; the end of the action uses the stored half) | `disassembly` | The only call is at `0x801EE2C0` in `FUN_801EC3E4` (PROT 0898), and the routine contains no data words. `FUN_801EC3E4` stores the result in `ctx[+0x269]` (`0x801EE2E8`). The path for a capture does not read it; the end of the action does (`0x801E6128`, `0x801E6224`), and so do the caption code (`0x801D9198`, `0x801DBAE0`) and `0x801EE348`. Row in [`functions/battle.md`](../../functions/battle.md). |
| What is the battle attack angle `ctx[+0x6D2]`? | resolved (a limited part of the camera framing, set to zero after the first hit) | `disassembly` | It is in `[0, 0x800]`. `0` shows the strike from the front; an attack from behind adds `atk / 32`. The battle code clears it at `0x801EC888` when the first hit connects, so it affects the approach and not the exchange of blows. |
| Which spells are `0x27` and `0x81`? | resolved (`0x27` Tail Fire, `0x81` Gimard / Burning Attack) | `disassembly` | The two ids are numbered in different lists. `0x27` is the enemy special *Tail Fire*. `0x81` is the first Seru spell of the player. Its call `FUN_8003EC70(0x81 - 0x79)` (`jal` at `0x801E463C`, `addiu a0,a0,-0x79` in the delay slot) loads extraction PROT 903: the loader adds raw `0x381` (`0x8003ECC4`), and `8 + 0x381` is raw `905`. |
| What is battle `ctx[+0xD]`? | resolved (the camera variant, compared with three values whose effects combine like two bits) | `disassembly` | `FUN_801D5854` compares it with `1`, `2` and `3` (`0x801D6510..0x801D6540`, again at `0x801D6698..0x801D66C4` and `0x801D689C`). `1` and `3` add `0x800` to the camera's yaw. `2` and `3` add `0x80` to the pitch **and** store `TR.y = 0x400`, which is a constant and not a reduction by `0x100` (`li v1,0x400` / `sh` at `0x801D6564` / `68`). The code never tests a bit, so a value above `3` changes nothing. No case writes a Z angle. See [`battle-action.md`](../../../subsystems/battle-action.md#the-three-movers). |
| What are battle `ctx[+0x17]`, `ctx[+0x18]` and `ctx[+0x19]`? | resolved (a mark that the end of an action has run, the id of a HUD element, and a mark that Spirit was used in this battle) | `disassembly` | `ctx[+0x17]` makes the code at the end of an action run only once per action, and `ctx[+0x18]` is the id of the HUD element that the action opened; both are at `0x801E2F50`. `ctx[+0x19]` is read only at `0x801E61CC`, which removes HUD elements `0x0F` / `0x52`, so it does nothing but record that Spirit was used in this battle. |
| What is battle `ctx[+0x270]`? | resolved (a second gradual change of the camera in `FUN_801D5854`) | `disassembly` | It is written over `0x801D5960..0x801D59B8` and read in one place, where case 8 frames a death. The result is stored with `sb`, so values above a byte wrap and do not stop at the maximum. A port must do the same. |

<a id="the-action-sms-idle-request-keeps-a-playing-idle"></a>

### Idle request while an idle plays

Grade: `disassembly` + `capture`. When the action code calls `FUN_801D5854(seat, 6..9)`, the port
asks for idle on the body (`World::apply_battle_pose`). In retail that routine is the battle
camera. In `overlay_battle_action_801d5854.txt` it stores only to its own stack frame and to the
camera words of `ctx`, never to the actor's `+0x1D9..+0x1DC` or to the node's cursor `+0x68`. A
request therefore never changes a body's idle animation.

The starting point of the idle comes from the loader. `FUN_800513F0` takes one `rand()` per body
and stores `(rand() % frames) << 4` into the node's `+0x68` (`jal 0x80056798` at `0x80051544`,
`sh v1,0x68(s1)` at `0x80051574`; for monsters from `0x800518D0`). In the port,
`World::seat_battle_setup_idle` starts clip `0` at that point when the loader installs the clips,
and later requests let the loop run. If the port waited for a body's first request instead, all
bodies would sway together, and each would jump to its own point in its first turn.

The starting point also decides when a cast begins. A clip that is requested without either start
bit in `+0x1DC` only starts when the running clip ends (`FUN_80047430` to `FUN_8004AD80` at
`0x80047B54`). A Spirit or Magic therefore waits for the rest of its caster's idle cycle, and a
loop restarted at keyframe `0` delays it by most of a cycle. In traces of the runs driven by the
pad, this restart was the first difference: it delayed Noa's first Magic (clip `0x11`, state
`0x48` ending at tick `133`) by eight ticks and the Spirit state `0x3D` of the heals (clip `9`) by
two.

With the right starting point `battle_uru2_nurga_heal_mid_cast` scores `.999` in the picture
comparison and `battle_rugi_puera_v2_strike` `1.000`. Eleven rows driven by the pad score lower
because the events before them are shifted, `battle_tunnelc_xain_bloody_horns_mid_cast` the most
(`.797`).

A replay at a fixed step starts its fight without the random numbers of the setup, so its first
turn has its own starting point. Retail's cannot be read from the RAM of the capture, because the
clip start on which it depends is far more than sixteen passes back.

In `battle_bylon_theeder_v2_thunderbolt_mid_cast` the starting point changes the harness's search
for the positions before drift and not the cast. A round that is closer by eight units moves
Gala's starting position and the box from which the displayed walk starts. The search keeps a
round only if it is closer by `UNDRIFT_MIN`, and the still scores `.999`
([retail-compare](../../../tooling/retail-compare/battle-walks.md#a-push-the-capture-already-holds)).

The `super_queue_replace_*` runs reach the first pass of Attack by its yaw threshold. They do not
wait for `ctx[+0x87C]`, which counts from the last start of the actor's idle clip
(`0x8004BF50..0x8004BF78`). A caster who is idle in `0x6E`, the first state of a capture, starts
at the capture's cursor, as in `0x6F..=0x71`
([retail-compare](../../../tooling/retail-compare.md#battle-states)).

<a id="battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose"></a>

### Battle end: results timeline and victory pose

*Status:* resolved. Evidence: `disassembly` + `capture`.

`FUN_8004E568` runs in every frame while the signal for the end of the battle is `0xFE`. The
battle is left when `ctx[+0x6CE] >= 0x43`, and the fighter in the **acting slot** `ctx[+0x13]`
plays the victory pose.

- `FUN_80046A20` stops running the action code when `DAT_8007BD71 == 0xFE` (`0x80047040`) and
  calls `FUN_8004E568` every frame (`0x800470D0..0x800470E8`). The test for leaving is
  `slti v0,v0,0x43` on `ctx[+0x6CE]` (`0x80046DAC`).
- `_DAT_8007BD2C` is also the phase of the results (jump table `0x800152FC`): `0 -> 2 -> 4 -> 5`
  through two CD loads for a victory. After a defeat it is `5` at once, the phase for a party that
  was wiped out.
- The results code stores the pose into `+0x1DA` of the seat that `ctx[+0x13]` names. The victory
  code of the action states is the last to write that seat. `s5` in `FUN_801E295C` is `ctx + 0x11`
  (`0x801E2994`), so its `sb v1,0x2(s5)` stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) write
  `ctx[+0x13]`. A search for `0x13(` does not find them.
- Times on `rim_elm_gimard_victory` (polled in PCSX-Redux, N = 1): signal v322, results v402,
  fade-out v657, exit v723.
- The state `noa_levelup_banner` with three members has `ctx[+0x13] == 0` and pose `0x14` on seat
  0, while Noa gained the level: Vahn had the last action of that fight.

Port: `world::battle::victory`. This is described in full in
[battle.md](../../../subsystems/battle.md#battle-end-retails-way---the-results-sequencer).

<a id="formation-species-limit---what-the-battle-setup-does-with-3-distinct-monster-ids"></a>

### Formation species limit

*Status:* resolved. Evidence: `capture` (write watchpoints, reading the cells back, a walk over
the heap; the loop was also read in disassembly).

A formation `[a,b,c]` of three different species is loaded as `[c,c,a]` in half of all cases and
as written (three blocks) in the other half.

- **The loop.** `FUN_80055B6C` (`0x80055C80..0x80055D2C`) counts the copies of `cells[0]` and
  keeps "the other species" in a **single register**. In half of the cases (`FUN_80056798() & 1`)
  it writes the cells again as `[other x n, first x m]`. With two species this only exchanges
  their order, and retail's own formations never have more than two.
- **Three species.** The third overwrites the register, so the middle id disappears and the last
  one appears twice.
- **Capture.** `autorun_formation_cell_writers.lua` (writes at `0x80055D14/18`): `[133,151,94]` /
  `[94,133,151]` / `[151,133,94]` / `[32,34,14]` were all read back as `[c2,c2,c0]` in battle,
  with seat 1 using the record pointer of seat 0, on both map03 and rikuroa.
- **The other half.** All three blocks are loaded. A trio that needs too much memory therefore
  makes the battle hang while loading, but only sometimes (captures of the freeze are in the
  heap-budget section of [`battle.md`](../../../subsystems/battle.md)).
- **Randomizer.** `enforce_species_limits` (`crates/patcher/src/encounter.rs`) limits every random
  formation to 2 species and to the highest memory cost that the disc's own formations have.

<a id="who-calls-the-battle-on-screen-test-fun_8005126c"></a>

### Callers of the on-screen test `FUN_8005126C`

*Status:* resolved; nothing calls it, and the search was exhaustive. Evidence: `disassembly`.

Nothing calls `FUN_8005126C` or two of its neighbours, and no drawing code uses its result.

- **The search.** `SCUS_942.54`, all overlay images with a known base and the raw bytes of every
  extracted `PROT.DAT` entry were searched for five forms of reference to `0x8005126C`. There is
  no literal address word (so no dispatch table and no actor template), no `jal`, no `j`, no
  PC-relative branch and no `lui`+`addiu` pair
  ([`address-reference-scan.md`](../../../tooling/address-reference-scan.md)).
- **The same result** holds for `FUN_80035274`, which draws a passive's name, and `FUN_80050D40`,
  which changes an angle over time. Each follows a clean `jr ra` whose delay slot closes the frame
  of the function before, so they are functions and not labels inside one. `FUN_80050D40` has no
  stack frame, the other two do.
- **`FUN_80025054`** is similar. It is the tick of a template whose record `0x80070614` nothing
  refers to. The whole table was searched, because a record reached as `base + index` is not an
  address pair. The start `0x800705FC` is used once, in the field overlay, and is passed directly
  to the allocator as a single record.
- **Controls.** The search finds the template word for `FUN_8004DA00` at `0x800767FC`, the 21
  `jal`s to `FUN_800195A8`, a branch target inside `FUN_8005126C` itself, and the pointer table of
  the menu overlay at `0x801E4F40`.
- **Limits.** A reference in an LZS-compressed PROT entry would not be found, but overlay *code*
  is stored uncompressed, so the images that could contain callers are covered. An address built
  from more than two instructions is not a `lui`+`addiu` pair.
- **The one found.** `FUN_8004DA00` is created by the battle loader `FUN_800513F0`.

Port: `battle_on_screen` is deliberately not called. The three functions are retail code that
cannot be reached, and they are in the `unreferenced` section of the ignore list
([`worklist-classification.md`](../../../tooling/worklist-classification.md#the-reachability-claim)).
They are described in [`battle.md` § Unreferenced SCUS entry
points](../../functions/battle.md#unreferenced-scus-entry-points). The complete list of ported
functions that retail cannot reach, in SCUS and overlays, is on
[`address-reference-scan.md`](../../../tooling/address-reference-scan.md#the-retail-unreachable-set).

<a id="action-sm-state-0xff-treated-as-battle-end-by-the-port"></a>

### Action state `0xFF`

*Status:* resolved. Evidence: `disassembly` (the retail part); the port could reach this path in a
running game and is fixed.

In retail `0xFF` is the **end of a round** and not the end of the battle. It is written only by
the `0x5A` state at the end of an action, if neither side is defeated (`li v0,0xff` /
`sb v0,0x7(a2)` at `0x801E67DC` / `0x801E67E4`, the only store of `0xFF` to `ctx[+0x07]` in
`FUN_801E295C`). A defeat is signalled by `DAT_8007BD71 = 0xFE` (`sb v0,-0x428f(v1)` at
`0x801E6674`) without a change of state. A port that turns `0xFF` into
`battle_end(BattleEndCause::MonsterWipe)` gives a false victory, with loot and XP, after one round
in which both sides survive.

- **Why this happens in play.** The counter is the **turn cursor** `ctx[+0x1A]`
  (`BattleActionCtx::turn_cursor`) and not a field of an actor. `Begin` sets it from the byte for
  a formation advantage, never from `ctx.queued_action`. If neither side is defeated, state `0x5A`
  increments it and compares it with `party_alive + monsters_alive` (`0x801E679C..0x801E67CC`:
  `ctx[+0x1A] + 1` against `ctx[+0x00] + ctx[+0x01] - ctx[+0x25]`). The limit is reached when each
  living fighter has acted.
- **When the test runs.** It runs whenever the caller leaves the state machine at `EndOfAction`
  over a tick (after a monster's spell, after a turn skipped through Sleep or Stone). The first
  round of any battle in which both sides survive therefore reaches the end of the round.
- **Port.** `ActionState::RoundEnd` returns through `EndOfAction`. What retail does there (raising
  the round counter `ctx[+0x28A]`, and `FUN_801F45A4`) runs in the program around it.
  `battle_end(..)` is called only where retail writes `0xFE` (a defeat in `0x5A`, the end of an
  escape in `0x66`). Regression tests: engine-vm
  `full_round_with_both_sides_alive_does_not_end_the_battle`, engine-core
  `round_boundary_state_is_not_a_spurious_victory`.

This is described in full in
[battle-action.md](../../../subsystems/battle-action/state-table.md#0xff-is-the-round-boundary-not-the-battles-end).

### The in-fight action framing and the yaw-counter ladder

*Status:* resolved. Evidence: `capture` + `disassembly`.

Case 6 of `FUN_801D5854` has two versions. The one at `0x801D64C4` is used for every ordinary
action of a running fight, by party and monsters alike.

- **What chooses between them.** `DAT_8007BD71` (`0x801D5CEC..0x801D5CF4`) is the signal for the
  end of the battle. It is `0xFF` until one side is defeated or escapes. It does not separate
  party from monsters:
  [re-do-not-re-walk.md](../../re-do-not-re-walk/battle-presentation.md#the-case-6-party-arm-is-the-battle-over-framing).
- **The pose.** `pitch 0`, `yaw = (ctx[+0x6DA] − actor[+0x46]) & 0xFFF`,
  `TR = (0, 0x500, ctx[+0x6D0])` (the depth scaled by `FUN_801D829C`), and as focus the negated
  `actor[+0x34/+0x38]` with height zero. Then the style in `ctx[+0xD]` is applied (`1`/`3` add a
  half turn; `2`/`3` set `TR.y = 0x400` and add `0x80` of pitch), and the special values for
  character `4`.
- **Start values of the yaw counter** (`ctx[+0x6DA]`, each read from the instruction):
  `sh zero,0x4(s7)` at the start of a round (`0x801E2B40`); `li 0x800` when an action is prepared
  in `0x0C` (`0x801E2CF8`); `li 0x200` next to the store `ctx[7] = 0x14` (`0x801E2F20`); and
  `(rand() % 2) << 11 + 0x280` in `FUN_8004E13C` (`0x8004E288..0x8004E2B0`). The last needs
  argument `2`, `ctx[+0x243] != 2` and `ctx[+0x13] < 3`. Its argument is the header byte `+0x87`
  of the clip that starts, passed by `FUN_8004AD80` (`0x8004BE18..0x8004BE2C`).
- **Change per frame.** The start of the routine adds `max(1, 4 × frame_step / 3)`
  (`0x801E29E4..0x801E2A24`). `battle_melee_hit_spark` has `ctx[+0x6DA] = 0x298` in the middle of
  an art, which is `0x280` plus 24 frames.
- **Captures.** In three PCSX-Redux `.sstate` files with `ctx[7] == 0x19` Gaza (seat 3) is acting.
  All three have `TR (0, 1280, 5324)` = `prescale(0xD00)` with `ctx[+0x6D0] = 0xD00`. The focus is
  `(−433, 0, −291)` / `(785, 0, −39)` / `(0, 0, −1490)` for Gaza's `+0x34/+0x38` of `(433, 291)` /
  `(−785, 39)` / `(0, 1490)`. The capture with `ctx[+0xD] == 2` has pitch `0x80` and
  `TR.y = 0x400`. In each, the yaw is eight units behind `(ctx[+0x6DA] − actor[+0x46]) & 0xFFF`
  (`1657` vs `1665`, `1412` vs `1420`, `574` vs `582`), because the camera follows a counter that
  keeps moving.

Port: `legaia_engine_battle_vm::battle_cam_script`. `ActionFraming::battle_over` is the byte that
chooses the version, `action_framing` leaves out the height of the focus, and
`BattleCamera::observe_action_state` applies the start values when the action state changes. The
change to `0x1E` stands for the start of the swing clip, because the animation player does not
give access to the clip's header byte.

### The fade actor's hold word

*Status:* resolved. Evidence: `disassembly`, read again from the listing.

A hold time of `-1` means that the fade **keeps its final colour until its actor is killed**
(`FUN_80020C14`, `80020c14.txt`).

- `a1 = actor + 0x7C`, so the start delay is `+0x98`, the hold `+0x9A` and the duration `+0x9C`.
  While the delay is positive the tick returns `-1` (`0x80020C28..0x80020C54`).
- When the duration has become negative, the tick sets `actor[+0x62] |= 0x100` (`0x80020C88`).
  With a negative hold, `lh v0,0x1e(a1); bltz v0,0x80020cd4` (`0x80020C90..0x80020C98`) skips the
  countdown, and the tick goes on computing and drawing the colour.
- A hold that is not negative falls by the frame step. When it is no longer positive (`bgtz` at
  `0x80020CB4`), the tick sets `actor[+0x10] |= 8` (finished, `0x80020CC4`) and returns `-1` (draw
  nothing).
- The white screen of an escape therefore stays until the battle is unloaded, and the first flash
  of a summon until state `0x34` kills it.
- Port: `engine-system::fade::FadeState::step`.

### Per-spell magic power / multiplier

*Status:* resolved; the mechanism is decoded, and the formulas are ported and in use

The power of a summon comes from the current stats of the caster and the summoned creature. There
is no fixed number per spell (`+5..+8` in the SCUS spell table are zero). Damage is computed in
three steps: `FUN_801dd0ac` rolls, `FUN_801dd864` scales and `FUN_801ddb30` finishes. The table of
move powers at `0x801F4F5C` is for the special attacks of monsters, not for magic or the party's
arts.

**Where the value is applied**

- The **tick body** of each module applies it, not the stager. The write to `actor+0x14c` is in
  the routine that steps through `ctx+0x279` and is listed in `0x801CF4EC`. PROT 0903, 0910 and
  0913 do damage (every module, including PROT 0909, is classified in
  [`cast-module.md`](../../../subsystems/cast-module.md)).
- The jump table with 7 entries that `FUN_801f2d68` reads (`jr *(0x801F69D8 + state*4)`) is
  something else. It is at offset 0 of PROT 0900 and has five entry points into one routine, which
  interpolates move-VM animation data (`FUN_8003ce9c` / `ce64` / `ceb8`) into GPU packets at
  scratchpad `0x1F800314`. It has no `mult` / `div`, does not write `actor+0x14c` and reads no
  power.
- Modules that do damage call `FUN_801dd0ac` (`a0` = a constant move type per summon,
  `0x10..0x12`; `a1` = the constant `7` for the player's modules; `a2` = target slot), limit the
  result in one of [three ways](../../../subsystems/cast-module/damage.md#the-three-clamp-shapes),
  add it to the displayed number at `actor+0x10` and subtract it.
- Two modules heal, each by a formula with the **level** byte of the caster's spell (found by
  searching 32 slots of the id list at `+0x705` for `actor[+0x1DF]`; the level is at the same
  position from `+0x729`). PROT 0905 (Vera) restores `record[+0x729 + slot] * 0x20 + 0xe0`,
  limited by the pair `+0x14C` / `+0x14E`, skipped if `HP == 0` or `+0x16E & 4`, and shown through
  `+0x10` as a negated number at `0x801F7D0C`. PROT 0911 (Orb) restores `(level << 6) + 0x1c0` for
  the whole party. Both also cure status effects from level `>= 3`. Neither formula is
  `(power_byte << 5) + 0xe0`.

**The roll (`FUN_801dd0ac`, `overlay_battle_action_801dd0ac.txt`)**

- For a summon (attacker slot `7`, the seat of the creature in `DAT_801C9370`):
  `roll = rand % (INT@+0x168 + 1) + HP@+0x14c + DAT_801C9370[ctx+0x13]_INT * 2`, minus the
  reduction by the defender. `HP` and the first `INT` are the creature's, the second `INT` is the
  caster's. The instructions are `bne a1,7` at `0x801DD104`, `lhu 0x168(s1)` + `div` + `mfhi` at
  `0x801DD114..0x801DD148`, `lhu 0x14C(s1)` without a shift at `0x801DD16C`, and the caster's
  `lhu 0x168` doubled at `0x801DD170..0x801DD17C`; on the way it stores `2` to `0x80084448`
  (`0x801DD178`). For all other attacks there are two random numbers:
  `rand % ((power >> 2) + 1) + rand % ((INT >> 1) + 1) + (HP >> 8) + power + INT * 2`
  (`0x801DD18C..0x801DD25C`).
- These other attacks read the table of move powers at `0x801F4F5C`, 26 bytes per record (static
  data of the battle overlay, PROT 0898; parser `legaia_game_tables::move_power`), through the map
  of 128 bytes from id to index at `0x801F4E63` (`param_1 = map[actor[+0x1df]]`). The record (`+0`
  power, `+0x0a` kind of impact, `+0x0b` texture page of the trail, `+0x0d` sound cue, `+0x12` /
  `+0x16` lists of effect ids, `+0x0c` a designer's tag that is not read) is on
  [`move-power.md`](../../../formats/move-power.md).
- The map covers 44 ids of the spell table: indices `0x10..=0x2b` are the named special attacks of
  monsters (`0x25..=0x74`), indices `0x01..=0x0f` unnamed enemy attacks (`0x04..=0x07` /
  `0x12..=0x1F`). The ids of basic attacks and arts, `0x08..=0x11` and `0x16..=0x18`, are not in
  it (from a live capture, Vahn's Somersault `0x0F` would use record 0 with power zero). The
  party's arts use the power byte of each strike in the art record (`art_strike.rs`), and
  `apply_basic_attack` the fixed `art_strike_damage_default`.

**Scaling and finishing**

- `FUN_801dd864` applies the 8x8 table of element affinities `0x801F53E8` (PROT 0898 file
  `0x26BD0`, parser `legaia_game_tables::element_affinity`), the status bits, and for summons
  `roll += roll*(power-1)>>3`. The table is `matrix[attacker][defender]`. Its values change the
  damage by +/-4% (diagonal 96, opposite pairs 104, default 100). It is not a table of weaknesses
  with x0 / x2.
- Element per character, `0x801F5480`: Vahn = fire, Noa = wind, Gala = thunder, Terra = wind. An
  enemy's element is in its record, `lbu ...,0x1d(record)` with `record = 0x801C9348[slot-3]`
  (`MonsterRecord::element`; the spoils of a victory read `+0x44/+0x46/+0x48` of the same record).
- Percentage of a summon's power per caster, `0x801F5468` (index `(char_id-1)*8 + summon_element`;
  PROT 0898 file `0x26C50`, `ElementAffinity::summon_power`): own element 100, opposite 40, Gala
  with dark 60.
- `FUN_801ddb30` halves the damage for equipment that resists the element, halves it for a guard,
  replaces zero damage by `rand%9+8`, applies the percentage for summons and the limit 9999, fills
  the Spirit gauge, takes MP and applies the stat reductions per element.

**Port** (detail: [`battle-formulas.md` § engine-side mirror](../../../subsystems/battle-formulas.md#engine-side-mirror---engine-battle-vmbattle_formulas))

- The formulas are in `legaia_engine_battle_vm::battle_formulas`: `summon_attacker_roll` /
  `summon_defender_roll` / `summon_predamage` / the `apply_*` functions / `heal_summon_amount` /
  `damage_finish` / `spirit_gauge_fill`. The part of the last step that changes state is in the
  live battle context.
- Special attacks of monsters: the table is loaded into `World::tables.move_power`
  (`engine-battle::move_power::MovePowerCatalog`). `cast_spell_on_slots` takes the damage of a
  monster's cast from `World::enemy_move_predamage` (`arts_physical_predamage_lazy` with the
  move's `+0` power, INT from `battle.accuracy`, defense from `battle.defense_split`). It uses
  three or five random numbers in the order of `FUN_801dd0ac`.
- Summons of the player: `World::player_summon_predamage` (the creature's record from
  `battle_data`, the caster's spells with ids at `+0x13D` / levels at `+0x161`, the `0x801F5468`
  percentage). A summon that has lost HP during the battle is not modelled.
- Affinity: `World::enemy_affinity_pct` scales by `matrix[enemy_element][party_member_element]`
  inside the roll, before the threshold for the bonus. `World::cast_affinity_pct` scales Seru
  magic by `matrix[summon-creature element][target element]` after the roll
  (`World::summon_attacker_element`, `World::battle_slot_element`).
- All of this runs only if the tables are installed, so a battle without a disc is bit-identical
  to the version without tables.

**Records that create the effects of a move (the `+0x12` / `+0x16` lists)** (detail:
[`move-power.md` § effect-prototype
records](../../../formats/move-power.md#effect-prototype-records---the-spawn-path))

- Other tables: `EffectAuxTables` for the table of prototype pointers `0x801F6324` and the sound
  table `0x801F6418`; `parse_impact_effect_table` for the entries `0x801F53D4` that `+0x0a`
  selects (packed `u32` settings, not pointers).
- Each `0x801F6324` entry is an overlay address of a move-VM record of variable length, in the
  format of a summon part (`+0x00 i16 model_sel`, `+0x04` bytecode), created by `FUN_80050ed4` →
  `FUN_80021B04`. A byte with its high bit set in the list selects the 2D effects in `efect.dat`
  instead (`FUN_801dfdf0` → `EffectCatalog`, `spawn_by_ui_id`).
- The first index of the library models, `gp[0x754]` (global `0x8007BA6C`), is `0` if no library
  of battle effect models is loaded, otherwise **`party_count + 2`**. One value per battle serves
  move effects and summon parts. Evidence: a PCSX-Redux breakpoint on `FUN_80021B04` (probe
  `autorun_summon_model_base`; chain `FUN_801e09f8 → FUN_80050ed4 → FUN_80021B04`,
  `ra = 0x80050F08`), and `0x8007BA6C` compared with the party count `0x80084594` over all
  mednafen states; checked by `crates/mednafen/tests/summon_model_base.rs`.
- Engine: `World::spawn_move_fx` (`MovePowerCatalog::fx_for_move_id`) creates a `SummonScene` at
  the start of the library (PROT 0871 at a fixed `DAT_8007C018[3..]`) and runs it in the move VM
  (`tick_move_fx` / `active_move_fx_part_draws`). The transform of a part is the engine's
  interpretation; retail's is in the last part of `FUN_80021DF4`. Texture page of the trail
  `+0x0b` → `0x7700 + id` (`World::active_move_fx_trail_texpage()`). Sound cue `+0x0d` through
  `World::take_pending_move_fx_cue()`, `legaia_engine_audio::classify_cue` → `CueDispatch` (the
  decoding in `FUN_8004fcc8`) and `engine-session::battle_fx::spawn_pending_move_fx` in both
  players. The third argument of a voice is the **length of a read** and not a pitch:
  `FUN_8003D53C` compares it with `0x2A31` at `0x8003D5C8`.
- Sound bank: `program` / `tone` of the cue (`DAT_8006F198`,
  [`sfx-table.md`](../../../formats/sfx-table.md)) index the music VAB of the scene, which the BGM
  sequencer already has open (`FUN_80065034` reads the current bank of libsnd).
  `SfxBank::play_one_shot(spu, scene_vab)` does the same; there is no separate bank.
- After-image: `FUN_801e1ab0`, which draws the streak, is ported as
  `legaia_render_kernels::afterimage::build_afterimage_quad`. Its projection of the corners,
  `FUN_800195a8` ([detail](../../functions/renderer.md#800195a8)), is
  `legaia_render_kernels::billboard::project_billboard`, called with the same values (`+0x120` in
  Y, half the width `state+0x6c6 - 0x200`, half the height `0x100`) by
  `afterimage::project_streak_corners`. The sine table of `RotMatrix*` is `trunc(4096*sin)` (test
  with a disc `gte_sin_lut_real`).

This is described in full in
[`battle-formulas.md`](../../../subsystems/battle-formulas.md#element-affinity-matrix-fun_801dd864-0x801f53e8),
[`move-power.md`](../../../formats/move-power.md) and
[`cast-module.md`](../../../subsystems/cast-module.md).

### MP-cost ability-bit priority (half vs quarter)

*Status:* resolved. Evidence: `disassembly`, read again from the listing.

If a character has both discounts, half wins over quarter. Both subtract the cost shifted right,
and neither divides (`overlay_battle_action_801e295c.txt`). The bits are in the word `+0xF4` of
the caster's record (`lw v1,0x6bc(v0)` relative to `0x80084140`, `0x801E4560` / `0x801E3D04`). The
shift is in the delay slot of each branch (`srl v0,s0,0x1` at `0x801E4570`, `srl v0,s0,0x2` at
`0x801E457C`). Without a bit, the `beq` to `0x801E4584` jumps over the one `subu s0,s0,v0` at
`0x801E4580`.

- The code exists twice, byte-identical: `0x801E4568` in state `0x28` (after `jal 0x8003EC70` at
  `0x801E44EC`, which loads the archive of a capture-class spell) and `0x801E3D0C` in state `0x3C`
  (after the case for the Point Card, `+0x1DF == 0xFE`, at `0x801E3C4C`).
- Order: `andi 0x20; bne <half>`, then `andi 0x10; beq <none>` =
  `if (bits & 0x20) {half} else if (bits & 0x10) {quarter}`.
- Formula: half = `cost - (cost>>1)` (rounded up for odd costs). "MP-quarter" =
  `cost - (cost>>2)`, so the character pays 3/4 and not `cost/4`.
- Port: `battle_formulas::mp_cost_after_ability_bits`, used by all three places that cast (the two
  states and `cast_spell_on_slots`); `MpCostModifier::from_ability_flags`. The MP cost uses no
  random number.

<a id="two-battle-context-bytes-read-wrong"></a>

### Two battle-context bytes

*Status:* resolved. Evidence: `disassembly`

- `ctx[+0x26]` is the **HUD element id of the level-up banner** (`0x65`). The code at `0x801E61B4`
  passes it to `FUN_801D8DE8` as the element id, among similar calls with constant ids.
  `0x801E723C` is the only place that assigns it, `0x801E6D3C` increments it, and `0x801E2CFC`
  clears it. It changes the start value of the countdown in `0x50` (`0x96` instead of `0x3C`) and
  lets the player skip the banner in `0x51` (59 frames that cannot be skipped, then a button
  press).
- `ctx[+0xD]` is the **camera variant of an action**, `0..=3` (the comparisons in the `ctx[+0xD]`
  row, `0x801D6510` / `0x801D6698` / `0x801D689C`). It gets `rand() % 4` when an action is
  prepared, and jump table `0x801CF144` restricts it for each category.

<a id="a-spell-its-caster-has-not-learned-rolls-9999"></a>

### Damage of an unlearned spell

`disassembly` + `capture`. If a script makes a character cast Zenoir or Gola Gola without having
learned it, retail shows `9998` / `9999`. The damage roll looks the spell up in the caster's list
(`FUN_801DD864`). For a spell that is not there it reads slot `0x20`, whose level is `0`. The
`srl` by `level - 1` then wraps, and the roll reaches the maximum. This happens only with a cast
injected by a script, never in play.

This is described in full in
[`battle-formulas.md`](../../../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned).

<a id="why-a-monsters-strike-gate-read-a-short-age"></a>

### Age of a monster's strike gate

Evidence: `disassembly` for the rules, `capture` for the states. The age is the number of passes
since a monster entered its strike state. In the comparison it was too short in some stills. Three
separate faults looked like one, a `camera` score of about `.87`.

- **The random numbers of the replay.** The strike loop starts a swing and tests for the end of
  the queue at the next position in the same pass (`0x801E3998..0x801E39AC`), so a queue of one
  byte leaves for `0x1F` in its first pass. `battle_cave01_mushroom_strike` has `06 06 00`, cursor
  `1`, and the swing started over the idle clip of the arrival (`+0x1DC` bit 1). A replay that
  draws `05 00` leaves `0x1E` at age `0`, and `age_short` runs it again in the first tick of the
  state, before case 7 is first set. Such a capture uses the [stream
  fallback](../../../tooling/retail-compare/battle-camera-ease.md#a-swing-staged-behind-the-capture).
- **In a capture with the walk clip, the accumulator does not tell when the monster arrived.** It
  counts from the last time the walk clip started again. `battle_nilboa_warfish_strike` has `288`
  at gap `1490`, increment `150`, one pass into case 7. The increments follow a fixed series from
  `0x700` (`ceil(gap / 0xC)`, then `gap -= inc * step`), so the increment tells the pass
  (`strike_passes_off_table`).
- **The camera moving closer to the monster.** `FUN_801E93C8` keeps `ctx[+0x243]` while `+0x87` is
  set in the seat's clip (`0x801E9458..0x801E94A4`). A port that does not read this lets the end
  of the strike loop clear the mark that the start of the clip stored, and case 7 then moves
  toward the wrong depth.

This is described in full in [`retail-compare.md`](../../../tooling/retail-compare.md) and
[`battle-stage-camera.md`](../../../subsystems/battle-stage-camera/camera-action-shots.md#post-strike-shots-cases-7-and-8).

<a id="how-long-0x6e-and-0x6f-hold-and-what-the-hold-moves"></a>

### The holds at `0x6E` and `0x6F`

Grade `capture` for the lengths, `disassembly` for what runs during the wait. These two states
wait for the disc. `0x6E` waits for the read that `0x28` started (`jal 0x8003DE7C` at
`0x801E4F08`), and `0x6F` for the seek to the monster's voice file that `0x6E` then starts
(`FUN_8003F2B8(1)`). In the casts recorded with PCSX-Redux they last `14..=17` and `4..=6` vsyncs
in every module and fight. With mednafen's disc drive `0x6F` lasts as long as the seek, with `20`
and `31` vsyncs left in the two states that were saved in it. The port uses the rule of that drive
([audio](../../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)).

Other things happen while these states wait, so a port that finishes the load at once still
differs from retail: `0x6E` moves the camera in each pass (`0x801E4F00`), and `0x6F` lowers
`ctx[+0x6D0]`. With the wait in the engine, the camera equals retail's to the unit through `0x6E`,
and the later shots that use `ctx[+0x6D0]` are where retail's are.

### A battle target surface's replay

Grade `disassembly` for the states, `capture` for the frames. This section covers the windows in
which a player chooses the target of a spell or item. The command code tests eight sub-cursor
values that are not among those for choosing a command (`0x801D0D30..0x801D0DA4`): `0x5B..=0x5E`
and `0x64..=0x67`, one for each window and kind of target, each with its own code, confirm and
cancel. `BattleFlowState` decodes all eight, and the World sets the flow byte to the one that fits
the open window. Spells of the magic window that hit all targets wait for a confirm, as in `0x5E`
/ `0x67`. The replay moves the window's cursor to the row that the seat's `+0x1DF` names before it
confirms.

`battle_magic_target_gaza2_retail` (`0x5C`) and `battle_item_allparty_gaza2_retail` (`0x66`) are
catalogued and are reached with a `phase` score of `1.000`. In the second, the `All Allies` plate
is at the position of record `0x3E`, which `FUN_801D57E8` copies to the plate for the target
(`image` `.996`). In the first, the third tab of the path at the top shows `Magic`, the name of
spell `0`, for a Seru spell (`.991`).

This is described in full in
[`battle-command-flow.md`](../../../subsystems/battle-command-flow.md#the-window-target-sub-cursors).

<a id="which-frame-the-effect-script-walk-reads-as-a-loop-ends"></a>

### Effect-script frame at a loop end

*Status:* resolved; the effect script uses the cursor after it has advanced, before a new clip
starts. Evidence: `disassembly` + `capture`

`FUN_80047430` passes `(+0x68 >> 4) & 0xFF` to `FUN_801DEA50` at `0x800478B8`, before both the
start of a requested clip by `+0x1DC` (`0x800478F4`) and the test for the natural end
(`0x80047A48`). A PCSX-Redux run of `cort_evolved_card_first_menu` with a breakpoint where parts
on the floor are created (`0x801DEF08`) shows the first approach of the evolved Cort. Its footstep
effects start at the frames `1`, `4`, `7`, `10` of the walk entry. The one for frame `13` starts
at frame `12` of the clip, which has 12 keyframes (cursor `200`), in the pass in which the idle
clip of the arrival ends the walk. `battle_jou_cort_181_strike` contains the same walk: three
rings `12` vsyncs apart, the newest on the ground where Cort arrived, at the distances the body
has at keyframes `6`, `9` and `12`.

In that pass the idle clip starts and the walk does not start again, so the effect for frame `1`
of a new cycle does not appear beside the one for frame `13`. A walk that passes the end of its
clip without arriving starts again and runs frame `0` in the same pass (`0x80047B54`, then the
second call of the script at `0x80047C08`). No recording contains such a pass.

This is described in full in
[`battle-action.md`](../../../subsystems/battle-action.md#the-per-action-effect-script-fun_801dea50).

<a id="a-walk-that-arrives-on-its-crossing-stomps-once"></a>

### Walk ring at the end of an approach

*Status:* resolved; the engine restarted the walk before it started the requested clip, and the
replay reached the end a pass too early. Evidence: `disassembly` + `capture`

In the replay of `battle_jou_cort_181_strike` there was a footstep ring that retail's frame does
not have, because of two faults in the port. In `FUN_80047430` the test of bit 0 comes first:
`andi v0,v1,0x1` / `bne v0,zero,0x80047940` at `0x800478F4`, then the movement and the start of
the new clip, `jal 0x8004AD80` at `0x80047A3C`. Then `lw s3,0x4c(s5)` loads the new clip's record,
and the test for the natural end at `0x80047A48` is made on that clip with the cursor at zero. A
walk that passes its end in the same pass in which a clip is requested with bit 0 is therefore
never restarted. The first call of the effect script uses the last record of the walk, and the
second reads the new clip. If the natural end is tested first, the walk restarts and the effect of
frame `1` appears beside that of frame `13`. The port now restarts a clip at its natural end only
if no clip is requested with bit 0 (`World::tick_battle_animations_walk`, `cut_first`).

The stored earlier values in the capture tell when Cort arrived. The cursors of the walk are
`.., 164, 176, 188`, and the next slot has the idle clip at `0`, so the pass of the arrival
advanced the walk to `200` of `192` and started the effect for frame `13` there. A replay that is
placed only by distance passes the end one pass before its arrival. If it is placed by the stored
cursors (`CaptureApproach::arrival_walk`), and requested clips start first as in retail, there is
one ring in the pass of the arrival. The two live rings of the capture are then present whether or
not the snapshot removes old ones, and `image` scores `.963`.

This is described in full in
[`battle-action.md`](../../../subsystems/battle-action.md#the-per-action-effect-script-fun_801dea50)
and
[`retail-compare.md`](../../../tooling/retail-compare/battle-effects.md#a-turning-effect-parts-banks-are-a-clock).

<a id="the-end-of-action-hp-wait-in-normal-play"></a>

### The end-of-action HP wait in normal play

At the end of an action, state `0x51` counts down only while `FUN_801E7250` finds that the current
HP `+0x14C` of the targeted party member equals the displayed HP `+0x172`. The displayed value
changes only through the accumulator `+0x10`. The game therefore hangs if a routine changes the
current HP of a party member and sets neither of the other two.

**What writes HP.** `SCUS_942.54` and PROT entries 0895 to 1000 were searched for stores at those
three offsets. The table lists each store to the current HP without a store to the accumulator
within about fifteen instructions:

| Site | Routine | Can it leave the two values of a party member different? |
|---|---|---|
| `0x8004219C` | effect of the Point Card, `FUN_800402F4` class `0x0E` | **yes** |
| `0x801E75EC`, `0x801E7684` | damage from poison and venom, `FUN_801E752C` | no: both copy the current HP into `+0x172` |
| `0x801EEA2C`, `0x801EEA3C`, PROT 0960 `0x801F80C8` | the total `+0x00` of a combo, applied at its end | no: the hits have already been added to `+0x10` |
| `0x80053D94`, `0x8005517C`, `0x801EEE38` | setup of a seat | no: both fields are written |
| `0x80046ECC`, `0x8004F398`, `0x8004FBA4`, `0x801E5924` | a fallen member set from 0 to 1 HP as the battle ends | no: the battle is over |
| `0x801E78A0`, PROT 0907 `0x801F7E58`, 0916 `0x801F7E14`, 0931 `0x801F8814`, 0940 `0x801F809C..0x801F816C`, 0957 `0x801F9364`, 0969 `0x801F6AB8` | a capture, kills by a summon, the seat of a double, the caster's own death, the evolved form | no: monster seats |

Four healing summons (PROT 0905 `0x801F7D0C`, 0911 `0x801F7B90`, 0919 `0x801F8114`, 0930
`0x801F7A3C`) and the three healing cases of `FUN_800402F4` overwrite the accumulator, and so lose
a change that is still being shown. Every other cast module adds to it. This matters only if the
displayed HP is still moving at that moment. The Final Heal in state `0x50` is the only heal that
can follow a hit inside one action, and in twelve recorded revivals the display had always stopped
before it. That case has not been observed, and the answer does not depend on it.

**The run.** Scenario `battle_menu_rugi_barra_retail`: a retail executable, a card that the party
owns and `1307371` points earned in shops.
[`autorun_point_card_ally_pad.lua`](../../../../scripts/pcsx-redux/autorun_point_card_ally_pad.lua)
writes nothing to the game's memory. It selects a Healing Leaf and cancels at the choice of the
ally, selects the Point Card, presses Left once and confirms.

| Target | State `0x51` |
|---|---|
| Vahn, the user | hangs to the end of the run: current HP `0`, displayed `796`, accumulator `0`, countdown `0x3C` |
| Noa, one step further with the cursor | hangs to the end of the run: current HP `0`, displayed `1372`, accumulator `0`, countdown `0x3C` |
| the monster that the cursor selects first | ends after `81` vsyncs, and the next round starts |

**Port.** The fix for the cursor of items used on enemies and the guard against battle freezes are
both on by default, and either one alone lets the fight go on. With both off, which is the
retail-faithful setting, the action hangs as in retail
(`a_point_card_on_an_ally_ends_the_action_with_the_readout_guard`).
