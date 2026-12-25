# Engine: gameplay systems

Part of [the engine reimplementation](../engine.md): the ported gameplay systems and the LGSF save format.

The shell loop closes: title -> save-select -> field / encounter -> battle -> save. Each system below has its own page; this is the map from system to module.

| System | Module | Notes |
|---|---|---|
| Game-mode driver | `engine-mode::mode` (`GameMode`, `ModeEntry`, `ModeDriver`); `World` side in `engine-core::world::mode_world` | The 28-entry table at SCUS `0x8007078C`. Boot starts in `MainInit`, as retail does. |
| Title screen | `engine-title::title::TitleSession` | The NEW GAME / CONTINUE menu, entered out of white, with its attract countdown and movie hand-off. The title TIM (PROT 0890 at `0x14228`, 256x256 8bpp) is decoded by `title_screen_atlas`. Layout: [boot](../boot.md#title-screen-overlay-state). |
| Save select | `engine-menus::save_select::SaveSelectSession` | Slot-list browse with Load / Save / Delete confirms. See [save-screen](../save-screen.md). |
| Encounters | `engine-battle::encounter` | Per-scene table, step-driven random battle trigger, 5-phase transition. |
| Battle | `engine-core` round loop over `engine-battle-vm` | Runs end to end, Tactical Arts included; the party is assembled from the player battle files' equipment sections. `engine-battle::target_picker` is the target cursor. See [battle](../battle.md). |
| Equipment | `engine-menus::equipment` | The typed 8-slot model and the catalog, overridable per id (`EquipmentCatalog::set`). |
| Seru capture + spell learning | `engine-battle::seru_learning` | Per-character per-Seru point accumulator with banner session. |
| Tactical Arts chain editor | `engine-battle::tactical_arts_editor` | Menu-side compose / name / save flow with a per-character library. |
| Field scenes + dialogue | `engine-scene-host`, `engine-core`, `engine-field`, `engine-dialog` | Scenes load and run their own MAN bytecode. `World::step_inline_dialogue` ports the retail dialog state machine `FUN_80039B7C` through the field VM (`play-window --simple-dialogue` opts out to the segment-pool fallback). |
| Dialog text | `legaia-mes::DialogPlayer` | Paces glyph / spacing / substitution / page-break events; both hosts render the `DialogSnapshot` at the retail geometry (`FUN_801D84D0`, the per-frame line pager). Encoding: [mes](../../formats/mes.md) (`FUN_8003CA38` / `FUN_80036044` / `FUN_80036888` / `FUN_80036514`). |
| Save / load | `engine-save-state` (`WorldSaveState::save_full` / `load_full`), `legaia_save` | LGSF files and real memory-card blocks (`legaia_save::card::write_block`). |
| Expansion packs | `engine-expansion` (`World::expansion`), `expansion-format` | Inert with no pack. Battles, quests, maps, cards: [expansion-pack](../../formats/expansion-pack.md). |
| The port's own modes | `engine-modes`, seated under `SceneMode::Expansion` | Poker, Grid Duel, golf, racing, prop hunt: [expansion-modes](../expansion-modes.md). |
| Netplay | `engine-netplay` over `netplay` | Rooms, roaming avatars, networked modes: [netplay](../netplay.md). |

## The LGSF save format

`crates/save/src/ext.rs`. Versioned and backward-compatible, each version a sentinel-guarded extension the previous reader stops at:

| Version | Adds |
|---|---|
| v1 | Party records, story-flag word, money, inventory. |
| v2 (`LGX2`) | Play-time, active party, per-character ext (learned arts mask, spell list, Seru captures, active chains), saved-chain library. |
| v3 (`LGX3`) | The full 512-byte story-flag bitmap. |
| v4 (`LGX4`) | The per-spell-slot shiny-Seru block. |
| `LGX5` trailer (optional, no version bump) | The resume point (`SaveResume`): the CDNAME label of the scene the save was written in and its banner name. Appended only when populated, so a file without one is byte-identical to a v4 file. Continue / Load re-enter that scene before hydrating the world. |
| `LGX6` trailer (optional) | The item-slot block: slot-level bag data. |
| `LGX7` trailer (optional) | The minigame purses: casino coin bank, Point Card bank, fishing point record. |
| `LGX8` trailer (optional) | The field position (`i16 x`, `i16 z`). |
| `LGX9` trailer (optional) | The audio levels (`i32 configured_level`, `i32 voice_volume`). |
| `LGXA` trailer (optional) | The options screen's nine config words, one byte each (Battle Camera, Select Attack, Battle Command, Field Move, Field HP Display, Sound, the three vibration rows). |
| `LGXB` trailer (optional) | The retail live game-state window ([save-screen](../save-screen.md)). |
| `LGXC` trailer (optional) | The previous scene's label. |
| `LGXD` trailer (optional) | One expansion pack's progress, an opaque `LXP1` block ([expansion-pack-quests](../../formats/expansion-pack-quests.md#saves)). |
| `LGXF` trailer (optional) | The run's rules, Boss Rush and ironman run id, versioned JSON ([run-rules](../run-rules.md#saves-and-replays)). |
| `LGXG` trailer (optional) | The records screen's battle and escape tallies (`u32 battles`, `u32 escapes`, [save-screen](../save-screen.md#the-records-tallies)). |
| `LGXH` trailer (optional) | An armed field-VM `4C D3` escape countdown (`i32 remaining`, `i32 duration`, `i32 threshold`, `u32 flags`, [script-vm-menuctrl](../script-vm-menuctrl.md#4c-d3-the-timed-flag-scheduler)); a card block carries the same four words at `+0x460..+0x484`. |

Each optional trailer is emitted only when it has something to carry, so a save without one is the same bytes as before the trailer existed. The writer emits the highest version any populated field requires; readers accept every earlier one. The retail-card bridge carries the same engine-only state in the SC block's unread tail (`LGXE`, [save-screen](../save-screen.md#the-engine-ext-blob-in-the-unread-tail)).
