# Battle actor rendering

How a combatant gets on screen in a battle: which mesh it draws, which animation clip poses it, what colour and blend mode the draw takes, and the trails it leaves behind a swing. Party members are not stored as finished models - each is assembled per fight from equipment sections - and monsters carry their model and texture pool inside their archive record. Every clip an actor plays goes through one staged byte, and every colour effect (hit flash, distance dimming, status tint, the translucent body near the camera) goes through one tint pass. The page ends with how the Rust port's two hosts, the native `play-window` and the browser play page, draw the same thing from shared kernels.

All retail routines here are resident in `SCUS_942.54` unless marked as battle-overlay code (`0x801D....` and above, PROT entry 0898). GTE is the PlayStation's geometry coprocessor; CLUT is a colour look-up table (palette) in VRAM; TSB / CBA are a primitive's texture-page and CLUT words; OT is the ordering table primitives are linked into for depth-sorted drawing.

## At a glance

| Retail routine | Role |
|---|---|
| `FUN_800513F0` | Battle loader: registers backdrop, party blobs and monster meshes into `DAT_8007C018[]`, seeds the rate byte. |
| `FUN_80053A28` / `FUN_80053B9C` | Party registration-time TSB/CBA relocation / texture + CLUT block upload. |
| `FUN_800542C8` / `FUN_80055468` | Monster archive streaming loader / per-slot texture-pool upload. |
| `FUN_80054CB0` | Fills the reaction-clip map `actor[+0x1EF..+0x1F3]` from the action tags. |
| `FUN_8004AD80` | Anim commit: installs the staged clip, runs the clip-tag ladder, sets the slow-motion rate. |
| `FUN_80047430` | Anim tick: advances the cursor by the rate byte, decides when a staged clip commits, shifts the history rings. |
| `FUN_80046A20` | Battle frame driver; calls the ghost pass and the tint state machine `FUN_80050120`. |
| `FUN_8004DC68` | Near-camera ghost pass (mode bits `0x83000000` at actor `+0x8`). |
| `FUN_800480D8` | Per-actor draw tick; runs the tint pass, the weapon trail and the after-image walk. |
| `FUN_8004A908` | Tint pass: actor tint words to render-node `+0x74` / `+0x78`. |
| `FUN_80048A08` / `FUN_80043390` | Draw pass (far colour + `IR0`) / packet wrapper that decodes the mode byte. |
| `FUN_8005112C` / `FUN_80048310` / `FUN_800485BC` | Weapon trail: trigger / sweep / band emitter. |
| `FUN_80049348` | After-image ghost walk (two ghosts from the history rings). |
| `FUN_801E09F8` / `FUN_801E1AB0` / `FUN_801E1D98` | Overlay: move-FX streak phase driver / single-quad afterimage / chained ribbon. |

| Actor field | Meaning |
|---|---|
| `+0x04` / `+0x0C` | Tint colour lanes / tint blend weight. |
| `+0x08` | Mode word; top byte is the draw's semi-transparency mode. |
| `+0x16E` | Status bits (tint colours; `0x1000` = Slowed). |
| `+0x1D9` / `+0x1DA` / `+0x1DB` | Playing clip id / **staged** clip id / camera-variant key. |
| `+0x1DC` | Commit flags: bit 0 commit now, bit 1 commit past the gate frame, bit `0x4` idle at natural end, bit `0x8` root-motion latch. |
| `+0x1EF..+0x1F3` | Reaction-clip map, one slot per action tag `2/3/4/5/0xB`. |
| `+0x21C` | Render flag (`1` solo-commit bystander dim, `2` capture / defeat fade, `0xC8` cursor dim). |
| `+0x21D` | Animation-rate scalar, normal `8`. |
| `+0x226` | Additive fade, written by the per-art camera's art `0x1A` arms (`FUN_801D71B8`). |
| `+0x22C` / `+0x230` | Radius source for the distance fade / mesh pointer. |

| Port piece | Where |
|---|---|
| Party assembly, monster mesh + texture relocation | `crates/actor-formats` (`battle_char_assembly`, `monster_archive`) |
| Per-fight form build, install | `engine-battle::battle_party_form` (build), `engine-core::battle_party_form` (install) |
| Staged clip commit, ladder, rate arms | `engine-core` `world/actors/battle_anim.rs`, `world/battle/clip_ladder.rs`; `engine-battle-vm::battle_anim_rate` |
| Tint pass, draw tick, ghost pass | `engine-battle-vm::{battle_actor_tint, battle_actor_tick, battle_action::camera_ghost}`, `engine-battle::battle_body_blend` |
| Trails, streaks, after-images | `render-kernels::battle_trail`, `engine-battle::battle_afterimage`, `render-kernels::{battle_trail, streak_pass, afterimage}` |
| Hosts | `crates/engine-shell/src/window/battle.rs`; `crates/web-play/src/play_battle_render.rs`, `play_battle.rs`, `play_battle_fx.rs` |

## Draw pipeline

```mermaid
flowchart TD
    PF["Player battle files<br/>PROT 863..865"] --> ASM["Party mesh assembly<br/>equipment sections"]
    MA["Monster archive record<br/>+0x04 TMD, +0x08 pool"] --> MM["Monster mesh"]
    ASM --> REL["Per-slot TSB/CBA relocation<br/>and VRAM upload"]
    MM --> REL
    REL --> REG["Registered actor set<br/>DAT_8007C018"]
    PROD["Clip producers<br/>action SM, damage arm, cast module"] --> STG["Staged byte +0x1DA"]
    STG --> COMMIT["Commit FUN_8004AD80<br/>tag ladder, rate +0x21D"]
    COMMIT --> TICK["Anim tick FUN_80047430<br/>cursor, history rings"]
    REG --> DRAW
    TICK --> DRAW["Draw tick FUN_800480D8"]
    GHOST["Ghost pass FUN_8004DC68<br/>mode bits at +0x8"] --> TINT
    DRAW --> TINT["Tint pass FUN_8004A908<br/>node +0x74, +0x78"]
    DRAW --> TRAIL["Weapon trail FUN_8005112C"]
    DRAW --> AFTER["After-image walk FUN_80049348"]
    TINT --> PASS["Draw pass FUN_80048A08<br/>far colour, IR0"]
    AFTER --> PASS
    PASS --> PKT["Packet wrapper FUN_80043390<br/>mode byte to ABE / ABR"]
```

## Meshes

### Battle party meshes (assembled)

The party draws the **battle-form meshes**, built per character the way the retail loader builds the blobs it installs into `DAT_8007C018[0..=2]`.

- **Source.** Each member's mesh is spliced from the equipment-id sections of their player battle file (extraction PROT 863..865), selected by the equipped ids in the roster record's `+0x196..+0x19A` bytes. Parser: `legaia_actor_formats::battle_char_assembly`.
- **Relocation.** `battle_char_assembly::relocate_tsb_cba` is the registration-time TSB/CBA pass `FUN_80053A28`: texpages `x ∈ [512, 896), y = 256`, CLUT row `481 + slot`. See [`character-mesh.md` § Battle render](../formats/character-mesh.md#battle-render-load-time-tsbcba-relocation).
- **Fallback.** PROT 1204 (the Baka Fighter / default-equipment sibling pack) is the per-member fallback when assembly fails. It also supplies the atlas pixel pages, uploaded at their authoring rects and, when an assembled mesh is bound, into the runtime band the relocated meshes sample.
- **Fourth slot.** The runtime texture band and CLUT rows cover party slots `0..=2` only, so Terra (player file 866, idle stream 17 parts) has no relocation target and is not drawn.

#### Pose source

The battle TMD is a set of object-local pieces (head, torso, limbs), not one pre-assembled mesh. The pieces are socketed with the character's own idle keyframe stream from `record[0]` of the same player file (`battle_char_assembly::idle_battle_animation`): the monster-format `[parts][frames][9-byte TRS]` stream at action entry `+0xAC`, where `parts` = skeleton bones. See [`battle-data-pack.md` § Battle animations](../formats/battle-data-pack.md#battle-animations-record0).

- Frame 0 is the combat-stance rest pose, applied `R*v + T` per object (`tmd_to_vram_mesh_posed_rot`). The clip then loops through the same `MonsterAnimPlayer` the enemies use.
- Channel `i` drives object `i` directly (post-sort object index == bone tag), for every channel the stream carries - so on a surplus-channel swing the `0xFE` extras sorted after the bones take their own channels.
- `expand_animation_for_objects` gives each object past the stream's part count its **attach-bone** channel (the assembler's `anm_bones` map): the `200+` variants are only ever drawn in that channel.

#### Model table

Retail draws a party body channel by channel: `FUN_80048A08` draws as many channels as the playing stream has parts, each with the object the render node's per-channel table (`*(node+0x44)+4`) holds. The table is the identity at registration; every anim tick the mesh-variant swap `FUN_8004CCD4` writes each attach-bone channel's default or `0xFF` variant from the entry's `+0xA4` windows ([`battle-data-pack.md`](../formats/battle-data-pack.md#equipment-variant-track-entry-0xa4--fun_8004ccd4)).

- The port keeps the table per party seat (`Actor::battle_model_table`, kernel `engine-battle::battle_attach_swap`) and steps it with every battle pose; `engine-world-views::battle_draws::battle_live_drawn_objects` is the drawn set, folded with the after-image walk's per-ghost re-runs.
- The native window masks the TMD before the posed rebuild (`battle_attach_swap::mask_tmd`); the browser page collapses the hidden objects' vertices after posing (`play_battle_actor_hidden`, `play_battle_actor_ghost_hidden`).
- An idle body therefore draws its bones only: no `0xFE` extra, no `0xFF` duplicate z-fighting its host. Noa's windowed arts and swings swap her attach piece for its alternate-vertex variant; Noa's `0x1E` band and Gala's high Ozma tiers draw their extra on its own channel during the 17-part swings.
- A monster's table stays the registration identity, but the loop bound is the same stream part count (`**(node[+0x4C] + 0x88)`, read at `0x80048B2C` and `0x80049020`), so a monster TMD with more objects than the playing stream has parts draws only the first `parts`. Koru's sixteenth object, a staff, has a channel only in his 16-part action `0x15`; every other clip leaves it undrawn. Both hosts take that bound through `engine-world-views::battle_draws::battle_drawn_objects` (`koru_strip_forced`, where the port stood the unposed staff through the hood: `image` `.998`). A monster's after-image ghosts take the same bound from their own historical stream (`BattleGhostDraw::drawn_objects`), as the walk re-runs `FUN_80048A08` with each ghost's entry.
- A summon creature goes through the same pass under the same bound: its entries put the stream at `+0x8C`, and `summon_readef::parse_cast` carries the part count to the player.
- The Rot limb dimming tests the draw pass's channel counter (`s3`, compared against the `0x80077998` ranges at `0x80048C64..0x80048D5C` and stepped at `0x80049024`), not the object, so a variant dims with the channel it is drawn in: both hosts map objects through `engine-world-views::battle_draws::battle_live_object_channels` before applying the plan.
- The PROT 1203 ANM (`other5`) is not this pose source. Its banks (Vahn @ 0 / Noa @ 9 / Gala @ 18) are authored against PROT 1204's own object order, which differs from the assembled tag order, so it is the rest pose of the **1204 fallback mesh only** (identity object→bone).

Pinned live and cross-pipeline in `crates/parity/tests/battle_party_pose_live.rs`.

#### Palette

Every upload block is `[CLUT struct][pixels]` and `FUN_80053B9C` writes both halves. The band uploads of `record[0]` and the five **equipped** sections therefore already put the character's palette on row `481 + slot`, with the equipped pieces in their own colours (a Ra-Seru armour set is not the unequipped default).

The separator-default collectors (Vahn `parse_record`, Noa / Gala `collect_palette`) only paint a fallback picture: a PROT 1204 mesh, or an assembled mesh whose pool decode failed. Running them over a real band repaints every equipped piece in default colours. Pinned against two late-game captures in `crates/parity/tests/battle_party_palette_retail_capture.rs`.

#### Engine install

Building the forms is an engine duty, not a host one, because retail's loader assembles the party whether or not anything draws it.

