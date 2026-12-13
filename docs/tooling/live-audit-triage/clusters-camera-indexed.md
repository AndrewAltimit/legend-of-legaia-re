# Live-audit cluster notes: camera eases, named mechanisms and the blocker index

Part of [live-audit triage](../live-audit-triage.md): the camera-ease and world-map gate block, rows with named mechanisms, the blocker index and the late rows.

## The camera-ease / world-map-gate block: two wires, and a channel that is not a yaw

Three anchors on `FUN_801DA390` plus the world-map horizon gate. Both closed as
`WIRE`, and the first one falsified the reading its own disclosure rested on.

### `FUN_801DA390` eases a height, not a camera yaw

`engine-field::camera_ease` described `_DAT_8007BCAC` as a smoothed **camera
yaw**, its target as "the camera-zone record's angle", and the player slot it
subtracts (`+0x16`) as "current facing" with `+0x1E` as "the facing's settle
target". The arithmetic was right; the units were not.

The routine walks `_DAT_8007BCAC` toward `scene_ctrl[+0x4A] - player[+0x16]`
(`0x801DA3A8..0x801DA3C0`, `lhu` both, `subu`). `+0x16` is the actor's
**footing** - the height of the floor it stands on. Three independent readings
agree and none of them is a facing: `FUN_801D1BA0` glides `+0x16` toward the
floor sample at a clamped rate before the ledge classifier reads it back
(`0x801D1C30..0x801D1C68`), the heading is `+0x26`, the move-VM actor struct
maps the same slot as `world_y`, and two wall-press captures each read
`player + 0x16 == -192` on `town0c`'s `-192` floor. So the eased channel is a
vertical offset in world units, and `scene_ctrl[+0x4A]` is denominated the same
way. The names in the module are corrected to match; `ease_camera_yaw` is now
`ease_camera_offset`.

The settle test compares `+0x16`/`+0x18` against the parallel slots eight bytes
on - Y and Z only, never X - so what it asks is whether the actor has stopped
moving. `World` answers from the previous tick's `(world_y, world_z)`, which
reproduces that outcome without asserting what retail keeps at `+0x1E`/`+0x20`.

### Op `0x4C` n4 sub-9 writes both globals on two of its three arms

The writer the disclosure named is real, and reading it settled the wire. Its
three arms are at `0x801E1480..0x801E162C` in `overlay_world_map_801de840.txt`:

| `_DAT_1F800394` | `scene_ctrl[+0x4A]` | `_DAT_8007BCAC` |
|---|---|---|
| bit 25 set | `target` | `target - player[+0x16]` |
| bit 24 set | `target + player[+0x16]` | `target` |
| neither | `target` | untouched |

Both non-default arms land the accumulator on exactly the value the per-frame
easing would have walked to, so they are snaps, not a second destination - an
independent confirmation of the target expression above. The bit-24 arm has to
post the accumulator itself because that same bit is `FUN_801DA390`'s input
lock (`0x801DA398`), so the easing returns before its first store while it is
raised.

`FieldCameraMotionHost::write_camera_offset_player_relative`'s hook doc named only the
`scene_ctrl[+0x4A]` store and missed the `_DAT_8007BCAC = target` one at
`0x801E1560`; it is corrected with the hook.

`World` now implements all four sub-9 hooks and steps the accumulator once a
frame from `World::tick`. The accumulator is observable state, not yet a camera
input: `crate::camera` keeps its float controller, and choosing between them
stays a fidelity-mode decision rather than a wiring one.

### The world-map horizon gate's source is the same opcode

`world_map::WorldMapController::horizon_params` disclosed its three scene
globals as unset, with the field-VM arms identified. They are op `0x4C`
outer-nibble-4 subs `0xA`/`0xB`/`0xC`, whose immediate stores are the
branch-delay slots at `0x801E1648` (`sw v0,-0x4330(v1)`), `0x801E1688`
(`-0x432c`) and `0x801E16C8` (`-0x4328`). `World` now implements
`FieldScreenHost::write_or_ramp_global_slot` onto the tuple, so a scene script that
sets the globals arms the gate the way `FUN_801D1344` does. Sub `0xD` scales by
`_DAT_8008457C >> 12` into `0x8007B910` (`0x801E1700..0x801E1720`) and is
dropped - the engine has no consumer, and parking it somewhere would only
invent a reader.

The old note cited `0x801E1638` for the first store. That address is the arm's
operand `jal`; the store is sixteen bytes on. The other two citations were
exact. Worth stating because the two forms look identical in a `grep` of a
decompiled body and only the disassembly separates them.

