# Battle action state machine

The action state machine, `FUN_801E295C`, carries out a committed battle command over many frames. It walks the attacker to the target, plays each swing, applies damage, runs the stages of a spell, waits for the HP readout to settle, and then picks the next combatant.

It is the largest function in the battle overlay (extraction PROT 0898, resident in the `0x801C0000+` overlay region): 16 KB, 4099 MIPS instructions, 155 outgoing calls. It runs once per frame and does not interpret bytecode. Each state waits for a condition, such as a clip being committed, a timer running out or a range check passing, and then stores the next state byte.

The Rust port implements every state in `crates/engine-battle-vm` and both play hosts run every battle action through it.

## At a glance

| Item | Value |
|---|---|
| Driver | `FUN_801E295C`, called every frame from the battle tick `FUN_80046A20` right after the command-flow dispatcher `FUN_801D0748` |
| Dumps | `ghidra/scripts/funcs/overlay_battle_action_801e295c.txt`, `overlay_0898_801e295c.txt` |
| Context | `_DAT_8007BD24` -> the battle context (`0x800EB654` in the captures); `ctx[N]` below is byte `N` of that struct |
| State byte | `ctx[+0x07]` (written `ctx[7]`). Jump table `0x801CED44`, 256 slots, no default |
| Active actor | `(&DAT_801C9370)[ctx[+0x13]]` - the [8-slot actor table](battle.md#battle-actor-record), slots 0..2 party, 3..7 monsters |
| Action category | `actor[+0x1DE]`: `0` Tactical Arts, `1` Item, `2` Magic, `3` Attack, `4` Spirit, `5` Run |
| Queue | `actor[+0x1DF..+0x1F2]`, cursor `ctx[+0x15]`; attack band ends on `0x00`, magic band on `0xFF` |
| Animation handshake | The SM writes the queued clip `actor[+0x1DA]` and waits for the committed clip `actor[+0x1D9]` |
| Timer | `ctx[+0x6D8]`, an `i16` countdown decremented by the frame step `DAT_1F800393` |
| Turn cursor | `ctx[+0x1A]`, a position in this round's battle order |
| Battle end | Signalled through `DAT_8007BD71 = 0xFE`, never through the state byte |
| Port | `legaia_engine_battle_vm::battle_action` (`crates/engine-battle-vm/src/battle_action/`), hosted by `engine-core`'s `World::step_battle` |

Three values decide what the state machine does with an action:

1. **Action category** - `actor[+0x1DE]`, read once at the seed state `0x0C` and used to pick the band.
2. **Execution phase** - `ctx[7]`, the outer `switch`.
3. **Per-actor sub-state** - the flag bits at `actor[+0x1DC]` (`0x01` windup done, `0x02` advance done - the latch held while a staged swing is in flight, `0x04` exit) plus scratch fields such as `+0x1DA` / `+0x1D9` and the queue.

### Related pages

| Topic | Page |
|---|---|
| The `0x51` exit gate, the HP readout wait, the `0x19` approach wait (the two retail softlock classes) | [`battle-action-exit-gates.md`](battle-action-exit-gates.md) |
| Helpers this SM calls: range, escape roll, AI delegation, summon dispatch, pose driver, voice cues, PRNG | [`battle-action-helpers.md`](battle-action-helpers.md) |
| How the queue is built: Tactical Arts, Miracle / Super Arts, the action validator | [`battle-action-queue.md`](battle-action-queue.md) |
| Command menu that commits the action; the round loop | [`battle-command-flow.md`](battle-command-flow.md) |
| Damage, accuracy and block kernels | [`battle-formulas.md`](battle-formulas.md) |
| Capture-class cast modules driven by states `0x6E..0x71` | [`cast-module.md`](cast-module.md) |
| Slow motion, after-image ghosts, tint passes | [`battle-actor-rendering.md`](battle-actor-rendering.md) |
| Banners and screen-element placement | [`battle-hud.md`](battle-hud.md) |
| Context struct, actor record, scene loader | [`battle.md`](battle.md) |

### Phase diagram

Each box is a band of state bytes. Every state is listed in [the state table](battle-action/state-table.md).

```mermaid
stateDiagram-v2
    [*] --> Begin
    state "0x00 Begin" as Begin
    state "0x0A / 0x0B Pre-action wait" as Wait
    state "0x0C Action seed" as Seed
    state "0x14..0x20 Attack chain" as Attack
    state "0x28..0x2E Magic / Item cast" as Magic
    state "0x32..0x38 Summon" as Summon
    state "0x6E..0x71 Capture cast module" as Module
    state "0x3C..0x40 Item or support spell" as Item
    state "0x46..0x48 Spirit" as Spirit
    state "0x64..0x66 Run" as Run
    state "0x68..0x6B Monster run" as Flee
    state "0x50..0x52 Done / cleanup" as Done
    state "0x5A End-of-action gate" as Gate
    state "0xFF Round boundary" as Round
    Begin --> Wait
    Wait --> Seed
    Seed --> Attack: category 3
    Seed --> Magic: category 2, or item 0x98 / 0x99
    Seed --> Item: category 1, or low-class magic
    Seed --> Spirit: category 4
    Seed --> Run: category 5, party
    Seed --> Flee: category 5, monster
    Seed --> Done: category 0, or dead actor
    Magic --> Summon: sub-route 9
    Magic --> Module: capture-class spell
    Attack --> Done
    Magic --> Done
    Summon --> Done
    Module --> Done
    Item --> Done
    Spirit --> Done
    Run --> Done: run failed
    Run --> [*]: escaped, battle-end signal
    Flee --> Gate
    Done --> Gate
    Gate --> Wait: next actor
    Gate --> Round: everyone has acted
    Gate --> [*]: a side is wiped, battle-end signal
    Round --> [*]: back to the command flow
```

## Outer dispatch - `ctx[7]` action-state cursor

- [Battle action: the outer dispatch and its state table](battle-action/state-table.md) - the `ctx[7]` action-state cursor and the table of its states.
- [Battle action states: attack, magic and summon](battle-action/states-attack-magic.md) - states `0x00` to `0x38` in detail.
- [Battle action states: spirit, done, run and capture](battle-action/states-spirit-run.md) - states `0x3C` to `0xFF` in detail.

## The cast-effect driver's camera script

- [Battle action: the cast cameras](battle-action/cast-cameras.md#the-cast-effect-drivers-camera-script) - the cast-effect driver's camera script and the summon close-up camera.

## The summon cast close-up camera

See [Battle action: the cast cameras](battle-action/cast-cameras.md#the-summon-cast-close-up-camera).

## Inner dispatch - actor action category

- [Battle action: the inner dispatch](battle-action/inner-dispatch.md) - the per-category arms, the camera-angle variant and which half of a cast the state machine runs.

## The turn cursor `ctx[+0x1A]`

- [Battle action: the turn cursor, the facing store and the per-actor sub-state](battle-action/turn-cursor.md#the-turn-cursor-ctx0x1a) - the turn cursor, the cast-begin facing store, the per-actor sub-state surface, port notes and decompile quirks.

## The cast-begin facing store

See [Battle action: the turn cursor, the facing store and the per-actor sub-state](battle-action/turn-cursor.md#the-cast-begin-facing-store).

## Per-actor sub-state surface

See [Battle action: the turn cursor, the facing store and the per-actor sub-state](battle-action/turn-cursor.md#per-actor-sub-state-surface).

## Notes for the engine port

See [Battle action: the turn cursor, the facing store and the per-actor sub-state](battle-action/turn-cursor.md#notes-for-the-engine-port).

## Decompiler artifacts

<a id="decompile-quirks-worth-knowing"></a>

See [Battle action: the turn cursor, the facing store and the per-actor sub-state](battle-action/turn-cursor.md#decompile-quirks-worth-knowing).

## Engine port

- [Battle action: the engine port](battle-action/port.md) - staged-anim playback and where an action leaves its combatants.
- [Battle action: the sound a melee swing makes](battle-action/melee-sound.md) - the swing's sound cues and which half of them the port plays.

## The per-action effect script (`FUN_801DEA50`)

- [Battle action: the per-action effect script](battle-action/effect-script.md) - `FUN_801DEA50`, the script each action's effects run from.

## Unhandled states

<a id="open-work"></a>

The state byte dispatches through a 256-entry `jr` jump table at `0x801CED44` with no `default` (`sltiu v0,ctx[7],0x100; jr v0`; see `ghidra/scripts/funcs/overlay_0898_801e295c.txt`). The handled states are `0x00`, `0x0A`-`0x0C`, `0x14`-`0x19`, `0x1E`-`0x20`, `0x28`-`0x2E`, `0x32`-`0x38`, `0x3C`-`0x40`, `0x46`-`0x48`, `0x50`-`0x52`, `0x5A`, `0x64`-`0x66`, `0x68`-`0x6B`, `0x6E`-`0x71`, `0xFD`, `0xFF`.

Every other value (`0x07`, `0x21`-`0x27`, `0x39`-`0x3B`, `0x41`-`0x45`, `0x49`-`0x4F`, `0x53`-`0x59`, `0x5B`-`0x63`, `0x6C`-`0x6D`, `0x72`-`0xFC`, and the low-band gaps) has no case body: its table slot is the shared post-switch epilogue (the knockback / shove settle at `0x801E6814`), a safe no-op. No path in the dumped battle-overlay corpus writes any of them into `ctx[7]`, with one exception: `0x67` is written by case `0x66` and has no body - the terminal hold after a successful escape.

Still open: every `0x51` park captured so far needed an external HP write to set up; the live-caught retail park is the `0x19` class. Both are written up in [`battle-action-exit-gates.md`](battle-action-exit-gates.md), with the settled thread in [`re-settled-threads.md`](../reference/re-settled-threads/battle/camera-stage.md#endless-camera-orbit---the-0x19-attack-approach-park).

`FUN_801E7250` (the `0x51` HP-bar settle check: it freezes the `ctx[+0x6D8]` countdown while any relevant actor's live HP `+0x14C` differs from its displayed value `+0x172`) and `FUN_801E7824` (the `0x68` removal of a monster that runs away: queued anim from the monster record, HP pair and facing zeroed, retarget to `8`, run-UI banner opened) are both ported in `crates/engine-battle-vm/src/battle_action/`.

The `actor[+0x1F9]` Spirit-shield branch of state `0x47` is set by the applier `FUN_800402F4` case 5 (gated on a non-zero target roll) and cleared by case 4. The case is selected by `actor[+0x1E8]`, seeded at state `0x3C` from the spell table's class byte (`DAT_800754C8 + spell_id*0xC + 0`): class 5 is the shield, class 4 the cleanse ([`spell-table.md`](../formats/spell-table.md)).

## See also

**Reference** -
[Battle scene loader](battle.md) ·
[Damage / accuracy formulas](battle-formulas.md) ·
[Move-table VM](move-vm.md) ·
[Effect VM](effect-vm.md) ·
[Art records](../formats/art-data.md)

## Moved sections

These sections live on sibling pages; the anchors remain so existing links resolve.

- <a id="0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind"></a>[`+0x0E`/`+0x0F` is the frame style, and `+0x10` is the kind](battle-hud/placement-arts-banner.md#0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind)
- <a id="3-damage-is-one-power-byte-per-animation-hit-event"></a>[3. Damage is one power byte per animation hit event](battle-action-queue.md#3-damage-is-one-power-byte-per-animation-hit-event)
- <a id="a-tactical-art-is-an-ordinary-attack-band-action"></a>[A Tactical Art is an ordinary attack-band action](battle-action-queue.md#a-tactical-art-is-an-ordinary-attack-band-action)
- <a id="action-validator-fun_8003fb10"></a>[Action validator (`FUN_8003FB10`)](battle-action-queue.md#action-validator-fun_8003fb10)
- <a id="actor-pool-leaf-helpers"></a>[Actor-pool leaf helpers](battle-action-helpers.md#actor-pool-leaf-helpers)
- <a id="ai-delegated-0x380-party-members---what-is-and-isnt-pinned"></a>[AI-delegated (`0x380`) party members - what is and isn't pinned](battle-action-helpers.md#ai-delegated-0x380-party-members---what-is-and-isnt-pinned)
- <a id="arts-announcement-banner-fun_801e2524--fun_801e2650"></a>[Arts announcement banner (`FUN_801E2524` / `FUN_801E2650`)](battle-hud.md#arts-announcement-banner-fun_801e2524--fun_801e2650)
- <a id="battle-helper-functions"></a>[Battle helper functions](battle-action-helpers.md#battle-helper-functions)
- <a id="battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout"></a>[Battle voice cues - the XA30 grunt vs the XA2/XA4/XA6 arts shout](battle-action-helpers.md#battle-voice-cues---the-xa30-grunt-vs-the-xa2xa4xa6-arts-shout)
- <a id="case-0---the-submenu-close-up-framing"></a>[Case `0` - the submenu close-up framing](battle-action-helpers.md#case-0---the-submenu-close-up-framing)
- <a id="enemy-agl-action-budget-fun_801e9fd4"></a>[Enemy AGL action-budget (`FUN_801E9FD4`)](battle-action-helpers.md#enemy-agl-action-budget-fun_801e9fd4)
- <a id="enemy-boss-stagers--the-record-table-trim"></a>[Enemy boss stagers + the record-table trim](battle-action-helpers.md#enemy-boss-stagers--the-record-table-trim)
- <a id="enemy-fire-tail---move-vm-part-not-the-widget-path"></a>[Enemy "Fire Tail" - move-VM part, not the widget path](battle-action-helpers.md#enemy-fire-tail---move-vm-part-not-the-widget-path)
- <a id="fun_80042558---per-frame-stat-aggregator"></a>[`FUN_80042558` - per-frame stat aggregator](battle-action-helpers.md#fun_80042558---per-frame-stat-aggregator)
- <a id="fun_801d829c---camera-angle-tween-prescale"></a>[`FUN_801D829C` - camera angle-tween prescale](battle-action-helpers.md#fun_801d829c---camera-angle-tween-prescale)
- <a id="miracle--super-in-the-live-player-driven-arts-submenu"></a>[Miracle / Super in the live player-driven Arts submenu](battle-action-queue.md#miracle--super-in-the-live-player-driven-arts-submenu)
- <a id="overlay-local-prng-fun_801d0290"></a>[Overlay-local PRNG `FUN_801D0290`](battle-action-helpers.md#overlay-local-prng-fun_801d0290)
- <a id="root-cause-the-walk-tag-fallback-in-state-0x14"></a>[Root cause: the walk-tag fallback in state `0x14`](battle-action-exit-gates.md#root-cause-the-walk-tag-fallback-in-state-0x14)
- <a id="seru-magic-summon-overlay-dispatch"></a>[Seru-magic summon-overlay dispatch](battle-action-helpers.md#seru-magic-summon-overlay-dispatch)
- <a id="the-0x19-attack-approach-park---a-second-distinct-softlock-class"></a>[The `0x19` attack-approach park - a second, distinct softlock class](battle-action-exit-gates.md#the-0x19-attack-approach-park---a-second-distinct-softlock-class)
- <a id="the-_dat_8007b910-ramps-are-an-audio-duck"></a>[The `_DAT_8007B910` ramps are an audio duck](battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck)
- <a id="the-after-image-ghost-walk-fun_80049348"></a>[The after-image ghost walk (`FUN_80049348`)](battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)
- <a id="the-animation-rate-byte-actor0x21d"></a>[The animation-rate byte `actor+0x21D`](battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)
- <a id="the-art-insertion-tail-0x801f0b4c0x801f1274"></a>[The art insertion tail (`0x801F0B4C..0x801F1274`)](battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274)
- <a id="the-battle-message-banner-elements-0x59-and-0x65"></a>[The battle message banner (elements `0x59` and `0x65`)](battle-action-helpers.md#the-battle-message-banner-elements-0x59-and-0x65)
- <a id="the-escape-roll-fun_801e791c"></a>[The escape roll (`FUN_801E791C`)](battle-action-helpers.md#the-escape-roll-fun_801e791c)
- <a id="the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state"></a>[The one caller is state `0x3D`, and it is an **Item / Spirit** state](battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state)
- <a id="the-raiser-and-why-its-three-writes-are-not-alternatives"></a>[The raiser, and why its three writes are not alternatives](battle-hud/placement-arts-banner.md#the-raiser-and-why-its-three-writes-are-not-alternatives)
- <a id="the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4"></a>[The retail queue-builder (`FUN_801EED1C`) and Super applier (`FUN_801EF9E4`)](battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4)
- <a id="the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag"></a>[The stale field: `+0x1DC` bit 2, the exit-to-idle anim event flag](battle-action-exit-gates.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)
- <a id="the-target-select-plaque-record-0x29"></a>[The target-select plaque (record `0x29`)](battle-hud/chrome.md#the-target-select-plaque-record-0x29)
- <a id="the-three-movers"></a>[The three movers](battle-hud/placement-arts-banner.md#the-three-movers)
- <a id="the-war-god-icons-per-stage-bump"></a>[The War God Icon's per-stage bump](battle-action-queue.md#the-war-god-icons-per-stage-bump)
- <a id="what-each-halfword-is-read-off-the-draw-site"></a>[What each halfword is, read off the draw site](battle-hud/placement-arts-banner.md#what-each-halfword-is-read-off-the-draw-site)