- `SceneHost::tick` runs `SceneHost::ensure_battle_party_forms` the tick a battle is up, once per fight (`BattleState::entry_serial`, bumped by `World::enter_battle`). Play hosts and headless drivers (the ladders, the soak harness) all get the idle, action clips, art bank and art records; without them a fight swings zero-length clips and matches no art.
- The build kernel is `engine-battle::battle_party_form` (`World`-free, over a `PartyFormDisc` reader and a `VramSink`). Its `World` adapter is `engine-core::battle_party_form`: `install_party_battle_forms` runs `PartyFormSources::load`, then `build_party_battle_form` per member with the member's roster slot and equipment, then `World::install_party_battle_form`.
- Its VRAM writes go to a `VramWriteLog`, not a live VRAM. A renderer reads `SceneHost::battle_party_forms`, replays the log into the battle VRAM it composes, and adds only the GPU upload, its own posing and the facial animator's registration.
- A session that drives a bare `World` with no `SceneHost` has no disc index. It is the one explicit injection point and calls `install_party_battle_forms` itself after `World::enter_battle`.
- The kernel falls back to PROT 1204 when the player file carries no idle stream (an assembled mesh with no pose source draws every piece at its object origin), and overlays the separator-default battle palette on a fallback mesh's rows only.
- Monsters install their texture slot and idle clip through `World::install_monster_battle_form`. A monster's texture slot is the rank of its id among the formation's distinct ids, not its seat (`World::battle_monster_texture_slots`, [the loader's rule](battle.md#the-battle-heap-budget)); a mid-battle summon's creature always takes slot `2` (`battle_stage::SUMMON_CREATURE_TEX_SLOT`), so a seat-keyed slot put the third seat of a two-species fight under the creature's texture.

#### Battle display list

Retail's loader gives the fight its own actor set: `FUN_800513F0` registers the backdrop, the party blobs and the monster meshes into `DAT_8007C018[]` and links **those** actors into the render OT. The field scene's actor list does not survive the transition.

The port keeps one actor array across the transition (the world clones it into `field_return` and restores it at battle end), so every field slot arrives in the battle still holding its scene-mesh binding. A scene actor that never moved would draw at the origin, dead centre of the arena.

The gate is the registration set, not `active`: some scenes (rikuroa) hand the battle live field actors. `unregister_non_battle_meshes` (native host, `crates/engine-shell/src/window/battle.rs`) drops the `tmd_binding` of every slot the battle loader did not just register. Nothing is stashed for the restore; the bindings return with the field actor table. Regression: `battle_display_list_tests` in the same module.

Diagnostics on the native host: `LEGAIA_DIAG_BATDRAW=1` prints the display list at battle entry (one row per bound slot: party ordinal / monster id / `STRAY`, seat, mesh vertex count, projected seat). `LEGAIA_DIAG_BATCAM` reports per-frame framing and `LEGAIA_DIAG_POSE` the per-frame mesh pose.

### Monster mesh (record `+0x04`)

Each decoded monster block carries the monster's **battle model**: a [Legaia TMD](../formats/tmd.md) at the block-relative offset in the stat record's `+0x04` field. The loader installs that pointer at battle-actor `+0x230`, and `FUN_80049858` / `FUN_800495C8` walk it as `0x1C`-stride records - the TMD's per-object table, whose entries are exactly `0x1C` bytes.

Of the archive's 194 slots, 186 carry a Legaia TMD at `+0x04` that the parser walks cleanly; the other 8 are empty / filler ids. Example: Gimard (id 10) = 200 vertices / 269 textured prims at block `+0x7c`.

Decoded-block layout:

```
+0x00  stat record head (name_offset, +0x04 mesh offset, +0x08 pool offset, stats, rewards, spells)
name   NUL-terminated name string (at name_offset, typically just before the mesh)
+0x04→ Legaia TMD              ; the monster's battle model (magic 0x80000002)
spells spell-entry blobs       ; each carries its own attack-effect geometry
+0x08→ texture / CLUT pool     ; per-monster palettes + 4bpp texture pages
```

#### Name string escapes

The name carries a two-byte **element-icon escape**: a `^` + letter prefix (`^A Gimard`, `^F Aluru`) that the battle UI renders as the element badge.

| Escape | `^A` | `^B` | `^C` | `^D` | `^E` | `^F` | `^G` | `^H` |
|---|---|---|---|---|---|---|---|---|
| Element | Fire | Thunder | Wind | Water | Earth | Light | Dark | Evil |

That is the icon-glyph row `0x1D..0x24` in the same order - not the element-id order of the [`+0x1D` element byte](battle.md#monster-record-source-layout). Every carrying monster's letter agrees with its element byte; `^H` maps to element byte `7`, the no-affinity id whose matrix row and column are all-100. Only 64 of the 186 populated records carry an escape. Counts per letter: [`battle-hud/widget-table.md`](battle-hud/widget-table.md#the-element-badges-and-their-per-badge-palette). Boss-tier `$2` / `$3` name suffixes are literal ASCII, not markup; the font draws cell `0x24` as the level mark ([`dialog-font.md`](../formats/dialog-font.md)).

The USA names are printable ASCII. The French, German and Italian archives also spell names with the font's accented Latin cells (bytes above `0x7E`); `monster_archive`'s name reader decodes those through `legaia_font::latin`, so every build populates the same ids.

#### Texture pool (record `+0x08`)

The mesh's primitives are textured through per-prim CBA / TSB. The palette and pixel bytes live in the pool at record `+0x08`. Its layout comes from the battle loader `FUN_80055468`, which the streaming archive loader `FUN_800542C8` calls with the pool pointer, the embedded TMD and the battle-slot index (see `ghidra/scripts/funcs/80055468.txt`):

```
+0x000  15 x [16 BGR555 colours]   ; CLUT region (0x1E0 bytes; zero-padded for
                                   ;   monsters that use fewer than 15)
+0x1E0  4bpp indices               ; texture page, width x 256 texels, row-major
```

- The CLUT region uploads to VRAM `(0, 484 + slot)` as a `256 x 1` rectangle from the pool's start (`0x80055510..0x80055554`), with the STP bit set on the fifteen palettes' non-zero entries; the row's last sixteen entries are therefore the page's first halfwords, raw (`monster_archive::battle_clut_row`). No primitive selects palette 15.
- The page uploads to `(slot*64 + 320, 256)`. It is always 256 rows tall; its width is 128 texels (32 fb-units) for most monsters or 256 texels (64 fb-units) when the per-monster wide flag is set, so `width_texels = (pool_len - 0x1E0) / 256 * 2`.
- A primitive selects its palette by `cba & 0x3F` and samples the page at its per-vertex `(u, v)`. Index 0 (colour `0x0000`) is transparent.
- The arithmetic is exact: Gimard `0x1E0 + 128*256/2 = 0x41E0`, Tetsu `0x1E0 + 256*256/2 = 0x81E0`, both equal to their pool sizes.
- The on-disc CBA / TSB are nominal defaults the loader relocates per slot, so the raw pool bytes do not appear verbatim in a battle VRAM dump.
- The relocation **adds** to them (`0x800555E8..0x80055610`): `slot + 3` to the CBA row (`addu` of `(slot + 3) << 22` into the word whose upper half is the CBA) and `slot + 0x10` to the TSB (the column moves by the slot, `+0x10` raises `tpage_y` to 256). On-disc row `481` / column `5` lands on the monster's own CLUT row and page. The ids `0xB3..=0xBA` (Songi's third form, both Cort forms, Koru and the four Cort copies) also carry prims on row `482` / column `6`, which land on the boss effect page the loader stages for those ids (CLUT row 485, page `0x16`, `legaia_actor_formats::monster_archive::boss_page`): about half of the evolved Cort's body (2390 of 5007 vertices), of Koru's and of Songi's; Cort's first form has 35 such vertices.
- Port: `monster_archive::relocate_cba` / `relocate_tsb`; overwriting every prim with the slot's own row and page painted those prims from the wrong palette and page.
- A reader with no VRAM (the site bestiary, the `.glb` export, the texture-replacement ownership map) makes the same two choices per prim: the TSB column picks the page (`5` the pool, `6` the boss page), the CBA row the palette set (`481` the pool's 15, `482` the boss page's 16). `MonsterMesh::preview` folds both into one atlas - the boss page right of the pool, its palettes after the pool's - and a disc-gated test checks every vertex of the archive against the battle-VRAM fetch. Reading `cba & 0x3F` against the pool alone paints a boss prim's page-6 UVs over the monster's own texels.

#### Parser and tools

`legaia_actor_formats::monster_archive::mesh(entry, id) -> Option<MonsterMesh>` returns the decoded block plus the TMD / pool offsets; `MonsterMesh::texture()` decodes the pool into `MonsterTexture { palettes, indices, width, height }`.

- CLI: `asset monster-archive --id N --obj <out>` exports Wavefront OBJ, `--texture-png <out>` bakes the texture page.
- WASM: the `LegaiaViewer::monster_mesh_{positions,normals,indices,bounds,uvs,palette_index}` and `monster_texture_{indices,palette_rgba,dims}` accessors feed the WebGL viewer on the site's enemy-table page, which textures the model with the index→palette lookup the PSX GPU does in VRAM.

## Clip selection

### One staged-anim channel: `actor[+0x1DA]`

Which clip an actor plays is a single byte, `actor[+0x1DA]`, with two committed mirrors: `+0x1D9` (the *playing* id, which the end-of-clip chains and a cast module's confirm gates read back) and `+0x1DB` (the key of the camera-variant dispatch in `FUN_801D5854`). Every producer writes the same staged byte, and the last writer wins.

| Producer | Site | What it writes |
|---|---|---|
| Action SM, party approach | attack band state `0x14` | literal `1` (the walk entry) |
| Action SM, strike loop | attack chain | the strike-script byte (`0x0C..0x0F` swings, art ids) |
| Damage arm, flinch | `FUN_800402F4` `0x80042124` | `actor[+0x1EF]` (tag-2 entry) |
| Damage arm, knockdown | `FUN_800402F4` `0x80042118` | `actor[+0x1F1]` (tag-4 entry) |
| Knockdown → get-up chain | `FUN_8004AD80` `0x8004BEC4..0x8004BECC` (living actor); `0x8004B690` (dead monster, Seru staged) | `actor[+0x1F2]` (tag-5 entry) |
| Capture-class cast module | slot-B module code ([cast-module.md](cast-module.md)) | caster stage literals / steppers; victim `actor[+0x1F1]` |

The commit `FUN_8004AD80` snaps `+0x1D9 = +0x1DA` and copies `+0x1DB` unconditionally (`0x8004AEB0..0x8004AEB8` for the `+0x1DB` copy; see `ghidra/scripts/funcs/8004ad80.txt`). There is no reaction guard on that path: a hit reaction is not a mode an actor is in, only the current value of the staged byte, and the next thing staged replaces it.

**Flinch or knockdown.** Decided at `0x800420F4..0x80042124`: flinch when `actor[+0x1F2] == 0` (no get-up entry) **and** the damage is survivable, knockdown otherwise. The `+0x1EF..+0x1F3` map is filled by `FUN_80054CB0` (`0x80055360..0x800553F0`), one slot per action tag `2/3/4/5/0xB`, with the tag-4 → tag-2 fallback at `0x80055428`. Every player battle file carries a tag-5 entry, so a party member takes the knockdown arm on any hit.

**Engine.** The port models the reaction with an `Actor::battle_reaction` latch (`engine-core::world`), because its per-frame `pose(Idle)` hook is an engine-local channel with no retail counterpart and would otherwise cancel a reaction the frame after it starts. The latch does not outrank the staged channel: `commit_staged_battle_anim` clears it whenever it installs a staged clip, so a struck party member still plays its approach and swings on its own turn. Regressions: `crates/engine-core/tests/battle_reaction_stage_precedence.rs`, and the GPU-free pose oracle `crates/actor-formats/tests/battle_pose_orientation_real.rs` (the upright family is upright, the reaction family prone).

### The commit's clip-tag ladder

Every path through `FUN_8004AD80` converges at `0x8004BDD8`: the new entry is installed at node `+0x4C`, `+0x1D9 = +0x1DA`, the entry's `+0x84` / `+0x87` bytes are folded, and the routine tests the **new** entry's tag byte `+0x00` once per commit (`0x8004BE30..0x8004BF4C`; `ghidra/scripts/funcs/8004ad80.txt`).

| Tag | Condition | Writes |
|---|---|---|
| `2` | first monster `0xB3` or `0xB5`, committing actor at HP `0` | the entry's tag byte becomes `4` in place (the tag-`4` row then runs); for `0xB3` also entry `+0x56 += 1` |
| `4` | HP not `0` | `+0x1DA = +0x1F2` (the get-up, staged behind the knockdown), `+0x1DC = 0` |
| `4` | HP `0`, party seat | `+0x1DA = 7`, `+0x1DC = 0` |
| `5` | - | `+0x1DC` bit `0x4` set (idle at the natural end) |
| `7` | - | `+0x1DA = 8` |
| `8` | - | `+0x1DC` bit `0x8` set (the latch that stops root motion, `0x80047D20`) |

`+0x1DA` is what the natural-end path commits next. `FUN_80047430` (`0x80047B30..0x80047B58`) replaces it with `0` when `+0x1DC` bit `0x4` is set, masks `+0x1DC &= 0xF8` (bit `0x8` survives) and calls the commit.

```mermaid
stateDiagram-v2
    direction LR
    state "Knockdown, tag 4" as Knockdown
    state "Get-up, tag 5" as GetUp
    state "Entry 7" as Down7
    state "Entry 8, latch 0x8" as Down8
    [*] --> Knockdown: hit
    Knockdown --> GetUp: HP not 0
    GetUp --> Idle: natural end
    Knockdown --> Down7: HP 0, party seat
    Down7 --> Down8
    Down8 --> Down8: natural end
```

A downed party member's chain is knockdown, entry `7`, entry `8`; entry `8` re-commits itself at every natural end with the latch raised. The entry-`8` commit sets the latch, not the knockdown (whose own commit clears `+0x1DC`). Three catalogued battle states read a dead party member at `+0x1D9 = +0x1DA = 8`, `+0x1DC = 8`. The party files carry entries `7` and `8` with `tag == slot` (Terra's hold empty streams). The action SM never stages either id: its literal `+0x1DA` stores are `0`, `9` and `0x15`, the rest come from the queue bytes and the tag searches.

**Monster death.** An earlier arm of the routine (`0x8004B094..0x8004B6A0`) handles a committing monster whose **previous** entry is tagged `4` at HP `0`. It re-installs that entry held on its last frame, runs the death spoils, sets `+0x21C = 2` and the same bit-`3` latch. With a Seru staged in `ctx[+0x269]` it overwrites `+0x1DC = 4` and restages the get-up `+0x1F2` (`0x8004B688..0x8004B6A0`), so the fallen monster rises for the absorb. Captures hold both: dead monsters on their knockdown entry with `+0x1DC = 8` and `ctx[+0x269] = 0`, and one on its get-up entry with `+0x1DC = 4` while `ctx[+0x269] = 1`.

The fade's lane gate (`FUN_80050120` arm 2) holds while `+0x1D9` reads that get-up, so the risen body stays lit until the get-up ends on idle; its natural ends there raise the absorb puff ([the film](../tooling/cast-sequence-oracle.md#the-seru-absorb-puff)).

**The idle commit re-raises the fade.** Past the death arm and around it, every commit tests the staged id once more (`0x8004B6A4..0x8004B6DC`): a staged `0` on a seat at HP `0` while `ctx[+0x269]` holds a Seru stores `+0x21C = 2`. The get-up's natural end is such a commit, so the risen monster goes back into the fade whatever a pass wrote over `+0x21C` while it stood; a party seat at HP `0` takes the same store. The port runs it on the action channel's commits and on the reaction channel's two hand-offs to idle (`World::raise_absorb_idle_fade`).

**A re-commit is a whole commit.** When `+0x1DA` already equals `+0x1D9`, the routine still latches `+0x1DB = +0x1DA` ahead of everything and re-installs the entry at `0x8004BDD8`, so its `+0x87` solo byte reaches `FUN_8004E13C` again: the bystanders dim, `ctx[+0x243]` is set and the track coin draws a `rand()` each time a solo clip re-commits at its natural end. The idle commit hands over the idle entry's byte the same way. An art re-committing on its dynamic slot latches the slot number, not the art id. The World-driven differential `anim_commit::a_transition_commit_is_the_worlds` holds these, the labels, the sustained-cue release and the rate decay.

**The acting seat's XA park.** In action states `0x1E..0x20` the acting seat's commit of a staged id below `0x1B` copies `gp+0x9F0` (`0x8007BD08`, the vsync stamp an XA clip start leaves) into `gp+0xA20` with `gp+0xA2C = 0xB4` and zeroes `gp+0x9F0` and `gp+0xA08` (`0x8004AE04..0x8004AE50`). No image reads `0x8007BD38`, `0x8007BD44` or `0x8007BD20`, and `0x8007BD08`'s only other readers are the PC file-shim preambles that park it the same way, so nothing is deferred: the arm has no effect a player can see.

**Engine.** `engine-core::world::battle::clip_ladder` ports the ladder as a pure kernel (`commit_tag_ladder`) and runs it on the reaction channel:

- A hit commits the `+0x1EF` / `+0x1F1` entry (the `FUN_80054CB0` map: last match wins, a missing knockdown takes the flinch entry).
- The ladder's staged entry is committed at the clip's natural end, in the slice of the advance that crossed it (`0x80047A48..0x80047B58`): a reaction's last pass is the pass that lands the next entry on its first keyframe, and state `0x20`'s hold reads the idle on the following pass. The downed party chain and the monster-death arm (latch, spoils via `battle_steal`, Seru get-up) follow the table.
- The root-motion drive reads the latch in `battle.flag_bits`, not "a knockdown is playing".

Differences from retail: the port stages the reaction inside the hit, ahead of the combo total's HP write, so the tag-`4` row is evaluated at the knockdown's natural end on the landed HP instead of at its commit.

The decoder's last-frame tween still reads the row while the knockdown plays: retail's `+0x1DA` holds the get-up from the knockdown's commit (`0x8004BED0`; a `--watch` on Vahn's `+0x1DA` through Blazing Slash reads `5` from that store), so the last frames ease toward the get-up's first keyframe, and the engine's tween target evaluates the row on the live HP until the natural end stages it. Without it the knockdown's last four frames pulled the body toward the idle stance  (Blazing Slash's arm `0x18` closing frame). The tag-`2` rewrite changes the clip's tag, not the disc entry, and the `+0x56` bump has no engine field.

