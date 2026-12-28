# Baka Fighter minigame

Baka Fighter is the Sol casino's one-on-one fighting cabinet. The player chooses a party member in battle form (Vahn / Noa / Gala) and plays best-of-three matches against a fixed series of CPU opponents, called the ladder; each opponent is a rung. Each exchange is rock-paper-scissors between three attacks. Damage depends on both fighters' stats and on the number of consecutive hits, and an opponent at 0 HP is finished by an automatic special. Each win adds coins to a pot that the player can take or risk on the next match.

The whole minigame is one RAM overlay (code loaded at run time above `0x801C0000`): PROT 0976 (an entry of the disc's `PROT.DAT` archive), `0xE000` bytes at base `0x801CE818`. Fight logic occupies the `0x801D4C50`-`0x801D6F44` band; the cabinet and round state machines sit below it. The Rust port runs the same rules, cabinet, chrome and 3D duel on all three hosts (native play window, browser play page, standalone minigames page).

Sections of this page:
[At a glance](#at-a-glance),
[Entry from the field](#entry-from-the-field),
[Assets](#assets),
[Cabinet state machine (`FUN_801CF388`)](#cabinet-state-machine-fun_801cf388),
[Round state machine (`FUN_801D3468`)](#round-state-machine-fun_801d3468),
[Combat tick (`FUN_801D3F44`)](#combat-tick-fun_801d3f44),
[Arena in 3D](#arena-in-3d),
[Effects](#effects),
[HUD and chrome](#hud-and-chrome),
[Sound](#sound),
[Developer screens](#developer-screens),
[RAM state](#ram-state),
[Key functions](#key-functions),
[Shared code outside this overlay](#shared-code-outside-this-overlay),
[Engine port](#engine-port),
[Case notes](#case-notes).

## At a glance

| Item | Value |
|---|---|
| Overlay | PROT 0976, base `0x801CE818`, size `0xE000` (dump prefix `overlay_baka_fighter_`) |
| Entry | field-VM op `0x3E` with `op0 = 104` (`sub_id 4`), game mode `0x18` |
| Init | `FUN_801CF00C` |
| Cabinet state machine | `FUN_801CF388`, state word `DAT_801DBF44` (37 states) |
| Round / match state machine | `FUN_801D3468`, phase `DAT_801DBF78` |
| Exchange resolver | `FUN_801D3A14` |
| Damage kernel / critical roll | `FUN_801D3B18` / `FUN_801D6660` |
| Per-fighter combat tick | `FUN_801D3F44` |
| CPU move picker | `FUN_801D487C` |
| HUD renderer / score tally | `FUN_801D2AFC` / `FUN_801D239C` |
| Widget quad emitter | `FUN_801D5ED0` over the 51-record table `DAT_801D7160` |
| Fighter data | roster table `0x801D769C` (17 records, `0x6C` stride); action tables `PTR_DAT_801DB8B8[char]` |
| Art | party pack PROT 1204 / 1205, ladder fighters 1206..=1219, HUD + stage pack 1203 |
| Sound | SFX VAB extraction PROT 0869, BGM extraction PROT 1043 |
| Pot | casino prize accumulator `_DAT_80084440`, banked into the coin bank `0x800845A4` |
| Port (rules) | `engine-minigames`: `baka_fighter`, `baka_cabinet`, `baka_fighter_chrome`, `baka_impact_fx`, `baka_duel` |
| Port (3D duel) | `engine-minigame-scenes::baka_duel_scene` |
| Port (parsers) | `legaia_minigame_formats::baka_opponents`, `legaia_minigame_formats::minigame_art` |

Provenance for every function named here is `ghidra/scripts/funcs/overlay_baka_fighter_<addr>.txt`. Read the two dispatchers from the disassembly: the decompiled C of `FUN_801CF388` renders most exit paths as fake `FUN_801Dxxxx()` label-calls.

The field VM (`FUN_801DE840`), actor VM, move VM, world-map controller (`FUN_801E76D4`) and summon / effect paths that appear in RAM beside this overlay are not Baka-Fighter code; see [`script-vm.md`](script-vm.md), [`actor-vm.md`](actor-vm.md), [`move-vm.md`](move-vm.md) and [`world-map.md`](world-map.md).

## Entry from the field

The cabinet is reached by the **mode-24 minigame door-warp**: field-VM op `0x3E` with `op0 = 104` (`sub_id 4`), which sets game mode `0x18` and loads PROT 0976. The mechanism, its `sub_id` -> overlay table and the return warp are in [`script-vm.md` § 0x3E WARP](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp). The port's id decoder is `legaia_engine_mode::minigame_entry::MinigameSubId`.

A disc-wide walk of every scene MAN finds four sites: the three interchangeable cabinet placements in the Sol casino (`koin1` P1[51], P1[52], P1[53]) and one in `map03` P2[20]. The last is left over from development: a record that contains only the warp, in a partition-2 slot that no reachable script spawns. Census test: `crates/engine-scene/tests/minigame_entry_census_disc.rs`.

The `koin1` cabinets run an entry test first: an `0x4E` inventory compare and a one-coin `0x4C 0xE5` debit before the fade and the warp. Failing it skips the warp.

### The seat and the return pass

All six `koin1` cabinet records (P1[51..=53] here, P1[54..=56] the [slot machine](minigame-slot-machine.md#entry-from-the-field)) share one choreography. The interaction pass runs from `+0x19` to the raw `0x21` at `+0x78`:

| Offset | Bytes | Effect |
|---|---|---|
| `+0x19` | `54 33` (`54 B6` at a slot) | raise the seat flag: `0x433..0x435` Baka, `0x4B6..0x4B8` slot, one per cabinet |
| `+0x20` | `A2 F8 04` | the player's walk clip |
| `+0x2C` | `C7 F8 <tx> <tz> 33` | op `0x47` walk-to-tile on the player: onto the stool, record parked until the player lands |
| `+0x37` | `B8 F8 8<d> 17` | op `0x38` turn on the player to compass `d` over 23 frames, record parked |
| `+0x47` | `A2 F8 05` | the sit clip |
| `+0x57` | `4E ..` / `4C E5 ..` | the coin gate and fee |
| `+0x65` | `34 01 FF FF FF 1E 00` | op `0x34`: a white wash on blend `2` (subtractive), held at full - the screen goes black |
| `+0x72` | `3E 68 ..` | the door warp |

`FUN_8003C83C` resolves the `0xF8` target byte to the player, so the walk and the turn move the **player**, and the record's next op aimed at the player waits for each to land ([halt-acquire](script-vm-menuctrl.md)). The walk target is the `0x47` arm's decode (`0x80037B84..0x80037C04` in `FUN_8003774C`): `tile * 0x80 + 0x40`, or `+ 0x80` when the operand's high bit is set. The `baka_fighter_entry_pretransition` capture (Vahn taking the P1[52] seat) holds the player at `(2752, 5952)`, P1[52]'s `C7 F8 15 2E 33` tile.

The pass after the `0x21` (`+0x79`) fades the wash out (`34 01 FF FF FF 00 00`), clears it (`34 01 00 00 00 1E 00`), makes the player stand up and moves them off the stool (`C1 F8 04 C2`). The scene's system script starts it: `P1[0]` loops on the six seat flags (`+0x12D..+0x175`), clears the one it finds and raises bit 8 on that cabinet's actor (`B1 3F..44 08`), which re-engages the record from its parked cursor once the field is back.

The port runs both halves through the field-VM talk runner (`engine-core` `step_inline_dialogue`), shared by both play hosts:

- The walk and turn on the player are `World::arm_talk_player_leg` / `World::step_talk_player_legs`, the walk on `step_player_walk_leg` (the one the prop runner and cutscene timeline use). Pinned by `crates/engine-core/tests/casino_seat_disc.rs`.
- The `0x21` after a door warp ends the pass (`InlineDialogue::spawned`), leaving the cursor at `+0x79` for the engagement. If it is treated as a prologue that has not reached its text box, the record's first text segment (the refusal line) is shown instead.
- `World::screen_tint_pushes` emits no field colour push in a minigame mode, as in a battle: the mode-24 entry streams the minigame's overlay over the field overlay that runs the tween. If it were drawn, the wash would turn the duel black under the HUD.

Both are pinned through the seat, not a launcher, by `crates/engine-shell/tests/casino_seat_round_trip.rs`.

The state machines have no `jal` callers, because the minigame starts in two stages. The sub-id-4 init `FUN_801CF00C` spawns the actor prototype at `0x801D75DC`, whose `+0x08` tick word is the cabinet SM `FUN_801CF388`. That SM spawns the prototype at `0x801D75F4`, whose tick word is the round SM `FUN_801D3468`. Both run through `jalr actor[+0x0C]` in the pool walk `FUN_8002519C`.

### Actor prototypes

Eight `0x18`-byte prototype records tile `0x801D75DC..0x801D769C`, ending immediately before the roster table. Each is `[0, 0xFFFF0000, callback, 0x00020080, 0, 1]` with the callback at `+0x08`. The spawn `FUN_80020DE0` takes one record: it allocates an actor, copies `+0x08` to `actor[+0x0C]`, the `+0x04` half to the model word `+0x64`, and the `+0x14` half onward.

| Record | Callback | Role | Named at (`lui`+`addiu`) |
|---|---|---|---|
| `0x801D75DC` | `FUN_801CF388` | cabinet SM | `0x801CF184` |
| `0x801D75F4` | `FUN_801D3468` | round SM | `0x801CFC94` |
| `0x801D760C` | `FUN_801D3390` | player-select lineup tick | `0x801CF8A0` |
| `0x801D7624` | `FUN_801D6310` | round-start cameo | `0x801D01C4` |
| `0x801D763C` | `FUN_801D3F44` | fighter combat tick | `0x801CFBC0`, `0x801CFD98` |
| `0x801D7654` | `FUN_801D6F18` | [all-clear fighter](#the-all-clear-fighter) tick | `0x801D1ACC` |
| `0x801D766C` | `FUN_801D4FC8` | developer keyframe editor | `0x801D1D68` |
| `0x801D7684` | `FUN_801D49E8` | special afterimage | `0x801D4558` |

Parser: `legaia_minigame_formats::baka_opponents::parse_actor_prototypes`, which refuses an image whose records break the band's uniform shape (a mis-based image would otherwise yield eight plausible pointers). Disc-gated in `crates/minigame-formats/tests/baka_presentation_real.rs`.

## Assets

### Fighter packs (PROT 1204..=1219)

The cabinet has no party meshes of its own and uses the battle-form character pack. `FUN_801CF00C` loads `data_field/other5.lzs` (the LZS-compressed battle pack, PROT 1204) when the streaming-mode flag `_DAT_8007B8C2 == 0` - the dev arm - and otherwise loads the equivalent uncompressed PROT entry `0x4B5` (1205) directly. Retail boots that flag at `1`, so the raw-PROT load is the path that runs.

It then calls the per-fighter installer twice: `FUN_801D4C50(0)` for the player, `FUN_801D4C50(1)` for the opponent. The installer either streams a `data_field` body or loads PROT entry `char_index + 0x4B6` and walks the pack, registering each chunk through the standard asset dispatcher `FUN_8001F05C` (type byte -> handler) with the "already decompressed" flag. It folds the party slots away first (`if (idx >= 3) idx -= 3`) and loads **extraction entry `1204 + k`**:

| Entries | Content |
|---|---|
| `1204` / `1205` | the party pack (meshes + the 8 party atlases), LZS / raw |
| `1206..=1219` | the fourteen ladder fighters, one entry each: roster id `3 + n` -> entry `1206 + n` |
| `1220` | not a fighter pack (breaks the pattern) |

Each ladder entry is a raw `[u32 (type<<24)|size][payload]` chain of `[TIM 256x256][TMD][anim]`:

| Chunk type | Content |
|---|---|
| `0` | a standard PSX TIM: the fighter's 256x256 4bpp atlas. Image rects `(448, 256)` / `(512, 256)` / `(576, 256)`, CLUT strips on rows 496 / 497 / 498. The rungs past the first two share one slot, loaded one at a time. |
| `9` | the fighter's Legaia TMD (the same `TMD2` streaming class as the PROT 1204 party slots) |
| `11` | the fighter's animation bank: a canonical ANM container (`[u32 count][u32 offsets]` + records per [`../formats/anm.md`](../formats/anm.md), marker `0x080C`), 8 records with `bone_count` equal to the TMD's `nobj` |

Record 0 of the bank is the idle; the attack / special / knockdown records follow in action-table order. The meshes are the same high-detail party TMDs the turn-based battle uses and render as full 3D TMDs through the registered-mesh pipeline. Pack layout and provenance: [`../formats/character-mesh.md`](../formats/character-mesh.md) and [`battle.md`](battle.md).

Parser `legaia_minigame_formats::baka_opponents::parse_fighter_pack`. Disc-gated oracle `crates/minigame-formats/tests/baka_presentation_real.rs`: all fourteen packs decode, every anim rig covers its TMD, entry 1220 is refused. **Confirmed** (load path and entry indices traced in `overlay_baka_fighter_801cf00c.txt` + `overlay_baka_fighter_801d4c50.txt`).

### HUD art and stage pack (PROT 1203)

**Extraction PROT 1203** is a separate 4-descriptor container:

| Descriptor | Content |
|---|---|
| 0 (`TIM_LIST`) | LZS -> a pack of **9 TIMs**: banner sheets, digit fonts, the pip / combo / attack-icon glyph page, the "Baka" / "Fighter" logo pieces, the boxing-glove halves, the title flame ellipse |
| 1 (type `0x02`) | a pack of **4 Legaia TMDs**, the stage set: model `0` a single-object arena wall whose floor plane is `y = 0`, models `1` / `2` single-object props, model `3` a 10-object piece with object-local parts (the [cameo](#the-round-start-cameo) figure) |
| 2 (type `0x05`) | the 30-record battle-form ANM bank ([`../formats/anm.md`](../formats/anm.md)) |

The widget pages sit at `(320, 0)`, `(384, 0)`, `(448, 0)`, `(320, 256)`, `(384, 256)`, `(832, 256)` with CLUT strips on rows 477 / 478 / 479 / 485 / 502..505. Every image block byte-matches the parked title-screen VRAM capture (`minigame_baka_fighter` scenario) except the `(832, 0)` sheet, which is partially overwritten live. The live CLUT rows differ because the engine merges several sources onto them.

### Action table

Each fighter is driven by a per-character action table reached through `PTR_DAT_801DB8B8[char]`: 17 (`0x11`) tables of 9 actions each, `0x60` bytes per action record. Record `0` is the idle, `1`..`3` the three attacks, `4` the special, `5` the hit reaction, `7` the knockdown and `8` the win flourish.

| Offset | Meaning |
|---|---|
| `+0x04` | clip speed: the combat tick's cursor step is `speed * DAT_1F80037D >> 3` |
| `+0x18` | base attack power (the damage formula's `power`) |
| `+0x1C` | sub-keyframe count |
| `+0x20` / `+0x22` / `+0x24` | per-keyframe strike offset (the impact pair's position), `0x08`-byte stride |
| `+0x26` | the keyframe's **strike frame**, in whole clip frames |

`FUN_801D6E5C(char, action, from, to)` returns the index of the first sub-keyframe whose frame falls in `[from, to]`, or `-1` when the range is inverted, the action has no sub-keyframes, or none match. The fixed point sits on the **query**: the function shifts `from` and `to` right by 4 (rounding toward zero) and compares `+0x26` raw, so callers pass a `<< 4` frame range against whole-frame keyframes. Port: `engine-minigames::baka_fighter::keyframe_in_range`.

Parser: `legaia_minigame_formats::baka_opponents::parse_actions` (`BakaActionSet::{speed, sub_keyframes}`). Across all 17 tables every attack and special record carries at least one strike, every strike frame is in `0..=64`, and a record's strikes are in frame order (disc-gated in `crates/minigame-formats/tests/baka_opponents_real.rs`). Record-space labels: `legaia_minigame_formats::baka_opponents::action_slot_label`.

Confidence: **Confirmed** record-field usage; **Inferred** action-slot meanings, from how the per-fighter controller indexes them.

### Roster record

The per-fighter roster table is based at `0x801D769C`: **17 records**, `0x6C` stride. The fighter-setup path installs the stat pointer as `DAT_801DC060[slot] = 0x801D769C + id * 0x6C`, so the "stat block" is the roster record. `DAT_801D76BC` is the same table viewed at `+0x20`, and `DAT_801D76E8` its `+0x4C` field.

| Offset | Field |
|---|---|
| `+0x00` | fighter name: 32-byte NUL-padded ASCII |
| `+0x20` | gold (coin) prize |
| `+0x24` | damage modifier (`mod`) |
| `+0x28` / `+0x2C` / `+0x30` | DEF tiers |
| `+0x34` | critical chance, percent |
| `+0x38` / `+0x3C` / `+0x40` | ATK tiers |
| `+0x44` | duel stand-off: the round setup stands the fighter at `X = ±(stand_off + 200)` |
| `+0x4C` | CPU pattern: a NUL-terminated byte list |

Roster ids `0..=2` are Vahn / Noa / Gala; `3..=16` are the fourteen ladder fighters. Parser `legaia_minigame_formats::baka_opponents::parse` (the 17 records with stats; `BakaOpponent::attack_at` is a forward view of the pattern). Names: `legaia_minigame_formats::minigame_art::baka_roster_names`. The names, gold values, stats and patterns decode from the disc (`baka_opponents_real`) and are not reproduced here.

<a id="cabinet-state-machine-fun_801cf388"></a>
## Cabinet state machine (`FUN_801CF388`)

The cabinet is one function of 2973 instructions that switches on the word `DAT_801DBF44`. That word has **37** branch targets and covers the whole run - attract, player select, per-rung setup, the round bracket, the duel, the win / lose / all-clear sequences, the "NEXT GAME / PAY OUT" menu, the in-duel pause menu and the developer menu. Only the value `0x64` (100) is "a round is live".

```mermaid
flowchart TD
    A["0x00..0x02 attract"] --> S["0x0A..0x0E player select"]
    S --> I["0x1E opponent install"]
    I --> R["0x32 round setup"]
    R --> B["0x33..0x38 banner beats"]
    B --> D["0x64 duel"]
    D -->|"round over, match open"| R
    D -->|"match won"| P["0x65 flourish"]
    D -->|"match lost"| L["0x96 lost"]
    D -->|"menu edge 0x110"| M["0xBE / 0xBF pause"]
    M --> D
    M --> H["0xC0 How to Play"]
    P --> T["0x66 tally"]
    T -->|"override armed"| X["0x6D secret tally"]
    T --> W["0x67 wind-down"]
    W --> C["0x68 NEXT GAME / PAY OUT"]
    W -->|"all-clear flag"| Q["0xFA..0xFE all clear"]
    C -->|"NEXT GAME"| N["0x6E reload"]
    X --> N
    N --> I
    C -->|"PAY OUT"| E["0x1F4 exit, bank the pot"]
    Q --> E
    L --> G["0x97 GAME OVER, pot zeroed"]
    G --> E
```

| State | Role | Leaves on |
|---|---|---|
| `0x00` | cold entry: zero the counters, arm the attract BGM | immediately, to `0x01` |
| `0x01` | attract / title card (`FUN_801D59D4` animates it) | pad edge `0x844` |
| `0x02` | attract fade-out | `DAT_801DC128 >= 0x3D` |
| `0x0A` | spawn the three party fighters, draw one `rand()` | immediately |
| `0x0B` | **player select** - a horizontal 3-way cursor | confirm edge `0x44` |
| `0x0C` / `0x0D` / `0x0E` | wipe start / hold (`0x1F`) / preview pose | timer, then immediately |
| `0x1E` | **opponent install**: resolve the rung, load its mesh + roster record | immediately |
| `0x32` | round setup: seat both fighters, HP to `0xC80` | immediately |
| `0x33`..`0x36` | round-banner beats (`FUN_801D5C7C`); `0x35` spins the camera, `0x36` holds to `0x79` | the camera's yaw, then the banner clock |
| `0x37` / `0x38` | scene-ready wait / "FIGHT!" flash | flag, then `0x31` |
| `0x64` | **the duel** - the round bracket + the pause-menu edge | round-over hold `0xB5` |
| `0x65` / `0x66` / `0x67` | victory flourish / score tally / wind-down | timers |
| `0x68` | **"NEXT GAME / PAY OUT"** - a horizontal 2-way cursor | confirm edge |
| `0x6D` | the secret opponent's own tally variant, entered from the tally's exit when `DAT_801DBF06` is non-zero | timer `0xB5` |
| `0x6E` | teardown + reload for the next rung | immediately |
| `0x96` / `0x97` | match lost / **"GAME OVER"** | timers |
| `0xBE` / `0xBF` | in-duel pause menu, 2 / 3 options (vertical cursor); `0xBE` has no writer | confirm or cancel |
| `0xC0` | "How to Play" screen (`FUN_801D6CBC`) | any face button `0xF0` |
| `0xC8` | **developer menu**, 5 rows | confirm edge |
| `0xFA`..`0xFE` | the all-stage-clear sequence, five beats | timers |
| `0x190` / `0x191` | developer keyframe editor entry / run | Select edge `0x100` |
| `0x1F4` | exit: pay the pot into the coin bank, fade out | never (mode leaves) |

Every unlisted value falls through to the shared epilogue, which draws the arena, calls the HUD renderer for the in-duel states, and decays the screen shake `DAT_801DBEC0`. **Confirmed** - branch targets, thresholds and transitions are read off the dispatcher's disassembly.

Port: `engine-minigames::baka_cabinet::BakaCabinet`.

<a id="the-front-end"></a>
### Front end

- **Attract (`0x01`, `0x801CF6E4..0x801CF804`).** The blink phase `DAT_801DC128` advances by the frame step first. Its bit 4 picks the level of the "PRESS START" widget (`0`) drawn at `(0xA0, 0xCC)`: `0x40` while set, `0x80` while clear. The title card `FUN_801D59D4` is then called with `DAT_801DBE94`, which advances after the call. The pad edge `0x844` fires cue `0x20`, zeroes the blink phase, moves to `0x02` and spawns a fade actor (`FUN_801D657C(1, 0, 0xFFFFFF, 0, 0x1E, 0x3E8)`).
- **Fade-out (`0x02`, `0x801CF808..0x801CF884`).** While the blink phase is below `0x1E` the prompt flashes at level `0x100` and the card is drawn; past that neither is. The card's clock does not advance here. At `0x3D` the state moves to `0x0A`.
- **Lineup (`0x0A`, `0x801CF88C..0x801CFA60`).** Sets the select camera - pitch `0x8C`, yaw `0`, roll `0`, eye trio `(0, 0x2D0, 0x3FC0)`, focus left alone (zero from the attract state). Draws one `rand()` (`jal 0x80056798` at `0x801CF88C`) into the second lineup focus `DAT_801DBF74 = rand() % 5 + 100` (`0x801CF934..0x801CF954`); the lineup fighters' roster ids are `0..3`, so the id highlights nothing. The draw still affects play, because every later exchange reads the random stream one step further on. A retail film of the attract through two rounds (the [minigame film](../tooling/minigame-film.md), `--set baka`) shows that draw on state `0x0A`'s frame. With it, every exchange's draw has the same index in retail and in the port (`BakaFight` draws it on the state's tick);
  without it the port's first round ends on a different damage roll.
  Spawns three actors off the prototype at `0x801D760C` from the 8-byte position records at `0x801DBC04`: Vahn `(0, 0, -1000)`, Noa `(350, 0, -600)`, Gala `(-350, 0, -600)`, yaw `0x800` (facing the camera), roster `+0x5A` = the column, clip `+0x5C` = `1 + 9 * column` (each fighter's idle). The stage counter re-seeds to `2`, and the "PLAYER SELECT" widget (`0x0C`) spawns as an effect actor through `FUN_801D6E04(0xC, 0x801DBA6C)`, moved to `(0xA0, 0x20)`.
- **Select (`0x0B`).** No widget draw of its own and no cursor arrows.
  The banner is the effect actor the lineup spawned, drawn by the sprite-actor hook `FUN_801D67F0` at the actor's `+0x78 / 16` held to `0..=0xFF`. Its script fades it up at rate `0x44` over 61 ticks and then keeps it at that level ([banner lives](#the-round-result-banners)); the hook retires it on the first draw with the match phase set. The lineup's tick `FUN_801D3390` shows the cursor: it sets each fighter's depth-cue level `+0x78` to `0` on the cursor's column and `0x800` (half toward black) on the other two, and steps the idle clip at its record's byte `+0x07`. The second focus id it tests, `DAT_801DBF74`, is `rand % 5 + 100` - never a column. The tick retires the actor once the match phase `DAT_801DBF78` is non-zero, which the confirm state `0x0C` sets.
- **Pose (`0x0E`, `0x801CFBBC..0x801CFCB4`).** The chosen fighter's duel actor spawns off `0x801D763C` with the cursor as its roster id and its X at `-(record[cursor] +0x44 + 200)`, and the round SM spawns.

The choice selects a roster record. The round setup stores the select cursor `DAT_801DBF70` as slot 0's roster id (`sw a0,0x94(v1)` into `DAT_801DC050` at `0x801D0058`) and reads that record's `+0x44` stand-off (`0x801D0040..0x801D005C`). The chosen fighter therefore has its own stats, action table, strike clips and special camera.

`FUN_801D3390` picks the clip bank by `actor+0x5C < 0x400` and reads byte `+0x07` of the record the id's low 10 bits reach into the clip step `actor+0x6A`. It matches `actor+0x5A` against both focus ids (`DAT_801DBF70` / `DAT_801DBF74`).

The arena pass runs from `0x0A` on, so the lineup is drawn in the walled arena. The attract arms draw no 3D. **Confirmed** (disassembly; the attract layout against the parked `minigame_baka_fighter` state, which sits on `0x01` with `DAT_801DBE94 = 373` and the whole card up - the card's last segment has no upper bound).

Port: the cabinet emits these as `CabinetFrame::widgets` / `title_card` / `install_player`.

State `0x38` draws the "FIGHT!" card (widget `4` at `(0xA0, 0x78)`) twice each frame through `FUN_801D5ED0`, its level the round-go clock times eight held to `0x100` below `0x20`, then falling sixteen a step to zero (`0x801D0504..0x801D05B8`, `baka_cabinet::fight_flash`).
The "NEXT GAME / PAY OUT" sheet is drawn inside state `0x68`'s arm after the cursor step and before the confirm, so it is absent on the frame the state is entered and present on the confirm frame (`BakaCabinet::choice_sheet`).
The exit state `0x1F4` fades to black on its way out: a full-screen subtractive quad on layer `0` at the exit clock times six, held to `0xFF` (`0x801D1F38..0x801D1F70`, `CabinetFrame::exit_fade`, drawn by both play hosts through `minigame_hud`).

The exit draws nothing else, and the last picture stays visible under the fade. The arm's epilogue zeroes `_DAT_8007B6CC` (`0x801D1F80..0x801D1F94`), the frame flip's background-clear gate (`gp+0x3B4`, tested at `0x80016F9C..0x80016FA8`),
so neither display buffer is cleared or redrawn. Each frame's quad is subtracted from what its own buffer already holds: the levels add up per buffer, over every other frame, and the picture is black in about a dozen vsyncs rather than the 43 frames the level takes to reach `0xFF`.
Port: `BakaFight` holds the last frame's draws through the state and sums the level per buffer (`cabinet_flow::hold_exit_picture`), and `BakaDuelScene::pose` leaves the scene as that frame posed it (`BakaFight::picture_held`). The exit zeroes the match phase, which would otherwise take the fighter out of the picture under the fade.

`BakaFight` runs no rule while `baka_cabinet::front_end` holds; it steps the select camera (`baka_duel::SELECT_CAMERA`) and the lineup clock, and `BakaDuelScene` poses the lineup (`SELECT_LINEUP`, the half depth cue as `SELECT_DIM_KEEP`). Every host enters here: the scene host's mode-24 arm boots the fight with `BakaFight::with_attract`, and the minigames page opens the same cabinet (`baka_start_cabinet`). The port keeps Start as its minigame escape everywhere except the attract card, whose own edge reads it.

The three idle clips tick on the frame that spawns them, still on the attract card's step of `1`, so a poll of retail's cursors `+0x68` reads `8`, then `24`, `40` and on by `16` a frame of step `2`. The clip selector zeroes the cursor at the clip's end (`0x800206E4..0x8002071C`), which drops the half frame at each clip's first wrap. The port steps the lineup through the same selector (`BakaFight::step_lineup`). Grade `disassembly` + `capture`.

<a id="the-epilogues-two-draw-gates"></a>
### Epilogue draw gates

The dispatcher carries two draw flags in registers, both entering at `0`:

| Flag | Gates | States that leave it clear / raise it |
|---|---|---|
| `s4` | the **arena pass** (the four walls, through `FUN_801D6BB8` / `FUN_801D6D60`) | clear in `0x00`..`0x02`, `0x66`, `0xFB` / `0xFD` / `0xFE` (the last two clear it explicitly) and the exit state |
| `s7` | the **HUD pass** (`FUN_801D2AFC`) | raised only in `0x36`, `0x37`, `0x38`, `0x64`, `0x65`, `0x6E`, `0x96`, `0x97` |

The tally screen and the "NEXT GAME / PAY OUT" menu draw no duel HUD. `DAT_801DBED4` also suppresses both passes, and while it is up the fighter tick sets the player actor's hide bit and returns ahead of its shadow (`0x801D4014..0x801D4040`). Both fighters retire themselves once the match phase `DAT_801DBF78` is `0` (`0x801D3F84..0x801D3F9C`). A lost match therefore goes to black under [the wipe](#the-gradient-wipe), with only "GAME OVER" on it, while a secret challenger's announcement shows the opponent by itself. Port: `baka_cabinet::{draws_arena, draws_hud}` into `CabinetFrame`, whose `draw_arena` the scene reads, and `BakaFight::player_hidden`. **Confirmed.**

Two smaller gates affect the same picture:

- The epilogue skips the floor grid while the camera pitch `0x8007B790` is below `-0x4F` (`0x801D20B4..0x801D20D8`), where the camera looks up from under it. Noa's and Gala's special-commit glides go to `-0xB4` and `-0x8C`; the pool of light stays. Port: `baka_duel::floor_drawn_at`.
- A secret opponent's first round clears the player block's visibility word `+0x9C` at the banner's first beat (`0x801D027C`), so the camera rises past the challenger alone. The spin's first pass sets the word again (`0x801D0360`). The player's shadow is still drawn during this time, unless the scene suppress is up. Port: `BakaCabinet::player_shown`.

<a id="the-cabinets-pad-masks"></a>
### Pad masks

The cabinet reads the packed Legaia pad word, which differs from the raw PSX layout (the `PACK_*` bits in `engine-system::pad`, the pump in `engine-system::retail_pad`). Every mask in this overlay uses that packing:

| Mask | Meaning |
|---|---|
| `0x44` | confirm (Cross plus L1) |
| `0x21` | cancel (Circle plus L2) |
| `0x844` | attract "press to start" (Start, Cross or L1) |
| `0xF0` | any of the four face buttons |
| `0x110` | in-duel menu (Select or Triangle - the HUD's "PRESS SELECT TO MENU") |
| `0x8000` / `0x2000` | cursor **left** / **right** (player select, tally menu) |
| `0x1000` / `0x4000` | cursor **up** / **down** (the pause + developer menus) |
| `0x4` / `0x100` | developer editor: dump the action table (L1) / leave (Select) |

### Cursor folds

| Screen | Fold | Behaviour |
|---|---|---|
| player select `0x0B` | two clamps: `>= 3` -> `0`, then `< 0` -> `2` | wraps both ways |
| tally choice `0x68`, pause `0xBE` | `& 1` | wraps both ways |
| pause `0xBF`, developer menu `0xC8` | unsigned `% 3` / `% 5` | wraps at the bottom, **sticks** at the top |

In the third row `-1` as a `u32` is `0xFFFFFFFF`, which both `3` and `5` divide exactly, so stepping up off row `0` folds back to row `0`. Ports: `baka_cabinet::{cursor_step, cursor_step_mod}`. **Confirmed** (the `0xAAAAAAAB` / `0xCCCCCCCD` reciprocal multiplies are in the disassembly).

The player select's Left / Right tests read the edge `_DAT_8007B874` **or**ed with `_DAT_8007B938` (`or a2,a3,v0` at `0x801CFA74`), the pad pump's AND over its 32-vsync ring of held words. A direction pressed once steps the cursor once; held for the whole window it steps it on every frame after, with a cursor cue each step. Confirm reads the edge alone (`andi v0,a3,0x44`). The port keeps the pump beside the fight (`BakaFight::frame` runs `RetailPadState::pump_packed` on the held word every frame, front end included) and hands its window to the cabinet as `CabinetInput::pad_edge_alt`, so the play hosts and the minigames page share it. **Confirmed** (disassembly).

<a id="the-ladder---which-roster-id-each-round-serves"></a>
### Opponent order

<a id="the-ladder"></a>

The stage counter `DAT_801DC10C` is **seeded to 2** (`FUN_801CF00C`, and again by the lineup state), incremented once per stage, and on reaching `0xE` sets the all-clear flag and **wraps to 0** (`FUN_801D0748`). Every consumer folds it the same way:

```text
roster_id     = stage + 3
mesh_name_idx = stage + 5
```

So the twelve rungs the cabinet serves first are roster ids **5..=16**, and across exactly those the prize gold is strictly monotonic. Every visit's first opponent is roster `5`. Roster ids `3` and `4` are the post-clear opponents that the victory art announces ("ALL STAGE CLEAR! ... IT'S NOT OVER YET"); the roster's gold column is ordered so that those two sit outside the first lap's range, not by prize.

Ids `3` and `4` are reachable two ways: the counter wrap serves them on a second lap (stage `0` / `1`), and the score gate below inserts them mid-run. Helper `legaia_minigame_formats::minigame_art::baka_ladder`. **Confirmed.**

<a id="the-secret-opponents-are-score-gated-not-lap-gated"></a>
### Secret opponents

<a id="secret-opponents-score-gate"></a>

Between the match-won test and the stage advance, the cabinet tests the rung it just cleared against the **running high score** `DAT_801DBEE4` and may arm the override `DAT_801DBF06`:

```text
stage == 5    && high_score > 0x3D090 (250,000)  ->  override = 1
stage == 0xD  && high_score > 0xAAE60 (700,000)  ->  override = 2
```

`high_score` is the running total `DAT_801DBEE4` the tally's score rows drain into (`0x801D26B0`, `0x801D2734`, `0x801D27E8`). It is kept across a visit's matches and cleared only at the fighter select (`0x801CF8F0`). The port keeps it in `BakaTally::total` and passes it to the cabinet.

The tally drains its rows in order, but each row's **fade** (`DAT_801DBEF4` / `..BEEC` / `..BEF0` / `..BEFC`, the brightness its row draws at, times ten) advances while the row *just above* it is empty. Rows further up have no effect, because each section tests only its neighbour (`0x801D26C4`, `0x801D274C`, `0x801D2800`). A zero score row therefore lets the row below it fade in while the first row is still counting, and that row starts draining the frame its turn comes, with no fade-in wait. A fade past `0x10` is held there (`0x801D28C0..0x801D292C`). Port: `BakaTally::tick`, run frame by frame against the routine by the retail kernel differential. **Confirmed.**

Both comparisons are `slt`, so a score exactly on the threshold does not qualify. A set override stops the stage advance and replaces the usual opponent lookup: the install state loads `roster = override + 2` / `mesh = override + 4` instead of `stage + 3` / `stage + 5`. The two secret opponents are therefore inserted at stages 5 and 13 and do not replace another opponent.
Winning against the secret opponent clears the override: the match-won arm zeroes it (`0x801D07A4`), after setting `DAT_801DBEB8 = 2` if `override == 2`. The stage advances on that win as on any other. Each secret opponent therefore appears once each time the override is set, and the win over the second one ends the run in the all-clear. A dev build can force either through the held pad (`_DAT_8007B9B0` gate, `_DAT_8007B850 & 0x8` / `& 0xA`).

The pause menu opens from the duel only while the gate `DAT_801DBEC4` is set. The player's combat tick sets it while the player is on the idle clip, either tick clears it while a knockdown latch is set, and the round-over arm clears it on its own frame (`0x801D0638`). The tally state's two-second hold (`0x79`) counts only once the drain `FUN_801D239C` reports every row empty, and the word is `0` when the flourish `0x65` ends. Every opponent install clears the tally rows and the round index (`0x801CFCE4..0x801CFDB0`), so each match starts at round `0`. `DAT_801DBF28` counts shutouts: the match-won arm skips it when the opponent took a round.

Port: `baka_cabinet::{secret_opponent_gate, rung_fold, advance_stage}`. **Confirmed.**

<a id="the-secret-rungs-fight-under-a-screen-wash"></a>
### The secret matches' screen wash

The cabinet's epilogue ends with the screen wash `FUN_8004695C(DAT_801DBEA8)` on every frame its gate `DAT_801DBEAC` is set (`0x801D21AC..0x801D21C8`): one subtractive full-screen quad at the farthest ordering-table bucket, behind everything the frame draws. Three arms write the pair.

- The opponent install (`0x1E`) raises the gate for a secret rung, with colour `0x081010` for override `1` and `0x101008` for override `2`, and clears it for any other rung (`0x801CFD0C..0x801CFD88`).
- The spin arm (`0x35`) drops the gate and the challenger latch `DAT_801DC120` (`0x801D0334`, `0x801D0348`).
- The secret tally (`0x6D`) raises the gate once, at colour `0x080808`, when its timer reaches `0x29` with the latch clear (`0x801D1008..0x801D105C`), and drops it from `0x79` on (`0x801D1110..0x801D1148`).

The wash is therefore up during the challenger's announcement between `0x29` and `0x79`, and from the install to the camera spin. An armed wash [stands in for the frame's clear](cast-module/port-presentation.md#the-armed-wash): it darkens what the buffer still holds from two frames back, so anything that moves leaves a trail. The scene suppress keeps the arena hidden during both spans, so the trail is visible on black: behind the challenger's line as it zooms in, and behind the challenger as the camera rises.

### The secret challenger's announcement

State `0x6D` runs at frame step `4`. At clock `0x29` it spawns one banner actor at the screen centre, widget `0x10` ("Hold it! Stop or i'll make you stop!") for the first challenger and `0x19` for the second (`0x801D1048..0x801D108C`). From `0x95` a fade to white covers it and stays until the end of the install.

Port: `CabinetFrame::banners` and `fade`, and `World::cast_armed_wash` for the wash, which the PSX target draws on both hosts. A target that is cleared every frame shows the line without its trail. **Confirmed** (disassembly + capture: the cabinet poked onto `0x6D` from `minigame_baka_fighter_retail_fight`). `LEGAIA_SEAT_BAKA_SECRET=<tick>` and the page's `debug_seat_baka_secret` seat it on the play hosts.

<a id="a-mid-run-defeat-really-does-forfeit-the-pot"></a>
### Frame pacing

Mode `0x19` uses the same master loop as the field and the battle, so the cabinet's frame step `DAT_1F800393` is measured by the frame driver: `FUN_80016B6C` stores each frame's hblanks from the vertical blank to the CPU finishing into the sixteen-entry ring `0x80084098`, takes the next frame's step from the ring's longest entry (`1` under `0xF1`, `2` under `0x1FF`, `3` up to `0x2D0`, else `4`) and raises it to the minimum `_DAT_8007B9D8`. The frame then waits in `VSync` for the step it ran on, or longer if its own work took longer ([engine](engine/runtime.md#the-frame-model)).

The cabinet writes this minimum in two arms: the opponent install (`0x1E`) stores `1` (`0x801CFCB8..0x801CFCC4`), and the secret opponent's tally (`0x6D`) stores `4` on every frame it runs, with the rate divisor `DAT_1F80037D` back at `8` (`0x801D0FA0..0x801D0FB8`). The secret tally therefore runs a game tick every four vsyncs: its timer `DAT_801DBF88` adds the frame step (`0x801D1154..0x801D1164`), so the tally lasts just as long but is drawn at 15 frames a second *(disassembly)*.

Above the minimum of `1`, the step depends on what the frames cost. A duel frame's own work is well under a vsync: the [frame runner](../tooling/retail-frame-cost.md#baka-fighter-frames) prices the first rung's duel at `162` hblanks with the vblank interrupt (the arena inside the cabinet arm `55`, the two fighter draws `88`, the combat tick `13`) and the spin's at `135..147`, because the camera turns away from the arena. The announcer makes the frames longer.
Every line goes through the clip player `FUN_8003D53C`, whose CdSync callback polls the drive from interrupt context until the head passes the clip's end sector (the [CD stop watch](battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)), and on PCSX-Redux those polls leave a frame about a third of the CPU. On a console the polls take about a sixteenth of the CPU, and by CPU work alone every frame except the select's would run at step `1` *(docs: the battle's stop-watch reading)*. Because the step comes from the maximum over sixteen entries, a slow stretch has an effect for sixteen frames after its end, and the duel starts at step `3`. The measurements are under [case notes](#frame-cost-recordings).

The port applies the same rule (`baka_fighter::pacing::BakaPacer`): `BakaFight::frame` is called every vsync. It runs a game tick when the previous frame has taken its number of vsyncs, using the step that the previous frame stored. `pacing::frame_work` gives each tick's cost from the cabinet state and from what else it draws ([below](#what-a-duel-frame-costs)). When a tick cues a line, the polls' window opens (`BakaPacer::cue_xa`), and work inside that window costs `3.22` times as much.
The polls follow the battle's CD timing (`WorldToggles::battle_cd_timing`): PCSX-Redux's timing in the films and harnesses, because the films are recorded on it, and a console's timing in play, where the cabinet runs at step `1`. Mednafen's timing adds the wait on the GPU ([below](#waiting-on-the-gpu)). A press between two ticks is held for the next; with the retail pad pipeline (`WorldToggles::immediate_pad` down) the cabinet reads the pad as the frame driver builds it at the end of each frame body (`pacing::FramePad`), so a press takes effect on the frame after the one that samples it. A vsync on which no tick runs starts no announcer line.
A frame costs what the cabinet state at its start costs. Pinned by `pacing::tests` and `baka_fighter::tests::the_secret_tally_runs_a_game_tick_every_fourth_vsync`.

<a id="what-a-duel-frame-costs"></a>
#### What a duel frame costs

A duel frame costs `166` hblanks under the settled camera and `155` after a special has turned it. The difference is one arena wall. The epilogue draws a wall only when its origin is past `0x2711` in eye depth (`FUN_801D6D60`, `0x801D6D98`): three of the four under the settled camera, two or three as the spin and a special's glide turn it.

| Drawn on the frame | Hblanks |
|---|---|
| An arena wall (`97` primitives, `24285..24940` cycles) | `11` |
| A ghost of the player's fighter (body `61.5`) | `79..87` |
| A ghost of the first rung's opponent (body `26`) | `31..36` |
| The hit's flash and burst, with their ticks | `8` the pair |

<a id="waiting-on-the-gpu"></a>
The ring entry is taken after `DrawSync(0)`, so a picture that outlasts the frame's CPU work sets it. PCSX-Redux draws at once and never shows this. Mednafen times the GPU, and its recording of `minigame_baka_fighter` stores `348..360` hblanks on a duel frame whose CPU work ends at `173..222`, `327..331` with two walls, and `515..538` under two of the player's ghosts *(capture)*. The duel then runs at step `2`, and at `3` for a special's end. The port follows that under `CdPollTiming::Mednafen` (`pacing::gpu_done`). The console timing used in play leaves the GPU out: no recording of the hardware prices it.

A ghost draws nothing until its lagged cursor reaches the clip's first frame. These costs decide the step around a knockout. During the polls a three-wall frame costs about `535` and runs at step `3`, and a two-wall frame costs `499` and runs at step `2`. One player's ghost with two walls costs `235`, below the `0xF1` limit of step `1`.
With retail's own frames and pad words as input, the rule gives retail's next step on `1944` of `1954` frames of a lost match and `1429` of `1433` of a won one. The other frames are where a line's polls start or stop. *(disassembly + capture: `retail-exec frame-cost --calls` on cabinet states, the ring in the film)*

On PCSX-Redux the pad is unreliable during the polls, because they delay the controller exchange. A released button can read as held for ten vsyncs more, and a short tap can be missed. The affected vsyncs differ between recordings of the same pad script. The port does not model that.

The opponent install loads its fighter synchronously (`FUN_801D4C50`, PROT `char_index + 0x4B6`), so the state word stays at `0x1E` until the read is done: the Baka Fighter [minigame film](../tooling/minigame-film.md#the-baka-fighter-film) has `0x1E` for `26` vsyncs on the first rung *(capture)*. Without a hold the port runs the arm on the next vsync and reaches everything after it that much too early. The retail-faithful mode (`WorldToggles::skip_load_holds` off) holds the cabinet in `0x1E` for `OPPONENT_INSTALL_LOAD_VSYNCS` (`26`) through `BakaFight::set_install_load_hold`; the default mode and the minigames page load without this wait.
On a drive that needs a console's time to seek, the first read takes longer. Mednafen, stepped one vsync at a time from `minigame_baka_fighter`, has `0x1E` for `51` vsyncs (`CONSOLE_OPPONENT_INSTALL_LOAD_VSYNCS`, used with the console and Mednafen CD timings) *(capture)*. No later rung is recorded on such a drive.
The film's second and third rungs have `0x1E` for `30` vsyncs each, because the CD head starts from the tally's line and not from the attract card's (`NEXT_OPPONENT_INSTALL_LOAD_VSYNCS`) *(capture)*. Pinned by `baka_fighter::tests::the_opponent_install_holds_for_its_load_only_under_retail_holds`.

### Pot, payout and forfeit

The pot is the casino prize accumulator `_DAT_80084440`.

- **Only the score tally adds to it** (`FUN_801D239C`, `0x801D28AC..0x801D28BC`). The cabinet's match-won arm writes the rung prize to `DAT_801DBEE8` for the tally to drain (`lw v1,0x20(v0)` / `sw v1,-0x4118(v0)` at `0x801D06FC`) and never touches the pot.
- **"GAME OVER" (`0x97`) zeroes it** on its first frame, before the banner spawns (`sw zero,0x300(s2)` at `0x801D1288`, `s2 = 0x80084140`). A loss in the middle of a run therefore loses the whole pot. The same state fires the game-over voice line (`FUN_8003D53C(0x20, 8, 0x4A)`) and spawns banner widget `0xB`.
- **Every exit runs through `0x1F4`**: PAY OUT on `0x68` (cursor row 1), the end of the all-clear chain, and `0x97`. The return warp `FUN_80026018` there pays the accumulator into the **casino coin bank** `0x800845A4` - not party gold `0x8008459C`.

The match-won arm also seeds the tally's first score row: `0x7530` (30,000) when the opponent won **no** round, else `0x4E20` (20,000) - a shutout bonus. Port: `baka_cabinet::match_bonus`. **Confirmed.**

In that arm, the store that sets the next state to the victory flourish (`0x65`) sits in the **delay slot** of the "did the opponent take a round" branch, so it runs either way: any match win reaches the flourish, and the branch only skips the shutout tally `DAT_801DBF28` when the opponent took a round. The player select zeroes the tally; nothing else reads it.

There is no save point inside mode 24, so the coin bank is the only result that remains after a visit.

### "NEXT GAME / PAY OUT" sheet

State `0x68` draws five widgets (`FUN_801D5ED0(x, y, widget, brightness, 0x1000)`, `0x801D0C10..0x801D0D24`) plus the pot numeral:

| Widget | Where | Brightness |
|---|---|---|
| `0x2C` NEXT GAME | `(0x4C, 0x20)` | `0xA0` when picked, else `0x40` |
| `0x2D` PAY OUT | `(0x100, 0x20)` | `0xA0` when picked, else `0x40` |
| `0x30` lit arrow | `(0x94, 0x20)` on NEXT GAME, `(0xAC, 0x20)` on PAY OUT | `0x80`, `0xA0` while blink bit 4 is clear |
| `0x31` unlit arrow | the other arrow slot | `0x40` |
| `0x2E` GET COIN | `(0x70, 0xCC)` | `0xA0` |

The arrow at x `0xAC` is mirrored whichever widget it is, so the pair points outward: the arm sets the emitter's one-shot flip flag `DAT_801DBE98` ahead of it (`0x801D0C68`, `0x801D0CD0`), and `FUN_801D5ED0` reads the flag (`0x801D6178`) and clears it (`0x801D62AC`).

The pot draws through the `0x10` px coin strip `FUN_801D6F44` at `(0x78, 0xCC)` off `_DAT_80084440`. The sheet is drawn only while the latch `DAT_801DBF88` is zero (`bne v1,zero` at `0x801D0BB4`), so it vanishes the frame NEXT GAME is taken. **Confirmed** (disassembly).

Port: `baka_cabinet::choice_sheet` / `choice_pot_cells`. The play hosts draw the sheet's widgets as textured quads against the duel VRAM, with `choice_sheet_labels` font labels as the fallback when the art is not resident (see [HUD in the port](#hud-in-the-port)).

<a id="round--match-state-machine"></a>
## Round state machine (`FUN_801D3468`)

The match driver is `overlay_baka_fighter_801d3468.txt`. It is gated by the phase global `DAT_801DBF78` (`0` = teardown / exit, `1` = paused, `2` = active) and runs its resolution body only while the cabinet state `DAT_801DBF44 == 100` (`0x64`).

A match is best of three: the first fighter to win 2 rounds wins. `FUN_801CF00C` writes the target `DAT_801DBED0 = 2`, and the match-over check in `FUN_801D0FE4` (an entry Ghidra dumps separately, inside the cabinet SM's body) tears the match down (`DAT_801DBF78 = 0`) once a fighter's round-win count (`DAT_801DBFF0` for the player, `DAT_801DC098` for the opponent) equals it. **Confirmed.**

```mermaid
stateDiagram-v2
    [*] --> Setup
    Setup --> Banners: seated, HP 0xC80
    Banners --> Open: FIGHT flash done
    Open --> Committed: a fighter picks a type
    Committed --> Open: strike lands, damage booked
    Open --> Paused: menu edge 0x110
    Paused --> Open: resume
    Open --> Finisher: one HP at 0
    Finisher --> RoundOver: special's last keyframe
    Open --> RoundOver: both HP at 0
    RoundOver --> Setup: hold 0xB5, match open
    RoundOver --> [*]: a side has 2 wins
```

| State | Where it lives | What happens |
|---|---|---|
| Setup | cabinet `0x32` | seats both fighters, HP to `0xC80`, idle clips, strike words cleared, round camera snapped |
| Banners | cabinet `0x33`..`0x38` | round banner, camera spin, READY / FIGHT; presentation only |
| Open | cabinet `0x64`, phase `2` | each combat tick may commit one attack type: the player's on an edge, the opponent's in answer to it |
| Committed | same | `FUN_801D3A14` has a result; the booking waits for the winner's strike keyframe ([strike clock](#the-strike-clock)) |
| Finisher | same | the standing fighter auto-commits the type-4 special against a foe at 0 HP |
| RoundOver | same | finisher latch `+0x2C` or both HPs at zero; the hold timer runs to `0xB5`, result banners rise |
| Paused | cabinet `0xBF`, phase unchanged | pause menu; the round SM's body is off because the state is not `0x64` |

The head runs before any of that. Phase `0` raises the SM's own retire bit (actor `+0x10 |= 8`, `0x801D3490..0x801D34A0`) and phase `1` returns at once; any other phase runs the rumble prologue (step 1 below) and only then tests the cabinet state for `0x64` (`0x801D352C..0x801D3534`). The levels therefore keep falling while the pause menu is open, because the menu leaves the phase at `2`. Off the duel state the combat tick `FUN_801D3F44` likewise runs only the clip selector `FUN_800204F8` (`0x801D4088..0x801D40BC`): a clip held on its last frame stays held through the pause, with no idle reset. Port: `baka_fighter::round_sm_head`, `FighterMotion::step_selector`.

Per frame, while active, the body:

1. Decays the two rumble levels `DAT_801DBEA0` / `DAT_801DBEA4` by `frame step << 4`, clamped at 0. The damage arms store `200` in them (`0` in the first when the opponent took the hit), and the cabinet's frame copies them to the [motor words](audio/libpad-rumble.md#not-ssapi-the-0x801ce628-cluster-is-libpad) `_DAT_8007B92C` / `_DAT_8007B930` unless the Events vibration row is off (`0x801CF3CC..0x801CF3F4`). Nothing else reads them: they pace no attack.
2. Records who is on the left into the facing words, block `+0x28` per seat (`DAT_801DBFE4` / `DAT_801DC08C`, `0x801D353C..0x801D357C`): while the player's actor X `+0x14` is below the opponent's (a signed `slt`) the player's word clears and the opponent's sets, otherwise (equal X included) the other way round. The stand-offs and the paired pushes keep the player on the left, so only the first case occurs in play. Port: `baka_fighter::facing_flags`, which `BakaFight::fighter_yaw` and the impact spawn read.
3. Steps the round clock (below), then calls `FUN_801D3A14` to resolve the current exchange. The resolver returns `-1` (undecided), `0`, `1` or `3` (draw), never `2`.
4. On a decided exchange whose strike has landed: spawns the impact pair (`FUN_801D4DF8`), applies damage (`FUN_801D3B18`), rolls a critical (`FUN_801D6660`), and resets per-fighter exchange state. A draw does both sides. Round wins are counted in the per-fighter records (`&DAT_801DBFF0[...]`). During the hold after a double KO, exchanges continue because neither fighter is marked as down, but an exchange won then credits no round and the round stays a draw.
5. Drives the round-end banners through the sub-state `DAT_801DBF84` ([Round-result banners](#the-round-result-banners)).

`FUN_8003D53C`, called along these paths, is the XA / CD streaming player (`xa_play_warning_1` / `xa_play_err_2`). It plays the announcer lines.

### Round-over hold

The duel state only *reads* the hold timer `DAT_801DBF88` against `0xB5` (`0x801D0620`). The round SM advances it, by the frame step, only on frames its round is decided (`0x801D3614..0x801D3668`, port `baka_fighter::round_clock_steps`): either fighter's finisher flag `+0x2C` - raised by `FUN_801D3B18` when a special lands its full chain (`0x801D3C2C`); a KO ends a round this way - or both HPs at zero. The hold therefore runs `0xB5` frames from the deciding exchange. Until the duel state sees it out and moves to the round setup (zeroing the timer, `0x801D063C`), the fighters, their HP and the result banners stay as they were after the exchange.

Port: the cabinet advances the word on those frames (`CabinetInput::round_clock`), and `BakaFight` holds `RoundOver` until the cabinet has left the duel state.

The game does not freeze during the hold. The pool walk keeps calling both combat ticks and the round SM, so the rumble levels run out at the SM's prologue (step 1 above, ahead of its duel-state gate), a downed fighter steps its knockdown at the rate its last clip left (the down arm `0x801D4088..0x801D40BC` steps the selector without rewriting `+0x6A`), and the standing fighter returns to idle at its clip's end and commits nothing (`0x801D4488..0x801D4490` refuse a commit while either seat is down).

Port: `BakaFight` runs both combat ticks and the rumble decay through a knockdown's hold. After a double KO neither fighter is marked as down, so retail's fighters continue to exchange blows during the hold: the round SM's resolver call (`0x801D366C`) follows the KO's round-clock step unconditionally, and the port runs it through a double KO's hold too.

<a id="exchange-resolution-fun_801d3a14"></a>
### Exchange resolver (`FUN_801D3A14`)

The resolver compares the two fighters' chosen attack types: P1's `DAT_801DBFE0` against P2's `DAT_801DC088`.

| Type | Meaning |
|---|---|
| `0` | no input this exchange |
| `1` / `2` / `3` | the three attacks: **2 beats 1, 3 beats 2, 1 beats 3** |
| `4` | the special: an immediate win for whoever throws it |

Outcome matrix (rows = P1's type, columns = P2's type):

| P1 \ P2 | `0` | `1` | `2` | `3` | `4` |
|---|---|---|---|---|---|
| `0` | undecided | undecided | undecided | undecided | **P2** |
| `1` | undecided | draw | **P2** | **P1** | **P2** |
| `2` | undecided | **P1** | draw | **P2** | **P2** |
| `3` | undecided | **P2** | **P1** | draw | **P2** |
| `4` | **P1** | **P1** | **P1** | **P1** | **P1** |

Return value: `0` = P1 wins, `1` = P2 wins, `3` = draw (same type), `-1` = undecided. The tests run in this order:

1. The settle timer `DAT_801DBF54` has not elapsed -> undecided. The timer is **vestigial**: it is only ever decremented / zeroed here and never positively stored anywhere in the overlay, so it stays `0`. Exchange pacing comes from the clips ([combat tick](#player-input--actions)).
2. A type of `4` on either side returns that side, P1 checked first (`0x801D3A54` / `0x801D3A5C`).
3. Both sides idle -> undecided.
4. Either committed flag `DAT_801DBFE8` / `DAT_801DC090` set -> undecided.
5. Equal types -> draw; otherwise the beats relation. The single-idle cells are undecided in the port (`BakaFight::resolve`): an attack never lands on a non-attacker.

**Confirmed** (the matchup table and special handling are fully visible in `overlay_baka_fighter_801d3a14.txt`; all six ordered attack pairs are consistent with the relation).

<a id="damage-fun_801d3b18"></a>
### Damage (`FUN_801D3B18`)

```text
hit  = power + power * ATK / 100
dmg  = (hit * (200 - (mod + mod * DEF / 100)) * 0x20) / 100  +  (combo - 1) * 0x40

critical pending on the winner:  dmg = power << 7
```

| Input | Source |
|---|---|
| `power` | the winning action's record `+0x18` |
| `ATK` | the **winner's** roster record `+0x38` / `+0x3C` / `+0x40`, picked by HP tier |
| `DEF` | the **loser's** roster record `+0x28` / `+0x2C` / `+0x30`, picked by HP tier |
| `mod` | the loser's roster record `+0x24` |
| `combo` | the loser's consecutive-hits-taken counter `&DAT_801DBFEC[loser]`: incremented after each application, cleared when that fighter wins an exchange or a clip of theirs ends |
| critical | `&DAT_801DC05C[winner]`, set by `FUN_801D6660` |

| HP | Tier index |
|---|---|
| `>= 0x8C1` | `[0]` |
| `0x3C1..=0x8C0` | `[1]` |
| below `0x3C1` | `[2]` |

The stat pointer is `&DAT_801DC060[slot]` (the roster record). The `atk %d def %d dm %d` debug printf receives the `+0x38`-family value as `atk`, which pins the ATK / DEF labels.

The counter is read before it is raised (`0x801D3E2C..0x801D3E54` against `0x801D3EA0`), and it starts at `0`. The first hit of a streak therefore gets `-0x40`, the second nothing and the third `+0x40`.

Effects of one application:

- Writes the hit cue `0x09` to the cue ring at the top of the routine, before the arithmetic ([Sound](#sound)).
- Decrements HP (`&DAT_801DBFC4[slot]`), floored at 0, and gated on `hp > 0` (`0x801D3E58..0x801D3E68`: `blez` skips the `subu`).
- Moves **both** fighters `0x20` world units the struck side's way and banks the same step in `DAT_801DBEC0`, which the cabinet's epilogue walks back off the camera focus at `|ease| * dt / 6 + 1` a frame (`0x801D3EB4..0x801D3F28`, `0x801D1FEC..0x801D2070`).
- Raises the struck side's lock `+0x20`, which masks its pad until a clip ends.
- Switches the struck side to the hit clip, held on its last frame: record `5` against types `1` / `2`, record `6` against type `3`, and the knockdown (record `7`) when the landed keyframe is the special's last (`0x801D3BA0..0x801D3CA0`). It leaves the clip-end flag alone, so a blow landing on the frame the seat's last clip ended is lost to that clip's idle reset on the next tick.
- Writes `2` to the winner's strike-state word (`0x801D3EB0`).
- A type-4 special landing on its **final sub-keyframe** (`DAT_801DC054[winner] == record[+0x1C] - 1`, tested at `0x801D3C00..0x801D3C0C`) credits the winner a round win outright and raises the finisher latch `+0x2C` (`0x801D3C2C`).

The special does no damage. Its action record's `+0x18` power is 0 for all 17 fighters, so the raw total for a type-4 win on a fresh combo is the bare combo term `(0 - 1) * 0x40 = -0x40`. The HP write is `hp > 0`-gated and the special only ever runs as the auto-finisher against a foe already at 0 HP, so the negative never lands. The special only credits the round win. The port applies exactly 0 damage for any special-won exchange (`engine-minigames::baka_fighter::apply_damage`).

**Critical roll (`FUN_801D6660`).** For the rolled fighter: only while its own HP is above 0 and below `0x280`, `rand() % 100 <` its roster record's `+0x34` chance sets its critical-pending flag.

A fighter with a pending critical flashes. Every frame the combat tick rewrites its fighter's colour word `+0x74` and depth-cue level `+0x78` (`0x801D3FCC..0x801D4010`): with the critical-pending flag `+0xA0` up and the cabinet's frame counter `DAT_801DC130` odd, `0x0080E0E0` at level `0x1000`, else the neutral `0x00808080` at `0`. The mesh pass cues every packet fully to the word's far colour, so a fighter with a pending critical flashes a brighter yellow on alternate frames until the critical lands or is cleared. Port: `baka_fighter::crit_flash_colour`, latched per seat by `BakaFight` (the player's before the round SM, the opponent's after it, as the pool walk orders them) and cued onto the fighter mesh by `BakaDuelScene::tint_fighter`.

A PCSX-Redux capture of two comeback criticals (`autorun_baka_flash_xa.lua` from `minigame_baka_fighter_retail_fight`, pad only) reads the player's word vsync by vsync: neutral on the frame the flag rises (the roll runs after the player's tick), then `0x0080E0E0` at level `0x1000` on every odd counter and neutral on every even one, and still yellow on the frame where the critical lands and clears the flag, because the player's tick wrote the word before the round SM ran. The counter advances once per cabinet frame and not once per vsync, and starts near zero at the overlay's load (`60` on `minigame_baka_fighter_retail_attract`), as the port's does. Grade `capture` for the player's seat; the opponent's flag never rose in the capture.

**Confirmed**: inputs and structure; the constants (`0x20`, `0x40`, `<< 7`, the HP
thresholds) are read from the dump.

<a id="player-input--actions"></a>
## Combat tick (`FUN_801D3F44`)

The per-fighter combat tick is called once per fighter actor. The fighter's slot is `*(actor + 0x50)` (0 = player, 1 = opponent). Each frame it picks at most one attack type:

| Mask bit | Button | Type written to `DAT_801DBFE0[slot]` | Display clip |
|---|---|---|---|
| `0x80` | **Square** | `1` | base + 2 |
| `0x20` | **Circle** | `2` | base + 3 |
| `0x40` | **Cross** | `3` | base + 4 |
| (none - automatic) | - | `4` | base + 5 (spawns the afterimage actor) |

- **Player (slot 0).** The mask comes from the edge-triggered pad word `_DAT_8007B874`.
- **Opponent (slot 1).** It reads no pad and attacks only after the player does. The player's commit leaves its action in `DAT_801DC124` (`0x801D44F4..0x801D450C`, `-1` for the special, seeded `-1` by the round setup), and only on seeing that does the opponent's tick clear its own lock, mark its strike consumed and draw the [CPU move pick](#cpu-move-pick-fun_801d487c), whose result index `0` / `1` / `2` maps to the same bits (`0x80` / `0x20` / `0x40`) (`0x801D41B4..0x801D42EC`). The pool walk runs the player's tick, then the round SM, then the opponent's (the actor list of `minigame_baka_fighter_retail_fight`), so the opponent's move is chosen on the same frame, and neither side sees the other's pick. A player who does not attack is not attacked.
- **Special (type 4).** It has no button. It starts automatically on own HP `!= 0`, opponent HP `== 0`, and the round not already decided. When the gate fires it sets `DAT_801DBF50 = 1`, plays clip base + 5, spawns the afterimage actor (prototype `0x801D7684`) and copies the fighter's transform onto it.

A commit requires that neither side's finisher latch is set, and one of three conditions: the seat's strike consumed (`+0x0C == 2`, a booked hit may be chained), its clip idle, or the opponent's answer (`0x801D4470..0x801D44B4`). A clip's end returns its seat to idle and clears its type, its lock and its streak (`0x801D411C..0x801D415C`). A struck player therefore has to wait for the reaction clip to end, while a struck opponent can leave its own when the player attacks again.
The two types are kept after a booking, so an attack with a second strike frame lands again in the same exchange, until a clip ends or either fighter commits. An attack button pressed during the banners does nothing, because the tick's logic half runs only in cabinet state `0x64`. While a special is latched, both fighters' input is ignored (`0x801D43A8`).

When an attack commits, the tick seeds the fighter's clip id (`actor + 0x5C`, `0x801D44D8` / `0x801D44DC`), zeroes the cursor (`actor + 0x68`), seeds the motion speed from the action record, zeroes both fighters' strike-state words (`0x801D44B8` / `0x801D44BC`) and records the combo step.

The display clip is separate from the action record. Its id is `fighter_base + {idle 1, t1 = 2, t2 = 3, t3 = 4, special = 5}`. The damage kernel's record index is derived back as `anim - (fighter_base + 1)` = `{idle 0, t1..t3 = 1..3, special = 4}` and stored to the fighter record `+0x10` (`0x801D4534`). The record index and the attack type are the same value.

Debug strings emitted under `DAT_801DBF94`: `%d %d`, `stat no %d %d %d`, `hit frame %d fo %d fn %d`, `mot speed %d`. The traces go through `func_0x8001a068`.

**Confirmed**: the button-bit -> type mapping, the physical buttons (slot-0 branch of `overlay_baka_fighter_801d3f44.txt`), and the auto-finisher gate.

### Strike timing

<a id="the-strike-clock"></a>

The exchange is booked on the frame the winner's **strike keyframe** is crossed, not when both fighters have chosen. Three words of the fighter block `&DAT_801DBFBC[slot * 0xA8]` are used for this. The debug print at `0x801D439C` names them: `hit frame %d fo %d fn %d` is the landed keyframe, the cursor before the step ("frame old") and after it ("frame new").

| Block word | Meaning |
|---|---|
| `+0x0C` (`DAT_801DBFC8`) | strike state: `0` armed (a fresh commit), `1` landed, `2` consumed |
| `+0x90` | the clip cursor before the last step |
| `+0x98` (`DAT_801DC054`) | the sub-keyframe last landed; `-1` at commit |

Each combat tick:

1. Unless the state is `1`, calls `FUN_801D6E5C(table, action, block[+0x90], actor[+0x68])` at `0x801D4334` - the range the cursor covered on its last step. A hit on a keyframe other than the cached one stores it at `+0x98` and sets the state to `1`.
2. Stores the cursor into `+0x90` (`0x801D47EC`).
3. Lets the clip selector `FUN_800204F8` advance the cursor by `frame_step * step`.

The step `actor +0x6A` is recomputed every tick as record `+0x04` times the rate divisor `DAT_1F80037D`, shifted right three (`0x801D4780..0x801D47CC`). The round setup stores `8` in the divisor (`0x801D01A4`), so the step is the record speed. A clip whose ANM record has bit 0 of byte `+1` set is stepped by `(step * 2 + n - 1) / n` instead (`n` = record byte `+6`); the party bank and two ladder packs (PROT 1209 / 1210) use that.

The round SM reads the state before every damage call: a fighter-0 win needs block 0's `+0x0C == 1` (`0x801D36DC`), a fighter-1 win block 1's (`0x801D3730`), a draw either (`0x801D378C..0x801D37A4`). The damage kernel's `2` re-arms the lookup, so the special's second strike lands the same way.

A **special** commit also lowers `DAT_1F80037D` to `4` (`0x801D4568`), which halves both fighters' steps for the rest of the round - the special plays in slow motion. The next round's setup restores `8`; after a match's last round the NEXT GAME / PAY OUT arm does (`0x68`, `0x801D0B94`) or the secret opponent's tally (`0x6D`, `0x801D0FB8`), so the tally runs at half rate and NEXT STAGE at full.

The effects started by the opponent's special tick one frame later than those started by the player's. The camera glide (`FUN_80021248`) and the afterimage (`0x801D457C`) join the tail of the same pool list the fighters are on (`0x8007C34C`, appended by `FUN_80020454`), and the list walk `FUN_8002519C` reads the next node before it ticks the current one (`0x800251D8`).
The opponent is the last node, so the walk has already read an end of list when its tick appends. Port: `exchange_rules::spawns_behind_the_walk`.

Port: `engine-minigames::baka_fighter::{StrikeClock, StrikeTable, ClipHeader}`, running inside `BakaFight::tick_with_input` for every duel built from the disc tables on all three hosts. `roster_clip_headers` stages each fighter's ANM record headers off PROT 1203 and the ladder packs.

### Display clip

<a id="the-display-clip"></a>

The clip that a fighter *shows* is separate from the strike clock: the actor's clip id `+0x5C` and cursor `+0x68`, advanced by `FUN_800204F8` once per combat tick. It continues after the exchange: an attack plays to its ANM frame count even after its exchange is booked, then returns to the idle. Four writers set it:

| Writer | Clip | `+0x62` bit `8` (hold) |
|---|---|---|
| commit (`0x801D44D8` / `0x801D44DC`) | the attack's record, cursor `0` | set only for the special (`0x801D4640`) |
| damage kernel on the struck side (`0x801D3C60..0x801D3CA0`) | record `5` (hit), or `7` (knockdown) when the landed keyframe is the special's last | set |
| round setup `0x32` (`0x801CFFB0` / `0x801CFFC0`) | record `0` (idle) | clear |
| tally exit `0x66` / secret variant `0x6D` (`0x801D0AA4`, `0x801D100C`) | record `8` (win flourish), player seat | set |

The selector's rule (`0x800205F0..0x8002072C`): the cursor steps by `+0x6A * DAT_1F800393`. Once it reaches `frames * 16 - 1` it holds there when bit `8` is set and wraps to `0` when it is not, and either way raises bit `0x100` for that tick. The combat tick's **idle reset** (`0x801D411C..0x801D415C`) reads that bit on the next tick and, unless the block's knockdown latch `+0x2C` is set, stores the idle and clears bit `8`.

So a normal attack plays out once and idles; a hit reaction plays out, holds one tick and idles; a knockdown holds until the next round setup.

**Display id -> ANM bank record.** The play path resolves `actor + 0x5C` through the ANM container header (`0x801D4744..0x801D47B4`). It picks the bank by id band (`< 0x400` = the party / roster container at `_DAT_8007B888`, `>= 0x400` = the ladder fighter's own pack bank), reads `word = container[(anim & 0x3FF) * 4]` and takes `container + word` as the record.

The container is `[u32 count][u32 offsets[count]][records]`, so word `d` is `offsets[d - 1]`: display id `base + k` is bank **record `k - 1`**. Record 0 is the idle (display `base + 1`: the idle reset at `0x801D4144..50` and both round-start seeds in `overlay_baka_fighter_801d0fe4.txt` store `base + 1`). The party base is `_DAT_801DBFD0 = DAT_801DBF70 * 9`. The tally exits store `base + 9` - bank record 8, the win flourish.

Port: `engine-minigames::baka_duel::FighterMotion`, one per seat (`BakaFight::motion`), stepped every tick after the rules. It is used only for the presentation; the exchange is still booked by the strike clock. **Confirmed** (disassembly).

### CPU move pick (`FUN_801D487C`)

Each opponent mixes random throws with a canned sequence. The picker keeps a cursor in `&DAT_801DC044[slot]` over the opponent's roster-record pattern (`+0x4C`, the NUL-terminated byte list at `DAT_801D76E8 + opponent_id * 0x6C`, opponent id from `DAT_801DC050[slot]`). The pattern is consumed **backward**.

```mermaid
flowchart TD
    A["roll = rand() % 6"] --> B{"cursor == 0 ?"}
    B -->|"no, pattern running"| P["cursor -= 1<br/>type = (pattern[cursor] - 1) % 3 + 1"]
    B -->|"yes"| C{"roll < 3 ?"}
    C -->|"yes"| R["random: type = roll % 3 + 1"]
    C -->|"no"| D{"pattern non-empty ?"}
    D -->|"yes"| S["cursor = pattern length"] --> P
    D -->|"no"| R
```

So an idle cursor gives a 3-in-6 chance of one uniformly random attack and a 3-in-6 chance of starting the pattern, which then plays back-to-front to exhaustion regardless of later rolls. The result is always one of the three attack types. Port: `BakaFight::ai_pick`, on a BIOS-`rand` stream. **Confirmed** (the roll and the pattern table).

**Mirror / reaction remap (dev).** In the opponent branch, gated by `_DAT_8007B9B0`, the held pad `_DAT_8007B850 & 2` and the mode global `DAT_801DBF94 == 2`, the tick overrides the pick from `DAT_801DC124`, so the CPU counters or copies the player's throw instead of choosing without knowing it.

## Arena in 3D

<a id="the-arena-in-3d"></a>

Everything the duel draws in 3D is placed by the cabinet state machine and the combat tick: the camera globals, the fighters' stand, the four walls and the floor are all immediates in PROT 0976.

### The camera

The world goes through the field view build `FUN_800172C0`, called once a frame from the cabinet's epilogue (`0x801D2074`), with the base matrix at `0x6000` (6x) and `H = 0x200`. Both are read off the parked `minigame_baka_fighter` state; `H` is stored by the init at `0x801CF080`. Four writers move the globals:

| Writer | Pitch / yaw / roll | Eye trio `0x800840B8` | Focus |
|---|---|---|---|
| round setup `0x32` (`0x801CFF34..0x801CFF7C`) | `0` / `0x2F8` / `0` | `(0xC8, 0x708, 0x1FE0)` | zero |
| state `0x33`, a secret opponent's first round (`0x801D01FC..0x801D0284`) | `0` / `0xC08` / `0` | `(0x28, 0x2D0, Z)`, `Z` `0xBF4` / `0x6E0` for override `1` / `2` | zero |
| state `0x34`, the same round (`0x801D02D0..0x801D02F8`) | - | Y `+= (15 dt) << 1` until it passes `0xBB8` | - |
| state `0x35` spin (`0x801D0324..0x801D03C8`) | yaw `+= dt << 6` until it passes `0x1000`, then `0` | Y `+= dt << 2`, Z `+= dt << 5` | - |
| the spin's glide (`0x801D03D0..0x801D0454`) | parked | Y to `0x898` at `0x1E`, Z to `0x3520` at `0xC8` | parked |
| tally exit `0x66` / `0x6D` (`0x801D0A38`, `0x801D0FBC`) | `0` (`0x64` on `0x6D`) / `0x3D4` / `0` | `(0, 0x8FC, 0x1900)` | - |

Every round starts with an oblique shot. The camera swings a full turn while moving back, and ends side-on: yaw `0`, eye `(0xC8, 0x898, 0x3520)`.

The spin is state `0x35`'s own body, and the state holds until the yaw passes `0x1000` (`slti a0,a0,0x1001` / `bnez` at `0x801D03A0..0x801D03C8`); `0x34` holds the same way on its rise. `0x33` and `0x34` step straight on unless the override `DAT_801DBF06` is set and the round index `DAT_801DBF8C` is `0`: an ordinary round runs one frame of each, then the spin. The duel state `0x64` writes no camera global. The only thing that moves the camera during a round is a **special commit** (`0x801D4644..0x801D4740`): the player's special glides to its row of the table at `0x801D7DC8` (three `0x20`-byte rows, one per party fighter, indexed by the actor's `+0x5A`), the opponent's to a fixed record - pitch `-0x14`, yaw `0xA8C`, eye `(-0x3C, 0x80C, 0x2120)`.

Both glides use the SCUS camera-relative glide family. `FUN_801D6910` / `FUN_801D693C` / `FUN_801D6968` / `FUN_801D6994` fill the ten `(step, target)` halfword pairs of the record at `0x80070764` (the angles, the eye trio, the focus, `H`). `FUN_80021248` normalizes it against the live globals and spawns the actor whose tick `FUN_8002149C` walks them there. The record is handed to `FUN_80021248` two instructions after the setters at both call sites (`0x801D044C`, `0x801D4738`).

### Placement

The round setup stands the player at `X = -(stand_off + 200)` and the opponent at `+(stand_off + 200)` on `Y = Z = 0` (`0x801D005C..0x801D00F4`; `sh v0,0x14(a3)` at `0x801D006C` for the player, `sh v0,0x14(t0)` at `0x801D00F4` for the opponent). `stand_off` is the roster record's `+0x44`: `0` for the first three ladder rungs, up to `140` for the widest.

The combat tick sets each yaw every frame from the block's facing word `+0x28`: `0x400` while it is clear, `-0x400` while it is set (`0x801D4070..0x801D4084`). The round setup clears it for the player and sets it for the opponent. The tally exit steps the player `0x3C` along Z when the actor's `+0x5A` is `1` (`0x801D0A74..0x801D0A90`).

<a id="which-side-the-player-stands-on"></a>
The player is on the left of the screen. The duel camera settles at yaw / pitch / roll `0` with the focus at zero, so the camera rotation is the identity and eye-space X is world X plus the eye trio's `0xC8`. The base matrix is `0x6000` on the diagonal (no reflection) and the GTE - the PlayStation's geometry coprocessor - projects `SX = OFX + H * X / Z` with no mirror. The player select agrees: the cursor's Right step (`0x2000`, `+1`) goes Vahn -> Noa, and Noa's record sits at `X = +350`. **Confirmed** (disassembly + the parked state's base matrix and focus).

Both mesh families (the party pack and the opponent packs) are authored with the same intrinsic facing, so the two fighters take opposite world yaws to look at each other.

### Walls and floor

The epilogue draws stage model `0` - the patterned wall with its lattice fence and lamps - **four** times through `FUN_801D6D60` (`0x801D20E4..0x801D2188`): at `(0, 0x64, 0x640)` yaw `0`, `(0x640, 0x64, 0)` yaw `0x400`, `(-0x640, 0x64, 0)` yaw `-0x400` and `(0, 0x64, -0x640)` yaw `0x800` - a room. `FUN_801D6D60` transforms the position through the camera and draws only when the resulting depth is past `0x2710` (`slti v0,v0,0x2711` at `0x801D6D98`), which drops the wall between the camera and the fighters. It applies `RotMatrixY` (`FUN_8004629C`) of the rotation's `Y` and draws scene model `DAT_8007C018[_DAT_8007B6F8]`.

The room has gaps at its corners. A wall's face ends 1530 units from its centre and the next wall is 1644 units out, so each corner has a gap 114 units wide. In the settled shot the gaps are outside both edges of the 4:3 picture; during the spin they are visible. In a clean view wider than 4:3 the port runs each wall's end bay on to the corner (`baka_duel_scene::close_wall_ends`); 4:3 and PSX mode keep the gaps.

The floor is `FUN_801CEB84`, the battle ground grid's emitter (`FUN_801D02C0` in PROT 0898) relocated: the same `0x200`-pitch cells of four quarter quads on the `(832, 0)` page's `(0xC0, 0xC0)` window, over the `6 x 6` window the init seeds at `0x1F8003F8` / `0x1F8003FA` (`0x801CF20C..0x801CF218`; the player-select state holds `6, 6`). It is gated off only when the pitch drops below `-0x4F` (`0x801D20B4..0x801D20C4`). The relocation keeps the battle emitter's two culls: pass 1's depth bracket on each cell's probe point (`0x801CECF4..0x801CED28`) and pass 2's screen reject on the outer lattice corners (`0x801CEDF0..`).

The floor is linked at the far end of the ordering table. Every quad goes into one slot, `OT + (0x3FEC >> shift) * 4` (computed at `0x801CEB90..0x801CEBA4`, linked at `0x801CEF54..0x801CEF78`), so the floor draws under everything else in the frame, the glow disc included: the player select's display list opens on the far floor cells, cued to black, and the glow's packets follow.

Port: `baka_duel_scene::floor_cell_mask` drops the culled cells each frame. PSX mode draws the floor at that deep end and the rest of the venue by link ([draw order](renderer-port/link-order.md#the-minigame-venues-draw-by-run)). A clean frame tests depth per pixel, so there `BakaDuelScene::place_glow` pulls every glow vertex `1/64` of its distance toward the eye, along its own ray, so a depth-tested host paints the glow over the whole floor without moving it on screen. Raising the glow slightly in world space is not enough: where the disc's long triangles meet the far cells at a grazing angle, a black band of floor shows in front of the back wall (`minigame_baka_fighter_retail_select`).

The floor lies on the emitter's own plane. Each lattice X is loaded as a sign-extended halfword and moved whole into `VXY` (`lh t0,-0x314(t9)` ... `mtc2 t0,0x0` at `0x801CEDA8`, ahead of the `RTPT` at `0x801CEDC8`), so the `VY` the GTE reads is the word's high half: `0` on the non-negative half of the grid and `-1` on the other, as in the battle emitter (`battle_ground_grid::implied_y`). Under the `0x6000` base matrix one unit is about a third of a stage pixel on the far rows, enough to move a lattice row across a scanline: `minigame_baka_fighter_retail_select_right` links its third row at `y = 149` left of the centre line and `150` from it on.

Port: `BakaDuelScene::push_floor` seats each vertex on that plane. With the battle host's one-unit offset (`battle_backdrop::GRID_PLANE_Y`) the two far tile rows were drawn a scanline too low, and every texel under the glow fan was a neighbour's. On the correct plane the two player-select stills match `.939` and `.932` of retail's pixels; the remaining differences are the fighters' poses and their shadows. Grade `disassembly` + `capture`.

The corners are the grid's own coordinates (`0x801CEC70..0x801CECB8`) under the view's `TR`, which already holds the camera's focus. The field's ground emitter instead subtracts the focus first and uses the eye words. With the focus at `0` the two agree; at `-64`, where the win pose settles, they round a corner a unit apart, which moves some floor corners by a pixel and shades others one level darker. Port: `BakaDuelScene::cue_floor` in PSX mode. *(disassembly + capture: the floor packets of a state saved in the win pose)*

The emitter's per-vertex colour is the `DPCS` depth cue the battle grid uses: `IR0 = SZ >> 2` (`0x801CEEC4..0x801CEF4C`, the `mtc2` unclamped) from the scratch colour word the epilogue stores (`0x801D1FCC`: `0x8007B7B0 = 0xE0E0E0`) toward the GTE's far colour.

The floor fades toward black. The epilogue calls `SetFarColor(0x20, 0x20, 0x20)` (`jal 0x8005B7D8` at `0x801D1FE0`), but the glow disc drawn after it (`jal 0x801D6BB8` at `0x801D20AC`) reaches `FUN_80043390` with the flag word `0x99000000` and `a2 = 1`. That routine loads the word's low three bytes `<< 4` into the far-colour registers (`ctc2` at `0x800434C8..0x800434D0`) and restores only `ZSF3` / `ZSF4` on the way out, so the floor emitter (`jal 0x801CEB84` at `0x801D20D8`) cues toward `0`. Every path that draws the floor draws the glow first (`0x801D2090..0x801D20AC`).

`minigame_baka_fighter_retail_fight`'s floor packets (`POLY_GT4`, CLUT `0x77C0`) carry `122`, `101`, `80`, `59`, `38`, `17` on the lattice rows whose screen rows place them at `SZ` `7456 + 1536 k`, and `0` from the far row (`SZ` `16672`) on: which is exactly the cue toward black. A cue toward `0x20` would give `137` on the first row. **Confirmed** (disassembly + the state's packets).

`FUN_801D6BB8` draws one `FUN_80028158` ground disc at a world point (mode `1`, the XZ plane, `0x18` columns, flag word through `FUN_80043390`). The combat tick passes each fighter's position with colours `0x808080` / `0x070707`, radius `0x100`, flag `0x8A000000` (subtractive): the drop shadow. The epilogue passes the focus X with `0x80A0C0` / `0x070707`, radius `0x400`, flag `0x99000000` (additive): the warm pool of light on the floor. The combat tick's two calls (`0x801D40B4`, `0x801D47F4` in `overlay_baka_fighter_801d3f44.txt`) are the only shadow calls, so no front-end state (the attract card, the player select) draws a shadow.

Port: `BakaDuelScene::cue_floor`, the `glow` and `shadows` ranges over `effect_default_arm::ground_disc_mesh`. Both discs sample the builder's patch texel (`0xB9CE`, level `14` of `31`, CLUT row 510 of the system page), which the duel VRAM does not hold, so the port's fill carries `texel * colour / 128`. `0x99` has no bank bit: bits `0x04000000` and `0x20000000` are clear, so the handler is the plain depth-cued bank.

### In the port

`engine-minigame-scenes::baka_duel_scene` is the whole 3D surface, and every duel host draws through it:

- `DuelCamera` (`engine-minigames::baka_duel`) holds the ten globals and runs the round setup's snap, the secret opponent's opening snap and rise, the spin (`DuelCamera::spin`, run by the cabinet's `0x35` arm, whose hold reaches the cabinet as `CabinetInput::camera_hold`), the glides (through `engine-camera::camera_rel_actor` and `engine-camera::camera_rel_glide`) and the tally-exit close-up. It hands a host one view-projection (`vp_raw`) for raw Y-down world vertices - the same unmirrored projection as retail. `BakaFight` owns it and steps it every tick; `parse_special_cameras` reads the player's table.
- Every body is posed at its clip cursor, not at the whole frame the cursor is in: `FUN_8001BE80` blends a clip whose header byte `+1` has bit `0` toward its next frame, and the party fighters' idle and the cameo's clips have it (`minigame_baka_fighter_retail_round2` holds a cursor of `140`, twelve sixteenths into frame `8`).
- `BakaDuelScene` builds one buffer set - both fighters, two darkened ghost copies of each, the four walls, the floor (`legaia_scene_formats::battle_backdrop::build_ground_grid_sized`) - and poses it each frame from the display clips, the afterimage passes, the wall cull and the round-start [cameo](#the-round-start-cameo). The impact parts draw into reserved ranges of the same buffers.
- `BakaDuelSurface` is the per-host cache: it decodes the assets once (PROT 1203 / 1204 / 1205 and the ladder packs), rebuilds the buffers when a rung seats a new opponent, and poses them.


| Host | How it draws the surface |
|---|---|
| native play window | uploads the posed buffers and the duel VRAM (`engine-shell` `window/minigames.rs`, `refresh_baka_duel_gpu`) and draws them in place of the field |
| browser play page | reads the buffers and matrix through the `play_mg_baka_scene_*` exports (`site/js/play-minigames.js`) |
| minigames page | reads its own fight's surface through the `baka_scene_*` exports (`site/js/minigame-baka.js`) |

Both browser export sets flatten the surface through one reader (the `duel_surface` module in `crates/web-minigames/src/baka_presentation.rs`), so both pages use the same buffer layout. The same surface draws the cabinet's front end - the select camera and the lineup - on all three hosts. The duel layout is also exposed as data: `baka_duel_facing_json()` returns `{ player: { side: -1, facing: 1 }, opponent: { side: 1, facing: -1 } }` (`side` / `facing` = the sign of the fighter's X placement / heading).

### Separate views for the arena and the fighters

Retail builds the frame's view twice. The cabinet runs its state's arm, eases the damage push, builds the view (`jal 0x800172C0` at `0x801D2074`) and draws the floor, glow, walls and HUD under it. The rest of the pool then ticks: the combat ticks, which draw the shadow discs and the afterimage's ghosts under that same view, and the camera's glide actor, which moves the globals. The frame driver `FUN_80016444` rebuilds the view (`0x80016670`) before it draws the pooled actors, so the fighters, the lineup and the impact parts are drawn with the moved camera, one glide step ahead of the arena.

A blow moves both fighters `0x20` in the round SM, which the pool runs between the two combat ticks. The player's shadow is drawn before the move and the opponent's after it, so on that frame the player's shadow stands one push behind him. Port: `BakaFight::disc_position`, in the retail-exact placement only. *(disassembly + capture: the disc call's position at `0x801D6BB8`)*

The port latches the cabinet's view (`DuelCamera::latch`, `DuelCamera::view`) and poses the actors with the globals as they are after the glide (`DuelCamera::actor_view`). The duel surface is one buffer under one camera, so it puts an actor's vertices where the arena's camera shows the points the actors' view gives them (`ActorStage`). **Confirmed** (disassembly; the `baka` [picture film](../tooling/walk-film.md#picture-films)).

A struck fighter shows the first frame of its own attack for the one frame of the blow. The clip selector `FUN_800204F8` binds the clip pointer `+0x4C` in the fighter's tick, and the round SM's hit store of `+0x5C` (`0x801D3C70`) follows it, so the draw still reads the old clip. Port: `FighterMotion::drawn_record`.

## Effects

<a id="impact-cue-and-afterimage"></a>
### Impact pair (`FUN_801D4DF8`)

`FUN_801D4DF8` is an effect spawn. It does not touch the fighter's clip id or cursor. It zeroes the fighter's `+0x38` accumulator (`&DAT_801DBFF4[slot * 0xA8]`), then places two spawns at the fighter's world position offset by the current action keyframe's strike offset (`+0x20` / `+0x22` / `+0x24`):

- X is **added** when the facing flag `&DAT_801DBFE4[slot]` is set and **subtracted** when clear.
- Y is added.
- Z is added, with a further `0x32` taken off unless the special latch `DAT_801DBF50` is up.

Its second argument forces the keyframe index to `0` instead of the fighter's live cursor `&DAT_801DC054[slot]`. Both spawns go through the shared part-spawn API `FUN_80021B04` at scale `0x1000`: the first with no rotation, the second with a yaw of `-0x400` for slot 0 and `+0x400` for slot 1, which mirrors the effect across the arena.

Callers are the round SM's booking arms: `0x801D36F0` (fighter 0 wins, `(0, 0)`), `0x801D3744` (fighter 1, `(1, 0)`) and the draw's `0x801D37B4` / `0x801D37C0` (`(0, 1)` / `(1, 1)` - both slots, keyframe reset). The spawn sits at the winner's strike offset: the fist, on the frame the strike lands.

The four templates are move-VM records in the overlay's rodata.

- **Template A** (`0x801DB8FC` / `0x801DB960`) is a transform node (`model_sel = -1`). Op `0x0C` sets the colour word `+0x74` to mode byte `0xC9` (ABE on, ABR 1 - additive). Op `0x23` makes it a draw-kind-4 node on the render dispatcher's `0x4000` **sprite arm** `FUN_8002A5A4` - one textured quad `0xA0` units square in the XY plane. Two loop pairs step its UV rect `0x20` texels at a time with op `0x24`, eight cells along one row and seven along the next, then halt. A flip-book flash.

  Op `0x15` sets the node's word `+0x52` to `0x0380`, so the dispatcher leaves pitch, yaw and roll out of its matrix (`0x8001B374..0x8001B3A4`, `FUN_8001CF50`) and the quad faces the camera from every angle. A quad left in the world plane looks narrow while the camera circles, and cuts into the bodies it should cover.
- **Template B** (`0x801DBBA4` / `0x801DBBD4`) is a mesh node, `model_sel` `1` / `2`. `FUN_80021B04` adds `gp[+0x754]` (`0x8007BA6C`), which the init zeroes at `0x801CF1B0` next to the scene-bank base (`0x801CF1C0`), so the meshes are the stage pack's TMDs `1` and `2`.

  Its colour word starts at depth-cue level `+0x78 = 0x1000`, fully toward the word's black far colour (the prim dispatcher `FUN_80043390` loads the word's RGB into the GTE far colour and `+0x78` into `IR0`), so under additive blending the mesh starts invisible. Op `0x0D` sets `+0x90`, which is `+0x78`'s **rate** in the part tick's motion block (`FUN_80021DF4` `0x80022B4C..0x80022B7C`): the level falls to zero and the mesh flashes on, then a second `0x0D` fades it back out before the halt. The yawed second spawn is this mesh.

  The mesh's spikes grow out of it through a vertex morph. Op `0x0A` arms lane 0 on VDF sub-entry `0` at the rate `(0x155 * DAT_1F80037D) >> 3`, and the draw walk stages the summed offsets into the object (`FUN_8001ADA4` through `FUN_8001C604`). The VDF pack is asset type `7` of PROT 1203. Without the morph the spikes are hidden inside the flash.

Op `0x08` ends a part by raising `0x8` in its flags, and the draw walk skips a node with `+0x10 & 0xA` (`0x8001AE54`), so a part draws nothing on the tick that halts it.

The part tick runs at `DAT_1F800393 * DAT_1F80037D`. In the duel the second factor is the rate divisor that the special halves, so a special's impact plays in slow motion like the fighters.

Port: `engine-minigames::baka_fighter_chrome::impact_effect_pair` for the placement; the parts are `engine-minigames::baka_impact_fx` (seat, tick, `FUN_8002A5A4`'s quad build, the colour word), spawned from `BakaFight`'s booking arms and drawn by the duel surface.

### Special afterimage (`FUN_801D49E8`)

The combat tick spawns it on every special commit (`0x801D4538..0x801D4634`, prototype `0x801D7684`). The spawn copies the thrower's position, rotation and clip id, sets live mask `+0x5A = 3`, colour word `+0x74 = 0x81000000` and `+0x78 = 0x800`, and takes the step `+0x6A = record[+4] * 4 >> 3` with the divisor that the commit has just lowered.

Each frame an empty live mask retires it. Otherwise it re-copies the owner's position, advances its own cursor by `(step * 2 + n - 1) / n * frame_step` (`n` = the clip record's byte `+6`; the double-step formula applied unconditionally, so the ghosts' clip runs at the pre-slow-motion rate), and runs two passes.
Each pass sets the cursor back another `0x30` (three frames) and draws the actor through the animated mesh renderer `FUN_8001B964` while the lagged cursor is inside `0 ..< record[+2] * 0x10 - 1`, clearing its bit once it has run past. `+0x78` steps `0x800 -> 0xC00` between passes, and both draw with the ordering-table base moved up `0x40` bytes (`0x801D4B68..0x801D4B70`), sixteen entries, so the thrower's body covers its ghosts wherever they overlap. The port puts each ghost vertex that much deeper on its own screen point.

`+0x78` is the depth-cue level `FUN_8001B964` hands its colour-blend call with the colour word `+0x74` (`lw a1,0x74(s0); lhu a2,0x78(s0)` at `0x8001BC7C`) and not a yaw. The passes draw two ghosts of the same clip, three and six frames behind the cursor, darkened by a half and by three quarters, and sorted behind the fighter.

The body reads `s5` without ever writing it: the transform call `FUN_8003D344(s5 + 0x14, s5 + 0x2c)` uses the value that the caller left in the register (visible in the disassembly; Ghidra renders it `unaff_s5`), which is `0` in a live round. The call therefore never moves the ghost. `FUN_8001B964` draws it at the eye-space translation in its own `+0x2C..+0x34`, which the frame driver's draw walk stored a frame earlier: last frame's position under last frame's view, turned by this frame's rotation.
Behind a steady or gliding camera the two agree. On the frame of a blow, and while the focus follows the push, the ghosts trail to one side. With the player at `-200` and `R11 = 23640`, `TRX = 128`, the ghost of the blow's own frame holds `-1027`, where his new `-168` gives `-842`. Port: `BakaFight::ghost_stand`, in the retail-exact placement only. *(disassembly + capture: the GTE registers at `0x801D4BE4`)*

The colour word's mode byte `0x81` makes the ghosts translucent. `FUN_80043390` raises the packets' ABE bit from bit 31 and ORs ABR `1` (`B + F`) into their tpage, so each ghost is the thrower's texture at half, then a quarter, of its weight **added** over the frame - a faint glow that thins with distance from the body, not an opaque dark copy.

A textured packet blends only where its texel has bit 15 set, and the files store the hair's and the jacket's palettes with it clear. The duel's entry routine raises the upload flag `_DAT_8007B998` ahead of its loads (`0x801CF060..0x801CF068`), and `FUN_800198E0` then sets bit 15 on every non-zero palette entry, as it does for the [Muscle Dome's pages](minigame-muscle-dome.md). Port: `muscle_dome::apply_upload_stp` on the duel's TIMs.

**Lifetime.** The afterimage is its own pool actor, run by the pool walk `FUN_8002519C` every frame through `jalr actor[+0x0C]` like the round SM `FUN_801D3468`, so the round SM cannot pause it. The special's last strike decides the round, and the ghosts are still mid-clip then. They keep running through the round-over hold: the nearer ghost runs past the clip end and clears bit 0, the farther one three frames later, and the next frame's empty live mask retires the actor. The impact parts are pool actors too and run out the same way.

The tick sets the clip's clamp bit (`+0x62 |= 8`, `0x801D4AC4..0x801D4AD0`), so a ghost on the clip's last keyframe holds it. Without the bit the sampler `FUN_8001BE80` blends the last keyframe toward the first.

Port: `baka_fighter_chrome::{afterimage_pass, AfterimageActor}`, spawned by `BakaFight` and stepped with the impact parts by `BakaFight::tick_pool_actors` in every duel phase, a decided round included. If it were stepped only while the round is open, the ghosts would stay frozen for the whole hold. Every host draws the ghosts through the duel surface (`BakaDuelScene::push_ghost`): copies of the thrower's mesh under the colour word, the packet colour depth-cued toward black and every prim's TSB taking ABE and ABR `1`.

The native window reads an untextured prim's word as its colour-mesh blend word (`engine-render::psx_blend::blend_words_of_tsb`, the same for the fishing, Muscle Dome and dance surfaces, where it carries the TMD group's ABE bit as every other colour-mesh draw does). Pinned by `the_finishing_specials_afterimage_runs_out_after_the_round_is_decided` (`crates/engine-minigames/src/baka_fighter/tests.rs`).

### VRAM cell blit (`FUN_801D65F8`)

It builds a VRAM `RECT` out of the 4-byte record at `&DAT_801DBE84 + index * 4` - source `x = 0x340 + (byte 0 >> 2)` (`0x801D6628` / `0x801D6634` / `0x801D6638`), source `y = 0x80 + byte 1` (`0x801D6644` / `0x801D664C`) - and blits it to `(0x340, 0x86)` through `FUN_80058490`, which is **`MoveImage`** (a VRAM-to-VRAM blit).

The table pointer and the rect's `(w, h) = (6, 0x18)` (`0x801D6610` / `0x801D6618`) are written only inside the first argument's `== 0` arm, so the routine is only defined for its mode-0 call. Retail's one caller (`FUN_801D6310`, `jal` at `0x801D6354` for index 0 and `0x801D63B0` for index 1) passes `0`.

`DAT_801DBE84` is the **last initialised data in the overlay**: its eight bytes run to `0x801DBE8B` and every byte above that, to the end of the entry's `0xE000`, is zero. The table is exactly two records:

| Index | Record bytes `0` / `1` | Source rect | Destination |
|---|---|---|---|
| `0` | `00` / `48` | `(0x340, 0xC8)` `6 x 0x18` | `(0x340, 0x86)` |
| `1` | `00` / `60` | `(0x340, 0xE0)` `6 x 0x18` | `(0x340, 0x86)` |

The blit moves a cell up its own column: a 6-halfword-wide, 24-row strip (24 x 24 texels at 4bpp) copied into the live cell at `y = 0x86`. Each record's high half (`+2` / `+3`, `00 70` in both) is never read.

Parser `legaia_minigame_formats::baka_opponents::parse_blit_rects` (disc-gated in `crates/minigame-formats/tests/baka_presentation_real.rs`); port `baka_fighter_chrome::sprite_blit`.

### Ring-girl cameo

<a id="the-round-start-cameo"></a>

`FUN_801D6310`, prototype record 3 (`0x801D7624`), is spawned by the round setup (`0x32`) only while Triangle is **held** - `_DAT_8007B850 & 0x10`, the packed held-pad word (`0x801D0190..0x801D01C4`).

The prototype's `+0x04` half is `0` on the disc but not at spawn. The cabinet init zeroes the scene-bank base `_DAT_8007B6F8` (`0x801CF1C0`), loads the PROT 1203 stage pack, then stamps base `+ 3` into the prototype (`lhu v0,-0x4908(s3)` / `addiu v0,v0,3` / `sh v0,0x7628(v1)` at `0x801CF2C8..0x801CF2D8`; records 2 and 4 read `6` and `9` in the same captured RAM, written by other init stores). `FUN_80020DE0` copies that half to the actor's model word `+0x64`, so the walk-on is scene model `3` - the stage pack's fourth TMD, the 10-object piece.

Each frame the animator forces `+0x6A = 8`, raises `+0x10 |= 0x200000` and the camera-relative bit `+0x52 |= 0x400`, poses from its phase `+0x22`, runs the clip selector and advances the phase by the frame step:

| Phase | `x` (`+0x14`) | yaw (`+0x26`) | clip (`+0x5C`) | VRAM cell |
|---|---|---|---|---|
| `0..0x20` | `0x100 - 8p` | `0x400` | `0x1D`, looping | 0 |
| `0x20..0x40` | `0` | `0x400 - 32(p - 0x20)` | `0x1D` | 0 |
| `0x40..0x90` | `0` | `0` | `0x1C`, held on its last frame | 1 |
| `0x90..0xB0` | `0` | `32(p - 0x90)` | `0x1D`, looping | 1 |
| `0xB0..` | `8(0xB0 - p)` | `0x400` | `0x1D` | 1 |

`y = 0x8C` and `z = 0x400` throughout; the retire bit is raised from phase `0xF0`. A figure walks in side-on, turns to the camera, strikes clip `0x1C`, turns back and walks off. The cell column is the blit above: index `0` runs every frame from phase `0`, index `1` every frame from `0x40`, so the cell changes once, at the pose, and stays changed.

**Captured** (`run_w3a_captures.sh baka_cameo`: `baka_fighter_entry_pretransition` with Triangle held, and a control run without it). The cameo spawns only in the held run. The spawn store at `0x80020E70` writes `3` into `+0x64`, and the sampled phase / `x` / yaw / clip follow the table frame for frame. The figure is a purple-haired girl in a blue jacket and cap - a ring girl, not a party model. The VRAM cell hashes equal source `0` before the pose and source `1` from it on, and the two sources are the page's eye sprites, open and closed: the swap is a **wink** at the pose.

Port: `baka_fighter_chrome::cameo_pose`. `BakaFight` spawns the cameo at a round setup under a held Triangle - the play hosts hand it the packed held word (`BakaFight::set_held_pad`, from `World`'s duel tick), the minigames page through `baka_set_held_pad` - and steps it as `CameoActor`: the pose above, and the clip cursor at the forced step `8`.

The duel surface draws stage model `3` posed by records `0x1B` / `0x1C` of the PROT 1203 bank (display ids `0x1C` / `0x1D`), placed camera-relative. `FUN_8001CF50` loads the base matrix alone for an actor with `+0x52 & 0x400` (`0x8001D018`), so its eye position is `6 * (Ry(yaw) . pose(v) + pos)`. The surface applies the blit row the frame leaves showing to its VRAM and bumps its generation so each host re-uploads.

<a id="hud-widget-table--traced-draw-geometry"></a>
## HUD and chrome

### Widget table (`DAT_801D7160`)

Every HUD glyph and banner goes through the textured-quad emitter `FUN_801D5ED0(x, y, id, brightness, size)`, which indexes a **51-record widget descriptor table** at `DAT_801D7160` (`0x14` stride - the same family as the slot machine's `DAT_801D347C`, plus per-quad gradient colour fields). Record 51 onward is string rodata, which bounds the table.

| Offset | Field |
|---|---|
| `+0x00` | base-size scale, 20.12 fixed point (`0x1000` = pixel-exact) |
| `+0x04` | texpage attribute |
| `+0x06` | CLUT id |
| `+0x08`..`+0x0B` | cell `u, v, w, h` |
| `+0x0C` / `+0x10` | top / bottom gouraud RGB (the glyphs' vertical tint) |
| `+0x0F` | semi-transparency enable (`(bit << 1) \| 0x3C` = the poly code) |
| `+0x13` | ABR rate, folded as `texpage + abr * 0x20` (`1` = additive `B + F`) |

The quad is **centred** on `(x, y)`:

```text
half_extent = ((cell * scale) >> 13) * size >> 12      (both shifts round toward zero)
span        = x - hw ..= x + hw - 1
channel     = c * brightness >> 8
```

A one-shot mirror latch (`DAT_801DBE98`, zeroed by every call) swaps the left / right texture columns. The quad links into the OT bucket at `_DAT_801DBEBC`.

Two records are patched live:

- **Widget 5** (the 24 px stage digit): `u` at `DAT_801D71CC = stage * 0x18`, written by `FUN_801D69A8` and the banner draw hook `FUN_801D67F0`.
- **Widget `0x13`** (the 8 px digit): `u = digit * 8`, patched by the digit drawer `FUN_801D69E4`. `FUN_801D6A18` draws right-aligned numbers with it.

`FUN_801D6F44` draws the coin strip through widget `0x2F`: `u = 0x58 + digit * 0x10`, `0x10` px stride. `FUN_801D6E04` is the screen-centre effect spawn that raises a banner widget as a sprite actor.

Parser `legaia_minigame_formats::baka_opponents::parse_baka_hud`. Ports in `engine-minigames::baka_fighter`: `hud_widget_quad` (the whole quad computation), `center_effect_spawn`, `right_aligned_number_cells`, `coin_digit_cells`, `single_digit_cell`.

### Duel HUD (`FUN_801D2AFC`)

Drawn per frame on the retail 320x240 frame, from the per-fighter block `&DAT_801DBFBC[slot * 0xA8]`.

The epilogue calls it (`jal 0x801D2AFC` at `0x801D21A4`) only while `s7` is up and the flag `DAT_801DBED4` is clear (`0x801D218C..0x801D219C`). Every cabinet arm starts the frame with `s7` at `0`, and the arms that raise it are `0x36`, `0x37`, `0x38`, the duel and the round-end states: the spin arm `0x35` does not, so no round HUD is shown while the camera turns. In a retail film from `minigame_baka_fighter_retail_attract` the bars are absent during the spin and appear a few vsyncs after the turn is complete.

The renderer builds its own packets and links them at `*(0x1F8003F4) + 0x14` (bucket 5); its four widget calls go through the emitter's bucket 3, so the round chrome draws over the whole HUD. In link order:

- **VITAL fill bars** - one `POLY_GT4` per side, y `0x26..0x2B`, one pixel per 32 HP (block `+0x08`). The player's is right-anchored at x `0x89` and fills leftward; the opponent's is left-anchored at `0xB8` and fills rightward. The gouraud runs `(0xBC, hp >> 5, 0)` at the far end to `(0xBC, 0, 0)` at the anchor. The packet is textured: it samples the resident system patch at texpage `0x1F`, `uv (0, 0xF0)..(2, 0xF2)`, CLUT `0x7F84` (BGR555 grey `14`, the patch the effect ribbon and the save screen's progress fill also sample), so the drawn red is `(14 * 0xBC) >> 7` = `160`, the value a retail duel capture measures.
- **Bar frames** - 3 `POLY_FT4` cells per side (texpage 5 = `(320, 0)`, CLUT `0x7D80`, colour `0x808080`), laid left to right from x `0x1C` / `0xB0`, y `0x20..0x30`. The cells come from a 16-byte-stride table at `0x801DBC34` (`+0` screen width, `+8..+0xF` the four corner UVs), initialised data that only the HUD renderer reads. It holds an 8-wide cap, a 100-wide body stretched from 8 texels, and an 8-wide cap: a 116-pixel frame round the 100-pixel bar. The frames are linked after the bars into the same bucket, so the bars draw over them. Parser `legaia_minigame_formats::baka_opponents::parse_baka_bar_frame`, layout `baka_cabinet::vital_frame_cells`.
- **No "VITAL" label.** The duel HUD draws only widgets `0x12` and `0x14` plus digits. Widget `0x18` (the 32x8 VITAL cell) is drawn elsewhere, at `(0x5B, 0x60)` (`0x801D2450`, inside the tally `FUN_801D239C`).
- **Combo counters** - per side, only while the count is non-zero: digit cells `(digit*16, 0x20)` 16x16 via CLUT `0x7D82`, descending 16 px from x `0x30` / `0x100`, then the "HIT!" cell `(0, 0x10)` 32x16 via `0x7D81` 16 px right of that start; y `0x40`, colour `0x808080`. The counters are shown on the opposite side: the `(s + 1) & 1` fold (`0x801D2DFC`) draws slot 1's hits-taken counter (block `+0x30`) on the player's side - the streak the player is landing - and vice versa.
- **Round-win pips** - 16x16 cells at `u = 0x30` (filled) / `0x40` (empty), `v = 0`, CLUT `0x7D80`; player at `x = 0x70 + i*16`, opponent at `0xC0 - i*16`, y `0x30`; `DAT_801DBED0` pips per side, filled while `i` is below the side's round wins (block `+0x34`).
- **Attack-icon columns** - the three 16x16 cells `(i*16, 0x30)` via CLUT `0x7D83` at x `0x20` / `0x110`, y `0x60 + i*16`. Each side reads its **own** block: row `chosen type - 1` (block `+0x24`) takes a level off the held-type timer (block `+0x8C`), the others stay at `0x808080`. The timer clamps to 12; `<= 3` and `>= 7` draw `0xF0`, `4..=6` dip to `(10 - t) * 16 + 0x80`, so a fresh commit flashes. The combat tick `FUN_801D3F44` adds the frame step to the timer while the type is `1..=3`, zeroes it otherwise, and a commit zeroes it after the add (`0x801D4448..0x801D44CC`).
- **Top strip** - "PRESS SELECT TO MENU" (widget `0x14`) at `(0xEA, 0x1E)`, at `0x80` while bit 4 of the blink phase `DAT_801DC12C` is set and `0x40` otherwise; the "STAGE" label (widget `0x12`) at `(0x30, 0x1E)`; the stage number `DAT_801DC110 + 1` through the 8 px digit drawer `FUN_801D69E4` - ones at x `0x48`, tens at `0x40` only from stage 10 (`0x801D32B4` / `0x801D32F8`).
- **High score** - `DAT_801DBEE4` through `FUN_801D6A18(x0, 0x36, score, 0xA0, 0)` (widget `0x13`, CLUT forced to `0x7D87`, an eight-cell right-aligned field 8 px a cell), skipped at zero. `x0 = 0x28 - n * 8`, where `n` starts at 8 and drops once for every `k` in `0..=7` with `score >= 10^k - 1`; the leading digit therefore lands on `0x28` - the readout is left-aligned there - except on an all-nines score, which the `- 1` shifts one cell right.

The renderer also latches the running-max combo `DAT_801DBEC8` once per frame ([Score-bonus tables](#score-bonus-tables)). Port: `baka_cabinet::hud_frame` (the frame model, built in the cabinet's epilogue) and `baka_cabinet::duel_hud_packets` (the packets, in link order).

### Round-result banners

<a id="the-round-result-banners"></a>

The round SM's tail (`0x801D3864..0x801D39F0`) raises them once per round, gated by the sub-state `DAT_801DBF84`, on the first frame a fighter's HP (block `+0x08`) is down. It reads which banner off the two HPs and the untouched flag `DAT_801DBF24`. The cabinet raises that flag at the round's go (`0x801D04E0`), and both exchange arms that damage slot 0 clear it (`0x801D375C`, `0x801D37B8`).

Every spawn goes through the screen-centre wrapper `FUN_801D6E04` at `(0xA0, 0x78)` with the template `0x801DB9C4`. The two-word banners shift the second word right by `0x30`, in the delay slot of the next `jal`, and "YOU" left by the same.

| Round | Widgets (x) | Announcer `FUN_8003D53C(0x20, ch, dur)` |
|---|---|---|
| both HPs down | DRAW `0x0A` (`0xA0`) | ch `4`, `0x35` |
| player down | YOU `0x07` (`0x70`) + LOSE... `0x09` (`0xD0`) | ch `3`, `0x6D` |
| foe down, player hit | YOU `0x07` (`0x70`) + WIN! `0x08` (`0xD0`) | ch `2`, `0x45` |
| foe down, player untouched | PERFECT!! `0x11` (`0xA0`) | ch `5`, `0x39` |

The perfect arm also increments `DAT_801DBF20` (`0x801D39D4..0x801D39E4`), a perfect-round count: the cabinet zeroes it (`0x801CFA30`), and no routine dumped from the overlay loads it. **Confirmed** (disassembly).

The tail reads HP signed (`bgtz` / `blez`), and the body has already floored a negative HP to zero (`0x801D3824..0x801D3838`) by then. Port: `baka_fighter_chrome::round_result`.

A banner's life is its spawn template's move script. Each game tick the actor-pool walk adds the level's rate to `+0x78` (saturating at `0x1000`) and the size's to `+0x72`, both over `frame step * DAT_1F80037D / 64`, and the script draws the widget at them. Brightness is the level over 16. `DAT_1F80037D` is the fight's rate divisor, `8`, and `4` under a special, so a special's slow motion slows its own banner; during a stretch of slow frames the word becomes brighter than its neutral `0x80`.

| Template | Who spawns it | Level | Size | End |
|---|---|---|---|---|
| `0x801DB9C4` | results; "NEXT" and "STAGE" | rate `0x88` for 31 ticks, held, falling from tick 72 | `0x1000` | halts ahead of draw 93 |
| `0x801DBAC0` | NEXT GAME's stage number (glyph cells) | the same | `0x1000` | the same |
| `0x801DBA18` | "GAME OVER" | rate `0x100` for 17 ticks, held | `0x1000` | the cabinet retires it (`0x801D12C4..0x801D12D8`) |
| `0x801DBA6C` | "PLAYER SELECT" | rate `0x44` for 61 ticks, held | `0x1000` | the draw hook's mode `1` retires it once the match phase is set |
| `0x801DBB14` | a secret challenger's line | rate `0x200` | `0x1000` to `0x200` over 8 ticks, then 25 ticks held | halts |

Port: `BannerLife` over `BannerScript`; `BakaChrome::raise_result` and `spawn_banner`. **Confirmed** (disassembly, and the actors' levels, sizes and loop counts logged each vsync on retail from `minigame_baka_fighter_retail_fight`).

### The cabinet's fades and black bands

`FUN_801D657C(kind, from, to, 0, frames, hold)` spawns a [fade actor](renderer.md) on layer `1`. Every call runs 30 frames.

| Arm | Fade | Until |
|---|---|---|
| `0x01`, Start pressed | to white (`0x801CF7F4`) | the card's exit (`0x801CF870`) |
| `0x0C`, fighter chosen | to black (`0x801CFB60`) | the install's end (`0x801CFED0`) |
| `0x1E`, install done | from black (`0x801CFF10`) | its ramp's end |
| `0x68`, NEXT GAME from clock `0xB3` | to black (`0x801D0F30`) | the install's end |
| `0x6D` from clock `0x95` | to white (`0x801D10F8`) | the install's end |

The choice menu draws two flat `0x101010` bands, `y` `0..0x3C` and `0xB4..0xF0` (`FUN_801D6770`, bucket `0x14`). Once NEXT GAME is taken one such rect covers the screen (bucket `0x1E`), and "NEXT STAGE" with the next stage's number is drawn on it.

Port: `CabinetFrame::{fade, fade_retired, blackouts, banners}` through `minigame_hud::baka_screen_prims`. **Confirmed**: `crates/retail-exec/tests/baka_cabinet.rs` compares each call's arguments over whole sessions.

### The gradient wipe (`FUN_801D6480`)

<a id="the-gradient-wipe"></a>

One call draws a semi-transparent `POLY_G4` under blend mode `2` (`B - F`), white along `y` and black along `y + h`. The cabinet always draws it twice, `(0, clock - 0xF0, 0x140, 0xF0)` and `(0, 0x1E0 - clock, 0x140, -0xF0)`: one gradient comes down from above the screen, one up from below, and at clock `0xF0` the two sum to white, which leaves the picture black.

| State | Clock | Bucket |
|---|---|---|
| `0x65` match won | `0` to `0xF0`, three a step | `2` |
| `0x66` tally | held at `0xF0` | `2`, behind the tally's rows (bucket `1`) |
| `0x67` tally out | `0xF0` to `0`, three a step | `0x1E` |
| `0x96` match lost | `0` to `0xF0`, two a step | `0`, in front of everything |
| `0x97` "GAME OVER" | held at `0xF0` | `6`, behind the banner |

The quad's draw-mode packet leaves the dither bit down (`SetDrawMode(0, 0, 0x46)`, `clear a1` / `move a2,a1` / `jal 0x80059010` at `0x801D6530..0x801D654C`), so the gradient is drawn undithered, and so is every widget linked nearer than it: "GAME OVER" over the held wipe shows no dither pattern. The all-clear fade links the same kind of packet at bucket `0xA`.

Port: `CabinetFrame::wipe`, drawn by `baka_strips::baka_wipe_prim`; `BakaFight::dither_cut` names the farthest bucket drawn undithered. **Confirmed** (disassembly + capture; `crates/retail-exec/tests/baka_strips.rs` compares the quad and its draw mode with the original routine's).

### Banner draw hook (`FUN_801D67F0`)

The per-frame sprite-actor draw callback, installed into the actor-draw hook `_DAT_8007BA2C` during init. The widget id is in `actor + 0x50`. Its shape follows the mode argument:

| Mode | Draw |
|---|---|
| `0` | widget `actor+0x50` at size `actor+0x72` |
| `1` | the same, then raises the actor's retire bit once `DAT_801DBF78` is live |
| `2` | the widget-5 glyph strip paged to `actor+0x50` |
| other | nothing |

The brightness is `actor+0x78` conditioned three ways first: values at or above `0x4001` are discarded to zero, the level rounds toward zero by `>> 4`, then clamps to `0..=0xFF`. The banners it draws are the "YOU" / "WIN!" / "LOSE..." / "DRAW" / "ROUND" / "FIGHT!" / "PERFECT!!" / "GAME OVER" cells of the widget table.

### Round chrome timelines

Three routines draw chrome with `FUN_801D5ED0` from a frame counter alone. From the elapsed frame they decide which widget is drawn where, at what brightness and size, and which announcer line starts. They use no fight state, and the round SM does not wait for them. All three are ported in `engine-minigames::baka_fighter_chrome`.

**Intro title card (`FUN_801D59D4`).** Three independent range tests on the same counter:

| Frames | Draw |
|---|---|
| `30..99` | fades the logo (widget `0x28`) up at `(0xA0, 0x80)`, brightness `(t - 30) * 8` with the multiplier held at `0x10`; fires `XA33` channel `0x0E` once |
| `100..139` | holds the logo at `0x80`, fires `XA33` channel `0x0F`, flashes the screen red for four frames (`FUN_80024EE4(1, 1, 0xFF)`, an additive quad whose colour word carries the red byte alone, `0x801D5ACC`), and shrinks the subtitle (widget `0x22`) in from `size = 0x1000 + (0x10 - k) << 11` while flipping widget 34's CLUT (`0x801D740E`) between `0x7742` and `0x7740` |
| `140..` | the full card: a four-cell caption ramp (widgets `0x24..0x27`, one per four frames from `t = 147`, tested **unsigned** so the negative early quotients fall through undrawn), a sweep bar (widget `0x32`) whose level ramps `4` per frame from `-0x80`, a screen tint fading white to black over 64 frames, then the logo, the subtitle, the two side ornaments (`0x2A` at `x = 0x86`, `0x2B` at `x = 0xBB`) and the underline (`0x23`) |

The Ghidra dump at this address is truncated (80 bytes / 20 instructions, no `jr ra`); the overlay image holds 680 bytes / 170 instructions. Disassemble PROT 0976 at base `0x801CE818` instead.

Both tints are `FUN_80024EE4(1, 1, colour)` (`0x801D5ACC`, `0x801D5BE0`): an additive full-screen quad on ordering-table layer `1`, in front of the HUD renderer's and the widget emitter's buckets, so the flash adds pure red and the fade-in starts the card washed white. The port carries the colour as `ChromeFrame::tint`, and both play hosts draw it through the one screen-layer builder `minigame_hud::baka_screen_prims` (`baka_strips::baka_screen_tint`).

The white fade out of the attract card steps first on the frame behind its spawn. The pool walk `FUN_8002519C` reads each node's link before it calls the node's tick (`0x800251D8`), and the cabinet is the list's only node there, so the walk ends before the new one. Later fades and banners join a list with other actors behind the cabinet and tick on the frame that spawns them.
The cabinet draws the card: its only two `jal` sites (`0x801CF784`, `0x801CF840`) are inside the attract arms, the only arms that advance its counter `DAT_801DBE94`. The port draws it on exactly those frames (`CabinetFrame::title_card`).

**Round banner (`FUN_801D5C7C`).** Two mirrored halves (widget 3, drawn through `FUN_801D5ED0` / `FUN_801D69A8`) converging on `x = 0x90`: offset `0xB4 - 6t` while `t < 30`, `0` through the hold, then `6 * (t - 90)` on the way out. The level ramps `0x80 + (t - 30) * 127 / 30` in (reaching `0xFF` at `t = 60`) and `0xC8 - (t - 90) * 127 / 30` out, clamped to `0..=0xFF`. The parted poses draw at half level and blended; the joined pose draws opaque.
The routine writes the choice into byte `+0x0F` of the caption's widget record `3` and the glyph strip's record `5` (`0x801D5DC0`, `0x801D5E34`), which the emitter shifts into the packet's blend bit (`0x801D5F20`). Frame `0` fires the round-announce voice line, and **its channel is the round index itself** - `FUN_8003D53C(0x1F, DAT_801DBF8C, 0x48)` - while the digit drawn beside the caption is that index plus one.

The banner runs on the cabinet's clock, like the title card. Its four `jal` sites (`0x801D01D8`, `0x801D0290`, `0x801D0344`, `0x801D0468`) are the banner arms `0x33..0x36`, each calling it with `DAT_801DC128` and then stepping that clock by the frame step; the round setup `0x32` zeroes the clock (`0x801D0188`). The routine draws quads and spawns nothing, and none of the overlay's `FUN_801D6E04` sites names widget `3`, so the caption is visible only on the frames where an arm calls it. It disappears when `0x36` ends at clock `0x79`, while its halves are still moving apart and fading. `the_round_caption_stands_only_on_the_banner_arms` pins that through the go and the round after it.

`DAT_801DBF8C` is zeroed when a rung starts (`0x801CFDB0`) and stepped by the duel arm on the way to the round setup (`0x801D0640`, clamped to `9` at `0x801D0648`), so the line on the first banner frame names the round about to start: round 1 reads channel `0`, round 2 channel `1`. Draws advance the index like any other round. **Confirmed** (disassembly). The port draws the banner on exactly those frames (`CabinetFrame::round_banner`, `BakaChrome::round_banner_step`) with the cabinet's round index.

**All-clear announcer (`FUN_801D21FC`).** It looks like a "READY / FIGHT countdown" for each round, but it belongs to the all-clear sequence: its four `jal` sites (`0x801D1B5C`, `0x801D1BD0`, `0x801D1C24`, `0x801D1C90`) are the tails of the cabinet arms `0xFA` / `0xFB` (which share the first), `0xFC`, `0xFD` and `0xFE`, each after the arm has moved its fades. The round banner states `0x33..0x36` call only `FUN_801D5C7C`.

State `DAT_801DC134` walks `0 -> 1` (`XA33` channel `0x0A`), `1 -> 2` (channel `0x0B`, seeding the timer `DAT_801DC138 = 0x20`), then waits for the all-clear's second fade `DAT_801DBEB4` to reach `0x11` before decaying the timer by `DAT_1F800393`. Running out fires channel `0x0D` on the final stage (`DAT_801DC110 == 0x0E`) or `0x0C` otherwise. The CD-XA in-flight word `_DAT_8007BC20` freezes the walk but not the two draws, which always run at half level: widget `0x1A` at `(0xA0, 0x60)` and `0x1D` / `0x1C` at `(0xA0, 0xA0)`.

The routine re-reads that word after each line it starts (`0x801D2234`, `0x801D2274`), and the clip starter `FUN_8003D53C` raises it as it cues a clip (`sw s1,0x908(gp)` at `0x8003D65C`). Each line therefore stops the timeline until it has finished: `0x0A` plays, then `0x0B`, and the countdown starts only after `0x0B` ends. The beat `0xFB` waits on the same word (`0x801D1A70..0x801D1A7C`): with its fade at full black and a line still playing, it parks the timer at `0xFF` and re-tests each frame before retiring the player. **Confirmed** (disassembly, and the capture below).

The same capture gives the timing. From the vsync that enters `0xFA` and cues `0x0A` (`dur 70`), the word reads `1` through the seek and `2` while the line streams, and clears `88` vsyncs later; `0x0B` (`dur 77`) is cued on the next vsync (`+89`); `0xFB` leaves for `0xFC` at `+186`, two vsyncs after the word clears again; `0x0C` is cued at `+259`. The pacer's model of the word (`dur` plus `XA_READ_TAIL_VSYNCS`) gives the same times: `the_all_clear_runs_on_retail_s_drive_word_and_fighter_load` holds a `BakaFight` to all four marks. The port models the word from the lines its pacer has cued (`CabinetInput::xa_in_flight`, `BakaPacer::xa_in_flight`); a cabinet driven with no pacer leaves it clear.

`DAT_801DC134` is read and written nowhere else in the overlay, so the walk runs once per overlay load. **Confirmed** (disassembly).

The port runs it from the cabinet (`BakaCabinet::tick`, the five all-clear beats), not from the round chrome. If it ran beside every round banner, its `0x0C` line would start about fifty frames into the banner's `0x48`-vsync `XA32` line and cut off the round number. `each_round_banner_plays_its_own_line_uninterrupted` (engine) and `each_round_announcement_plays_its_own_xa32_channel_uncut` (the minigames page, disc-gated) pin each round's line as `(0x1F, round, 0x48)`, the index of the round about to start, with nothing starting inside its span.

### All-clear fighter

<a id="the-all-clear-fighter"></a>

The all-clear states remove both duel actors and place another fighter:

| Edge | Disassembly | What it does |
|---|---|---|
| `0xFA -> 0xFB` | `0x801D1A20..0x801D1A40` | retires the opponent (`DAT_801DBFA4 +0x10 \|= 8`) |
| `0xFB -> 0xFC` | `0x801D1A84..0x801D1B3C` | retires the player, loads `FUN_801D4C50(6)`, spawns the fighter unless `DAT_801DC110 == 0xE` |
| `0xFE -> 0x1F4` | `0x801D1CB8..0x801D1CD8` | retires the fighter |

`FUN_801D4C50(6)` reads PROT `0x4B6 + 6 - 3` in the raw TOC's numbering: ladder
entry `1207`, roster id `4`, one of the post-clear opponents that the art announces.
Its atlas lands over the opponent's page. The spawn takes prototype `0x801D7654`
on the opponent's mesh slot and stands it at `X = -(player stand-off + 200)`,
`y = z = 0`, yaw `0x400`, on `+0x5C = 0x401`: the `>= 0x400` bank's record `0`, the
idle, at the allocator's rate `+0x6A = 0x10`. The tick is two lines: raise `+0x10`
bit `0x200000`, which opts out of the field drop shadow (`FUN_8001B964` tests it
before `FUN_8001C394`), and run the clip selector.

The beats `0xFB..=0xFE` each end on `FUN_80024EE4(0xA, 2, level * 0x010101)`, a
full-screen subtractive quad: rising to `0xFF` on `0xFB`, `0xFF` on `0xFC`,
falling to `0x50` on `0xFD` and rising to `0xFF` on `0xFE`. The fighter is therefore
visible only on `0xFD` / `0xFE`, and always darkened and behind the announcer's art.

In a run with both secret opponents the value is `0xE`, and the run ends on the empty arena.
**Confirmed** (disassembly).

The load on the `0xFB -> 0xFC` edge is synchronous, inside the frame that moves to
`0xFC`, so the next frame opens late. A PCSX-Redux capture across the all-clear
(`autorun_baka_flash_xa.lua` from `minigame_baka_fighter_retail_fight`, the stage
counter and the opponent's HP poked so the duel reaches it) shows the cabinet's frame
counter `DAT_801DC130` unchanged for `34` vsyncs after that frame. The frames there run
at step `2`, so the load takes `32` vsyncs more than a normal frame
(`CLEAR_FIGHTER_LOAD_VSYNCS`). Port: `BakaFight` holds
the cabinet that long under retail's load holds, as it does the opponent install.
Without the hold the closing line `0x0C` came `35` vsyncs early. Grade `capture`.

Port: `baka_fighter_chrome::clear_fighter_tick`, spawned by `BakaFight` off
`CabinetFrame::spawn_clear_fighter`, posed by `BakaDuelScene::pose_clear_fighter`
over the shared `BakaDuelSurface` on every host. The quad is
`CabinetFrame::clear_fade`. The port's duel draws no field drop shadow, so the bit
has no reader there.

### Score tally (`FUN_801D239C`)

The end-of-match tally animates four counters, each a row with its own fade-in:

| Counter | Fed by | Drains into |
|---|---|---|
| `DAT_801DBEE0` | the match bonus (30,000 shutout / 20,000) | score total `DAT_801DBEE4` |
| `DAT_801DBED8` | combo bonus ([below](#score-bonus-tables)) | score total `DAT_801DBEE4` |
| `DAT_801DBEDC` | HP clear bonus ([below](#score-bonus-tables)) | score total `DAT_801DBEE4` |
| `DAT_801DBEE8` | the rung's coin prize (roster record `+0x20`) | the pot `_DAT_80084440` |

The rows drain **strictly in sequence**: a row drains once every earlier row has emptied and its own fade counter has reached `0x11` frame steps; the fade itself waits only for the row just above it. It moves one `FUN_801D6710` step per frame and writes the tick blip (`0x21`) to the cue ring on every step.

`FUN_801D6710` draws nothing; it returns the per-frame step for a remainder:

| Remainder | Step |
|---|---|
| `> 5` | a fifth |
| `3..=5` | a half |
| `< 3` | exactly one |

The fast-forward flag `DAT_801DBF00` is latched at the top of `FUN_801D239C` from `_DAT_8007B874 & 0xF0` (any face button) and makes the step the whole remainder, so holding a button ends the tally at once. Nothing inside the tally clears the latch. **Confirmed.**

The cabinet calls the tally from two arms: the wipe-out `0x65` (`0x801D09A8`) and the tally state `0x66` (`0x801D09B8`). The win hold ahead of them drains nothing. Every call draws the sheet at ordering-table bucket `1`, over the wipe, each row at ten times its fade:

| Row | Labels (widget at x, y) | Number at `0xA6` |
|---|---|---|
| ROUND BONUS | `0x15` at `(0x60, 0x38)`, `0x16` at `(0x90, 0x38)` | `DAT_801DBEE0` |
| COMBO BONUS | `0x17` at `(0x5E, 0x4C)`, `0x16` at `(0x90, 0x4C)` | `DAT_801DBED8` |
| VITAL BONUS | `0x18` at `(0x5B, 0x60)`, `0x16` at `(0x90, 0x60)` | `DAT_801DBEDC` |
| TOTAL SCORE | `0x1B` at `(0x5D, 0x74)`, `0x21` at `(0x90, 0x74)` | `DAT_801DBEE4`, on the first row's fade |
| GET COIN | `0x1E` at `(0x58, 0x88)`, `0x1F` at `(0x88, 0x88)` | `DAT_801DBEE8`, CLUT `0x7D88` |
| TOTAL COIN | `0x20` at `(0x5D, 0x9C)`, `0x1F` at `(0x88, 0x9C)` | the pot, on the prize row's fade, CLUT `0x7D88` |

The total score draws after the frame's drain, the other rows before it. The numbers go through `FUN_801D6A18`.

Port: `engine-minigames::baka_fighter::{BakaTally, tally_drain_step}`; `BakaTally::tick_drawn` returns the sheet's cells, compared draw for draw with the retail routine. `tally_drain_step` delegates to `engine-minigames::other_game_overlay::step_scale` ([shared scaler](#the-tally-drain-scaler-is-shared-with-the-muscle-dome)).

### Score-bonus tables

`FUN_801D2A28` is the per-exchange **score accumulator**. Per resolved hit it adds:

- a combo-step bonus `DAT_801D70C4[combo]`, the combo clamped to `0x13`, into row `DAT_801DBED8`;
- an HP-keyed clear bonus into row `DAT_801DBEDC`: `50000` at full HP `0xC80`, else `DAT_801D711C[hp / 0x140]`.

Both tables are overlay rodata. Their index spaces are what the consumers can produce: 20 `i32` combo rows and 11 `i16` health rows (`0xC80 / 0x140 = 10` is the last reachable). Neither table has a terminator.

The combo input is the running maximum `DAT_801DBEC8`, which the HUD renderer latches once per frame (`if (DAT_801DBEC8 <= DAT_801DC094) DAT_801DBEC8 = DAT_801DC094;`). `DAT_801DC094` is the hits-taken array `&DAT_801DBFEC[slot * 0x2A]` at slot 1 (`0x801DBFEC + 0xA8`), so the score's combo term tracks how long a streak the player is landing. The banner state `0x36` zeroes the maximum on every frame it runs (`0x801D05C0`), so each round is paid on its own best streak. `DAT_801DBF58` is a second running-max latch fed from the same word.

Port: `BakaScoreTables::from_overlay` reads both tables out of a loaded PROT 0976 image; `BakaFight::max_combo` feeds `baka_round_score` when a won round's hold runs out (`0x801D0678`), after the deciding special's last hits have raised the streak. With no tables supplied the port runs no score channel and the tally opens on the coin prize alone - a host model, since retail always has the tables resident. The full-HP bonus is an immediate in the kernel, not a table cell. See `overlay_baka_fighter_801d2a28.txt`. **Confirmed.**

### The pause menu (`0xBF`, `0xC0`)

The duel state's pad edge `0x110` opens `0xBF` (`0x801D0908..0x801D091C`), or the developer menu when `_DAT_8007B868` is up. Triangle is a bit of that edge and is also the button that the round setup's cameo test reads as held. The two do not conflict, because the setup reads it before the duel state starts.

| Arm | Lines through `FUN_80036888` | Cursor `FUN_8002C488(x, 0x68 + cursor * 0x10, 0x4E)` | Frame `FUN_8002C69C` |
|---|---|---|---|
| `0xBF` (`0x801D145C`) | `x = 0x7C`, `y = 0x68 / 0x78 / 0x88`: Continue (`0x801CE9C8`), Quit (`0x801CE9DC`), How to Play (`0x801CE9E4`) | `x = 0x6C` | `(0x6C, 0x68, 0x75, 0x30)` |
| `0xBE` (`0x801D131C`) | `x = 0x80`, `y = 0x68 / 0x78`: Continue, Title (`0x801CE9D4`) | `x = 0x70` | `(0x6C, 0x68, 0x4E, 0x20)` |
| `0xC0` (`0x801D1608`) | the help panel below, `FUN_801D6CBC(0x30, 0x20)` | none | `(0x20, 0x20, 0xF0, 0x8F)` |

No writer of `0xBE` exists, so the two-row menu is unreached. The fight is paused under the menu because the round SM's body tests `DAT_801DBF44 == 0x64` (`0x801D352C`) and the combat tick falls through to the clip selector and the draw off it (`0x801D4098..0x801D40BC`): clips keep playing, but no attack is committed or booked. The epilogue's HUD flag stays clear, so the duel HUD is gone. Row 1 goes to the exit state `0x1F4`, row 2 to `0xC0`, and any face button in `0xC0` returns to `0xBF`.

The help lines hold button icons as `CE nn` escapes, one of them `CE 00`, so a plain C-string read of the pool stops mid-line. Parser `baka_opponents::parse_pause_text`.

Port: `baka_cabinet::pause_panel` lays both menus out and `BakaFight::pause_panel` gates them on the disc text, and without that text the menu does not open. The arm that ran draws them, so the frame that opens the menu still shows the duel, and the frame that closes it still shows the menu. Both play hosts draw the rows, the hand and the frame through `engine-screens::baka_pause_draws`. The minigames page has no menu art: a half-black shade (`baka_strips::baka_pause_shade`) stands in for the frame, and its browser font marks an icon `*`.

### Help panel pointer table

<a id="the-help-panels-pointer-table"></a>

`PTR_..._801D7134` (file `+0x891C`) is eleven words running `0x801CE948` **down** to `0x801CE818`. `0x801CE818` is the overlay base: the words address the image's own head string pool at `+0x00..+0x130`, emitted in reading order over a pool the compiler laid out backwards. The lowest word points at the image's leading NUL, so the panel's eleventh line is a deliberate blank.

`FUN_801D6CBC(x, y)` sets `DAT_80073F20` (the width-table entry of byte `0x04`) to `0xC`, walks the table drawing each line through the glyph renderer `FUN_80036888(str, 0, 0, x - 0x10, y)` with `y` advancing `0xD` per line, and closes with the widget dispatcher `FUN_8002C69C(x - 0x10, y, 0xF0, 0x8F)` - a 240x143 frame. Its one caller is the cabinet SM at `0x801D1638`, the state `0xC0` "How to Play" arm. The body forms `0x801D7134` with a `lui` / `addiu` pair split across an unrelated store, so a backward-only scan from the table finds no reference.

### HUD in the port

`BakaChrome` emits one `ChromeDraw` per call of the retail emitter, carrying the same `(widget, x, y, brightness, size)` tuple, plus whichever announcer line fired (`BakaFight::chrome_frame`). The cabinet emits its own cells the same way (`BakaFight::cabinet_cells`), and its epilogue builds the duel HUD's frame model (`CabinetFrame::hud`).

| Host | Widgets | Fallback |
|---|---|---|
| native play window, browser play page, minigames page | one builder, `engine-screens::minigame_hud::baka_screen_prims`: the duel HUD's packets (`BakaDuelSurface::duel_hud_packets`) at bucket 5 - the bars as untextured gouraud quads carrying the texel-modulated colours (`engine-ui::baka_strips::baka_bar_prim`), the cells as textured quads - then every cabinet cell and `ChromeDraw` through `hud_widget_quad` at bucket 3, all against the duel VRAM, which carries the PROT 1203 pages (`BakaDuelAssets::vram`) | font labels (`chrome_labels`, `choice_sheet_labels`, drawn by `baka_widget_label_draws_for`) on a frame whose HUD art is not resident (`hud_art_resident`) |

Both play hosts also share the font-digit placement (`minigame_hud::baka_digit_placements`), the stand-in for a frame without the HUD art. With the art resident the STAGE strip, the tally sheet and the pot all draw in retail's own digit cells. `check-ui-host-drift.py` pins both calls on both hosts. The minigames page stages the builder's list through `baka_prims_stage` (`crates/web-minigames/src/screen_prims.rs`) and draws it with `site/js/minigame-prims.js`; only the pause menu's text is the browser's own font.

The chrome's announcer line plays through each play host's CD-XA clip path. The minigames page decodes every line the chrome can start (`baka_fighter_chrome::announcer_xa_prestage`, `XA32` / `XA33`) at disc load and plays them through the same XA output (`baka_xa_state_json` reports staged and fired lines).

## Sound

Baka Fighter uses no runtime-bank cue (`>= 0x200`). Every cue is a static descriptor (`DAT_8006F198 + id*8`, see [`sfx-table.md`](../formats/sfx-table.md)). It does not go through the cue dispatcher `FUN_8004FCC8` either. It writes the cue **ring** `_DAT_8007B6D8` directly, and the ring value is the descriptor index the drainer `FUN_80016B6C` looks up. A sweep of every ring write in the overlay finds exactly **four** cue ids:

| Event | Cue | Written by |
|---|---|---|
| hit - an exchange's damage lands | `0x09` | `FUN_801D3B18` (top of the damage kernel) |
| confirm / cursor / cancel | `0x20` / `0x21` / `0x37` | the menu SM (`FUN_801CF388` family) |
| score-tally tick | `0x21` | `FUN_801D239C` |

The round-start READY / FIGHT banner, the KO, a drawn exchange's trade, the round-result banners and the victory flourish fire no cue; the only fight sound effect is the hit. The ring write sits at the top of `FUN_801D3B18` and is a store into slot 0 (`sh v0,-0x4928(v1)` at `0x801D3C7C`), so a draw, which applies damage twice in one frame, stores the same id into the same slot twice and the drainer keys it once: a film of drawn exchanges reads one `0x09` an exchange *(capture)*. Voice lines are separate: they are XA clips through `FUN_8003D53C`.

The overlay has thirteen `FUN_8003D53C` sites. Ten belong to the chrome (the intro card's two `XA33` lines, the all-clear announcer's four, the round banner's `XA32` line, the four result lines). Three sit in the cabinet dispatcher itself, each on its arm's first frame:

| Arm | Line | Site |
|---|---|---|
| `0x38` "FIGHT!" flash | `XA33` channel `1`, span `0x36` | `0x801D04E4..0x801D04F0` (`a1 = s4 = 1`) |
| `0x68` NEXT GAME taken | `XA33` channel `9`, span `0x4E` | `0x801D0DEC..0x801D0DF8`, the frame the latch `DAT_801DBF88` reads `1` |
| `0x97` GAME OVER | `XA33` channel `8`, span `0x4A` | `0x801D125C..0x801D1268` |

Port: `CabinetFrame::xa` carries the cabinet's three (`FIGHT_FLASH_XA`, `NEXT_GAME_XA`, `GAME_OVER_XA`), and `BakaFight` folds it into the chrome frame's one XA slot, which every host already plays; `announcer_xa_prestage` lists them for the page's staged bank.

| Asset | Entry | Loader |
|---|---|---|
| SFX bank (class-2 VAB) | extraction PROT 0869 (raw `0x367`) | `FUN_8001FC00(0x367, 2, ...)` + `FUN_8001E54C(2, ...)` |
| BGM | extraction PROT 1043 (raw `0x415`) | `FUN_8001FC00(0x415, ...)` + `FUN_8001E54C(5, ...)` |

The SFX bank is the same one the battle scene loader `FUN_800520F0` loads (also class 2, swapping to raw `0x36D` when `DAT_8007BD11 == 4`), so it is the shared battle / minigame bank. All four cue descriptors resolve in it (programs `0` and `3`). The BGM is `music_01` sound-test #55 `M112` "Sol disco fever"; the bank map is piecewise, see [`../reference/music-tracks.md`](../reference/music-tracks.md). **Confirmed.**

Port: the rules engine queues the cues itself. `BakaFight::take_cues` drains `BAKA_CUE_HIT` (queued from inside `apply_damage`, where the retail ring write sits), the cabinet's menu blips and the tally ticks. Both play hosts drain it each frame. The minigames page drains it in its per-frame calls (`baka_frame` / `baka_tick`) into the page's live SPU through the director the play hosts run (`minigame_sfx_cue`, opened inside a user gesture and gated on the site-wide `LegaiaSound` toggle), and plays nothing else.

The page resumes its live SPU on every `MgSpu.ready` call and on every tab click, because the browser suspends an audio context that was opened outside a user gesture (the cue load at disc load, a cached disc).

## Developer screens

Retail contains three developer screens that cannot be reached: the developer menu (`0xC8`), the keyframe editor (`0x190` / `0x191`) and the action-table dump.

The editor states are written in exactly one place, the developer menu arm (`0x801D19DC`, state `0xC8`). The cabinet enters `0xC8` only when `_DAT_8007B868` is non-zero (`0x801D08E8`, the pause-menu edge; otherwise state `0xBF`). A disc-wide `find-gp-relative-refs.py --va 0x8007b868 --prot` sweep finds two stores to that word in any image: the boot store of `FUN_8002B92C`'s result (`0x80015F18`), whose whole body is `jr ra; move v0, zero`, and a bit-clear (`0x8001E008`). The word boots to zero and is only ever cleared. The ports have `REPLACED-BY:` tags that record this.

### Developer menu

<a id="the-developer-menu"></a>

State `0xC8` (`0x801D1648..0x801D19E4`) is five rows on Up / Down, each move cueing `0x21`. Left / Right edit two words: row `2` the debug-mode word `DAT_801DBF94` (non-zero enables the cabinet's debug traces, `2` the opponent's mirror mode), row `3` a stage pick `DAT_801DBF60`, which every pause-menu edge seeds from the stage counter (`0x801D08F4`, whichever menu then opens). The cursor, the stage pick and the mode word are wrapped unsigned every frame (`% 5`, `% 14`, `% 3`).

Circle confirms the row; Cross resumes from any row, by writing the Circle bit into the shared edge word `_DAT_8007B874` and putting the cursor on row `0` (`0x801D192C..0x801D1940`). Row `0` resumes the duel, or, when the stage pick differs from the stage, stores it as the stage and runs the next-rung reload (`0x6E`, match phase `1`). Row `1` reboots the cabinet (state `0`, match phase `0`); row `4` opens the keyframe editor. A confirm raises no cue.

State `0` zeroes the all-clear flag, the scene suppress and the shake (`0x801CF694..0x801CF6D0`) and leaves the high score and the blink phase alone, so a reboot keeps both until the player select zeroes the score. Port: `BakaCabinet`'s state `0xC8`; the cabinet differential raises the gate in one session in four and drives the menu, the reboot and both editor states.

### Developer keyframe editor

<a id="the-developer-keyframe-editor"></a>

`FUN_801D4FC8` is the in-game **action-table editor**. It is linked: its address is the callback of prototype record `0x801D766C` ([Actor prototypes](#actor-prototypes)), so the ordinary actor path could spawn it. Only its states are never entered. Compare `FUN_801D5C2C` in [`minigame-fishing.md`](minigame-fishing.md#scene-geometry-helpers), which has no reference of any form.

Its gate is the cabinet state read as an unsigned window - `DAT_801DBF44 - 400 < 100`, the `400..=499` band. Outside it the tick retires both the editor actor and the fighter actor and returns. Inside it:

- draws the action / frame cursors and their labels (`func_0x8002b98c` / `func_0x8002b984` / `func_0x80017d98`);
- on a change of the selected action, reloads the record's speed `+0x04` and power `+0x18` into the edit fields;
- calls `FUN_801D6E5C` to find the keyframe the frame cursor sits on, and on a cursor move installs or removes that keyframe through `FUN_801D57BC` / `FUN_801D58E0` depending on the edit-mode flag;
- writes the edited values back into the action record - speed `+0x04`, power `+0x18`, and, for a selected keyframe with the write flag set, the strike offset `+0x20` / `+0x22` / `+0x24`;
- wraps the action cursor at `0x11` (the 17 tables) and the frame cursor at `record[+2] - 1`;
- spawns a marker effect at the edited keyframe's position and re-poses the fighter by writing `actor + 0x5C` and re-entering the actor dispatcher.

So `FUN_801D6E5C` has two callers: this editor and the combat tick. Only the second can
run in the released game.

**Slot helpers.** `FUN_801D57BC` ("add frame") rounds the incoming key toward zero by `>> 4`, scans the fighter's live slots (count at `+0x1C`, key at slot `+0x26`, `8` stride) for a match, rewrites that slot or appends a new one, zeroes the slot's three accumulators either way, and refuses once the block already holds 8 slots. It always returns `-1`. `FUN_801D58E0` is "delete frame".

**Action-table dump.** `FUN_801D553C` writes a human-readable dump of the whole action table to a debug file (`ot5stat.txt`, "ot5" = `other5`), looping the `0x11` tables of 9 actions. It is reached from cabinet state `0x191` on the L1 edge. Per action it prints the record's eight leading words and the four halfwords of each live sub-keyframe. Port: `baka_cabinet::action_table_dump`, which prints the same numbers line for line under its own labels; the retail kernel differential holds it to the routine's buffer.

## RAM state

All addresses are overlay-resident globals. The fighter cluster sits around `0x801DBF00` and `0x801DC040`. Per-fighter arrays are strided `0x2A` words (`* 0x2a` in C) = `0xA8` bytes by slot (0 = player, 1 = opponent).

**Cabinet and match**

| Global | Role |
|---|---|
| `DAT_801DBF44` | **cabinet state** - the 37-way `FUN_801CF388` switch; `100` is the one value a live round runs in |
| `DAT_801DBF78` | match phase (0 teardown / 1 paused / 2 active) |
| `DAT_801DC10C` | stage counter (seeded `2`, wraps at `0xE`) |
| `DAT_801DBF06` | secret-opponent override (`0` none / `1` / `2`), armed by the high-score gate |
| `DAT_801DBEB8` | latched to `2` when override `2` is consumed |
| `DAT_801DBF70` / `DAT_801DBF74` | player-select cursor (slot 0's roster id) / second lineup focus id |
| `DAT_801DBED0` | round-win **target = 2**; also the drawn pip count |
| `DAT_801DBF20` | perfect-round count (stepped by the PERFECT!! arm; no reader in the overlay) |
| `DAT_801DBF8C` | round index the round banner announces; zeroed per rung, stepped at each round setup, clamped to `9` |
| `DAT_801DBF84` | round-end banner sub-state |
| `DAT_801DBF88` | round-over hold timer in `0x64` (runs to `0xB5`); the choice sheet draws only while it is zero |
| `DAT_801DBF24` | player-untouched flag (PERFECT) |
| `DAT_801DBF28` | shutout tally (matches won without dropping a round) |
| `DAT_801DC110` | displayed stage counter (the HUD draws it `+ 1`); `0xE` picks the final-stage all-clear line |
| `DAT_801DC128` | the cabinet's scene clock: attract blink phase, round banner clock (zeroed by the round setup), the FIGHT flash's first-frame test |
| `DAT_801DBE94` | title-card clock |
| `DAT_801DC134` / `DAT_801DC138` | all-clear announcer state / timer |
| `DAT_801DBEB4` | the all-clear's second fade (announcer gate `0x11`) |
| `DAT_801DBEC0` | screen-shake amplitude the epilogue decays toward zero |
| `DAT_801DBED4` | suppresses both epilogue draw passes; raised by the tally's secret branch, it stands through `0x6D`, the next install and the banners until the spin arm `0x35` drops it |
| `_DAT_8007B868` | non-zero routes the in-duel menu to the developer menu; retail boots it to zero and never sets it |
| `DAT_801DBF94` | debug-verbosity / mode global (enables the `func_0x8001a068` traces; `== 2` = mirror input mode) |

**Fight**

| Global | Role |
|---|---|
| `DAT_801DBFA0` / `DAT_801DBFA4` | player / opponent actor pointers |
| `&DAT_801DBFAC[slot]` | per-fighter actor-pointer table |
| `&DAT_801DBFBC[slot*0xa8]` | per-fighter block; the rows below are its fields, listed by slot-0 address (slot 1 is `+0xA8`) |
| `+0x08` `DAT_801DBFC4` | HP |
| `+0x0C` `DAT_801DBFC8` | strike state (0 armed / 1 landed / 2 consumed) |
| `+0x10` | action-record index (= attack type) of the committed clip |
| `+0x24` `DAT_801DBFE0` | chosen attack type this exchange (0..4); `DAT_801DC088` is the opponent's |
| `+0x28` `DAT_801DBFE4` | facing flag; `DAT_801DC08C` is the opponent's |
| `+0x2C` `DAT_801DBFE8` | the resolver's "already committed" short-circuit; the same word the round SM and the idle reset read as the finisher / knockdown latch. `DAT_801DC090` is the opponent's |
| `+0x30` `DAT_801DBFEC` | consecutive-hits-taken counter; `DAT_801DC094` is the opponent's |
| `+0x34` `DAT_801DBFF0` | round-win count; `DAT_801DC098` is the opponent's |
| `+0x38` `DAT_801DBFF4` | accumulator the impact spawn zeroes |
| `+0x88` `DAT_801DC044` | CPU pattern cursor |
| `+0x8C` `DAT_801DC048` | held-type timer: frames since the chosen type (`1..=3`) was committed; the HUD's lit attack icon flashes off it |
| `+0x90` | clip cursor before the last step |
| `+0x94` `DAT_801DC050` | roster id (indexes the pattern table) |
| `+0x98` `DAT_801DC054` | sub-keyframe last landed |
| `+0xA0` `DAT_801DC05C` | critical-pending flag (set by `FUN_801D6660`) |
| `+0xA4` `DAT_801DC060` | stat pointer -> the fighter's roster record |
| `DAT_801DC124` | queued / last player input the mirror remap reads |
| `DAT_801DBEA0` / `DAT_801DBEA4` | the rumble levels the damage arms store |
| `DAT_801DBEC0` | the push the camera focus has still to follow |
| `DAT_801DBF50` | special-in-progress latch |
| `DAT_801DBF54` | vestigial settle timer (always `0`) |
| `_DAT_801DBFD0` | party clip base (`DAT_801DBF70 * 9`) |

**Score and tables**

| Global | Role |
|---|---|
| `DAT_801DBEE4` | running high score |
| `DAT_801DBEE0` / `DAT_801DBED8` / `DAT_801DBEDC` / `DAT_801DBEE8` | tally counters (three score rows, coin prize) |
| `DAT_801DBEC8` / `DAT_801DBF58` | running-max combo latches, fed from `DAT_801DC094` |
| `DAT_801DBF00` | tally fast-forward latch |
| `PTR_DAT_801DB8B8[char]` | per-character action-table base |
| `0x801D769C` / `DAT_801D76BC` / `DAT_801D76E8` | roster table base / its `+0x20` view / its `+0x4C` pattern field |
| `DAT_801D7160` | HUD widget descriptor table (51 records, `0x14` stride) |
| `DAT_801D71CC` | widget 5's `u` field, patched to `stage * 0x18` |
| `DAT_801DBC34` | VITAL bar-frame cell table (3 cells per side) |
| `DAT_801D70C4` / `DAT_801D711C` | combo / HP score-bonus tables |
| `DAT_801DBE84` | cameo blit-rect table (2 records) |
| `DAT_801DBE98` | emitter mirror latch |
| `_DAT_801DBEBC` | emitter OT bucket link |
| `_DAT_8007B8C2` | streaming-mode flag; `0` = dev LZS `other5`, non-zero (retail) = raw PROT load |
| `_DAT_8007BA2C` | actor-draw hook (set to `FUN_801D67F0`) |

## Key functions

| Address | Role |
|---|---|
| `FUN_801CF00C` | overlay init: loads the battle pack, stage pack, SFX bank + BGM; installs both fighter meshes; seeds stage counter and round target |
| `FUN_801CF388` | **cabinet state machine** (port `baka_cabinet::BakaCabinet`) |
| `FUN_801D4C50` | per-fighter mesh installer (`data_field` or PROT `idx + 0x4B6`) |
| `FUN_801D3468` | **round / match state machine** |
| `FUN_801D3A14` | exchange resolver |
| `FUN_801D3B18` | damage kernel |
| `FUN_801D6660` | critical roll |
| `FUN_801D3F44` | per-fighter combat tick (input / CPU pick -> type, clip sequencing, strike clock) |
| `FUN_801D487C` | CPU move picker |
| `FUN_801D0FE4` | match-over check; seeds round-start clips; loads the rung prize. An entry inside the cabinet SM's body (its dump repeats the cabinet's disassembly) |
| `FUN_801D0748` | stage advance + wrap; likewise an address inside the cabinet SM's extent |
| `FUN_801D2AFC` | HUD renderer (port `baka_cabinet::hud_frame`, `duel_hud_packets`) |
| `FUN_801D239C` | score tally |
| `FUN_801D2A28` | per-exchange score accumulator |
| `FUN_801D6710` | tally drain step |
| `FUN_801D21FC` | all-clear announcer (cabinet states `0xFA..0xFE`) |
| `FUN_801D5C7C` | round banner fly-in / hold / fly-out |
| `FUN_801D59D4` | title card animator |
| `FUN_801D4DF8` | impact effect pair spawn |
| `FUN_801D49E8` | special afterimage |
| `FUN_801D6310` | round-start cameo animator |
| `FUN_801D65F8` | cameo VRAM cell blit |
| `FUN_801D6E5C` | action-table keyframe lookup by frame range |
| `FUN_801D67F0` | banner sprite-actor draw callback (`_DAT_8007BA2C`) |
| `FUN_801D5ED0` | textured-quad emitter over the widget table |
| `FUN_801D6E04` | screen-centre banner / effect spawn |
| `FUN_801D69A8` | stage-digit helper: patches widget 5's `u`, then draws widget 5 |
| `FUN_801D69E4` / `FUN_801D6A18` | 8 px single digit / right-aligned decimal number |
| `FUN_801D6F44` | "GET COIN" coin-strip drawer |
| `FUN_801D6CBC` | "How to Play" text drawer |
| `FUN_801D3390` | player-select lineup tick |
| `FUN_801CEB84` | arena floor grid emitter |
| `FUN_801D6D60` | placed stage-model draw (the walls) |
| `FUN_801D6BB8` | ground disc at a world point: the fighters' drop shadows and the pool of light |
| `FUN_801D6910` / `FUN_801D693C` / `FUN_801D6968` / `FUN_801D6994` | setters of the camera-glide record at `0x80070764`: angles, eye trio, focus, `H` |
| `FUN_801D6480` | [the gradient wipe](#the-gradient-wipe)'s quad: `POLY_G4`, code `0x3A`, through `FUN_8003D2C4` |
| `FUN_801D6770` | flat quad emitter (code `0x28`), through `FUN_8003D2C4` |
| `FUN_801D657C` | [the cabinet's fade spawner](#the-cabinets-fades-and-black-bands): unpacks two RGBs into a template for `FUN_80024E80` |
| `FUN_801D6F18` | the [all-clear fighter](#the-all-clear-fighter)'s tick (`actor +0x10 \|= 0x200000`, then the clip selector `FUN_800204F8`) |
| `FUN_801D6300` | do-nothing stub (`jr ra`); a disabled hook the SM family still calls |
| `FUN_801D4FC8` | developer keyframe editor tick |
| `FUN_801D57BC` / `FUN_801D58E0` | editor "add frame" / "delete frame" |
| `FUN_801D553C` | developer action-table dump (`ot5stat.txt`) |

## Shared code outside this overlay

### Tally drain step shared with the Muscle Dome

<a id="the-tally-drain-scaler-is-shared-with-the-muscle-dome"></a>

`FUN_801D14B0` (PROT 0977, the contest hub) and `FUN_801D6710` (this overlay) are the same routine linked into two overlays. Over the 96-byte body, 22 of the 24 words are byte-identical. The two that differ are the `lui` / `lw` pair that loads the bypass flag: `lui v0,0x801d` + `lw v0,0x1ab4(v0)` = `DAT_801D1AB4` in the hub image against `lui v0,0x801e` + `lw v0,-0x4100(v0)` = `DAT_801DBF00` here - one relocation across two instructions.

The three internal branches are PC-relative, so their encoded words match. There is no `jal` in the body. Each flag lives in its own image's `.bss` (hub file `+0x329C` of `0x32D0` own content; this image's at file `+0xD6E8`). The word before the entry and the word after the `jr ra` delay slot differ between the two images.

A third copy of those 96 bytes sits at `0x801D6710` in `overlay_dance_0980.bin`, with `jal` sites at the same file offsets in `overlay_field_battle_intro_0979.bin`. Neither is a link site: both images' own content stops below them (PROT 0980 at file `0x787C`, PROT 0979 at `0x3C68`, donor PROT 0976 in both cases), so the bytes are [inherited tail](../tooling/disc-coverage.md). The dance copy even reads `DAT_801DBF00`, an address past the end of the dance image.

The port keeps one implementation (`engine-minigames::other_game_overlay::step_scale`). Another routine with two link sites, `sin_4096`, is recorded in the [live-audit triage](../tooling/live-audit-triage.md).

<a id="shared-overlay-helpers-out-of-scope"></a>
<a id="the-0x801f-band-belongs-to-the-field-overlay"></a>
### Field-overlay code in the `0x801F` band

<a id="the-0x801f-band-is-field-overlay-code"></a>

The statically extracted Baka Fighter overlay stops at `0x801DC818` and cannot hold any `0x801F....` address. Dumps named `overlay_baka_fighter_801f....txt` are a [dump-corpus artifact](../tooling/dump-corpus-integrity.md): the Ghidra programs are RAM-derived captures in which those addresses belong to resident **field-overlay** code (PROT 0897, base `0x801CE818`). The same byte-identical dumps exist under the dance / fishing / slot-machine / debug-menu names.

- `FUN_801F6D48`, `FUN_801F159C`, `FUN_801F0ADC` and `FUN_801F20B0` byte-match the field overlay at the same VA (classifier image `field(897)`). The `0x801F1138`-`0x801F2200` cluster is instruction-for-instruction the field overlay's, and the field overlay's own two tables name these routines.
- The minigame-named dumps of `FUN_801F0ADC` are truncated at 46 instructions;
  `overlay_0897_801f0adc.txt` carries the whole discontiguous 264-instruction body.
- `field_subsystem_enter.rs` diagnoses the same artifact at `FUN_801F1278`.

`FUN_801F159C` is the family's dispatcher: the resume / close half of the field VM's op-`0x49` submode, whose enter half is `FUN_801F1278` ([`script-vm/overlay-0897.md`](script-vm/overlay-0897.md#the-op-0x49-party-cursor-submode-fun_801f1278--fun_801f159c)). The family is ported as `engine-field::submode_hub_actors`, hosted by `engine-core::field_submode_screen`.

<a id="the-two-tables"></a>
**Handler table.** `PTR_FUN_801F33B4` is the 52-slot table the dispatcher indexes by the actor's `+0x50` word:

| Slot | Handler | Role |
|---|---|---|
| `0x00`, `0x14`-`0x18` | `FUN_801F2134` | close tick - the initial slot of a new driver actor |
| `0x13` | `FUN_801F1D90` | deactivate with a chosen re-arm state |
| `0x1A` | `FUN_801F20B0` | draw tick - the hand-back re-arm target |
| `0x25` | `FUN_801F0ADC` | casino coin counter |
| `0x27` | `FUN_801F1138` | Genesis Tree notice ([`script-vm/overlay-0897.md`](script-vm/overlay-0897.md#sub-op-8-the-genesis-tree-notice)) |
| `0x28` | `FUN_801F1FDC` | prompt |
| `0x32` | `FUN_801F1E48` | Incense wear-off notice ([`script-vm.md`](script-vm.md)) |

**Panel-window record table.** `0x801F2B98` holds 17 records of `0x1C` bytes: `[u32 0][u32 kind][3 geometry words][u32 0x0c][u32 painter]`. The base and stride are the installer's own arithmetic: `FUN_801E9B3C` forms `0x801F2B98` (`addiu s4,v0,0x2b98` at `0x801E9B70`) and indexes it by the descriptor entry's window halfword times `0x1C` (`0x801E9B78..0x801E9B8C`). Painters are not handler slots: a state machine installs a panel descriptor through `FUN_801E9B3C`, and the descriptor names the window whose `+0x18` callback draws it.

| Records | Kind | Painter |
|---|---|---|
| `0`..`3` | `0x2A` | none |
| `5` / `6` / `7` | `3` | `FUN_801F1950` / `FUN_801F1A1C` / `FUN_801F16C0` |
| `11` / `12` | `3` | `FUN_801F1890` / `FUN_801F17D8` |
| `13` / `14` | `3` | name-entry renderer `FUN_801E6B34` / `FUN_801E6984` |
| `15` / `16` | `3` | `FUN_801F1AB0` / `FUN_801F1B64` |

Not `0x801F2C0C` with the painter at `+0x14`: the records are periodic, so that frame lands on every painter but starts four records late. Port indices: `engine-field::submode_hub_actors::window`.

Every handler has the same structure. It reads its sub-state `+0x54`, installs its panel, and - where it takes input - hands the actor back on a confirm: write `-1` into the cursor context's `+0x2E`, stash `+0x50` into its `+0x40`, then re-arm `+0x50` to `0x1A` and `+0x54` to `0`. Most confirm tests are `_DAT_8007BB80 == 0 && (pad_edge & (_DAT_800846D0 | _DAT_800846D4)) != 0`; the coin counter tests the two masks separately.

### The casino coin counter (`FUN_801F0ADC`)

Handler slot `0x25`. Its head runs every frame whatever the sub-state: divide party gold `0x8008459C` by `100` (the `0x51EB851F` reciprocal multiply plus the sign fixup, truncating toward zero), publish that to `0x8007BB90`, and clamp it so the casino coin bank `0x800845A4` cannot pass `9,999,999`. `+0x54` then tail-jumps a five-slot sub-table at `0x801CF734` whose arms share the frame, so the dumped body is discontiguous.

| `+0x54` | Arm |
|---|---|
| `0` | zero the eight digit cells + both cursors, install panel `0x801F3340`, advance |
| `1` | digit entry |
| `2` | Yes / No confirm through `FUN_801E9DC8(&_DAT_8007BB98, 2, 1)` |
| `3` | the commit |
| `4` | count `_DAT_8007B458` down by `DAT_1F800393`, then hand back |

The entry field is eight signed byte cells at `DAT_801F35F0`, **least significant first**, so the amount is `sum(cell[i] * 10^i)`. The cursor `_DAT_8007BB9C` wraps over six of them - the top two are only ever written by the clamp - and counts right to left, so the right-edge bit `0x2000` walks the index **down**. Up / down (`0x1000` / `0x4000`) edit the selected cell with `0..=9` wrap. Every edit is followed by an affordability pass that rewrites the whole field to `min(gold / 100, ceiling)` when the typed amount is out of reach.

The commit at `0x801F1080`-`0x801F109C` has two different destinations:

```text
coin_bank(0x800845a4) += n          ; the credit is COINS
gold(0x8008459c)      -= n * 100    ; the debit is GOLD
```

Port `engine-field::submode_hub_actors::coin_exchange`, whose `HubAction::BuyCoins` carries the two deltas separately.

### Other `0x801F` helpers

| Address | Role |
|---|---|
| `FUN_801F1138` | the [Genesis Tree notice](script-vm/overlay-0897.md#sub-op-8-the-genesis-tree-notice)'s tick (2-state): counts its Ra-Seru rows from `_DAT_8007B450`, sizes the panel, waits a face button, then plays confirm cue `0x20` and re-arms |
| `FUN_801F16C0` | stacked per-entry label list over the `DAT_80084594` entries; publishes each code to `DAT_8007B469` first, draws only codes below `3`, restores `y` |
| `FUN_801F17D8` | header string + a row of per-row sprite cells keyed by the grid actor's `+0x54` bytes (`_DAT_8007BB88` rows) |
| `FUN_801F1890` | three-line panel draw + a cursor sprite positioned by `_DAT_8007BB98` |
| `FUN_801F1950` | two-option panel with the selected row (`_DAT_8007BB88`) highlighted by a cursor sprite |
| `FUN_801F1A1C` | count-gated single label (`DAT_80084594 < 2` picks the alternate string) + cursor sprite |
| `FUN_801F1AB0` | two-line panel + cursor (`_DAT_8007BB88 * 0x10`), then fires effect `FUN_80024EE4(3)` |
| `FUN_801F1B64` | single label + cursor sprite (offset by actor `+0xE`) |
| `FUN_801F1C88` / `FUN_801F1CB0` / `FUN_801F1D20` | thin wrappers over `FUN_801ECA08(actor, lo, hi, mode)` for frame bands `0..7` / `8..0x10` / `0x11..0x17` (modes `0` / `1` / `2`) |
| `FUN_801F1CD8` / `FUN_801F1D48` | actor deactivate / reset: draw, stash `+0x50` into `DAT_801C6EA4`, zero `+0x50` / `+0x54` (identical bodies) |
| `FUN_801F1D90` | actor deactivate with the re-arm state (`+0x50 = 0x2C` vs `2`) chosen from hub-progress flags |
| `FUN_801F1E48` | Incense wear-off notice (3 states): show window record 16, wait for confirm / cancel (cue `0x20`, hide), clear `_DAT_8007B450` and hand back ([`field-menu.md`](field-menu.md)) |
| `FUN_801F1FDC` | prompt SM (2 states): entry sting `FUN_80035B50(0x26)` + draw, then wait-confirm + deactivate |
| `FUN_801F2134` | draw tick that clears the grid actor's `+0x3E` when `_DAT_8007BB80 == 0` |
| `FUN_801F69EC` | shared 3D tile-grid GTE rasterizer: per visible tile (attr bit `0x1000`) of the scene map (`_DAT_1F8003EC + 0x8000`) runs RTPT + depth-cue and links a textured `POLY_GT` into the OT `_DAT_1F8003A0` |

`0x801F90DC` does not belong to the hub. Every dump at that address is `dump-extent-attribution.csv` class `misbased`: the bytes are the menu overlay's (PROT 0899) shared item-info panel `FUN_801D0F1C` printed `0x281C0` high. The first sixty-three instructions match `overlay_menu_801d0f1c.txt` operand for operand (the one branch among them differs by exactly that delta), and the Baka print holds zeros from there on. `engine-ui`'s pause lists port the panel.

What the panel reads: `DAT_801E46B0` is an **item id**, and the two strings it draws are the static `SCUS_942.54` item table's record fields. The routine bases at `0x80074368` with a `0x0C` stride and reads words `1` and `2`, which is `0x8007436C + id * 0x0C` - the item-name pointer of [`item-table.md`](../formats/item-table.md) - and the record's next word.

The id `0xFE` is the **Point Card**: it adds a fixed caption and prints the eight-digit total at `_DAT_800845B4`, the Point Card counter of [`memory-map.md`](../reference/memory-map.md), the same counter the shop's buy commit credits behind a `FUN_80042F4C(0xfe)` inventory-has gate ([`shop.md`](shop.md)). Party gold `_DAT_8008459C` and the coin bank `_DAT_800845A4` are not read there.

## Engine port

The port is from-scratch Rust. The rules crates carry no world, scene or renderer; the 3D surface loads through a `read_prot` closure.

| Retail | Port |
|---|---|
| exchange resolver `FUN_801D3A14` | `baka_fighter::BakaFight::resolve` |
| damage kernel `FUN_801D3B18` | `baka_fighter::apply_damage` (HP-tiered ATK / DEF, combo bonus, crit override, the special's keyframe-gated round win) |
| critical roll `FUN_801D6660` | `baka_fighter` (comeback-crit roll) |
| CPU picker `FUN_801D487C` | `BakaFight::ai_pick` (BIOS-rand stream) |
| strike clock, display clip | `baka_fighter::StrikeClock`, `baka_duel::FighterMotion` |
| score tally `FUN_801D239C` | `baka_fighter::BakaTally` |
| cabinet SM `FUN_801CF388` | `baka_cabinet::BakaCabinet` |
| chrome timelines, banners, afterimage, cameo | `baka_fighter_chrome::BakaChrome` and its kernels |
| impact parts | `baka_impact_fx` |
| camera, walls, floor, fighters | `baka_duel::DuelCamera`, `engine-minigame-scenes::baka_duel_scene` |
| roster, action tables, widget table, packs | `legaia_minigame_formats::baka_opponents` |

**Structure.** In retail the cabinet SM runs each frame and calls the fight resolution. The port's `BakaFight` owns one `BakaCabinet` and one `BakaChrome` and steps both once per tick. The cabinet state during a duel is `0x64`, as in retail, so everything around the duel follows retail as well: the round count, the win / lose exits, the score-gated secret rung, the stage advance and wrap, the shutout bonus and the pot.

**Per frame.** `BakaFight::frame(edge, held, pot)` runs the front end, the duel's throw, the result tally, the choice sheet and the next rung off the packed pad words. It returns what the host has to do with its winnings accumulator: add the tally's drain, clear it on a forfeit, and leave on the exit state. The player's commit reads the face buttons the way the slot-0 branch does - Square / Circle / Cross = types 1 / 2 / 3, tested in that order with the last edge winning. `BakaFight` commits the special for the fighter who has just brought the other to 0 HP, and its last strike credits the round. A fight built without strike data has no finisher clip and ends the round at the knockout.

<a id="the-ladder-in-the-port"></a>
**Ladder and pot.** The ladder lives inside one mode-24 visit. `World::tick_baka_fighter` hands the packed pad edge to the cabinet (`BakaFight::set_cabinet_pad`); the cabinet walks the tally into `0x68`; NEXT GAME passes through `0x6E` into the install state `0x1E`, and the fight loads the next opponent's roster record (`BakaFight::install_rung`, off the tables `BakaFight::from_tables` keeps). The first opponent is roster `5` (`baka_fighter::first_rung_roster`).

The cabinet takes the live accumulator from the host (`BakaCabinet::set_pot`) and never adds the prize itself. PAY OUT and the all-clear reach `0x1F4`; the World leaves on the exit fade's end (`BakaCabinet::exit_done`). A loss's first "GAME OVER" frame zeroes the accumulator.

**Payout.** A player match win installs `BakaTally`, which the world's tick runs frame by frame, adding each drained step into the mode-24 winnings accumulator as retail adds it into `_DAT_80084440`. Leaving the duel before the tally finishes banks the remainder. The exit runs the mode-24 return warp (`World::minigame_return_warp`, `FUN_80026018`), which pays the accumulator into the coin bank `_DAT_800845A4`, restores the backed-up scene name and latches the field mode.

**Hosts.**

| Host | Entry | Notes |
|---|---|---|
| native play window | the casino door warp, or the `Ctrl+B` chord (same mode-24 warp; `Ctrl+B` again aborts with no coins) | `SceneMode::BakaFighter`; `engine-shell` `window/minigames.rs` |
| browser play page | the casino door warp | `crates/web-play/src/play_minigame_arena.rs`, `site/js/play-minigames.js` |
| minigames page | `baka_start_cabinet`, stepped with `baka_frame` | `crates/web-minigames/src/baka_session.rs` + `baka_presentation.rs`, `site/js/minigame-baka.js`; keeps the winnings accumulator the play hosts keep on the world, and no ladder of its own |

The minigames page hands the duel its held Triangle (`baka_set_held_pad`) for the cameo and keeps ticking past the deciding exchange so the cabinet's tally, the result close-up and the pinned win flourish draw.

**The rules.** They run `FUN_801D3F44` and `FUN_801D3468` in the pool walk's order; `crates/retail-exec/tests/baka_fight.rs` holds them to the bytes frame by frame through whole rounds. A fight built from bare configs has no clips or strikes and keeps a simplified pace of its own.

**Known differences from retail.**

- The VITAL bars draw untextured with the system texel's grey folded into their colours; the duel VRAM does not carry texpage `0x1F`.
- The keyframe editor's tick `FUN_801D4FC8` is ported as a kernel (`baka_fighter_chrome::editor_tick`, with its slot helpers `anim_slot_install` / `anim_slot_delete`), as are the developer menu and the action-table dump; no shipped path reaches the editor.

**Tests.** World-level oracles in `crates/engine-core/tests/`: `baka_tally_world.rs` (disc-free: the tally, the accumulator and the return warp), `baka_front_end_world.rs`, `baka_ladder_world.rs`, and the disc-gated `baka_minigame_real.rs` (counter-play through the world tick beats a real ladder opponent and banks the parsed prize), `baka_duel_scene_real.rs`, `baka_impact_fx_real.rs`.

`crates/engine-shell/tests/baka_seat_duel_hud.rs` seats the player at a `koin1` cabinet, plays into the duel band and asserts the shared builder emits the bars and the renderer's cells against the disc's art. Format and export oracles: `crates/minigame-formats/tests/baka_opponents_real.rs`, `crates/minigame-formats/tests/baka_presentation_real.rs`, and `crates/web-minigames/tests/baka_presentation_wasm_api.rs` (`a_cabinet_run_banks_the_rung_prize_on_pay_out`).

## Case notes

### Frame cost recordings

A PCSX-Redux film of two rounds records the frame-cost ring and the drive word `0x8007BC20` beside the cabinet state *(capture)*. Ring entries are in hblanks.

| Stretch | Drive | Ring entry | Step |
|---|---|---:|---:|
| Duel, settled | idle | `165..170` | `1` |
| Round banner's line (`0x48`) over the spin `0x35` | streaming | `435..500` | `2` |
| The same over `0x36` | streaming | `526..540` | `3` |
| FIGHT flash's line (`0x36`) over `0x38` and the duel's first second | streaming | `526..546` | `3` |
| The finishing special after the KO | idle | `324..347`, then `234`, then `155` | `2` |
| The KO's result line (`0x45`) over the special | streaming | the clamp `0x2BC` | `4`, frames of `5` vsyncs |
| NEXT GAME's line (`0x4E`) over the sheet | streaming | `437..456` | `2` |
| The live player select | idle | `278..282` | `2` |

The drive word reads `1` through the line's seek and `2` while it streams; a frame goes loaded about `3.3` vsyncs after the cue, and the polls run `17..20` vsyncs past the line's `dur` from it, PCSX-Redux deferring a sector while a command's interrupt is pending. Over the film's frames a loaded entry is `3.2` times the work the same state stores with the drive idle.

A frame's cost belongs to the state it opened in, because the ring entry measures the work of the arm that ran, even if that arm stores the next state. With the ring and the drive word filmed beside the state, the first frame showing banner state `0x36` costs `441..493` under the line (`0x35`'s price, below the step-3 line `0x1FF`), so it runs two vsyncs where the frames after it run three; the frame that shows the round setup `0x32` costs the install's `301` on a first round and a duel frame's `157` on a second, whose banner states then run a vsync each *(capture)*.

Taking the cost from the state a frame stores instead changes each step one frame too early: banner state `0x36` then runs `63` vsyncs for retail's `65`, and a second round's `0x32..0x34` two vsyncs each for retail's one. With the cost of the opening state, the film's first fight reaches the duel on retail's vsync, state for state.

Held against the [Baka Fighter film](../tooling/minigame-film.md#the-baka-fighter-film) (START, then Cross every `20` vsyncs), every state of the first fight but the duel runs retail's vsyncs, and the duel from its KO to the round's end runs `258` for retail's `255`. The remaining difference comes from one Cross press: the press made at vsync `340`, as the duel opens under the FIGHT line's polls, never reaches retail's held word `_DAT_8007B850` (it reads `0` from vsync `336` through `360`), so retail's first exchange is the next press's and the port's is this one, `20` vsyncs sooner, and each round ends that much early *(capture)*.

Two PCSX-Redux recordings of the same state and pad open the duel two vsyncs apart, so the edge is marginal on retail's side too. A later rung's heavier fighter costs more a frame (`181` for the first rung's `165`, an install frame of `424` for `301`), which the port does not price: its banner state `0x36` runs two vsyncs long there.

### Floor comparison

Paired with `minigame_baka_fighter_retail_fight` (the host pair's `baka` scene at tick `331` holds the same pose), the floor rows of both hosts sit a mean `8.6` off retail's frame, and the hosts within `0.2` of each other. The shadow ranges are collapsed in every front-end state (`pose_front_end`); posed nowhere, they sat at the origin under the title card and the lineup (`baka_duel_scene_real.rs`, `the_drop_shadows_draw_in_the_duel_and_never_in_the_front_end`).

## See also

**Reference** -
[Battle character mesh](../formats/character-mesh.md) ·
[Battle scene loader](battle.md) ·
[Tile-board grid](tile-board.md) ·
[Move VM](move-vm.md) ·
[Actor VM](actor-vm.md)
