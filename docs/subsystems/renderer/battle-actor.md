# Renderer: the battle per-actor draw and the drop shadows

Part of [the renderer](../renderer.md): which bodies the battle per-actor draw reaches, rotted limbs, the ground shadow and the field drop shadow.

## The battle per-actor draw

`FUN_80048A08` is the draw every battle body goes through once per rendered
frame - monsters, the party, and a player Seru summon's parts. It:

1. composes the actor matrix (`RotMatrix(actor+0x24)`, translation
   `+0x2C/+0x30/+0x34`, under the camera matrix saved at `0x1F8003C8`);
2. runs the pose decoder `FUN_8004998C`;
3. applies the render scale `actor+0x72` when it is not `0x1000`;
4. walks the mesh's objects (count `*(*(actor+0x4C)+0x88)`), handing each to
   one leaf: `FUN_8002735C` while `actor+0x42` is set, `FUN_80029888` while
   `actor+0x7A` is set (with the 12-byte row `0x8007BE60 + actor+0x6D * 12`),
   else the dispatcher `FUN_80043390`.

An actor whose `+0x10` has bit `0x00800000` set draws every object twenty
ordering-table buckets deeper: the draw adds `0x50` bytes, twenty four-byte entries, to the
table base (`0x80048E60..0x80048E80`). The field's draw routines read the same bit the other
way and link the actor [ten buckets
nearer](../renderer-port/link-order.md#an-arts-ghost-links-farther). The function row is
[`80048A08` in the battle function table](../../reference/functions/battle.md#80048a08);
see `ghidra/scripts/funcs/80048a08.txt`.

<a id="which-bodies-reach-it-and-with-what-colour"></a>

### Bodies and colours

The draw is reached through the draw tick `FUN_800480D8`, which the render dispatcher's
mode-2 case calls only for a body at view depth `>= 0xA1`. The test is a near-plane
reject on the `MVMVA`'d `+0x34`; it does not select bodies by id. The tick first runs
the tint pass `FUN_8004A908`, which writes the colour word `+0x74` and weight `+0x78`
this draw stages. Its inputs are the actor's colour lanes (the R, G and B channels of
its tint), a distance fade that darkens a body past half its radius (brightens it on the
outdoor stages), the status colours and the cursor dim. A zero word skips the draw,
except that a lone defeated monster in a scripted fight is stamped grey.

Bit 26 of the word raises the dispatcher's alpha bank
([per-prim dispatch](dispatch.md#per-prim-dispatch-table-fun_80043390)). The tint pass
sets it for a body at depth `>= 0x180 * 16` (and for a near one with any of
`0x8300_0000`) on every battle slot except `7`.

Both play hosts run the pair per body per frame through
`World::battle_actor_draw_plan`; the decode and the capture match are in
[`battle.md`](../battle.md#the-distance-fade).

<a id="rotted-limbs-draw-dark"></a>

### Rotted limbs

The colour word `actor+0x74` and blend `actor+0x78` are reloaded for **each object**
(`0x80048BEC..0x80048C00`), because a party slot (`actor+0x5A < 3`) may override them
per object. The status word `+0x16E` of the battle actor in that slot has the three Rot
limb bits. A five-byte row per character at `0x80077998` (indexed by the roster id
`0x8007BD10[seat] - 1`) gives each bit an object range of that character's battle mesh:

| Status bit | Dimmed objects |
|---|---|
| `0x08` | `row[0]..=row[1]` |
| `0x10` | `row[2]..=row[3]` |
| `0x20` | every object from `row[4]` up |

A dimmed object draws with R and G quartered and B halved (`((c & 0xFEFCFC) >> 1)`, then
B `& 0x7F0000` and G/R `(& 0x7E7E) >> 1`) and a blend of `0xC00`. The dispatcher stages
these as the GTE far colour and `IR0`, so the limb's own packet colours move three
quarters of the way toward a blue-black. The draw has no other per-object colour rule.

The word it quarters is the node's `+0x74` as the draw tick left it, not the lanes the
tint pass reads. That is either the word written by the tint pass `FUN_8004A908` (the
plain lanes, a darker copy past the body's radius, the outdoor inversion, or a status
colour) or the grey stamp. A far rotted limb therefore dims a darker word than a near
one. The port reads it off the draw plan's `draw_colour`
(`World::battle_limb_dim_plan`).

Port: `legaia_engine_battle_vm::battle_actor_draw` (`LimbDimPlan`), resolved by
`World::battle_limb_dim_plan`. The native window applies it to the per-frame
posed mesh; the browser play page re-uploads the actor's packet-colour stream
when the plan's key changes (`web-play::play_battle_limb_dim`).

The Rot pair **replaces** the body's own word and blend; it does not stack on
them. The reload stores `+0x74` / `+0x78` into `gp+0x9D8` / `gp+0x9DC`, the
override writes both slots (`0x80048D6C..0x80048DA8`), and every draw call
reads its far colour and weight back out of those two slots (`lw a1,0x9d8(gp)`
/ `lw a2,0x9dc(gp)` ahead of `jal 0x80043390` at `0x80048ED0`, and ahead of
the light-source sibling `FUN_80029888` at `0x80048FC0` and the table renderer
`FUN_8002735C` at `0x80048FE4`). The hosts stage the
body's word and blend as a cue over the whole draw (the tint pass, the cursor
dim) and bake the Rot cue into the dimmed corners' colours, so each dimmed
corner is marked to leave the draw's cue out: the third UV byte on a native
VRAM-mesh vertex (`engine_render::VERTEX_CUE_SKIP`), bit 16 of a colour-mesh
blend word (`BLEND_CUE_SKIP`), and on the browser page an alpha a quarter off
the textured or untextured flag (`web-play::play_battle_limb_dim::mark_cue_skip`).
Both vertex stages are held equal by
`vertex_law_parity::a_rot_dimmed_corner_skips_the_draw_cue_on_both_hosts`.
With the body's grey tint cue stacked on top, Noa's rotted arms on
`teien_berserker_strike` drew about two five-bit steps too bright. Without it, and with
the Rot word read off the tint pass's depth-cued word, that film scores `exact` .9999.
The shatter renderer is handed the same two words (`gp[+0x9D8]` / `gp[+0x9DC]`,
`0x80048F2C` / `0x80048F50`), so on both hosts a rotted limb's shards keep the mark of
the corners they came from.

### The ground shadow

Unless `actor+0x6A` is set, the draw ends with a shadow disc under the actor's body.

**Position.** The disc's translation is the node position `+0x14` with its height
`+0x16` zeroed (`0x80049044..0x800490AC`). The GTE `MVMVA` (`0x80049104`) then moves it,
through the actor's rotation, onto the pose centroid the decoder `FUN_8004998C` has just
left in the pose pool (`gp[0xA0C] + 0x6F4`, `+0x120` / `+0x124`, read with its height
forced to `0` at `0x800490B0..0x800490F8`). The disc is therefore under the body and not
under the node. When a clip moves the body away from its node, as when Tail Fire knocks
Vahn back some 470 units on `battle_gimard_tail_fire_a`, the shadow stays under the
body.

**Shape.** The procedural builder `FUN_80028158` builds a 24-column ring of inner radius
`0` and outer radius `actor+0x58 * 4 / 10` into `_DAT_8007B85C + 0x62400`. Its mode word
is `1`, which is shape `0` laid in the XZ plane, not a separate "disc" shape
([effect-vm.md](../effect-vm.md#the-default-arms-draw)). `FUN_80043390` draws it with
flag word `0x8A000000`: semi-transparent, blend mode 2, subtracted from the frame.

**Tipped bodies.** The disc is drawn only while the actor is neither pitched nor rolled
(`+0x24 == 0 && +0x28 == 0`). In battle the node's angle trio is the battle actor's
`+0x44..+0x48`, which the anim tick `FUN_80047430` copies across on every pass
(`0x800476AC..0x800476C4`, `0x80048088..0x800480A0`), so a body tipped by a cast module
casts no shadow: Kemaro's frozen victim (pitch `1`, `0x801F8388`), Mushura's banking
creature (roll `+0x48`), Barra's diving pair. The port reads the battle pitch and roll
there (`engine_world_views::battle_draws::battle_ground_shadow`).

| Case | Centre / rim colour |
|---|---|
| default | `0x404040` / `0x080808` |
| `+0x74 & 0x83000000` | `0x202020` / `0x040404` |
| `+0x16` non-zero | derived from `+0x74`: `>> 1 & 0x3F3F3F` / `>> 5 & 0x070707` |

The party's radius is `256` (`640 * 4 / 10`).

The disc goes through the body's own matrix. The draw's head scales the node matrix by
the render scale `+0x72` when it is not `0x1000` (`ScaleMatrix` at `0x80048AF4`), and
the shadow section loads that rotation back (`0x80049084..0x800490AC`), replacing only
its translation, so both the disc and its centroid offset shrink with the body. Terra's
and Meta's casts draw the monster row at half scale and also halve each monster's
`+0x58` (`0x801F6C38..0x801F6C68` in PROT 0933, `0x801F6C14..0x801F6C44` in 0932,
doubled back when the cast restores the row), so the row's discs are a quarter of their
size. The same applies to Terra's victim through the whirl, and to Mule's arms 12 and 14
and Iota's arm 9, whose bodies a module also rescales. The port scales the disc and the
offset by the body's render scale (`battle_draws::battle_ground_shadow`).

The skip flag `+0x6A` belongs to the after-image walk. The draw tick
`FUN_800480D8` raises it to `1` for the call to `FUN_80049348`, which draws
each motion-trail ghost through this routine (`sh` in the `jal`'s delay slot
at `0x80048258`), and clears it before the body's own draw unless `+0x5A` is
the move VM's render mode `7` (`0x80048264..0x80048274`). A battle body's
`+0x5A` is its pool slot, so its own draw always casts a shadow and its
ghosts never do.

Port: `battle_actor_draw::shadow_plan` models the numbers and
`engine-effects::effect_default_arm::ground_shadow_mesh` builds the disc; every
ground-shadow block in the capture library is reproduced byte for byte
(`effect_default_arm_retail_capture.rs`). `engine-world-views::battle_draws::battle_ground_shadows`
lists one per battle body, gated on the same draw plan the host's actor pass
uses, centred on the drawn pose's centroid turned by the facing (the body-pair
store's rotation), and both hosts draw that list in their battle FX pass. The disc sits
`BATTLE_SHADOW_DEPTH_LIFT` above the floor so a depth test draws it over the
coplanar stage floor; retail has no depth buffer to tie. The after-image
bracket is `battle_actor_draw::body_shadow_skip`, and the after-image pass
(`battle_afterimage`) draws no shadow.

## The field drop shadow (`FUN_8001C394`)

The animated-actor renderer `FUN_8001B964` can end each field actor's draw with a dark
blob under the actor's feet. The renderer tests for it last (`0x8001BE20..0x8001BE48`):
the actor's flag word, which the actor pass `FUN_8001ADA4` stages into scratchpad
`0x1F8002D0`, must have a class bit of `0x01020000` and must not have `0x200000`.

- The MAN placement loader `FUN_8003A1E4` ORs `0x20000` into every partition-1 actor it
  places (`0x8003A3A4..0x8003A3B4`) and `0x01000000` into a party-bank one; the player
  has `0x01000000`.
- The jump take-off and the scripted vanish set `0x200000`
  ([`field-locomotion.md`](../field-locomotion.md)).
- The renderer's own `+0x72 == 0` early-out branches to this test, not past it, so an
  actor collapsed to a point still casts its blob unless `0x200000` is set.

`FUN_800460AC(actor + 0x14)` projects the grid with the camera matrix the
renderer has just restored from `0x1F8003C8`: three `RTPT`s over the rows
`z + 0x20`, `z` and `z - 0x20`, each row `x - 0x20`, `x`, `x + 0x20`, all at
the actor's own `y`. Each point lands as an `[SXY, SZ]` word pair from
scratchpad `0x1F800020`, a row every `0x18` bytes. `FUN_8001C394` walks the
four cells and links one `POLY_FT4` per cell:

| field | value |
|---|---|
| command + colour | `0x2E808080`: textured, semi-transparent, texture-blended, neutral |
| texpage | `0x001F`: `(960, 256)`, 4-bit, ABR `0` (`B / 2 + F / 2`) |
| CLUT | `0x7F86`: row 510, `x = 96` |
| UVs | `u = 0xE0 + 8c .. 0xE7 + 8c`, `v = 8r .. 8r + 7` |
| OT slot | `((SZ_a + SZ_b + SZ_c + SZ_d + 0xA0) >> 4) >> DAT_1F8003A4`, ten slots nearer when the actor carries `0x800000` |

The four cells tile one `16 x 16` blob of the menu-glyph atlas page: a dark
grey fill with the STP bit set, surrounded by the transparent index `0`. The
`0xA0` bias sorts the blob behind the actor standing on it; a ground tile
without the `0x8000` sort bit sits in the fixed far bucket
([the field ground pass](field-ground.md)), so
the blob draws over it. On the overworld every corner's `SY` also takes the
curvature entry at `(sum >> 2) >> 5` - the mean depth, with **no** `+1`,
unlike the prim leaves and the fog. Nothing culls.

Port: `legaia_render_kernels::drop_shadow` (the grid and the packet) under
`World::field_drop_shadows`, which walks the player and every partition-1 channel whose
clip id `+0x5C` is non-zero. The clip test is the port's stand-in for draw kind `1`,
which an actor with no clip never reaches. Both hosts wrap the cells through
`screen_prim::drop_shadow_prim` into their field screen-prim pass with each corner's
scene depth taken six units nearer the eye along the view axis. The depth test then
gives the same result as retail's ordering: the blob draws under the actor and over the
ground.

The pull is along the eye ray because raising the blob's height fails under a level
camera. In the dance hall (pitch `0x3C`) six units of height came to less than a unit of
depth, and the stage floor hid every blob. Retail links that floor's quad under a dancer
into the blob's own slot and draws the floor first (`minigame_dance_retail_go_in`: CLUT
`0x7E80` quads and the blob's cells both in slot `2220`), so the blob draws over it.

The depth test orders the blob against opaque geometry. Against blended geometry, the
drawing order decides. Retail's blob shares the ordering table with every effect packet,
so an additive packet linked nearer draws over it. The Genesis Tree's burst
(`vozz_tree_burst`) shows it. The state's packet buffer has all three party blobs
(`0x2E808080`, CLUT `0x7F86`), each linked under the burst's additive rays (CLUT
`0x7F84`, texpage `0x3F`). The frame shows none of them, since the blob halves a floor
that is still dark and the rays light it afterwards.

In the port each cell therefore has its link's depth as a scene sort key
(`CornerDepth::with_scene_key`, the `+0xA0` bias included, converted to the mesh frame's
clip `w`, the scale the blended primitives are keyed on). The native renderer draws the
cell inside its semi-transparency pass, sorted far to near with the blended 3D
primitives, instead of after the 3D pass. The play page joins each cell to its blend
merge the same way
([host drift](../../tooling/host-drift/host-pair-findings.md#the-cross-mesh-blend-merge)).

Each cell starts as a run (a separate draw) of its own, so the pass can place it, but
cells the pass draws back to back are combined into one draw where the picture allows
(`screen_prim::merge_disjoint_runs`, the page's `ScreenPrimPass._mergeRuns`). A cell
joins the run before it when no triangle of it overlaps the interior of one already in
the run; a shared edge or corner does not count. The page looks further back, to the
earliest run it can join without passing a run it overlaps, so a shadow takes as many
draws as its cells lie deep. A semi-transparent run draws in two passes (its STP-clear
texels, then the blend), so cells that share no pixel draw the same in one run as in
several. The native renderer stages the cells in the order its pass draws them (key far
to near, a tie latest first). It leaves a cell wholly off the clip square out of the
blend list, where it would only split the scene's runs.

The blob's darkening is the blend arithmetic, not its texel: the blob texel
is grey `3` (`0x8C63`) under ABR `0`, and the GPU averages in 5-bit,
`(B + F) >> 1`, so a floor at `3` stays `3` and one at `4` reads `3`. The
PCSX-Redux software GPU the dance states were captured on does the same on a
`POLY_FT4`'s pixel pairs (`getTextureTransColShade32`); its halving rule,
`(B >> 1) + (F >> 1)`, which would take the floor at `3` to `2`, reaches only
a span's last odd pixel. On the hall's dark floor the blob is all but
invisible on both. PSX mode blends by the capture's rule
([Blending at 5-bit precision](knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)).

The blob and the body share one camera: the matrix `FUN_800460AC` projects
through is the frame's, the one the actor's mesh just drew with, scripted
shot or not. The shared pass `HostView::drop_shadow_prims` therefore takes
the host's glided scripted shot and projects through the same frame the
scene pass draws (`HostView::frame`); the light pools and the move strips
take it the same way. Projected through the follow frame instead, every
blob of a scripted event moves by one common screen offset while keeping
its spacing to the others - the party's formation drawn beside the party.
`crates/engine-session/tests/taiku_security_door_camera.rs` checks every
blob of Zora Castle's door shot against a body's projection.
`crates/parity/tests/drop_shadow_retail_capture_disc.rs` rebuilds the
packets from `town01`, `map01` and `map03` states and matches every retail
blob packet exactly (vertices and UVs), and checks the blob's texels and
palette in the engine's scene VRAM against the state's VRAM word for word.
See `ghidra/scripts/funcs/8001c394.txt`, `800460ac.txt` and `8001b964.txt`.