<a id="arts-presentation-slow-motion-and-after-image-ghosts"></a>

## Arts presentation: slow-motion and after-image ghosts

Two channels make a retail art read as an event: the battle clock slowing while the art plays, and the mesh trail behind a Super / Miracle dash. They are one per-actor byte and one per-actor draw walk.

### The animation-rate byte `actor[+0x21D]`

`+0x21D` is the per-actor **animation-rate scalar**, normal `8`. The anim tick `FUN_80047430` advances each render node's 12.4 anim cursor per game frame by

```
(DAT_1F800393 * actor[+0x21D] * clip[+0x78]) >> 1
```

- `4` is half speed, `2` quarter speed, `0` a freeze. Every animation-driven edge (swing pacing, root motion, the strike loop's per-clip gate) stretches with it.
- The shift is `>> 2` only for a **Slowed** actor on idle: status `+0x16E & 0x1000` at `0x800476E0`, then `+0x1D9 == 0` at `0x800476EC` (`0x800476D8..0x80047764`). An ordinary idle loop advances as fast as any clip.
- A **Stone** or **Numb** actor on idle takes no advance at all: `andi v0,a0,0x404` on `+0x16E` at `0x80047640` and `+0x1D9 == 0` at `0x8004764C` refresh the node's position and rotation, run the tint pass (`jal 0x8004A908`) and jump to the epilogue (`j 0x800480B0`), past the advance, the commits and the history push. The draw still decodes the node every frame, so the body holds the keyframe its cursor stands on (`zora_glare_petrify_post`: Vahn's idle cursor `0`). Port: `battle_anim_rate::FROZEN_IDLE_STATUS_BITS`, tested at the head of each actor's step in `World::tick_battle_animations`.
- Battle seating (`FUN_800513F0`, `0x80051608` / `0x80051888`) seeds the byte from the scratchpad speed scalar `0x1F80037D`.
- The strike loop also multiplies the byte into its per-frame impact drift; that is one consumer, not the field's meaning.

**When a staged clip commits.** The same tick decides it, idle and walk loops included. Mid-clip, `+0x1DC` bit 0 commits at once and bit 1 commits once the cursor frame is past the entry's gate frame by more than two (`0x800478EC..0x80047948`); the entry's `+0x76` lock refuses both. Otherwise the staged byte waits for the natural end (`0x80047B54`), which calls `FUN_8004AD80` whatever is staged. A clip left staged behind itself re-commits from its first frame, which is how a loop loops.

**One natural end, one commit.** A loop whose end hands over to another staged byte
makes a single call to `FUN_8004AD80`, the staged clip's, and no re-commit of the loop
beside it. The commit's tail runs once with it, and in the strike loop that tail walks
the acting attacker onto the edge of its reach (`0x8004BF7C..0x8004C118`). A monster
that walked into `0x1E` on a locked walk commits its swing so: from an in-range pair the
snap steps it back until the range law reads out of range, the in-range back-off
(`0x80047C3C`) then finds it out of range, and the swing's own root speed `+0x0C`
steps it forward (`0x80047D20..0x80047E18`). `battle_tunnelb_warman_strike`'s Warman
goes from `(116, 289)` to `(140, 337)` on the snap and `(136, 325)` on the swing's
step, as the recording holds. Counted as the walk's re-commit and then the swing's
install, the port ran the snap twice, back and then forward onto the edge, and the
back-off and root step then cancelled: Warman struck from `(138, 333)`, Warhalf from
`(-110, 338)` for `(-106, 331)`, Mad Ogre from `(81, 293)` for `(79, 285)`. Port:
`World::tick_battle_animations` (the hand-over path). Grade `disassembly` + `capture`.

