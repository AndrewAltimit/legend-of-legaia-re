# Battle HUD: action-phase records

Part of [the battle HUD and screen chrome](../battle-hud.md): which HUD elements appear while an action plays, when they open and close, and where the HP / MP figures come from. A **record** is an entry of the placement table, a **pass** is one battle frame, and a **glide** is the sixteen-vsync slide between a record's seats A and B.

## Action-phase openers

The action SM raises the bar from three places:

| Opener | Address | Raises |
|---|---|---|
| `0x0C` seed | `0x801E2F24` | the bar for the acting actor's target byte `+0x1DD` when it is a party slot; mode `0`, so it rises from `y = 234` to `192` beside the plaque's descent |
| Item pre-arm `0x3C` | `0x801E3DA0` | the bar for the acting member |
| item band `0x3E` | `0x801E401C` | the bar for a member target, or all three panels for a party-wide one (`t2 == 8`) |

A party member's attack on a monster shows no readout at all, and a monster's cast on a member shows that member's bar (`nivora_duel_mid_blazing_slash` holds bar and plaque at ten of sixteen).

The openers test the target byte once, so a group cast raises no bar even after the band rewrites its `8` / `9` to a slot (`sb t2,0x1dd(s3)` at `0x801E42D0` / `0x801E431C`). `evolved_0x91_midcast`, Holy Eyes from a lone Vahn, holds `0` mid-cast and its handle list carries no bar. The port draws the bar only after an opener ran this action (`BattleState::readout_bar_glide`).

A counterattack keeps the elements of the action it interrupts. The strike loop's swap gives the monster's action to the counterer without running a seed, so the bar the monster's seed opened for its party target (the counterer) stays up and the plate goes on showing the monster's name to the end of the action. The combo cluster opens on the counterer's applied hit, as on any other (`0x801EEA68`); `battle_vahn_tri_somersault_super` holds no cluster record because it is taken before that hit. Port: `BattleState::counter_hud`, read by the bar predicate and by `World::action_plaque_seat`.

## Action-phase records

| Record | Element | Behaviour |
|---|---|---|
| 68 | actor plaque | at `(16, 12)` through every action |
| 81 | target plaque | a party member's action on a monster; `x` written to `304 - w` so the blue plate's cap ends at 312; rises from `y = 236` to the bar's row; wiped by the `0x51` teardown, sliding back out for categories `1..=3` |
| 76 / 77 | move name | `y = 150`, four X fields written to `0xA0 - width / 2`; plain glyphs, no plate |
| 80 | combo cluster anchor | `(328, 170)` to `(168, 170)` over sixteen frames |

**Spell names.** A monster spell's name opens on the cast-begin pass `0x28` (`FUN_801D8DE8(0x4C, 0)` at `0x801E4458`), not on the seed that stores `0x28`. The films of Bloody Horns and Scythe Wind hold no name on the frame the seed's framing shows, and the name on the next. The port shows it from the pass after `0x28` (`battle_move_name`).

A Heal or Hyper Heal rides the item band, whose `0x3C` pass opens the label (`FUN_801D8DE8(0x4C, 0)` at `0x801E3DC8`). The pass that seeds `0x3C` shows none, and the label stands past `0x40`'s category clear through `0x50` and `0x51` until the teardown's wipe, as an item's does: `0x3E`'s `FUN_801D8DE8(0x4C, 1)` re-spawns it in place. Port: `BattleState::spirit_cast_label`. The heal films (`taiku_topaz_pre_hyper_heal__2F`, `ropeway_orb_pre_heal__2E`) hold the label on every `0x50` and `0x51` frame.