## Four more rows whose mechanism is named and live

| Anchor | Verdict | `REPLACED-BY:` mechanism |
|---|---|---|
| `battle_stream_slot::decode_request` (`801F17F8`) | `REPLACE` | `legaia_actor_formats::summon_readef::stream_target`, which resolves file + slot from the action id directly. The request byte exists only to hand one `u8` across a frame boundary to a CD state machine. |
| `battle_stream_slot::StreamSlotSm::arm` (`80055B4C`) | `REPLACE` | `legaia_actor_formats::summon_readef::parse`, which owns the whole side-band file. Arming schedules a `0x10800`-byte libcd read; the port's equivalent is an already-resident slice. |
| `battle_stream_slot::StreamSlotSm::step` (`801F17F8`) | `REPLACE` | the synchronous disc reader behind the same `parse`. Every stage is a libcd step - release, seek, start DMA, wait - and the port models no CD device. |
| `battle_intro_styles::tick_particle_field` (`801CFDA0` / `801D0370`) | `REPLACE` | `render-kernels::battle_intro::emit_particle_field`, which carries the same two PORT tags, steps each particle through `step_particle` and builds the `POLY_FT4` in the same pass. Superseded, not blocked. |

### Rows re-read and left `DISCLOSE`, with what each is waiting on

A pass over the rest of the owed-a-host set found the existing reasons already
naming a prerequisite rather than restating the audit, so they are recorded
here rather than rewritten. The value of the row is that the next sweep does
not have to re-derive it.