**A one-shot's natural end lands in its own pass.** The commit at the natural end sits behind the advance that crossed the end, in the same tick, so the pass that finishes an action clip draws the next entry on its first keyframe: `battle_jou_nighto_v3_eye_beam_mid_cast`'s retail film reads Nighto on clip `0` at cursor `0` on the pass its Eye Beam clip `0x0A` ends, with `+0x1DC` bit 2 (raised by `0x2A`'s terminator) staging the idle.

The port takes a finished staged one-shot there too (`World::finish_staged_clip` from the slice's tail); taken at the head of the next slice, it held the clip's last keyframe a pass longer. Over the strike films (`--retail-steps`) it lifts the mean, the frogs' most (`battle_map01_frog_strike` `1.000`), and the Seru set's `0x9F` reads `1.000`. Grade `disassembly` + `capture`.

The summon band's `0x34` waits on that end: it leaves once the caster's `+0x1D9` reads `0` (`lbu v0,0x1d9` / `bne` at `0x801E4AD4..0x801E4ADC`), and `0x33`'s `sb zero,0x1da` (`0x801E4ABC`) left idle staged behind the invoke clip `9`. The PCSX-Redux film of Seru `0x86` reads clip `9` at cursor `204` on its last `0x34` pass, clip `0` at cursor `0` on the next with the state still `0x34`, and `0x35` on the pass after; the port's `0x34` runs the film's `60` vsyncs (`61` with the end a pass late).
Arm 1 of the summon module therefore opens two vsyncs sooner against the side-band read, whose first-slot seek is fitted against that arm (`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`, refitted from `9` to `7`). Without the refit the mednafen stills placed on the flash-out's age stood a pass off their arm's step change: `zenoir_summon_mid_cast` camera `.980`, `slippery_summon_mid_cast` `.997`; with it both read `1.000`.

**A melee reaction over a locked clip is dropped.** The strike kernel stages the defender's reaction with `+0x1DC |= 5` (`0x801EEC6C..0x801EEC84`): bit 0 for the cut, bit 2 for idle at the reaction's end. Where the playing entry carries the lock, the cut is refused, the clip plays out, and its natural end reads bit 2 first (`sb zero,0x1da` at `0x80047B44`): idle commits and the reaction never plays. The damage arm's stage sets bit 0 on both of its arms and adds bit 2 on the flinch arm only (`ori v0,v0,0x4` at `0x80042140`, which the knockdown arm jumps past): over a locked clip its flinch is dropped like the melee one, and its knockdown waits for the natural end and commits there.
No reaction entry is locked: flinch, block, knockdown and get-up read `0` at `+0x76` on every monster record and in the four player files. The locked entries are 19 monsters' walks and a share of the attack and cast clips (tags `0x0C..=0x15`, `0x21`, `0x23`), so the drop is a seat struck inside its own swing. Port: the stage is `Actor::battle_reaction_stage`, which the struck seat's own slice resolves through `battle_action::tick_commits` (`World::commit_staged_battle_reaction`).

The re-commit zeroes the node cursor (`sh zero,0x68` at `0x8004B068`, on every path through `FUN_8004AD80`), so the advance's overshoot past the clip's end is dropped rather than carried into the next cycle: `tunnelc_freed_water_crystals_mid_cast`'s Vahn wraps his rate-`7` idle from `138` to `0`. Port: `player.rewind()` on the natural-end re-commit in `World::tick_battle_animations_walk`. The law is the battle node tick's.

The zero lands ahead of the draw, so the wrap pass draws the loop's keyframe 0, not a blend a few sixteenths into the next cycle.
`noaru_barra_v2_strike`'s Vahn idles at step `3` and wraps from `136` on the pass Barra's swing lands: the body-pair store (`0x8004A4CC` / `0x8004A538`, read at `0x8004A5FC` by `autorun_cast_sequence.lua` under `LEGAIA_BODY_DECODE=1`) reads clip `0` at cursor `0` with the centroid `(-5, -60)`, keyframe 0's, where the advance's `148` blends to `(-5, -61)`.
That unit is enough to move the separation pass: the pair angle between Barra's body and Vahn's crossed the `sin >> 10` step, and the pass pushed Vahn `(+3, -7)` and Barra `(-3, +7)` where retail's push is `(+1, -7)` / `(-1, +7)`. Barra's strike heading then turned off retail's by seven units, and case 7's yaw ran `+5..+9` ahead for the rest of the string.
Port: the same re-commit redraws the pose at the zeroed cursor (`World::show_committed_first_keyframe`, retail's frame cadence only). Grade `capture` (the decode trace) on the cursor store (`disassembly`). Field actors' clips run on their own driver `FUN_800204F8`, whose loop arm already stores zero rather than carrying the overshoot (`FieldClipPlayer::advance`), so the field path needs no change; the field retail-compare corpus holds its baseline with the battle law in.

**Each node commits inside its own tick.** The battle actors' nodes are ticked one after another by the actor-list walk `FUN_8002519C`, which calls each node's `+0x0C` handler, `FUN_80047430`, in seat order (party seats, then monsters: four nodes `0, 1, 2, 3` in `cort_evolved_card_doomsday_mid_cast`, Vahn's ahead of the Skeleton's in `minigame_muscle_dome_retail_skeleton_hyper_arts`). Within a node's tick the advance comes first, then the hit walk (`FUN_801EC3E4`, `0x8004787C`), then the commits. Two orderings follow:

- A commit's battle-wide rate arm reaches a later seat in the same pass, before that seat's advance. Vahn's event-path cut into the SpecialStarter `0x1A` freezes every slot (`0x8004B728..0x8004B750`) ahead of the Skeleton's tick, so the Skeleton's flinch holds keyframe 3 (cursor `48` through the whole cursor ring) rather than taking one more step first.
- A clip committed on a seat from outside its own tick is only staged there: the damage arm writes `+0x1DA` with `+0x1DC` bit 0 (`0x80042118..0x80042170`), a cast module stages with the same bump. The seat's own tick then advances the clip it was playing and commits after, with the cursor zeroed (`sh zero,0x68` at `0x8004B068`), so the new clip starts its next pass on keyframe 0. Doomsday's arm 0 stages Cort's clip `7`; the capture holds it at cursor `128` four step-`4` passes later.

- A stage made from the **draw** waits a whole pass. The draw passes follow every tick pass (`FUN_80016444`: five `FUN_8002519C` walks, then the `FUN_8001D140` walks), and the first body drawn runs the cast tick `FUN_801E09F8` (`jal` at `0x80048130` in the draw tick `FUN_800480D8`), whose landing arm calls the damage primitive. So a homing cast's hit stages its victim after every node has ticked: the HP and the landing cue are the hit pass's, the reaction's commit and its own cue the next pass's. `retona_viguro_v2_pre_thunder_break`'s recording holds Vahn on idle with the knockdown staged for one step-`3` frame, HP already down, and commits it on the next with the cursor at `0`.

The commit sites themselves are one kernel, `battle_action::tick_commits` (`mid_clip_cut`, `natural_end_commit`), run against the routine by the [kernel differential](../tooling/retail-kernel-differential.md) (`tick_commits`): every `+0x1DC` byte, the lock, the gate frame and both ends of the clip.

Port: `World::tick_battle_animations_walk` runs each actor's hit walk and staged commit in its own slice, after its advance and ahead of the pass's root motion, and skips the advance of a seat whose clip was committed since its last slice (`BattleState::anim_slice_commits`). A reaction the damage primitive or the melee kernel stages is held as `Actor::battle_reaction_stage` and committed in the struck seat's slice, behind that seat's advance and its old clip's hit / effect / cue walks (`World::commit_staged_battle_reaction`, through `tick_commits`): a seat the walk has passed commits on the next pass, one still ahead commits in this one, and a Stone or Numb body on its idle holds the stage, since its tick jumps past the commits.

The pass that commits a staged reaction draws the reaction's keyframe 0, as the draw's decode of the node cursor does, so the body pair the next pass's range law and separation read is the reaction's (`kor_shade_strike`: the struck Vahn's body pair on the commit pass is `(-16, -144)`, not the outgoing clip's `(-8, -124)`). Retail's frame cadence only.

The same holds for every commit a node's own tick makes behind its advance - the natural end, the bit-1 event cut, the staged commit - and so for an attacker's next swing in the strike loop. `FUN_8004AD80` zeroes the cursor (`sh zero,0x68` at `0x8004B068`) and the draw decodes the new entry there, so the attacker's body pair stands on the new swing's first keyframe from the commit pass on.
`battle_ropeway_party_gala_flying_knee_mid`'s retail film holds Gala on clip `0x0F` at cursor `0` with his body pair at `(-260, -133)`, the keyframe-0 centroid, about `150` units behind where the outgoing swing left it. Drawn on the outgoing pose instead, the pair stood beside the Killer Bee for a pass, the separation pass `FUN_80050BB8` pushed the target `(+7, -3)` on that pass where retail's stood still, and the range law then stepped Gala in after it. The strike framing's yaw, which reads the attacker's heading, ran `30` to `40` units off retail's for the rest of the action.
Port: `World::show_committed_first_keyframe`, run at the end of a seat's slice when the slice committed a clip, the staged reaction's commit included. Grade `capture` (the film's body ring), on the routine's cursor store (`disassembly`).

The idle install is one of those commits. `FUN_8004AD80` takes the same cursor zero on the path that installs idle (`+0x1DA == 0`) as on every other, so the pass whose node tick commits the idle draws the idle's keyframe 0. A party attacker's arrival is the plain case: the approach poll stages idle under `+0x1DC` bit 0 (`0x801E35BC..0x801E35C8`), the frame driver runs ahead of the node tick in the pass, and the tick cuts the walk behind its advance. `battle_jou_party_noa_dragon_fangs_super_open`'s Noa holds clip `0` at cursor `0` in that pass's ring slot, over the walk's `96`, and her body pair stands on the idle's keyframe-0 centroid.
Port: the idle arm of `World::commit_staged_battle_anim_at_boundary` shows the first keyframe when it swaps the idle in (`WorldToggles::battle_idle_commit_first_keyframe`, on by default). Before it, that pass drew the walk's advanced pose and the body pair stood on the live pair, a pass behind retail's.

A cast module that cuts a party seat's reaction for its idle does the same: it stages `0` with the bump, and the seat's tick advances the reaction, takes the bit-0 cut (`0x800478EC..0x800478F8`) and commits at `0x80047A3C`, so the idle stands on cursor `0` for that pass and advances from the next. `chitei2_cort_pre_mystic_circle`'s recording holds Vahn's idle at `0` for the pass after his reaction's `368`, then `8`.
A bump the zero-colour skip held while the seat was hidden commits the same way on the first pass its tick runs: behind that pass's advance, so the clip draws keyframe `0` there and advances on the next. Evil Seru Magic's arm `21` shows Cort and stages his idle with the bump, and the recording holds clip `0` at cursor `0` on that pass, `8` the pass after *(disassembly + capture)*.
Port: `World::cut_battle_reaction_to_idle` counts the cut as a commit, so the seat's slice skips that pass's advance. Uncounted, the idle advances on the pass it goes in, and every party idle stands a pass ahead of retail's for the rest of the cast; the film's arm `26`, which frames the party close in a white flash, shows it on every body. Grade `capture` (the recording's `rates.csv` cursors), on the routine's cut and commit (`disassembly`).

So the strike loop's first swing, staged under bit 1 over the idle `0x19`'s arrival committed under bit 0 (`0x801E35C0`), waits for idle frame 3 (capture `player_steal_skeleton_pre`: idle cursor `0x20`, `0x0F` staged). Every loop cycle of the acting actor re-zeroes the camera's ramp / accumulator / latch like any other commit (`0x8004BF50..0x8004BF78`). Port: `World::commit_staged_battle_anim` (the looping-clip gate) and the natural-end re-commit in `World::tick_battle_animations`.

**Writers.** The rate is written by arms of the anim commit `FUN_8004AD80`. The first row runs on every commit, monster or party, ahead of the branch; the staged-id arms are on the **party** ladder (the monster path branches clear at `0x8004B6F4`):

| Trigger (raw staged id `+0x1DA`) | Effect | Site |
|---|---|---|
| any commit, rate `!= 8` | rate = `4` | `0x8004B080..0x8004B090` |
| `0x1A` SpecialStarter | all slots `0`, acting actor `2` | `0x8004B728..0x8004B750` |
| `>= 0x1B` art constant | all slots `2` if `ctx[+0x243]` set, else `4` | `0x8004BB78..0x8004BBA8` |

The first row holds on a re-commit too, a looping clip's natural end included: a summon creature seated at rate `2` loops at `4` from its first wrap (capture: PROT 0916's arm 9). It holds on the idle commit that follows a finished reaction chain as well: a party seat a cast left at `2` gets up and idles at `4` until the Done band's restore (Stone Circle's recording reads `4` on each seat from the pass its knockdown chain ends in `0x71`; `World::finish_battle_reaction`).

Outside the commit, a cast's arms slow the seats they strike, beside each reaction
stage, and so pace its knockdown and get-up. Earthquake stores `4` and restores `8` in
its own `0xFF` arm, on every living seat, monsters included. The Rogue strikes and Stone Circle store `2` on the hit and again
on every pass of their next arm, so a commit's decay to `4` lasts one frame
(`cast_module_ticks::party_rate_sweep`, `ChainArm::hit_rate`). Scythe Wind's arm 2 drops caster and victim to `1` as it stages the swing, so
the caster's commit lifts it to `4` and the victim idles at `1` until the damage arm.
A move-power record
whose `+0x16` list holds `0xFF` (Thunder Break) stores `0x20` on its victim for as long
as a landed slot's counter runs (`0x801E1800..0x801E1824`), so the body shivers until
the hit; the hit's commit decays that to `4`. The Done tail's restore puts every seat
back.

A Super / Miracle starter is therefore a freeze-frame with only the dashing actor moving, at quarter speed. Each art strike then plays the whole battle at half speed. Direction swings (`0x0C..=0x0F`) never slow anything.

The `0x1A` arm also raises the `ARTS!!` banner byte `ctx[+0x28B]` (from the queue-builder's side-array mark at `0x801F6990` / the Miracle marker; default `2`), zeroes the banner clock `+0x28C`, and queues the per-character arts shout (`FUN_8004FCC8` ids `0x101/0x111/0x121` plus per-follow-up variants). This is the `+0x28B` writer behind the [`flash_ramp` banner](battle-hud.md#arts-announcement-banner-fun_801e2524--fun_801e2650).

**Restore.** `FUN_801E93C8` is `jal`ed from the shared tail at `0x801E5F64`, which the Done arm falls into and which states `0x1E`, `0x1F` and `0x20` jump to on nearly every pass (`0x801E39AC`, `0x801E3A68`, `0x801E3A80`, `0x801E3AF8`, `0x801E3B18`, `0x801E56C8`, `0x801E55A0..0x801E5658`). Once the acting actor's materialised art clip has ended (party: `+0x1D9 < 0x10`; monster: committed record flag `+0x87 == 0`), every slot returns to `8` and `ctx[+0x243]` clears. The battle is back at full speed the pass the last art clip ends, so a monster an art killed plays the rest of its knockdown at normal speed.

**Port.** Kernel `legaia_engine_battle_vm::battle_anim_rate` (`BattleActor::anim_rate`, default 8); commit arms in `engine-core`'s `commit_staged_battle_anim`, and the decay row again in `commit_battle_reaction_entry`, the reaction channel's half of the same commit (PROT 0912's damage arm drops its victims to `2` beside the knockdown it stages, and a retail capture of the cast holds the fallen monster at `4` through it); the rate-scaled advance in `battle_anim::MonsterAnimPlayer::tick_rated`; the restore in `battle_gauge_rearm::restore_anim_rates`, whose monster gate reads the `+0x87` of the entry the seat's clip `+0x1D9` names (`BattleActionHost::staged_art_record_flag`).

### The after-image ghost walk (`FUN_80049348`)

The anim tick keeps four 32-deep per-actor **history rings**, shifted one slot per frame with slot 0 taking the live values (`0x80047E58..0x80048060`):

| Ring | Actor offset | Contents |
|---|---|---|
| Position | `+0x4C` (8-byte stride) | per-frame position |
| Anim cursor | `+0x17A` | per-frame cursor |
| Clip record | `+0x234` | committed clip record |
| Anim id | `+0x1FB` | party = `+0x1D9`; monster = `clip_tag + 0x10`, or `0x11` when record flag `+0x87` is set |

The per-actor draw tick `FUN_800480D8` runs `FUN_80049348`, which draws **two ghosts** of the actor's own mesh from the rings.

**Spacing.** `step = 8 / actor[+0x21D]` (monster seats double it), at ring depths `step` and `2*step`. The trail stretches exactly when slow-motion drops the rate (quarter speed → depths 4 and 8).

**A ghost past a loop window reads the live lap count.** The walk decodes the ring's cursor through the ordinary draw, whose blend on the window's last frame (read off the clip record, `0x80049A30`, which a module can move after the ring took the entry) tests the actor's loop counter `+0x21B` as it stands now (`lbu v0,0x21b(s3)` at `0x80049A44`): back to the window's first frame while laps are left, on to the next frame once they are spent. The port decodes that cursor again on the live player (`MonsterAnimPlayer::window_end_pose`); Dark Typhoon's caster and Hyper Wave's are the cases. Grade `disassembly` + `capture`.

**A hidden body has none.** The tick reaches the walk only past its word-zero test (`bne v0,zero,0x80048244` at `0x800481CC`), so a cast module's hide (`+0x04 = 0`, `+0x21C = 0xFF`) takes the ghosts off with the body. PROT 0947 hides its caster on arm 2 and then flies the camera past where it stands.

**Nor does a body behind the eye.** The render dispatcher `FUN_8001ADA4` calls the draw tick only for a node whose view depth `+0x34` is above `0xA0` (`slti v0,v0,0xa1` at `0x8001AEE8`, the battle body's arm), so the near reject that drops the body drops its ghosts with it. PROT 0910's creature stands behind the camera from arm 10 on: a `--ghost-trace` recording of `s88` draws its two ghosts on every frame of arm 9 and none from arm 10's first, with its clip, ring and rate unchanged. The port gates the ghost plan and the frame cost's ghost count on the same test (`World::battle_body_dispatched`), and counts no ghost of a retired seat. Grade `disassembly` + `capture`.

**A shattering body's ghosts shatter.** The walk re-draws through the node, whose `+0x7A` it leaves alone, and `FUN_80048A08` routes every object of a node with a non-zero `+0x7A` to the shatter renderer `FUN_80029888` (`0x80048EE0..0x80048FC4`). That renderer reads the ghost word's mode byte itself: bit `0x80` raises ABE on every packet and the low bits pick the rule (`0x80029A84..0x80029AB0`), so the shards stay additive; it has no bank 2 and no `NCLIP`.
PROT 0914's creature shatters through arm 14 with its after-images on, and a ghost drawn whole stood as an olive copy of Gola Gola across the shot where retail's shards have flown off it. Both hosts build a shattered ghost through the same kernel (`BattleGhostDraw::shatter`): the native window at the ghost's pose, the browser page from `play_battle_actor_ghost_shatter`, the kernel's corners over the bound mesh posed with the ghost's pose and drawn de-indexed in the ghost's place, as the page draws the body's own shards. Grade `disassembly` + `capture`.

**Gate.** Ring id `> 0x10` (`sltiu 0x11` at `0x80049460`). The anim tick stamps the ring id from the committed record's own bytes, never from staging state:

- A party seat copies the committed dynamic slot `+0x1D9` (`0x80047FCC`). A party art materialises at dynamic slot `0x10`, except the `0x1A` / re-staged-`0x10` commits, which land at `0x11`. Party mesh ghosts therefore belong to the **SpecialStarter dash** and to **chained** arts (a re-staged `0x10`); an ordinary art swing leaves the 2D weapon trail instead. Capture `battle_melee_hit_spark` holds Vahn at `+0x1D9 = +0x1FB = 0x11` mid-Somersault with his ghosts drawn, and Gimard at ring id `0x10` with none.
- A monster seat stamps `record[+0x77] + 0x10`, or `0x11` when the record's `+0x87` solo byte is `1` (`0x80048044..0x80048060`). A monster ghosts only on a clip whose record carries a non-zero `+0x77` or `+0x87 == 1`: the solo / special entries (Tetsu's tag-`0x0F` special carries both; Gobu Gobu has none). No idle entry qualifies, so an idle or walking monster never ghosts. Not "any non-idle clip tag": see [re-do-not-re-walk.md](../reference/re-do-not-re-walk.md#battle--arts--level-up); disc census `crates/engine-battle/tests/battle_afterimage_gate_real.rs`.

**The ring is cleared at each art.** A party seat's art-bank install (staged id `>= 0x10`) zeroes the seat's whole ring id column before the shout (`sb zero,0x1fb(v0)` over `0..0x20`, `0x8004BCD4..0x8004BCE8` in `FUN_8004AD80`), so every entry fails the gate until the passes after the commit refill it: an art's ghosts go out at the next art and come back one ring depth at a time. A `--ghost-trace` recording of Tri-Somersault (`battle_jou_party_vahn_tri_somersault_super_open`) drops both ghosts at the `0x1E` / `0x1F` boundary, brings the depth-`4` one back three passes in and the depth-`8` one seven. The port marks the history ineligible at the same install (`World::commit_staged_battle_anim`). Grade `disassembly` + `capture`.

**Colour.** The body's texture modulated by the ghost colour, added over the frame - not a flat fill. The walk changes two words of the render node and calls the ordinary object draw: the colour word `+0x74 = rgb | 0x85000000` (`0x800494A4..0x800494C4`) and the weight `+0x78 = 0x1000` (`0x800493D8`). The draw wrapper `FUN_80043390` decodes the mode byte:

| Bit of `0x85` | Effect | Site |
|---|---|---|
| `0x80` | the GP0 ABE bit on every packet | `0x80043510` |
| `0x01` | ABR mode 1, `B + F` | `0x80043504` |
| `0x04` | prim bank 2 (`0xA0` into the handler table `0x8007657C`) | `0x800434D8..0x800434E8` |

Bank 2 is the tint bank (bank 1) with two handlers swapped. Kinds `12..=17` share bank 1's entries, and kinds 18 / 19 (the two gouraud-textured extended kinds) take single-colour handlers at `0x800457C4` / `0x80045988`: one DPCS on the prim's colour word, then a `0x24` `POLY_FT3` (`0x800458E0`) or its quad twin. Every textured kind stays textured. With the weight at `0x1000` the DPCS output is the far colour, which the wrapper loads from the colour word's RGB, so the packet colour is the ghost colour and the GPU draws `texel * rgb / 128`.

`battle_melee_hit_spark` shows it: Vahn's two ghosts carry his texture's light and dark (skin reads near `(132, 49, 41)`, the vest near `(66, 8, 8)`), where a flat fill of the second ghost's `0x50/0x20/0x20` would read one colour throughout.

The base colour is per character, from the SCUS word table `0x80076908` (Vahn red `0x60/0x30/0x30`, Noa green, Gala blue; monsters `0x80076914` olive `0x50/0x50/0x30`), stepped down `0x101010` per drawn ghost. The ghost links twenty ordering-table buckets deeper than its own corners put it: the table base moves `0x50` bytes, twenty word slots (`FUN_80048A08`, the `+0x10` bit-`0x800000` arms at `0x80048E60` and `0x80048FEC`; [renderer port](renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).

**The commit pass stamps the new clip.** The anim tick's natural-end commit (`jal 0x8004AD80` at `0x80047B54`, which stores `+0x1D9` at `0x8004BDE0`, behind an art install's ring clear) runs ahead of the ring shift (`0x80047E58`) and of the id store (`lbu 0x1d9` / `sb 0x1fb` at `0x80047FCC..0x80047FD4`; a monster's record pointer is reloaded at `0x80047B60` before its bytes are read at `0x80048044`). So slot 0 of the pass that commits a clip holds that clip's id, not the one it left.

The same recording reads it: the Somersault's install pass is frame `1547`, the depth-`2` ghost draws in `1549` and `1550` and both from `1551`; the plain swing that follows commits in `1533`, which still draws two, `1534` draws one at depth `2` (the rate is back at `8`, so the walk samples depths `1` and `2`) and `1535` none. Stamped with the clip the pass left, the port's ghosts came and went one pass late. Port: `World::show_committed_first_keyframe` re-stamps the front entry's id with its pose. Grade `disassembly` + `capture`.

**Port.** Kernel `engine-battle::battle_afterimage` (schedule / gate / colour law, file `crates/engine-battle/src/battle_afterimage.rs`), history ring on `Actor::battle_pose_history`, plan API `engine-world-views::battle_draws::battle_ghost_draws`.

**The ring's clock.** Retail's ring takes one slot a battle frame and the walk reads slot `step` itself, with slot 0 the live frame (`+0x1FB + s0`, `+0x4C + 8 * s0`, `+0x17A + 2 * s0`, `0x80049454..0x800494A0`). `battle_melee_hit_spark` shows the cadence: Vahn's cursor ring steps `12` a slot at frame step `3` and `8` at step `2`, one whole battle frame per slot at rate `4`, and his position ring climbs `5` / `3` units a slot.

The node tick shifts the ring after the pass's root motion (the shift at `0x80047E58`, the root-motion product at `0x80047D20..0x80047E18`), so slot 0 pairs the position the body draws at this pass with the cursor it was posed at. The engine pushes its history inside the anim walk, ahead of the pass's root motion (`World::tick_battle_anim_pass`), and re-seats each pushed slot's position once that motion has run (`BattleState::ring_pushed`).
Pushed with the position the pass started from, every ghost stood a pass further back along the walk than its pose: `battle_korb2_kemaro_strike`'s walk back read `.973` and reads `.993` on `--retail-steps`, King Frog's and Flip Frog's `.982` / `.980` read `.994` / `.993`.

**A cursor past its clip's end decodes off the live clip.** The ring holds a cursor, not a pose,
and the walk decodes it at draw time (`FUN_80049348` through `FUN_8004998C`). A cursor on its
clip's last key tweens toward the first key of the clip the actor has queued *now*, so a ghost
of an ended swing leans into whatever its body is about to play, where the pose stored at push
time leaned into the older choice. The ring entry a commit stamps also takes the new clip's morph
weights at cursor `0`. Port: `World::battle_ghost_pose` over `BattleGhostFrame::last_key`.
Grade `disassembly` + `capture` (a `--ghost-trace` of `battle_jou_kemaro_v3_strike`, `.9885` to
`.9991` strict).

The same capture's red figures are those ghosts, not a hit tint: its ordering table carries Vahn's two ghosts as `POLY_FT4` packets of code `0x2E` (semi-transparent, modulated) on texpages `0x38` / `0x39` (ABR `1`), coloured `(0x60, 0x30, 0x30)` and `(0x50, 0x20, 0x20)` after the DPCS rounding, while the struck Gimard's tint words read neutral (`+0x04 = 0x20080200`, `+0x0C = 0`, `+0x21C = +0x21F = 0`, node `+0x74 = 0x808080` with the distance fade's `+0x78 = 0x350`). Because a replay's ring runs on its own frame step, the depth a ghost is read at names another keyframe than the capture's (the capture's passes ran step `3`); the retail comparison seats the displayed frame's ghosts from the capture's ring ([retail-compare](../tooling/retail-compare.md#battle-states)).

The port's ring takes a slot each anim pass - a vsync on the per-vsync cadence, a battle frame on retail's - so the plan reads slot `depth * frame_step` on the first and `depth` on the second (`World::ghost_ring_slots_per_frame`), slot 0 the live frame, and a ghost stands `depth` battle frames back on either. The ring keeps 32 battle frames at up to four vsyncs each. `cort_guilty_cross_mid_cast` shows the depth: Cort's ring holds cursors `142, 136, 130, ..` six apart a frame, his two ghosts sit `4` and `8` frames back, and read a vsync a slot the ghosts' claws swept out past the body where retail's sit inside it. The weapon trail does not read the ring: its sweep re-decodes the clip at rewound cursors ([below](#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)).

- Both hosts draw a ghost through the body's own textured path, as retail does: the body's mesh at the historical pose with ABE and ABR 1 ORed into every prim's TSB (`battle_body_blend::apply_body_blend` with `battle_afterimage::GHOST_ABR`), and the ghost colour staged as a full-weight per-draw cue (`ghost_far_colour`), the port's seat for the DPCS far colour.
- The native window re-poses and uploads the mesh each frame (`build_battle_ghost_uploads`); the browser play page keeps two per-actor ghost mesh copies and poses them from `play_battle_actor_ghost_pose`.
- A ghost is single-sided, as the live body is. The walk's draw word is the base word with `0x85000000` ORed over it (`0x800494AC..0x800494C4`), never the double-sided bit `0x08000000`, so `FUN_80043390` keeps the full winding mask and the bank-2 leaves skip back faces (`bltz` on the masked `NCLIP` at `0x8004586C`). Both hosts stage `BattleGhostDraw::nclip_mode` on the ghost draw (the native window's per-draw NCLIP word, the play page's placement `nclip` from `play_battle_actor_ghost_nclip`). Drawn both-sided, the far shell added over the near one: `battle_melee_hit_spark`'s ghosts read about twice retail's contribution over the background (`image` `1.000`, `cort_guilty_cross_mid_cast` `1.000`).
- A ghost wears the clip morph of its own frame. The walk swaps the node's entry `+0x4C` and cursor `+0x68` to the ring's before each `jal 0x80048A08` (`0x8004950C`), and the draw's blend `FUN_800495C8` reads those two (`lw v0,0x4c(s8)` at `0x800495FC`, `lhu v1,0x68(s8)` at `0x80049634`), so the [clip-morph lanes](../formats/monster-animation.md#clip-morphs-fun_800495c8--fun_80049858) are weighted at the ghost's cursor, not the live one.
  The history frame keeps its lanes and weights (`BattleGhostFrame::morphs`) and both hosts blend them into the ghost's mesh (`World::battle_ghost_morphed_tmd`; the page through `play_battle_actor_ghost_morph`).
  Caruban's Flap stretches its wing by a lane: drawn from the rest mesh, the two ghosts of the swept wing stood folded inside the body, where a retail `--ghost-trace` recording of `battle_rikuroa_caruban_strike` draws them at depths `2` and `4` across the whole sweep. Grade `disassembly` + `capture`.
- The ring carries no rotation: the walk swaps the node's position, cursor and clip record and keeps its live rotation trio, so both hosts turn every ghost by the body's live facing `+0x46`, as the body itself turns.
- Nor a matrix of its own. The walk re-runs the body's draw `FUN_80048A08` on the live node, which builds its matrix from the whole rotation trio `+0x24..+0x28` (`jal 0x80026988` at `0x80048A60`) and scales it by `+0x72` (`0x80048ABC..0x80048B18`), so a pitched, rolled or scaled body's ghosts tip and scale with it. Under PSX mode the native window places a ghost's corners as it places the live body's (`ActorGtePlace::battle` over `battle_body_gte_inputs`, at the ghost's ring position); placed on the `f32` skin with the facing alone they stood a rounding off the body's own placement (`korb2_kemaro_strike` on `--retail-steps`). The browser page places them through the same kernel (`play_battle_actor_ghost_exact_positions`).
- Both hosts' additive passes deliberately pass on **equal** depth (coplanar decals), so each carries retail's deeper-bucket ordering explicitly; otherwise a ghost coincident with the live body would wash the whole mesh additive. The native window scales each ghost uniformly about the eye until it sits past the body (`battle_afterimage::ghost_eye_push_scale` in the redraw pass). The play page draws ghost placements with a strictly-nearer depth test (`strictDepth` → `gl.LESS`). Either way the live body hides the overlap and only the separated trail shows.

**The walk keys on the seat, not the actor's kind.** Its depth and colour rule reads
the node's category (`sltiu v0,s3,0x3` at `0x8004938C`): `3` and up walks as a
monster, depths doubled (`0x8004941C..0x80049428`) and coloured from `0x80076914`. A
summoned creature stands in category `7`, so it ghosts as a monster although it is
none (`World::battle_seat_walks_as_monster`); a `--ghost-trace` of Rogue Flame
ghosts its standing-in golem on every frame of arms 6 and 7. The ring stamp that
gates the walk keys on the seat the same way (`sltiu v0,s1,3` at `0x80047F10`): a
seat `>= 3` stamps the record's `+0x77 + 0x10`, or `0x11` under its `+0x87` solo byte.
Grade `disassembly` + `capture`.

## Tint and blend

### How the tint words reach the pixel

The tint pass `FUN_8004A908` packs the actor's `+0x04` lanes (`>> 2`) into the render node's `+0x74` colour word, and copies `+0x0C` into the node's `+0x78` whenever it is non-zero (`0x8004AA24..0x8004AA70`). With `+0x0C == 0` it derives `+0x78` from the transformed depth instead - the [distance fade](#the-distance-fade).

The draw pass `FUN_80048A08` then stages the two words as the GTE far colour and `IR0` (`gp[0x9D8]` / `gp[0x9DC]`, `0x80048BEC..0x80048C00`) for the actor's prims. The prim's **modulation** colour becomes

```
baked + (tint - baked) * blend / 0x1000
```

and the GPU still multiplies the texel through it (`texel * colour / 128`). A hit is the actor's own texture pushed toward the element colour, never a flat silhouette. `IR0` is loaded bare, so the item / spirit cue-group flash's `0x2000` extrapolates past the far colour until the DPCS output clamp bounds it.

Facts pinned by capture and data:

- `battle_gimard_tail_fire_a` / `_b` (Tail Fire striking Vahn) hold `+0x21F = 1`, `+0x0C = 0x1000` and a red `+0x04` word eight lane-units apart between the two frames (the arm-0 ease at `1 * 8` per frame). The struck Vahn reads red `160..248` over green / blue `8..80` across his texture.
- The impact table's five words are red, two blues, a violet and white (`0x801F53D4`, parsed by `legaia_game_tables::move_power::parse_impact_effect_table`).
- `battle_ropeway_party_gala_flying_knee_late` (Gala's Flying Knee on a Killer Bee) puts no tint on either monster seat: a store watch on seats `3` and `4` (`+0x04`, `+0x0C`, `+0x21C`, `+0x21F`) logs only arm 0's pass over a neutral word (`0x8005059C`) and the selector clear (`0x80050210`) every pass of the film. The orange on the bee in its first frames is the hit sparks over it, not the body's colour.
- A colour word of `0` is the summon-hide's "not drawn" value (`FUN_800480D8`'s word-zero arm), not a black tint.

**Engine.** Both hosts render the whole tint pass through the per-draw depth-cue seam, one rule for every writer. `World::battle_actor_draw_plan` runs `engine-battle-vm::battle_actor_tint` (the port of `FUN_8004A908`) and the draw tick `engine-battle-vm::battle_actor_tick` (`FUN_800480D8`) per body per frame; both hosts take the far colour and `IR0` from it and skip the bodies it does not draw.

The capture / defeat fade (`+0x21C == 2`, arm 2) additionally ORs `0x81000000` into the node's mode word, so the fading actor draws additive (ABR 1, `B + F`). `BattleActorDrawPlan::semi_mode` decodes that top byte and `apply_body_blend` (`engine-battle::battle_body_blend`) raises the blend on every stream the body draws, on both hosts. The fade takes the tint cue only while its word raises ABE (`tint_cue_applies`), so it is never drawn as an opaque black silhouette, and the body drops out once its lanes reach zero.

The one fading body that draws on past its lanes is the lone monster of a scripted fight, which the draw tick's grey gate stamps (`FUN_800480D8`, `0x800481D4..0x800482DC`). The stamp is a whole-word store of the opaque `0x00808080`, made before the draw and undone by the pass's re-tint after it, so the draw takes the cue at the weight the node keeps: arm 2 writes the blend word `0x1000` every pass and the plain arm carries it into `+0x78`, where the no-lanes arm leaves it once the lanes are spent (a `--watch` on a killed monster's node reads `0x1000` from the fade's first pass to its last drawn frame). The body therefore draws whole in the stamp's grey, opaque; the plan marks such a draw `grey_stamped`, and `tint_cue_applies` takes the cue for it.

The near-camera ghost pass writes the same top byte: it clears `0x83000000` on every seated body it does not ghost. Retail's frame driver runs it first and the presentation tick after it (`jal 0x8004DC68` at `0x80047124`, `jal 0x80050120` at `0x8004712C`), so arm 2's OR is what the draw reads. The port's tint pass runs inside the tick, ahead of its ghost pass, so `World::tick_battle_camera_ghost` puts the fade's bits back on every body in arm 2 - without that the fading body drew opaque (`rim_elm_gimard_seru_capture_before`'s Gimard, rising for the absorb, drew solid and dark where retail's shows additive).

A killed monster also **sinks** while it fades: the same arm adds `(record[+0x1F] * step) >> 2` to its height `+0x36` each pass and stores `1` into its render node's `+0x42` (`0x800504AC`). That halfword sends every object of the body through `FUN_80048A08`'s clipping arm (`FUN_8001C204` then `FUN_8002735C`, `0x80048E84..0x80048FE4`) under object-effect row 0, which battle setup seeds as the floor's half space (`lo = -0x7FFF`, `hi = 0`; [renderer](renderer/mesh-leaf.md#what-a-raised-0x42-draws)). So the body goes down through the stage floor and is gone once it is wholly below.

The clipping renderer sets the blend its own way. The dispatcher ORs the word's ABR over each page's, but `FUN_8002735C` builds each packet's command from the group's mode byte `& 0xF6`, raising `0x02` on the word's bit 31 (`0x80027480..0x800274B0`), and its clip `FUN_80027F00` writes each page word as `(page & 0x19F) | rule << 5` (`0x8002810C..0x80028124`), the rule being the word's bits 24/25 under bit 31 and `0` otherwise.

So a sinking body's semi-transparent groups blend at the fade's `B + F` whatever their own rule, and a raised summon creature's opaque word draws them at `B/2 + F/2`. `retail-exec`'s `tmd_render` differential holds every packet's command and page word to the kernel (`battle_body_blend::table_page_word`, `table_packet_code`) under a varied word. Both hosts draw such a body by it (`BattleActorDrawPlan::apply_body_blend_on`, `apply_body_blend_color_on`) and leave bank 2's flat packets to the dispatcher, since the renderer has no handler banks: a raised body keeps its Gouraud corners under a bank-2 word.

Both hosts stage the clip per draw from `engine-world-views::battle_draws::battle_actor_floor_clip` (the page through `play_battle_actor_floor_clips`), and both place a body's height with the frame flip (`T(F pos)`), so the sink lowers it.

#### The distance fade

With no blend running the pass still writes both words.

- **Inputs.** View depth `a3 = node[+0x34] / 16` (the `MVMVA` of the node position, `FUN_8003D344`) against `a2 = radius / 2`. The radius is `*(actor[+0x22C]) + 0x58`: `640` on the party seats (`1024` on Terra's, `0x80051528..0x80051538`, which also sizes her ground shadow), the record size class `<< 5` on a monster, and on the seated creature (seat 7) the cast record's byte `+0x1F << 5`, which the seat installer stores (`0x801F1DE4..0x801F1DF0`). Cort's Juggernaut reads `+0x58 = 0x380`, so under the raised `ctx+0x243` its plain arm weighs `a2 << 2 = 0x700`; read at the party seat's `640` it capped at `0x500` and drew the body two levels darker per channel (`chitei2_cort_pre_mystic_circle__AD`).
- **Near body** (`a3 < a2`): its lanes at weight `a3 * 4`.
- **Far body:** each lane scaled by `a2 / a3` (floored at `4`) at weight `3 * (2*a3 - a2)`, saturated at `0x1000` - pushed toward a darker copy of itself.
- **Outdoor stages.** On the thirteen outdoor stages (`DAT_8007BDA8`, the `DAT_80078C1C` table) a grey result is complemented and its weight divided by eight, so the far body brightens a little instead.
- **A shown seat starts neutral.** A cast module that shows a hidden row stores the whole word `0x20080200` beside `+0x21C = 0` (PROT 0928 `0x801F7F74`, 0929 `0x801F6D34`, 0930 `0x801F6CAC`, 0921 `0x801F7470`). Left on a hide's zero, the word eases up from black and an outdoor stage complements it: Meteor Cluster's row, `0x4000` out, stood a few percent too bright for the ease.
- **Then** the `+0x16E` status colours (`0x1` → `0xFF2020`, `0x2` → `0xFF0420`, `0x380` → `0xF020F0`, weight `0x800`), bit 26 of the word, and the `+0x226` additive fade.

The view depth is one row of the battle camera: `R * (4p - 4*focus) + tr`, with `R = Rx(pitch) * Ry(yaw)` over the camera trio `0x8007B790` and translation `0x800840B8` (`battle_cam_script::battle_view_depth`). It reproduces the stored `+0x34` of 296 of 379 captured bodies to within two units (341 within 32); the rest read as states where the camera or the body moved after the draw.

Over the 97 catalogued battle states, recomputing the pass from each seated actor's fields reproduces the stored `+0x74` / `+0x78` exactly for 258 of 266 drawn bodies, 54 of them on the distance-fade arm (e.g. the Tetsu command menu's monster at depth `9098`: colour `0x48` a channel at weight `0x990`). The eight that differ are frames where a later writer touched the node after the draw.

**The seated words.** The stage loader `FUN_800513F0` writes every occupied seat's `+0x04` before the tint pass first runs on it: `0x20080200` on a party seat (`0x800515F4`), `0x10040100` on a monster seat (`0x80051874`). Arm 0 then eases each monster from half brightness up to neutral, `8 * dt` lane units a pass, so a monster at a battle's start draws its lanes climbing for a second while the party draws lit. A body seated at zero instead climbs from black over twice the span: `s5_tetsu_battle`'s Tetsu read lanes `0x188` on the displayed frame where retail's had reached `0x200`, its packets one to two 5-bit steps dark. Port: the stage load (`World::run_battle_stage_load`), constant `battle_formulas::MONSTER_SEAT_LANES`.

**Bystander dim.** A clip commit whose header byte `+0x87` is non-zero calls `FUN_8004E13C` (`0x8004BE28`), whose loop over pool slots `0..7` (`0x8004E15C..0x8004E24C`) raises `+0x21C = 1` on every live body but the acting seat `ctx[+0x13]` and its target `+0x1DD`, leaving any other arm in place. A group target undoes it on its own side: `+0x1DD == 9` zeroes the monster seats' byte, `8` the party seats'. `FUN_80050120` arm 1 eases those lanes toward `0x20` at rate `4` under weight `0x1000`, and the rate restore `FUN_801E93C8` drops every `1` back to `0`, after which arm 0 walks the word home.

So every monster cast and solo strike and every party art darkens its audience: `battle_tower_guardian_windhash_mid_cast` holds lanes `0xE0` on three bodies, `battle_korb2_aluru_cannon_mid_cast` `0x100`. Port `World::sweep_solo_bystanders`, over `battle_formulas::solo_commit_state`.

**Cursor dim.** `+0x21C == 0xC8` (the target cursor's non-pointed monsters) is its own arm: colour `0x010101` at weight `0x1000`, unless the seat's formation cell (`0x8007BD09 + seat`) holds monster `0xA8`, which reads as a black silhouette. Both hosts draw it as the pass computes it (`BattleActorDrawPlan::tint_cue_applies`); the pointed-at flag `5` takes the pass too and does not pulse: the tint SM `FUN_80050120` has no arm for it (its jump table sends `5` to the default store, which writes the colour word back unchanged), so the body draws on the stamped neutral `0x20080200` at weight `0x1000`.

PROT 0918's arm 16 raises the flag on Kemaro's victim (`+0x04 = 0x401004`, `+0x0C = 0x1000` in a retail RAM image of arm `0x12`), and retail draws the body as a dark silhouette through arms 16 to 19, where a cursor cue at weight `0.55` left it textured: arm `0x12` reads `.638` on the Gobu Gobu film with the cursor cue.

The target cursor draws the same: on a retail three-monster cursor (rugi: Barra, Barra, Slippery, the cursor on Slippery) the two dimmed Barras are black to the pixel, and the port's frame matches them (`retail-compare` image `.997`).

#### The near-camera ghost pass (`FUN_8004DC68`)

The tint pass takes the colour word's top byte from the pool actor's `+0x8` word (`0x8004AA44..0x8004AA50`), and that byte is the draw's mode: bit 31 raises semi-transparency, bits 24/25 pick the blend rule. `FUN_8004DC68` owns those bits. The frame driver `FUN_80046A20` calls it once per battle frame (`jal` at `0x80047124`, between the camera update and the tint SM `FUN_80050120`). It only ever sets or clears `0x83000000` - mode `3`, `B + F/4`, a faint ghost of the body (`ghidra/scripts/funcs/8004dc68.txt`). The reference point is the camera, not an actor, and the effect is translucency, not dimming.

- **Near the camera.** It forms a point on the view axis: the focus trio `0x80089118` / `0x80089120` pulled back by `dist * 25 / 128` along the yaw `0x8007B792`, `dist` being the eye depth `0x800840C0`. For each of pool slots `0..=6` it measures the planar distance to that point (the sum `|dx| |sin b| + |dz| |cos b|` over the `FUN_80019B28` bearing `b`). Within `dist / 4` a body ghosts.
- **Which pose.** `FUN_8004DC68` sits in the controller node `FUN_80046A20`, ahead of the walker task `FUN_8002149C` in the node list, so it reads the pose the walker left on the pass before, and the frame draws under the pose one pass newer. Over the captured strike band, 24 bodies have a test that parts between the RAM's pose and the pose one increment back, and `+0x08` follows the older pose on all 24. A body therefore goes translucent a pass late on a camera that is closing on it: `battle_map01_frog_strike`'s left Lippian draws opaque on the displayed pose, which alone would ghost it (reach `1214`, radius `1228`), and is ghosted by the two tables after it. `World::tick_battle_camera_ghost` runs ahead of the camera step for this reason.
- **Exceptions to that.** No ghost if the body is the acting actor; the command-flow byte `ctx[+6]` is below `0x1F` or one of `0x32` / `0x6E` / `0xFE`; the action state is below `0x0B`; or it is the actor's target while `ctx[+6]` is `0x64` / `0x65` (or `0xFF` with the actor's category in `1..=3`).
- **Whole-side scopes** clear a side: target byte `8` keeps the party's bits, `9` keeps the monsters', anything above clears both.
- **Nothing ghosts** during a run (category `5`), on a pre-emptive round (`ctx[+0x290] == 1`), in action state `0x0B`, or after the battle ends with `ctx[+0x26B]` raised.
- **Magic casts** (action states `0x28..=0x2E`, `MagicCastBegin` through `MagicExit`) ghost the caster's whole side, then clear the caster and its target: the allies fade while the spell plays and the one it lands on stays solid.

The action SM's `0x5A` end-of-action sweep clears the bits on every slot (`0x801E6478`), and `FUN_801D5854`'s out-of-range guard does the same through `FUN_801DB9C4`.

**Driver gate.** The driver skips the call while `gp[+0x330]` is non-negative (`lb` at `0x800470EC`). That byte is `0x8007B648`, the battle-load stage `FUN_80046A20` hands to the loader `FUN_80052770` while it is below `0x80` (`0x80046EEC..0x80046F08`). It reads `0xFF` in 59 of the 60 battle-mode (`0x15`) mednafen library states and `0x84` in the other, so the pass ran on every one of those frames.

**The summon flash.** A lone caster's summon `0x34` walks the camera onto the monster it targets, and in retail that body vanishes rather than ghosting: a RAM read on `party_basic_attack_vs_gobu_gobu`'s `0x86` film (flow `0xFF`, state `0x34`, Vahn `+0x1DE = 2` on target `3`) holds the monster's `+0x8` clear and its colour word neutral, so the target rule keeps it solid, and what removes it is the dispatcher's near reject once its view depth falls under `0xA1` (`battle_actor_tick::NEAR_REJECT_DEPTH`; about `24` on that read's pose). The port computes the same depths (`110`, then `24` on retail's two poses), so a film frame that still shows the monster is the pose a pass behind, not a ghost-pass defect.

**Measured.** Recomputing the pass from RAM over the catalogued battle states reproduces the stored bits on 277 of 279 seated slots. The two misses are bits set where the pass would clear them (action states `0x1E` and `0x35`, flow `0xFF`).

`battle_tunnelc_xain_bloody_horns_mid_cast` shows Noa ghosted where the engine draws her solid. A breakpoint probe on the pass (entry `0x8004DC68`, and `0x8004712C` after it) holds her `+0x8` clear in the state's RAM and sets it on the first pass after the state, which reads the RAM's own pose (yaw `2986`), and on every pass after that as the cast camera swings on. She stands within a few units of the `dist / 4` radius there, so one pass's pose decides her.
The displayed frame is older than both and shows her ghosted, so the pose its bits were computed on is one the RAM no longer holds. Walked back along the RAM's tween table it reads yaw `2578`, where she clears; the walker tasks the actor pool still holds name it instead, chained one pass past the displayed pose (`3100`) to yaw `3090`, where she ghosts ([retail-compare](../tooling/retail-compare/divergence.md#which-pose-names-a-strike-captures-ghost-bits)). Grade `capture`.

The draw is not what parts there: the engine's frame ghosts the body its pass flags, Vahn (pool slot `0`, `+0x08 = 0x83000000` in the RAM and in the engine), as retail's ordering table does (his packets on CLUT row `481`, texpage `0x79`, ABR `3`, flat codes `0x2E` / `0x26`), and Noa's are on row `482` (slot `1`), ghosted in the displayed table (`0x7A` / `0x7B`, flat) and opaque in the one the CPU is still building (`0x3A`, `0x34`).
Her bit flips across passes because the walk-arm follow is re-armed every pass with a new endpoint, so the yaw does not run one way: a retail film of the same cast (`tunnelc_xain_strike__5C`, `cam.csv`) steps it `3331`, `2974`, `3226`. Walking the RAM's table back (`2578`) is a pose that follow never stood on; a re-armed pose near `3070` puts her `43` units inside the radius, as the displayed table has her, and so does the walker tasks' `3090`.
The overlay code holds no other writer of the mode word: every resident and on-disc image stores `0x83000000` only from `FUN_8004DC68`. Grade `capture`.

**The party-art "beam".** In the party Tactical Arts captures a large translucent purple band sweeps across the frame, in a different place in each of the two framebuffers. It is this pass, not an effect: a body standing beside the camera drawn ghosted. Rasterising the state's ordering tables (`scripts/mednafen/ot-raster.py`) puts the band in them, as textured packets of the body's own mesh on texpage `0x75` / `0x7C` (ABR `3`):

- `battle_rikuroa_party_vahn_chain_open`: the second monster (`0x1C`, pool slot 4, `+0x08 = 0x83000000`, mesh `+0x230` on its battle TMD). Its purple band is the TMD's own semi-transparent wing panels (codes `0x26` / `0x2E`, palette `0x7902` on CLUT row `484`), with the opaque body faces (`0x7900` / `0x7901`) ghosted beside them as the dark red strip along the band's edge.
- `battle_ropeway_party_vahn_slash_kick_mid`: Gala's body (pool slot 2, CLUT row `483`) behind the camera, a fan of large panels over the sky. They cover most of the frame on both sides: none of them fails the polygon-size limit or the near cut on the engine's seat of the displayed pose, and the retail frame carries their light over the same region, in flat colours ([below](#the-near-camera-ghost-pass-fun_8004dc68)).

The band moves from one buffer to the next because the strike's recover glide turns the camera about `70` yaw units a pass while the panels stand within a few hundred units of the eye, so a pass of yaw moves them a third of the screen. The same nearness puts the wing panels' corners hundreds of pixels apart: the GPU's polygon-size limit decides which of them draw, and a corner a few units off retail's drops a whole panel. Grade `capture` (ordering tables, packet CLUT / texpage, mesh owner by `+0x230`, the forward walker read by a PCSX-Redux probe).

On `battle_rikuroa_party_vahn_chain_open` the panels the engine leaves out of the displayed frame are not a question of which size rule runs. They are `POLY_FT3` packets, so the quad halves never arise, and the one that would cover the band's top-left corner has a corner at view depth `84`, under the divide's cap (`H / 2 = 128`), which lands at `SX = -1024` against its neighbours at `35` and `-199`: `1059` px across and `614` down, past the console's limit and past PCSX-Redux's corner-pair test (`SoftRenderer::checkCoord3`) alike.
Retail drew a panel there, so its corners on the displayed pass stood elsewhere, and what stood elsewhere is the body. The capture is two passes into Vahn's walk-in, the make-way countdown `ctx[+0x6D6]` still at `10`, and the action SM's tail steps the second monster `(14, -8)` a pass along its make-way heading ([the make-way step](battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)): its position ring holds `(533, -42)`, `(519, -34)`, `(505, -26)`.
Stood on ring slot `2`, the displayed frame's pair, the whole band draws and the still reads `.986` against `.882` ([retail-compare](../tooling/retail-compare/divergence-field.md#bystanders-the-make-way-step-is-still-moving)). A camera eight yaw units off the walk back drew most of it (`.938`) by moving the eye where the body had not moved. Grade `capture`.

`battle_ropeway_party_gala_flying_knee_late`'s band is the second monster (pool slot 4, CLUT row `485`, `0x2E` panels in the state's older table), and its offset on screen is the displayed pass's eye, not the body.
Hiding seat 4 removes the engine's whole band; seating that body on the RAM's heading or other idle cursors moves the score by a point at most. A grid over the displayed camera finds a ridge (three yaw units trade for about five units of focus) whose best point, yaw `2152` on the walk back's focus `(-71, -45)`, reads `.985` against the walk back's `2143` at `.877`, the band's edge then on retail's to the block.
`2152` is what the walk back gives when the arm before the RAM's reads the heading `822` a retail film shows, an endpoint of `2146`, which the yaw stood above and walked down to `2149`; the walk back keeps the RAM's heading there instead. The ring pose it would rebuild that heading from decodes on the Killer Bee's heading after the hit's re-face (`0x801EEC34..0x801EECBC`), and no ring slot reaches the heading before it: the Bee idles on one looping clip through every record slot the ring keeps. Grade `capture`.

**`ctx[+0x26B]`** is the battle's side-band stream request. `FUN_80055B4C` stores `a0 + 1` there (`0x80055B58`) for the victory hook's win-pose archive and the summon stagers' streams; the stream tick `FUN_801F17F8` clears it once the stream lands (`0x801F19D8`). The pass reads it only with the battle-end signal `0xFE` up, where the request is the win-pose archive the results sequencer also waits on (`0x8004E5C0`). It reads `0` on the one results-frame state (`noa_levelup_banner`). The command-flow byte `ctx[+6]` reads `0x1E`, `0x28` and `0x14` in the library's command-band and round-start states, and `0xFF` in every state of a running action.

**Engine.** `engine-battle-vm::battle_action::camera_ghost_pass` is the kernel. `World::tick_battle_camera_ghost` runs it every frame after the battle camera tick, converting the engine's compacted seating to retail's fixed pool slots, and keeps the word in `BattleActor::flag_word`. `battle_actor_draw_plan` hands that to the tint pass as its top byte (`BattleActorDrawPlan::semi_mode`). Both hosts draw the ghost: `engine-battle::battle_body_blend` ORs the word's ABE / ABR into the body's TSB words, as `FUN_80043390` does into its packets.

- `ctx[+6]` is the engine's flow mirror `BattleFlowState` (the selection band byte for byte) while the command band runs, `0xFF` while the action SM owns the round, and `0x14` before the first round executes. Retail's one-frame `0xFE` hand-off has no engine frame.
- `ctx[+0x26B]` follows the measured span, since the engine streams nothing. On `rim_elm_gimard_victory` the request rises with the battle-end signal (v322) and clears 28 vsyncs later (v350); the phase walk's own two CD waits then run the rest of the 80-vsync load hold (`autorun_victory_timeline.lua`, columns `req26b` / `prog26c`). Bodies near the camera ghost again for the last 52 vsyncs, and the engine raises the byte for exactly the first 28 (`VictorySequence::side_band_request_up`).
- The `gp[+0x330]` gate has no engine twin because the engine has no load stage.
- **The pose actor is the acting slot.** The battle-over close-up sits right behind the posing character, well inside `dist / 4`. Retail keeps that body solid because the pass's acting slot `ctx[+0x13]` is the field the results sequencer frames (`noa_levelup_banner`: `ctx[+0x13] == 0`, seat 0's `+0x8` clear, the dead monster in slot 3 the only body near the point). On a win the pose actor is the seat the victory arm left in the acting mirror; while a non-escape `VictorySequence` is armed `tick_battle_camera_ghost` feeds the pass the pose actor. Other party members near the close-up still ghost, as in retail.
- The field's camera-occlusion fade is a separate mechanism and never arms in battle (`field_occlusion::fade_armed` requires `SceneMode::Field`).

**A ghost draws flat.** The tint pass raises bit 26 of the ghost's word (`0x87......`), which sends the body to handler bank 2 (`0xA0`), and that bank's textured leaves write one colour per primitive: the quad leaf `0x80045988` loads the record's first word (`lw s7,0x0(a1)`), cues it with `DPCS` and stores it as the `POLY_FT4`'s only colour (`0x80045B58..0x80045B78`, code `0x2C`); the triangle leaf `0x800457C4` does the same for `POLY_FT3`.
A Gouraud body therefore ghosts in each primitive's first-corner colour, not in its corner gradient. Gala's near panels in `battle_ropeway_party_vahn_slash_kick_mid` carry corner greys `88..128` (the one over the frame's right half is `[88, 128, 88, 128]`), and the state's ordering tables hold her packets as flat `0x2E` / `0x26` in those greys; drawn Gouraud that panel averaged `108` where retail draws `88`, a quarter more light over half the frame.
Both hosts flatten the colour stream through `BattleActorDrawPlan::apply_flat_bank_colours` (the native posed and blended rest meshes; the play page's `play_battle_actor_limb_rgba`, whose key carries the bank). Grade `disassembly` for the leaf, `capture` for the packets.

## Trails and streaks

Three different things trail a battle actor. The after-image ghosts above are copies of the mesh. The two below are 2D primitives: an untextured gouraud band swept behind a blade, and a textured streak tied to a staged move effect.

| Trail | Primitive | Driven by | Routine |
|---|---|---|---|
| Weapon trail | `POLY_G4`, untextured, semi-transparent | committed clip's `+0x77` identity byte | `FUN_8005112C` |
| Move-FX afterimage | one `POLY_FT4` billboard | streak counter `ctx[+0x6C6] >= 0x281`, party | `FUN_801E1AB0` |
| Move-FX ribbon | chained `POLY_FT4` strip | counter `< 0x201`, or any value for a monster | `FUN_801E1D98` |
| Mesh after-image | actor mesh, textured, additive | ring id `> 0x10` | `FUN_80049348` |

### Weapon trail builder (`FUN_8005112C` + `FUN_80048310` + `FUN_800485BC`)

The swept `POLY_G4` streak an ordinary arts swing leaves behind a party character's blade.

**Trigger** (`FUN_8005112C`, called per party seat from the draw tick `FUN_800480D8`). Fires only while the committed action record's `+0x77` clip-identity byte matches a per-character constant, always with **3 control points** (the weapon bone chain `base..base+3`):

| Character | `+0x77` | Base object | Tint |
|---|---|---|---|
| Vahn | `0x29` | `0x0C` | `0x802040` |
| Noa | `0x1E` | `0x04` | `0x80FFC0` |
| Noa | `0x2A` | `0x0A` | `0x208040` |
| Gala | `0x64` | `0x06` | `0x204080` |

**Sweep** (`FUN_80048310`). Saves the anim cursor `actor[+0x68]`, then up to 16 times: re-decodes the pose at the current cursor (`FUN_8004998C`), copies the control points' decoded object positions out of the pose pool (`gp[0xa0c] + 0x6f4`, stride `0xC`) into a 16-step scratch, and rewinds the cursor by `2 * record[+0x78]`, stopping once it is no longer above zero (`0x800483E4..0x80048408`). A cursor of zero captures nothing (`blez` at `0x80048350`).

The walk is in clip time, not in frames. The anim tick moves the cursor `(step * actor[+0x21D] * record[+0x78]) >> 1` a battle frame, so a sweep step is half a vsync of the swing at the normal rate `8`, one vsync at an art's `4` and two at a Super Art's `2`: the trail covers the same sixteen half-steps of the clip however slowly it plays, and holds its shape through a freeze. It never reaches into the clip before: each strike of a chained art commits into the same dynamic slot under the same `+0x77` byte, and each starts its trail from nothing. With at least two captured steps it emits gouraud bands, all semi-transparent and stacking additively:

- segment 0: white → `0x808080`;
- segment 1: `0x7F7F7F` → black;
- then every segment `k` of `n` with the trigger tint faded linearly, `rgb * (n-k)/n → rgb * (n-k-1)/n` (truncating division).

**Band emitter** (`FUN_800485BC`, 275 instructions). Per band:

1. Yaw-rotates the two steps' local control points by `actor[+0x26]` against the sin / cos LUTs (`_DAT_8007B81C` / `_DAT_8007B7F8`, a 12-bit angle **mask** into 4096-entry `s16` 1.12 tables). Negative products take a `+0xFFF` bias before the `>> 12` (round toward zero).
2. Adds the battle slot's world base (`*(int*)(0x801C9370 + actor[+0x5A]*4) + 0x34/+0x38`).
3. Projects each vertex through `FUN_800195A8`.
4. Drops `0x3B808080` packets into the OT - a `POLY_G4`: four-point gouraud, semi-transparent, untextured. `0x808080` is a placeholder the per-vertex fill overwrites; `v0/v2` are the leading step's pair carrying the band's lead colour, `v1/v3` trailing. The OT slot is the average of the four corner depths with the same rounding fixup.

**Port.** Trigger table and sweep / band schedule: `render-kernels::battle_trail`. Projected band packets: `render-kernels::battle_trail` (a gouraud `FlatQuad` through the shared screen-prim pass, ABR 1). `engine-world-views::battle_draws::battle_weapon_trail_draws` runs the same walk: `battle_trail::sweep_cursors` gives the rewound cursors and `MonsterAnimPlayer::pose_at_sixteenths` decodes the playing clip at each, the live loop counter and tween target included.

**Placement.** Each control point is turned by the body's facing and set on its slot's ground base with retail's integer arithmetic (`battle_trail::trail_world_point`: products rounding toward zero, no base height), then projected as the emitter projects it: `FUN_800195A8(point, 1, 1, 0, out x4)` with all four out-pointers on one slot, so the point kept is the last corner, a view unit right and down, through the integer matrix the battle frame loads (`battle_trail::project_trail_point` over `FieldGteView::from_battle_pose`). `battle_trail::band_quads` / `trail_packet` give each quad's `POLY_G4` and OT entry, held to the emitter by the retail-exec differential; a band whose corner sits at or behind the eye keeps the GTE's saturated `SXY`, and the GPU's polygon-size limit drops it.
The kernel is `engine-world-views::screen_passes::weapon_trail_prims`; both hosts reach it through one caller, `engine-screens::battle_fx::battle_fx_prims`. `the_weapon_trail_lands_on_the_body_it_trails` pins a trail point onto the body's own drawn point under both hosts' `f32` compositions.
PROT 0904's Theeder beam projects through the hosts' `f32` battle view (`battle_trail::project_battle_point`), from `engine-screens::battle_fx::theeder_prims`. The bands composite over the scene; retail's OT interleave with scene depth is not reproduced.

<a id="weapon-trail-afterimage-streak"></a>

### Move-FX afterimage streak (`FUN_801E1AB0`)

The streak a staged move leaves is one semi-transparent `POLY_FT4` per emitter call. Its two projection inputs are context words the action effect script's terminator writes: the billboard centre from `ctx[+0x1144]` and the half-width as `ctx[+0x6C6] - 0x200`.

The terminator stages both in one block (`FUN_801DEA50`, `0x801DF284..0x801DF2E0`): `sw` of the move-power record pointer to `+0x1014`, `sh` of that record's `+0x04` to `+0x6C6`, then a four-slot loop writing phase `1` to `+0x24E + i` and the launch position to `+0x1144 + i*8`.

The launch position is not the bare actor position. Retail re-seeds its stack pair from `actor[+0x34..+0x3B]` at the top of every record iteration and runs the scale + facing rotation on it before the terminator test, so the seed loop copies out the terminator record's own placement.

**The emitter's gates.** The phase driver `FUN_801E09F8` runs the emitter only while slot `0`'s phase byte `+0x24E` is `1` and the counter `+0x6C6` was non-zero before the pass's walk (`0x801E0BF4..0x801E0C14`), and only for a record whose `+0x0E` list byte is `0xFF` (`0x801E0C54..0x801E0C5C`). Three records carry that byte: moves `0x1B`, `0x1F` and the unused Freeze Thunder `0x2C`. Every other move draws no streak.

The emitter is a loop of four (`0x801E0C64..0x801E0CE8`): a party acting actor (`ctx[+0x13] < 3`) calls `FUN_801E1AB0` once while the walked counter is `0x281` or more and leaves the loop (`li s3,0x4` in the call's delay slot), calls nothing through `0x280..0x201`, and below `0x201` calls the ribbon `FUN_801E1D98` on every iteration; a monster calls the ribbon on every iteration. So the ribbon arm is four ribbons a pass on one anchor, each on its own `rand()` words.

**Port.** `engine-effects::action_effect_script::MoveFxStreak` (file `crates/engine-effects/src/action_effect_script.rs`) is the block: record id rather than pointer, one shared launch point rather than four identical copies. The live per-frame walk `World::step_actor_effect_script` installs it and `World::move_fx_streak` reads it back. The pass's counter walk runs the emitter on those gates (`World::deal_move_fx_streak`, `render-kernels::streak_pass::streak_pass_dealt`) on the game's stream, projecting through the battle view the pass holds, and keeps the packets on `BattleState::move_fx_streak_quads`, which the hosts draw as built. 

The packet builder `afterimage::build_afterimage_quad` carries retail's jitter law, brightness band, UVs, CLUT (`0x7700 + trail id`) and texpage (`0x0027`).

No host rebuilds a ribbon at draw time or runs one for a move whose list byte does not gate it; no capture holds a retail streak from these three moves, so the gates are `disassembly`-grounded.

Both hosts draw it through one function, `engine-screens::battle_fx::battle_fx_prims`: the packets as semi-transparent screen prims at `streak_pass::MOVE_FX_STREAK_OT`, projected through the battle VP with the 4x world scale composed.

The layer composites under the text layer (`engine-screens::screen_layers`, split at `screen_prim::push_covers_text` as the screen-effect pushes are): its buckets, `0x18` and deeper, lie behind the HUD's `1` and `0`, so the status panels and the caption draw over a ribbon. Composited over the text, a Thunder Storm ribbon would cross Noa's panel and tint the caption's last word; the `noaru_gilium_lv2_thunder_storm` film reads arm 5 `.981` and arm 6 `.919` with the layer under it.

Differences from retail:

- **Projection** is the engine camera's, not the GTE's. `project_streak_corners_mvp` takes the screen-space gradient of the battle MVP and fans the corners out along the screen axes - the operation `FUN_800195A8` performs in view space. The exact port `billboard::project_billboard` needs a GTE rotation / translation pair the engine's battle camera does not carry.
- **Depth.** Retail links each packet at the projected billboard's own OT bucket, inside the scene. The hosts draw the streak over the actors, not interleaved with them.

**When it draws.** The pass is gated on `World::active_move_fx_trail_texpage()`, which is set while a move-FX scene is staged: `World::spawn_move_fx` surfaces the move-power record's `+0x0b` trail id when it stages the record's Spawn prototypes, and drops it when the scene drains. The spawn is requested from the cast path (`World::request_move_fx_spawn`, `world/battle/casting/spell_resolution.rs`). A plain weapon swing (the `0x0C..0x0F` bytes of the actor's `+0x1DF` action queue) stages no move-FX scene, so it draws the weapon-trail bands and no streak.

<a id="the-streak-emitter-schedule-decoded-dispatcher"></a>

#### Streak emitter schedule

Which 2D emitter runs is not per-move data. The phase driver `FUN_801E09F8` walks the streak counter `ctx[+0x6C6]` down by `DAT_1F800393 << 2` per frame (`0x801E0C1C..0x801E0C40`, floored at 0) and selects by its value (`0x801E0C64..0x801E0CE8`):

| Acting actor | Counter | Draws | Call site |
|---|---|---|---|
| Party | `>= 0x281` | single-quad afterimage `FUN_801E1AB0` (half-width `counter - 0x200`, so it shrinks) | `0x801E0CA0` |
| Party | `0x280..0x201` | nothing | - |
| Party | `< 0x201` | chained ribbon `FUN_801E1D98` | `0x801E0CD0` |
| Monster | any | chained ribbon | `0x801E0CD0` |

Port: `render-kernels::streak_pass::streak_quads_scheduled` + `MoveFxStreak::tick_counter`.

The ribbon has a second caller outside that dispatcher: the per-clip pass of `FUN_8004CE2C` (SCUS). Its Gala tag-`0x67` arm (`0x8004D1E8..0x8004D248`) calls `FUN_801E1D98(&target[+0x3C], 0xC)` on every frame the committed clip's cursor sits in `0xB0..=0xF0` (`addiu a0,s1,0x3c` in the branch delay slot at `0x8004D220`, `li a1,0xc` at `0x8004D224`). The anchor is the target's seat vector (`+0x3C..+0x43`, copied verbatim from the spawn node by the battle setup at `0x8005158C..0x80051598`), not the launch point `ctx[+0x1144]`, and the trail id is the literal `0xC`, not the move record's `+0x0B`.

The clip is Gala's Heaven's Drop (art record `0x2E`, the only record in his bank whose `+0x77` is `0x67`). Port: the impact pass stores the frame's source in `BattleState::clip_ribbon`, and `World::deal_clip_ribbon` makes the call once a pass on the game's stream, ahead of the frame's draw, as the actor-pool walk does; both hosts draw the packets it kept (`BattleState::clip_ribbon_quads`).

`+0x3C..+0x43` is the target's display trio, so the anchor's Y is its display height `+0x3E`, not the floor: the recording below hands the routine `y = -249..-316` over the Theeder's seat, which the port reads as `World::battle_readout_trio` (the trio the previous pass's draw stored).
The routine projects through whatever matrix the GTE holds, and the sweep runs ahead of the frame's camera load, so each call projects through the camera the previous pass drew: the recording's TR on each call is its previous call's pass's. The port keeps that pass's view (`BattleState::clip_ribbon_view`).
Anchored on the floor through the new camera, the strip stood some `90` pixels low and grew one segment more than retail's (four `rand()` words) from the second call on; on both rules the film's stream matches retail's pass for pass to the Done band, and its `0x20` rises on `--retail-steps`. Grade `capture`. A PCSX-Redux recording of the art (Gala on a Theeder in `jou`, the strike loop entered by the harvester's `LEGAIA_PARTY_ARTS`, `--ribbon-trace`) logs ten calls returning to `0x8004D248`, one every three vsyncs, each anchored on the target's moving seat; the port's film from the same state draws the burst over the same frames. Grade `capture`.

### Move-FX streak ribbon (`FUN_801E1D98`)

Both streak emitters take the trail-texture id from the move-power record's `+0x0b` byte and build the same kind of packet: a semi-transparent textured `POLY_FT4` (`0x2e808080`), texpage `0x27`, CLUT `0x7700 + trail_id`.

The ribbon starts from one `FUN_800195A8` billboard projection of the actor point: half-width `0x100`, half-height `0x200`, no in-plane spin, and no `+0x120` Y push (that push is the afterimage's, not shared). Two numbers come out of the projected quad:

- **Suppression.** If the projected top edge spans `0x41` px or more (`x1 - x0`, signed), the routine returns without linking anything. The packet already carved out of the frame arena is abandoned; there is no single-quad fallback.
- **Segment height.** The projected height `y2 - y0` is kept when it is at least `0x40`, otherwise `0x40` is substituted. That is a floor, not a cap: a tall billboard produces tall segments and a shorter chain.

Every further segment reuses the previous segment's top edge as its bottom edge, so the quads form one continuous strip, and the un-jittered baseline steps up by exactly one segment height per iteration. The walk is a `do`-`while` (`0x801E20F8..0x801E2290`): the first segment above the bottom one is drawn whatever the baseline, and the walk stops once the stepped baseline (sign-extended to 16 bits) is no longer greater than `-height`, i.e. once the strip has left the top of the screen. A bottom billboard already at the screen top still grows that one segment.

The jitter magnitudes are all shifts of the segment height `h`:

| Segment | `rand` draws | What each moves |
|---|---|---|
| Bottom (from the projection) | 7 | one shared `[-h/4, +h/4]` X wobble on the whole top edge, one shared `[-h/8, +h/8]` X wobble on the whole bottom edge, then four independent `[-h/8, +h/8]` Y wobbles in corner order, then the brightness band |
| Each further segment | 4 | one shared `[-h, +h]` X wobble carried across both new top corners, two independent `[-h/4, +h/4]` Y offsets off the stepped baseline, then the brightness band |

Because the X wobble is shared inside an edge, the strip keeps its width and snakes sideways rather than shearing. The brightness band is `(rand & 3) << 5`, selecting one of four `0x20`-wide texture sub-columns; the quad samples `band ..= band|0x1f` horizontally and `0 ..= 0x3f` vertically, assigned `TL, TR, BL, BR`. That corner assignment is **mirrored relative to `FUN_801E1AB0`**, which puts the `|0x1f` edge on corners 0 and 1, so the two UV builders cannot be folded together.

Retail links every segment at the **same** OT bucket, the depth `FUN_800195A8` returned for the bottom billboard, so the strip is depth-flat.

A landed move projectile is a third caller: each pass a phase-3 homing slot's counter runs, `FUN_801E09F8` calls the ribbon once per `0xFF` byte of the move-power record's `+0x16` list on the slot's position, in the record's trail ([battle-action-helpers](battle-action-helpers.md#fun_801e09f8---cast-effect-census--projectile-flight--impact)); Thunder Break's lightning columns are these.

Port: `legaia_render_kernels::afterimage::build_streak_ribbon` (injected rng; held to the routine segment by segment by the [retail kernel differential](../tooling/retail-kernel-differential.md)); projection `project_ribbon_corners`. Arena allocation and OT linking belong to the retail renderer the port replaces.

## Port hosts

Both hosts tick the same `World` and draw from the same kernels; each owns only its GPU upload, its camera-to-clip projection and its draw calls.

### Native renderer bridge (from-scratch engine)

The engine draws the decoded monster through its standard PSX-VRAM texture path. `MonsterMesh::battle_render_mesh(slot, &mut vram)` (`crates/actor-formats/src/monster_archive/mesh.rs`) reproduces the loader's per-slot relocation:

- writes the CLUT region to VRAM row `484 + slot`, with the loader's STP bit on every non-zero entry (`battle_clut_region`). Without that bit the near-camera ghost and the defeat fade, both semi-transparent draws, blend nothing and draw the body solid;
- writes the 4bpp page to `((5 + slot) * 64, 256)`;
- rewrites every prim's CBA / TSB to point at those regions (`relocate_cba` / `relocate_tsb`), leaving the page-local UVs untouched.

The CLUT region (`x < 240`) and the texture pages (`x >= 320`) never overlap, so up to five monster slots coexist in one VRAM.

`World::battle_monster_slots()` reports the active enemies as `(actor_index, monster_id, battle_slot)`. The world itself never loads the archive, so the host resolves each id to a `MonsterMesh`, injects it, and binds the relocated mesh to the actor. `play-window` does this on each `Field → Battle` transition in `enter_battle_render` (`crates/engine-shell/src/window/battle.rs`), against a throwaway copy of the VRAM so the field VRAM is clean for `exit_battle_render`.
The same entry replays the party forms' `VramWriteLog`, draws the stage the session resolved on the battle edge (`engine-session::battle_stage::stage_battle_world`, which also installs each monster's texture slot and idle clip on the world, renderer or not), and prunes the display list (`unregister_non_battle_meshes`); `spawn_summon_creature` adds a mid-battle summon's mesh and texture slot.

### Browser play-page battle render

The browser play page runs the same `Field → Battle` edge through `legaia_web_play::play_battle_render` (`LegaiaRuntime::enter_battle_render` / `exit_battle_render`), reusing the shared kernels:

- **Stage.** The scene's battle-kind resource build (`SceneLoadKind::Battle`) makes the stage dome and its textures resident. The dome takes `drawn_objects_tmd` plus the `MirrorXTable` second copy, pre-appended via `VramMesh::append_scaled` so the page uploads one mesh. The ground grid comes from `build_ground_grid` with the `DAT_80078C1C` far colour.
- **VRAM.** The flame atlas, per-slot monster injection and assembled party bands land in a throwaway battle VRAM the page swaps in for the fight; battle exit re-uploads the untouched field VRAM.
- **Actors.** Each actor's idle / action / swing / art-bank clips are installed on the world so the shared battle SM poses them. Meshes are exported object-local, and the page poses them per frame from `play_battle_actor_pose` (the engine's live `pose_frame`). Actor draws compose the same live-facing yaw and retail 4× world scale as the native window.
- **Per-tick VRAM re-stamps.** Facial animation, the Stone CLUT recolour and the effect CLUT stage run the same three drains against the battle VRAM copy; the page re-uploads on `play_battle_vram_take_dirty`.

**A seat with a zero colour word does not tick.** Past the party seats, `FUN_80047430` reads the render node's colour word and jumps to its epilogue when the low 24 bits are zero (`lw v0,0x74(s5)`, `beq v0,zero,0x800480B0` at `0x800474D4..0x800474E0`). No cursor advance, no commit, no clip cue. The tint pass leaves `+0x74` at zero exactly under the hide, `+0x04 = 0` with `+0x21C = 0xFF`, so a creature seated hidden holds its first frames until shown (Terra's clip 0 stays on cursor `12` through arms 3..5). Port: the tick's early `continue` on `Actor::battle_node_colour_zero`.

Only the draw tick refreshes `+0x74`, and the render dispatcher `FUN_8001ADA4` reaches the draw tick only for a node at view depth `0xA1` or deeper (`slti v0,v0,0xa1` at `0x8001AE9C` / `0x8001AEE8`). A body the camera leaves behind keeps the word it last drew with, so a monster a module hides there ticks on. Water Crystals' arm 2 hides Freed (`+0x04 = 0`, `+0x21C = 0xFF`, `0x801F6F40..0x801F6F44`) under a cut to its victim; a retail recording with a watch on Freed's node holds no `+0x74` store from arm 1 to the show in arm 5, and Freed's idle cursor walks on throughout. Port: `World::latch_battle_node_colours` latches the hide's zero at the end of each anim pass only for a body at view depth `0xA1` or deeper.

The skip jumps the whole tick, so the root-motion term at `0x80047D20` stands behind the same read: a body hidden on this pass still steps on it, since its node word is the last draw's, and stands from the next. Aluru backs off through PROT 0916's arm `0x11` and is hidden on the arm's last pass; the `0x8E` recording's creature steps once more on that pass (`z = -3051` to `-3075`). Port: `BattleState::anim_slice_skipped`, the verdict each node's slice of the walk read, which `World::tick_battle_locomotion_dt` steps behind on retail's cadence.

**Clip morphs.** A monster, summon creature or party clip whose entry names [clip-morph lanes](../formats/monster-animation.md#clip-morphs-fun_800495c8--fun_80049858) deforms the mesh while it plays (`FUN_800495C8` before the draw, `FUN_80049858` after it). Both hosts take the blended clone from `World::battle_morphed_tmd`: the native window builds its posed mesh from it (`build_posed_actor_overrides`), the page poses `play_battle_actor_morph`'s object-local positions instead of the rest upload. A party member's lanes come out of the equipped sections ([player battle files](../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)): a weapon that bends through its own swing.

Shared with the native window from one kernel: the phase-scripted camera (`battle_cam_script`), the ground grid's per-draw depth cue, the battle-intro screen-prim emitter (`tick_battle_intro`), the mid-battle summon-creature spawn (`spawn_summon_creature_web`), the tint / ghost / blend plan (`play_battle_body_blend`), the weapon trail, the move-FX streak and clip ribbon, the after-image ghosts, and the floating damage numerals and `N HIT` / `TOTAL` counter (`engine-ui::battle_numerals`, sampling retail's 24x24 cells off the resident battle effect atlas; the page falls back to font-atlas text only on frames before the battle VRAM exists).

Remaining host difference: the field move-VM stager parts resolve against the scene TMD pack, which the page does not upload while a battle is on screen, so they are drawn on field frames (`build_field_fx`) and not during a battle.