Every monster clip commit works on the same window, in a cast as in a swing: leaving a clip whose entry `+0x77` names a move destroys the label, and entering one opens it on that name ([monster-animation](../../formats/monster-animation.md#a-monster-clip-names-its-move)). Gaza leaves a named slash clip mid-way through Astral Slash's arm 4, and the spell's label goes with it for the rest of the cast. Port: `BattleState::cast_label_commit`. Grade `disassembly` + `capture`.

A monster's physical attack opens the same label from its clip: the anim commit
`FUN_8004AD80` reads the incoming clip entry's `+0x77` as a spell id and opens element
`0x4C` on that name, and the next commit takes it down
([monster-animation](../../formats/monster-animation.md#a-monster-clip-names-its-move)).

**Art names.** A party art's name opens when the art's clip commits, not when it is staged. The anim commit's art-constant arm (`FUN_8004AD80`, `0x8004BB5C..0x8004BC40`) places the record with `FUN_8004C650` and opens element `0x4C`. The strike loop stages the art's byte as soon as the clip ahead of it commits and raises the `+0x1DC` bit-1 latch (`0x801E3758`), so an art behind its starter waits out the starter's whole clip with no name on screen.

The port names the last art byte the strike cursor has passed, less the byte the latch still holds (`battle_move_name`). The `battle_ropeway_party_vahn_slash_kick_mid` film shows `Slash Kick` from the art's commit on, as retail's frames do, and nothing through the `0x19` starter.

The target plaque's name carries the `0xCE` badge escape (`Gimard` at `x = 241`,
`Skeleton A` at 245, `Gobu Gobu` at 249). Move-name seats: `Somersault` 130,
`Tail Fire` 135, `Glare` 146. The cluster's own seats are in
`engine-battle-vm::battle_value_readout`.

### Combo cluster

The combo cluster is the `HIT` / `TOTAL` or `DAMAGE` readout (record 80) that slides in when an action's damage lands.

**Layout.** Its draw (`FUN_801E805C`, `0x801E89D8..0x801E91B8`) places every part off record 80's widget: the word at `x + 0x50 - 0x10 * digits` (`DAMAGE` eight further left, when the push count `ctx[+0x273]` reads `1`), the value's 16-px cells ending at `x + 0x88`, and on a count above `1` the `HIT` word and the count's 24-px cells above. The digit loops multiply by ten over the 32-bit total in `DAT_8007BD14`, so a total past `65535` draws all its digits. `crates/retail-exec/tests/value_readout.rs` (`the_combo_cluster_draws_as_retail`) compares `combo_cluster` with that draw.

**Word.** For every action, one hit reads `DAMAGE` and more than one reads `HIT` / `TOTAL`. The readout pass tests the action's damage-number push count `ctx[+0x273]` against `1` (`0x801E8AB0..0x801E8AB8`, and again at `0x801E8B64` ahead of the `HIT` word). A one-hit cast therefore reads `DAMAGE` (`battle_gimard_tail_fire_a`), and so does every one-swing monster strike (the Ogre's on `battle_geremi_ogre_strike`, Cort's on `battle_jou_cort_181_strike`). Port: `BattleHud::push_popup` sets the cluster's style from its hit count.

#### Opening

A flag opens the cluster. `DAT_8007B64C = 0x78` is raised where damage lands. The readout pass `FUN_801E805C`, which the action SM's prologue calls on every pass (`0x801E2A70`), answers a raised flag with a non-zero damage word by calling `FUN_801D8DE8(0x50, 0)` and clearing the flag (`0x801E808C..0x801E80B0`). Mode `0` spawns record 80 at seat A and registers a fresh glide to seat B (`0x801D92E8..0x801D93D8`).

**Melee strings** open it when the total lands, not on each hit. The melee kernel accumulates each hit's damage in the target's word `+0x00` and writes the sum to live HP in one arm (`FUN_801EC3E4`, `0x801EEA10..0x801EEA78`, selected by the apply mode; see [battle-action-queue](../battle-action-queue.md)). That arm is the kernel's only store to the flag: it raises `DAT_8007B64C = 0x78` and stores the sum in `DAT_8007BD14` (`0x801EEA64..0x801EEA78`). Any earlier hit pushes its numeral and writes neither.

Port: `BattleHud::push_popup` counts a melee hit hidden, and `BattleHud::land_combo_total` opens (or restarts) the cluster on the next battle frame after the hit event whose `applied` is set (`BattleHud::defer_combo_total`). The delay exists because the frame driver runs the action SM, and with it the readout pass, ahead of the actor-list walk whose anim tick raises the flag.

**Casts** open it on the battle frame after the hit. The finisher `FUN_801DDB30` raises the flag on the hit's own pass (below), the readout pass answers it at the head of the next (`0x801E8068`) by placing record 80 at seat A, and the record takes its first glide step on the pass after. A module cluster that was held (below) has the same delay when released. A later hit leaves a cluster already up in place until its own open restarts the slide. Port: `BattleHud::release_cast_open`. Grade `disassembly` for the order, `capture` for the films.

**Monster strings on the party** open it too, because the cluster belongs to the action and not to the party.

#### Held clusters

Some cast modules clear the flag after each hit, so the hits are counted but the cluster does not open until the module raises the flag itself. It then slides in already showing the full count. Port: `BattleHud::hold_combo`, driven by `BattleState::combo_cluster_held`.

| Cast | Hits that clear the flag | When the cluster opens |
|---|---|---|
| Megaton Press (PROT 0959) | Every wrapper hit, beside its HP write (`0x801F7244` / `0x801F7AF4` / `0x801F7F18`) | Arm `0xF`, the barrage's last pass: `11 HIT` / `TOTAL 378` |
| Plasma Strike (PROT 0960) | The burst (`0x801F81BC`) | Arm `0xF` (`0x801F84BC`), `DAMAGE` |
| Summon pre-hits (PROT 0908, 0915, 0928, 0929, 0932, 0933, 0934) | The pre-hits | The band's fold |
| Mule (PROT 0929) | The wave before the fold | Arm 18's last pass, `4 HIT` |
| Swordie (PROT 0910) | All party slashes but the fourth (`sb zero,-0x49B4(v1)` at `0x801F88DC`, behind the module's own count at `0x801F8DAC`) | The lethal slash, `4 HIT` / `TOTAL` |
| Hyper Lightning arm 7 (PROT 0937) | All but the fourth (`0x801F76F8`, beside the `HP - 1` cap) | Two battle frames after the fourth hit, `4 HIT` / `TOTAL` |
| Spore Gas arm 4 (PROT 0939) | All but the fourth (`0x801F70FC`, behind a `bne` on the count the arm increments ahead of its roll) | Two battle frames after the fourth hit, `4 HIT` / `TOTAL` |

Mule's arm 18 counts its timer `0x801F9A80` down and strikes the row only on the pass it runs out (`0x801F869C..0x801F8904`), `154` vsyncs after the arm starts. Swordie's slashes run past the band's fold. The port reads the hold a frame late, so Hyper Lightning and Spore Gas hold it from the start of the cast; raised on the first hit alone, that hit's popup would open the cluster. Port: `SplitHits::holds_cluster_below`. Grade `disassembly` + `capture`.

### Value rows

A cast aimed at the whole enemy row opens one pair of records per monster instead of the cluster: the monster's name plate and its value.

The action seed `FUN_801E6D84` lists every living monster in `0x801F6978` when the target is the every-enemy code `9` and no lone survivor replaced it (`ctx[+0x24B]`). It always does so for spells `0x82`, `0x86` and `0x8D`, whose single target stays on the plate list. The finisher then adds each hit to its target's halfword in the value window `0x801F6980` (`0x801DE3C4..0x801DE43C`) with `_DAT_8007BD14` left at `0`, so the flag pass finds no cluster to open and opens the pairs (`0x801E8128..`):

- **Name plate**, records `0x60..=0x63`, rising from `y = 236` to `194`.
- **Value**, records `0x5C..=0x5F` at the same `x`, gliding in from `160` off it.

`0x801F6834` lists the records by row count, so one row rests at `x = 244` and four at `16 / 92 / 168 / 244`. Each value record has its own seat A. `0x5C` and `0x5D` spawn at `x = 404` / `328`, right of their rests, and `0x5E` and `0x5F` at `-68` / `-144`, left of theirs, so a three-row window brings its first row in from the left and the other two from the right. `FUN_801E805C` draws a row's digits as `16` px cells under its value record and the `DAMAGE` word once, over the last row.

Port: `BattleHud::multi_readout`, `battle_value_readout::multi_row_cluster`, `battle_multi_readout_plates`, and `battle_value_readout::MULTI_ROW_SLIDE_SIGN`, compared with the placement table by `value_readout::the_value_readout_tears_down_and_draws_as_retail`. The retail states behind this are in the [case notes](#case-notes).

**Targets that fall.** The list is made when the action starts, so a monster that the cast fells keeps its plate and value until the window closes (`0x801E6E70..0x801E6F90`). The flag pass opens the window on the pass after the hit is added (`0x801E80B4..0x801E818C`). Grade `disassembly` + `capture`.

**Plate height.** A plate rises on its own seat pair, not on the value rows' glide scaled down. The HUD glide step `FUN_801D9BBC` sets `y = 236 + (194 - 236) * elapsed / total` (`mult`, then a truncating `div`, `0x801D9CB4..0x801D9CC4`). The negative quotient truncates up, so a plate between two rows is drawn on the lower one. `theeder_summon_value_rows_rising` holds its three plates a row below the rows' `160`-unit glide scaled to `42` units. Port: `battle_value_readout::multi_plate_dy`.

**Plate names.** A row's plate prints the seat's **name line** `ctx + 0x292 + (seat - 3) * 0x20` (`0x801E6EF0..0x801E6F78`), not the plaque's name. The battle install cuts it from the record's name (`FUN_80054CB0`, `0x80054D68..0x80054FF4`): past a `> ` lead, past the `^X` caret escape and its space, up to the `$` level mark. A line measuring `0x40` or wider whose last space is at index `3` or later becomes its first letter, a `.` and the rest from that space. The twin letters (`Gimard A`) go to the plaque's `+0x1BC` copy only, so a row carries no instance letter, no level mark and no element badge. Port: `monster_catalog::battle_name_line`, which `battle_multi_readout_plates` prints; `monster_install::the_seat_name_line_is_retails` compares it with retail.

**Held rows.** A module can hold the rows as it holds the cluster, and they open on the battle frame after the pass that releases them. The readout pass answers the flag at the head of the next pass (`lbu v0,-0x49B4(s0)` at `0x801E8068`) and places the records at seat A, and they take their first glide step on the pass after. Port: `BattleHud::hold_combo_at`.

| Module | Stores `0` | Raises the flag |
|---|---|---|
| PROT 0915 (`0x8D`) | Its rolls | Arm `0xC`'s pass (`0x801F7DA0`); rows at arm `0xD` |
| PROT 0904, Theeder (`0x82`) | Each ray hit in arm 12 (`0x801F7D58`) | The pass that leaves the arm (`0x801F7F00`); rows with arm 13 |
| PROT 0908, Zenoir's slam | - | Its own exit pass (`0x801F8104`), the fold's pass |

**Party-wide casts** open nothing. The flag a cast hit raises is the finisher's: `FUN_801DDB30` stores `0x78` and adds the hit to the damage word `_DAT_8007BD14` only when the attacker's `+0x1DD` is a slot (`sltiu v0,v1,7` at `0x801DE370`), or the every-enemy code `9` with a party or creature attacker (`0x801DE3B8..0x801DE428`). The party-wide code `8` takes neither path, so a monster's party sweep (Neo Star Slash, Doomsday) lands every hit with the cluster closed, and the `0x51` close finds no damage to open it on. Port: `battle_combo_style` returns `None` for a party-wide Magic or Item action.

### Instance letters

Monsters of the same kind get a letter after their name (`Gimard A`, `Gimard B`). The letters come from the install's tail (`0x80054FF8..0x80055144`). A seat past `0` walks back to the nearest earlier seat whose formation cell (`0x8007BD0C`) holds the same monster id. If that seat's `+0x1BC` is still bare (the same length as this one), this seat takes ` B` and, while the action-state byte `ctx[+0x7]` reads `0`, that seat takes ` A`. If it already carries a letter, this seat takes the next one. The battle init installs with `ctx[+0x7]` at `0` (a retail three-Gilium state reads `A`, `B`, `C`); the summon's seat-`4` install (`0x801F1D1C`) runs mid-action.

Port: `engine-battle-hud`'s `monster_name`, which letters the seated monsters sharing a catalog name in slot order. `monster_install::twins_are_lettered_as_retail_letters_them` compares it with retail over generated formations at battle init. Retail keys on the monster id and the port on the name, which differ only for two ids sharing one name.

### Closing

Every action element that the `0x51` fade-down closes leaves on a glide. The band's teardown runs once per action, when the countdown is under `0xC` (`0x801E6158..0x801E6214`). It wipes the element list (`FUN_801D99BC` at `0x801E6170`) and spawns the elements again with mode `1`, which places a record at seat B and glides it to seat A (`FUN_801D8DE8(id, 1)`, `0x801E6178..0x801E6204`):

- the action's own element `ctx[+0x18]`: record 7, the readout bar, for the member in `ctx[+0x20]`, or record 6 with `0x4E` / `0x4F`, the roster panels;
- the level-up banner `ctx[+0x26]`;
- the Spirit pair `0x0F` / `0x52`, under the `ctx[+0x19]` latch;
- the actor plaque `0x44`, for every category but Run;
- the combo cluster, record 80, when the action landed damage (`_DAT_8007BD14 != 0`, `FUN_801D8DE8(0x50, 1)` at `0x801E6360`);
- the target plaque, record 81, only for a monster target under categories `1..=3` (`FUN_801D8DE8(0x51, 1)` at `0x801E6344`). It slides from its row back to `y = 236`. After a cast that opened the value row, the sweep closes the row's own values and plates instead and jumps past `0x51` and `0x50` (`0x801E6248..0x801E630C`). A plaque the sweep does not spawn again is gone at the wipe.

All of them start on the one pass and run the same sixteen vsyncs, which outlast the band, so the next actor's `0x0A` still shows them low on the screen. The `*_pre_*` monster-cast states record the closes of what came before them: Kemaro's strike on Noa (bar, plaque, cluster), a party-wide item (the three panels and the plaque), a Spirit turn (the AP bar and plate and the plaque). A `0x51` capture taken before the teardown still shows the cluster at rest (`noa_levelup_fight_pre`). The continuation band `0x52` shows neither cluster nor target plaque (`rim_elm_gimard_seru_capture_after`).

The teardown can run on the pass that leaves the band. A level-up banner's pad skip sets the countdown to `-1` from above `0xC`, so one pass stores `0x5A` and falls into the teardown, and the cluster glides out from there.

The next action's seed wipes the list first (`FUN_801D99BC` at `0x801E2CF4`) and clears `ctx[+0x18]` and `ctx[+0x19]` (`0x801E2D00` / `0x801E2D08`), so the closes are per action. `ctx[+0x18]` is written where a bar or the panels open:

- `7` by the seed's Attack arm and the Magic arm's keep-`0x28` route for a party **target** (`sltiu v0,t2,0x3` at `0x801E2F2C`, whoever the actor is), and by the `0x3E` band (`0x801E4044`);
- `6` by the `0x3E` band for the party-wide code (`0x801E407C`) and by `FUN_801E6D84`'s party-wide arm for a monster caster.

**Port.** `BattleState::action_hud_close` is read by the plaque, bar, panel and Spirit predicates through `battle_hud::action_hud_closing`. The port's glide stepper leaves the closes out of its return value, so a round prompt opening under the last action's closes is not held for them as retail's menu SM is.

`BattleHud::close_combo_on_fade_down` closes the cluster, keyed on the action SM's teardown latch in `0x51` and `0x5A`. It tests that the cluster is up in place of retail's `_DAT_8007BD14` gate, which is equivalent: the action's seed clears the total (`0x801E2C4C`) and the readout pass opens the cluster only on a non-zero one (`0x801E80A0`). `action_sm.rs` checks that the two agree on the pass. The target plaque is `BattleState::action_hud_wiped`, set on the teardown's actor-plaque unload, with the closing launch on `target_plaque_glide` (`battle_hud::battle_target_plaque` / `battle_target_plaque_dy`).

## Party HP / MP seed

Every member's HP and MP come from the **character record**, never from a field actor. `FUN_80053CB8` reads record `0x80084140 + (n - 1) * 0x414` per present-party id `n = DAT_8007BD10[slot]` (`0x80053D8C..0x80053E58`):

| Record field | Actor field |
|---|---|
| `+0x6CE` | live HP `+0x14C` and the displayed-HP cursor `+0x172` |
| `+0x6CC` | max HP `+0x14E` |
| `+0x6D2` | MP `+0x150` and `+0x174` |
| `+0x6D0` | max MP `+0x152` |

The port's party band is the field actor table, which a scene script can blank
(`opurud` resets slots 1 / 2), so its battle entry re-seats the three values
off the roster (`World::seed_party_battle_hp_from_records`).

**Port.** `engine-battle-hud` carries the visibility rules of this page as predicates (`battle_panels_visible`, `battle_readout_bar_slot`, `battle_begin_tab_visible`, `battle_ring_ap_plate_value`, `battle_move_name`, `battle_target_plaque`, `battle_combo_style`, `battle_magic_chip`) and decodes the table itself (`subdraw_step`). The disc-gated `crates/engine-scene/tests/battle_hud_subdraw_disc.rs` compares those constants with the disc's bytes. Both hosts feed the predicates into one `engine-ui::BattleHudFrame`, and the chip projection (`battle_command_chips`) is shared too.

## Case notes

- **Cluster on a landed string.** `battle_melee_hit_spark`: the Somersault's parked last beat landed the string, and the cluster reads `3 HIT` / `TOTAL 29` beside its `15`, at elapsed 12 of 16, `x = 208`.
- **Cluster not yet open.** `minigame_muscle_dome_retail_skeleton_hyper_arts`: three swings' `430` is accumulated on the Skeleton at full HP, `DAT_8007BD14` reads `0`, and no cluster is up as the Hyper Art commits.
- **Frame of the melee open.** On `map03_speed_wolf_strike`'s film, retail's cluster is at `x = 274` twelve vsyncs past the landing on the displayed frame. Opening it in the same tick would put it there in eight.
- **Frame of a cast open.** On Gigaton Press's film the `DAMAGE` word is one step in (`x = 314`) two passes past the hit.
- **Monster string.** The retail film of `battle_map03_heavy_grude_strike` reads `6 HIT` / `TOTAL 1392` beside Vahn once the sixth hit lands, the sum of the six hits (`207 + 251 + 227 + 204 + 209 + 294`), not the 180 HP he had, and holds it through the fall. The engine film of the same state draws it on the same frames at the same position and value. Grade `capture`.
- **Held clusters.** With the hold on the cast's start missing, the `0x88` film (Swordie) shows `DAMAGE` from the first slash on, Mule's cluster shows the wave's `3 HIT` from arm 18's first pass, and the `retona_songi_hyper_lightning` and Spore Gas films show a cluster under every hit where retail shows none.
- **Value rows.** `0x8D` reads count `1`, window `2574` and `_DAT_8007BD14 = 0` in arm `0xC`; it holds `75`, then `2574`, in the window from arm 8 on. `0x82` and `0x86` have the same shape, with `+0x1DD` staying `3` under `0x82`.
- **Held rows.** The `0x82` film's retail frames show no plate until arm 13. Paired on retail's frame steps, the `DAMAGE` word is at `x = 288` on the same pass of arm 13 on both sides (arm 13 reads `.998`).