| Anchors | Waiting on |
|---|---|
| `effect_ribbon` x3 (`801CFA48`) | nothing any more: the move-VM store offsets that kept the carriers from arming it were wrong and are fixed, and both battle hosts draw its mesh through `World::active_effect_ribbons`. |
| `menu_list_rows` x2 (`80030628`) | nothing any more - and the tables they were said to be waiting on were both already installed. See [the two tables that were there all along](#the-two-tables-that-were-there-all-along). |
| `fade::spawn_fade` / `fade_ramp` x3 | the fade's *lifetime*, not a call: `World::presentation.fade` drops a ramp when `step()` reports it complete, and the retail escape template never reports complete (hold word `-1`). Substituting moves the clear from the world tick to the battle teardown. |
| `move_vm::spawn` x2 (`80050E74`) | the part-pool pair needs retail's `DAT_801C90F0` seat table. Its engine counterpart is **not** the field-FX list an earlier reading named - the 89 `jal` sites are summon / special-attack stagers, so the population is `World::casting.active_summon`, dropped whole at the end of a cast rather than emptied seat by seat. `spawn_move_actor` left this set: its address already has a live port in `engine-core::world::ambient`. |
| `vram_rect_copy::build_packet` / `enqueue` | nothing any more - both run under `World::apply_vram_rect_copies`, drained by each host beside the sibling `4C 60` `MoveImage` stamps. The actor tick's kind-7 draw arm is still the busier retail route and still has no engine actor kind. |
| `scus_leaf_kernels` x3, `scene_name_sync` x3, `chunk_install`, `morph_weight_apply` x2 | a retail-shaped producer in each case - the sprite index buffer, an `initmap.txt` boot override, the `[type, size, data]` side band, an actor whose morph set is a block. Each reason already names it. |
| `save::add_to_slot` (`80042FE8`) | nothing. No reference of any form reaches it in any image, so retail never calls it either - the retail-unreachable bucket above, not a wiring gap. |
| `battle_party_panel::cross_out_mark` / `panel_labels`, `monster_archive::find_action_by_tag`, `move_vm::flush_part_actor_pool` | unchanged verdicts; their lead sentences opened with "no caller", which restates the audit, and now open with the blocker instead. |

### `mdec::strv2_decode::decode_frame` stays `DISCLOSE`

It is tempting to call it `REPLACE` on the grounds that Legaia's movies are the
Iki bitstream and `MdecDecoder::decode_frame` decodes those. That fails the
test on this page: `REPLACE` needs a mechanism doing *this routine's* job, and
nothing in the port decodes STRv2. The correct reading is the one already in
the file - the two slots that clear the Iki flag ship files that are not on the
released disc, so no reachable `fmv_id` selects this path, and a second
prerequisite (a code-list-to-RGBA entry point) outlives the missing input. That
is a permanent structural gap, which is exactly what `DISCLOSE` is for.

## The disclosed set, indexed by blocker rather than by anchor

The tables above are per-anchor, and the disclosed-inert set has outgrown the
subset they cover. Re-reading the `NOT WIRED:` text of every anchor the page
does not already name finds no row restating the audit - each one names a
prerequisite - so rewriting them here would duplicate the source. What the page
was missing is the other cut: **which prerequisite**, so the set can be worked
in the order that closes the most rows per unit of work rather than
alphabetically.

Six classes cover the anchors not otherwise named on this page. A class is not
a verdict: every member below is `DISCLOSE`, and the class says what a `WIRE`
for it would have to build first.

| Blocker class | Closes when | Representative members |
|---|---|---|
| **The caller above it is unported** | that one routine is ported; the row then goes live transitively and must never be given a call site of its own. | `panel_backread_loader` (whole file, behind `FUN_80025358`), `field_actor_program`'s three (behind `step_scene_program`), `field_ledge_hop_arc::spawn_arc_helper`. |
| **No host produces the retail input shape** | a backend or a channel that does not exist yet exists. | `input::set_pad_reports` (raw two-port libpad reports), `frame_tick::resolve_frame_step` (an hblank sampler), `effect_ribbon` x3 (an actor render-mode-4 flag word plus a packet chain). |
| **The record or table has no parser** | the owning format crate grows one. | `move_no_effect_guard` x3 - the `[element][band]` follow-up table at `0x801F6870` is the only input still missing; its sibling input, the affinity matrix, is already disc-parsed and live. |
| **Retail-unreachable** | never. Not a wiring gap; the routine is linked and unreferenced on the whole disc. | `menu_open_sequence::menu_open_step`, `save::add_to_slot`, `fishing_actors::project_segment`, `baka_fighter_chrome::editor_tick` (linked as an actor prototype's callback word, but its band is a phase no shipping path enters). |
| **A geometry kind the port has no sink for** | the sink is built - and the sink is usually not the obvious one. | `slot_machine::payline_prims` needed a *projection pass*, not a `ScreenPrim::Line` - the endpoints are model-space; `projected_paylines` is that pass, and the row is live. |
| **Host drift is the blocker, not the caller** | the *other* host gets the missing half; wiring one alone is the drift `host-drift.md` exists to catch. | `field_passive_hud` x2 - the native side could take it today and the browser has no projector at that seam at all. |

Inside the retail-unreachable class, the **dev-only** members need calling out,
because they fail the test a reader applies to the rest of it: a dev screen is
*spawnable* and its gate is what never fires, so a reference sweep finds a
reference and the row reads as wireable. `baka_fighter_chrome::editor_tick` is the worked example - nothing
`jal`s `0x801D4FC8`, but its address is the callback word of the `0x18`-byte
actor prototype at `0x801D766C` (callback word `0x801D7674`).

## Three rows closed, and one whose blocker was the wrong shape

### `World::clock.frame_begin_skip` has no producer because **retail** has none

`take_frame_begin_skip` (`FUN_8001698C`) reads a request flag that nothing in
the engine sets, and the gap was carried as "a host frame-time sampler is
owed". That is the wrong shape. The flag is `gp+0x3D8` = `0x8007B6F0`, and a
`gp`-relative sweep plus the five-form address scan over `SCUS_942.54` and
every based overlay image finds exactly three sites that touch it:

| Site | What it does |
|---|---|
| `0x800161E8` | `sh zero,0x3d8(gp)` - the mode-change edge's clear, which `ModeSeat::take_edge` already performs. |
| `0x8001E100` | `sh zero,-0x4910(at)` - a reset path's clear, beside the sibling clear of `_DAT_8007B6E8`. |
| `0x80018850` | `sh v0,-0x4910(at)` after `nor v0,zero,v0` - the **only setter**, and it is a toggle, not a set. |

The setter's gate settles it. It sits in `FUN_8001822C`'s tail, which the
whole function skips with `beq v0,zero,0x800188B4` at `0x800185FC` when
`_DAT_8007B98C` is zero - the dev-build word, zero on retail. Inside that
gate the toggle needs the master mode word in
`{0x03, 0x09, 0x0B, 0x11, 0x15, 0x17, 0x19}`, the held mask's bit `0x08` and
the new-press word's bit `0x800`: R1 held plus Start pressed. A second arm
(`_DAT_8007B83C == 3` and held mask exactly `0x900`) calls
`FUN_80026740(0x8007056C)` and clears both the mode word and this flag.

So the channel is a **debug pause**, and `crates/engine-system/src/retail_pad.rs`
already says so about the same tail. The verdict stays `DISCLOSE`, but the
prerequisite it names changes from "a frame-time sampler" to "the port's own
debug surface" - the tag on `World::clock.frame_begin_skip` now carries the three
sites and the gate.

### The battle-intro mode hand-off gained its consumer

`TransitionTick::entered_battle_mode` was produced by the intro kernel and read
by nothing. It is retail's `_DAT_8007B83C = 0x14` store at `0x801CF8F8` (inside
`FUN_801CF5BC`, the transition kernel `tick_transition` ports), which lands
only once the intro clock has passed its full duration and the entity's
`ready` reads exactly `3`. The port seats the battle *scene* at the encounter
trigger, so `World::mode` reaches `Battle` a whole transition early; the mode
*word* must not follow it that early. `World::battle_mode_word_held` reports
the hold and `ModeSeat::adopt_world_mode` consults it, so the word now moves on
the retail edge. Putting the rule in `engine-core` rather than at the host is
what keeps a second host from getting a different edge for free.

### The effect-script `0x801F6418` arm was queueing sound cues, and is a palette copy

`World::drain_battle_effect_spawns` pushed each table-form spawn's
`0x801F6418` byte into `World::audio.battle_sfx_cues` as a cue id. The byte is a VRAM
**x** and `FUN_80058490` is `MoveImage`, so the SFX scheduler was being handed
palette columns to look up in a sound bank. The arm is now
`engine-battle::battle_effect_clut::stage_effect_clut` - a 16x1 copy from
`(map[code], 476)` onto `(224, 476)` - drained on both play hosts by
`engine-session::battle_vram::step_battle_vram_edits`, beside the status-CLUT
recolour and the face stamps, against each host's battle VRAM copy.

## The rows this page had never reached

Every verdict above was written for a row that already had one. The audit's
disclosed-inert table is longer than this page, and the remainder had never been
read at all: thirty-one files whose name appears nowhere above, carrying
fifty-one anchors. They are settled here, and the split is worth stating before
the rows, because it is not the split the page's earlier sections have.

Most are **accurate as they stand**, and the last section below lists them.
The disclosures written alongside the ports they describe are, on the whole,
precise: they name a missing state shape, a missing parser column, a missing
device layer, and they say what would have to exist first. That is the form
this page asks for, and those rows need nothing but the record that they were
checked.

The rest divide into three shapes, one section each, and only one of the three
is a wiring gap:

* **Misclassified.** The reason argues replacement - "the port does this
  differently, and correctly" - while wearing a `NOT WIRED:` marker, which
  leaves the row on the wiring worklist forever.
* **Stale.** The reason states something about the tree that is no longer true,
  or was never true: a caller that does not exist, a table that is a different
  table, a blocker that has since been built, a host that does stage the thing
  the tag says nothing stages. Several of these defects span more than one
  anchor, because a module blanket is read by every anchor under it.
* **Genuinely open with a sharper reason.** The row is inert for the reason
  given, but the reason names the weakest of several blockers and reads as a
  closed door.

No row in the set is a `WIRE`. That is itself the finding: the un-triaged tail
of the wiring worklist is not a backlog of missing call sites, it is a backlog
of *classification* - ports the engine has already replaced, and disclosures
that drifted away from the code under them.

### What "stale" meant here

Each of these had a false sentence in a shipped tag. They are listed with what
the sentence asserted and what the bytes or the tree say instead, because a
withdrawn claim is only useful with its refutation attached.

| Anchor | The claim that does not hold |
|---|---|
| `801de2b0` | Named a host hook for field-VM op `0x34` sub-0 as missing. The hook exists and is live (`World::set_effect_colour`), and both retail call sites are in that op's sub-0 arm - `jal 0x801DE2B0` at `0x801DFD68` and `0x801DFEE8`, on the `_DAT_1F800394 & 0x800000` default side of the fork. The gap behind that was a representation conflict, since resolved in favour of the push: the op seats its tweens through `World::spawn_colour_tween` and the float ramp beside them is gone. |
| `801cee80` | Named `FUN_80025980` at `0x80025AA0` as the retail caller, ported in `engine-core::world::mode_world`. That `jal` is one arm of a seven-way jump table (`sltiu v0,v1,0x7`, base `lui v0,0x8001; addiu v0,v0,0xae4`) dispatching per minigame sub-id into the **slot-A overlay's own** routine at this VA, which has a real prologue. The body ported here is different bytes - its dump opens `sh a1,0x16(v0)`, mid-function code storing through a register nothing in the window sets. So the port has no identified caller, and whether the VA is a function entry wants a re-dump. |
| `8004c650` | Called the walked table a runtime table and made staging it the prerequisite. The walk is over the **static** SCUS arts-name table `DAT_80075EC4` (`lbu v1,0x5ec4(a2)` at `0x8004C664`, 20-byte stride, `0x63` sentinel); `0x80076C10` is only the placement block the X is written into. `legaia_art::arts_table::parse_from_scus` already decodes that table and is live. |
| `801d4c50` | Made "the duel host must stage art at all" the prerequisite. The browser minigames host stages the duel's art in full - both fighters' meshes, both anim banks, the stage set and the duel VRAM - and still does not call this walk, because `legaia_minigame_formats::baka_opponents::parse_fighter_pack` walks the same chunk chain into typed sub-assets. |
| `801d57bc` / `801d58e0` | Asserted the keyframe-editor phase is one no shipping path enters. The Baka overlay's own dispatcher writes `400` into `DAT_801DBF44` at `0x801D19DC` (`li v0,0x190; sw v0,-0x40bc(v1)`) on the arm taken when the selection word `0x801DBF90` holds `4` under the pad test at `0x801D194C`, and the dispatcher carries explicit `0x190` / `0x191` / `0x1F4` arms at `0x801CF654..0x801CF684`. |
| `801d6e5c` | Said the duel draws no fighter clip. The browser host plays both sides' clips; the native window stages none. That is an undisclosed per-host split, and neither host is the blocker - the action record's per-sub-keyframe `+0x26` column is undecoded, so the `frame_indices` slice cannot be built at all. |
| `801da59c` | Said no engine-side chain slot exists to write back into. The port holds saved chains (`legaia_save::SavedChainRecord`, `World::party.saved_chains`, persisted and editable). The blocker is a mapping: `legaia_save`'s retail `0x414` record model declares no accessor at record-relative `+0x1A7` / `+0x1B7`. |
| `801e2524` | Named `resolve_arts_input_entry` in the battle command flow as the raiser's engine-side home. No such function exists. The live chain matchers are in `World::build_battle_arts_rows`. |
| `801d32bc` / `801d57e8` / `801d5778` / `801d9ae8` | One sentence of the shared module blanket said `battle_chrome`'s own functions (then in `engine-vm`, now `engine-ui`) have no caller outside test blocks. `engine-ui::battle_hud::party_panel_stage_x` calls `battle_chrome::panel_seats` and reads `PANEL_TEXT_INSET` in production. The blanket's load-bearing claim - that no live path reads a *parsed* record, so the disc table reaches no pixel - is unaffected. |

### The ones that were replacements wearing the wrong marker

A `REPLACE` is not a softer `DISCLOSE`. It removes the row from the wiring
worklist *and its denominator*, and each of these was already arguing the
replacement case in its own prose.

| Anchor | Mechanism that does the routine's job |
|---|---|
| `80036c4c` | `legaia_render_kernels::screen_prim::ScreenPrim::gouraud` - per-corner modulation carried on the typed prim and folded into vertex colours by the geometry builder. The port emits no `POLY_G3` / `POLY_G4` byte packet, so there is no packed colour field for a spreader to fill. |
| `80034a6c` | `legaia_engine_core::new_game` plus the world's new-game reset, which seed a typed `World` instead of writing SC-block cells. The table's job here is to be the disc-gated oracle that re-derives the routine's own store set. |
| `800597c8` | The renderer's single fixed-orientation wgpu surface. The port programs no PSX display environment - the retail caller is ignore-listed libgpu - so the mirror's two globals have no counterpart and the identity arm is the only reachable one. |
| `801d9ae8` (fn) | `engine-ui`'s per-frame battle draw-list builders. Retail tracks battle-UI widgets in a `0x28`-slot pool with explicit lifetimes; the port rebuilds every readout from `World` state each frame, so no widget outlives its draw. The module blanket stays `NOT WIRED` for the file's other three addresses. |
| `801d4c50` | `legaia_minigame_formats::baka_opponents::parse_fighter_pack`, which walks the same `[u32 (type<<24)|size][payload]` chain into typed sub-asset bytes. Retail's transient `0x46000` buffer and its dev-vs-CD load fork have no analogue to host. |
| `801da6b4` | `World::apply_target_cursor_tint`, which stamps the same render-flag / colour / blend triple over the engine's *compacted* monster window. Retail's fixed actor-table slots `3..=6` are a property of retail's seating; run against the port's seating this kernel can only tint empty slots. |

### The rows that hold as written

Read and confirmed against the source, the crate graph and - where the tag made
a retail claim - the disassembly. Nothing to paste; the record is that they were
checked.

`80016230`, `800195a8`, `80020f88`, `8002174c`, `80029724`,
`8003cb54` (both anchors), `8003cbf8`, `8005126c`
(both anchors), `80064090`, `801d32bc` (both
anchors), `801d65f8`, `801d820c`, `801d9ae8` (module), `801dcc20`,
`801e4140`, `801ddb30`, `801de37c`, `801e2650`, `801f81dc`. (`800480d8` is
since live, as is `801d4df8` - the Baka impact pair, now seated and drawn through `engine-minigames::baka_impact_fx` - `801cf754` is `REPLACED-BY` the contact probes, and `801e0080`'s
duplicate port is deleted in favour of the live effect-VM walker; `8001d088` is since live through the two-frame pose sampler `PlayerAnmBundle::sample_bone`; `80056208` is since live, the side-band kernel moved to `engine-battle::battle_sideband` and run every battle frame by `World::tick_battle_sideband`, with the two Cort stage modules it drives ported beside it.)

Two of them are worth singling out. `8005126c` is a documented **negative**, not
a gap: the five-form reference sweep found no reference to the on-screen test
anywhere, and two committed pages already record that. And `80029724`'s row
declines a plausible `REPLACE` on purpose - hardware clipping is not retail's
affine clip arithmetic, so the conservative reading is the accurate one.

### The ones whose reason led with the wrong blocker

Inert for real, but the sentence a reader met first named the least actionable
of several causes. Rewritten to lead with the one that can move.

| Anchor | Led with | Leads with now |
|---|---|---|
| `8004da00` | "the device half is not modelled" | No host builds the selector's inputs - two per-battle seat maps written at battle load and an unparsed voice-index table - and what it arms is a whole XA channel played from the file start, which the engine's pre-decoded clip bank has no player for. |
| `801ce844` | Reads as "no engine path enters game-over" | Nothing dispatches retail mode 18; the port's party wipe is the mode-22 title hand-off, which is a different screen and is already host-wired. The stager's two disc inputs have no producer. |
| `80020118` | A count of call sites in the workspace | The prerequisite is a staged-bundle mode the scene loader does not have; every scene here is handed resources that already own their bytes, so no caller forms the question. |
| `801f3c34` | Inherited a blanket written for its module-mate | Nothing produces the outcome value it tests, and the banner emit it gates has no live caller either - both ends of the chain are open. |

## The two tables that were there all along

Two rows of this page named a missing table as the blocker, and in both cases
the table was parsed, installed at boot and reachable from the world. The
lesson is narrower than "check the claim": both readings looked for the table
where the *screen* would naturally ask for it, rather than asking what the
gate's value actually is.

**The sell list** (`build_price_gated_rows`, `FUN_80030628` content id 2) dims
on the item record's `+2` price halfword, for every id. The reading reached for
the open shop's stock list through `ShopInventory::sell_price`, whose answer
for an id the merchant does not sell is a floor of `1`, and concluded from that
floor that no gate could exist. The per-id table is
`shop_catalog::ShopItemData` - 256 entries read straight off `+2` - which both
hosts install at boot because the field-VM merchant-record scan needs it as a
sellable mask.

**The Throw Out list** (content id `0x22`) dims on the equipment record's `+7`
flags byte. Both hosts parse `legaia_game_tables::equip_stats::EquipStatTable` at
boot and then keep only two *derived* views of it - the battle-stat modifier
table and the equip restrictions - neither of which carries `+7`. The raw
records now ride along on `World::tables.equip_stats`.

Neither gate is decorative on the retail disc: 96 of 256 item ids carry price
`0`, so a real bag's sell list has rows to sink; 12 of the 105 equipment bonus
rows set `+7` bit `0`, and 48 kind-2 ids set the item-effect record's
not-discardable flag.

Wiring the sell list also closed a divergence the row had hidden: the drawn
rows were built id-sorted and the sell commit rebuilt them as a slot walk, so
on any bag whose slot order is not ascending by id the hand and the sale were
on different rows. Both sides read `MenuRuntime::sell_list_rows` now.
