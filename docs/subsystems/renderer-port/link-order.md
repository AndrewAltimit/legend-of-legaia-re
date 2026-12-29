# Port renderer: draw order by ordering-table link

<a id="port-renderer-drawing-at-each-primitives-ordering-table-link"></a>

Part of [the port's wgpu renderer](../renderer-port.md): the field's and the battle's per-primitive link order.

<a id="the-field-sorts-by-each-primitives-link"></a>

## Draw order on the field

In PSX mode the field pass draws each primitive at the depth of its ordering-table link
instead of per pixel (`Renderer::set_field_prim_order`, `prim_mean_depth` on the vertex
stage), wherever the ground keeps retail's buckets. A frame whose ground takes the
dropped floor depth-tests its meshes per pixel instead
([renderer](../renderer/field-ground.md#off-retails-vantage-the-floor-is-depth-tested-a-few-units-lower)).
Retail has no depth buffer, and three rules set the link:

- A primitive links at the mean `SZ` of its corners (`mfc2 s2, OTZ` / `andi s2,
  s2, 0xFFFC` / `addu s2, s2, t0` in `FUN_80043B58`), a corner behind the eye
  counting as `0`.
- A primitive of a draw whose colour word has `0x10000000` set links at its farthest
  corner, the banks' max of `SZ0..SZ3` (`FUN_80045194` at `0x800452AC..0x800452F8`). The
  word comes from an object record's flag `0x800`
  ([renderer](../renderer/field-ground.md#a-decoration-cell-with-record-flag-0x800-sorts-at-its-farthest-corner)),
  on a decoration cell and on a placed object alike (`FUN_8003A55C` at `0x8003A754`).
- An actor whose `+0x10` has a bit of `0x80800000` set draws with the table base `0x28`
  lower, ten buckets nearer (`FUN_8001ADA4` at `0x8001B204..0x8001B21C`, `FUN_8001B964`
  the same). A prologue's `31 1F` raises the high bit on a placed object or a seated
  prop, and the floor sampler raises `0x800000` on the player each step over a cell
  without bit `0x1000` (`FUN_80019278` at `0x80019314..0x80019328`). A lead whose height a
  script holds (`+0x10 & 0x20000000`) is not sampled and keeps the bit of the last floor he
  stood on (`World::lead_near_buckets`). On `1041` retail field states the player's bit is his
  cell's on every one of the `1036` that hold no height; `town0d_mei_closeup`, held, has it
  clear over a cell that would raise it, and so do the pictures of `rugi` `P2[72]`'s flight
  at z `10560..10688`.
  Grade `capture`.

A battle's effect parts never take the last rule. The bit is written by the move VM's
extension op `0x2F` sub-op `0x15`, which only the field overlay has, by the prologue
flag ops and by the floor sampler. No battle module image (PROT `0898`..`0970`) stores
it at a `+0x10`, and no part in the library's battle states has it set. In battle the
bit is used by the after-image walk, which raises it on a body's node for the ghosts'
draws and takes it off (`0x800493E0..0x800493EC`, `0x8004954C..0x8004956C`). There it
means twenty entries [farther](#an-arts-ghost-links-farther). Grade `disassembly` +
`capture`.

The hosts pass the last two per draw (natively `Renderer::set_draw_order`,
`DRAW_ORDER_FAR_CORNER` / `DRAW_ORDER_NEAR_BUCKETS`; on the play page the placement's
`meanDepth` word, from `field_terrain_draw_order` and `field_placement_draw_order`). A ground cell keeps the bucket
its own emitter gives it (the far bucket, or two behind its farthest corner), so
its vertices never take the primitive's rule.

In that frame a drop-shadow cell takes the one depth of its own link: its mean `SZ` plus
the `0xA0 / 4` bias and less the ten buckets of a near actor (`FUN_8001C394`). A clean
frame tests it with the per-corner scene depth instead. Against a floor's flat primitive
a per-corner depth loses to whichever row the primitive's mean is in front of, and on
`bubu2_field_door_hop` the player's blob did not show at all. The overworld's blobs take
the same depth (`camera_frame::shadow_links_by_entry`): on `sebucus_overworld_resident`
the near cells are on entry `274` and the landmark's quad under the player on `273`, so
the quad covers them.

A state's table confirms the three rules: on `koin1_field_route_walk` every `0x7F84`
quad of the floor sheet is at the bucket of its farthest corner, and the terrain's
`0x7DC3` wall quads at their mean, ten buckets behind the bucket the sheet's rule gives.
The mean alone, with no record flags and no ground exception, hides floors and cabinets.
With them `concend_field_door_hop` reads `1.000` (`.942` per pixel), where the sky's
quads link among the far ridge's and cover them. `ropeway_field_route_walk` reads `.990`
(`.979`), because of the same ordering in its Octam trees.

The overworld's actors and landmarks go through the same draw kernels as a town's
(`FUN_8001ADA4`, `FUN_80043390`), so the rules above apply there too, and PSX mode draws
them by link on the world map as well. A landmark or decoration record with `0x800` set
sorts at its farthest corner. On `map03` the Conkram plaza's records have it, and a
player standing there (a retail frame with him poked onto `(66, 103)`, footing `-96`)
paints over it. That is retail's draw order; per-pixel depth buries all but his hair.

A landmark takes the ten nearer buckets from its own floor, as a town's placement does:
the field actor tick hands it to the floor sampler (`jal 0x80019278` at `0x8003BC98`),
which raises `0x800000` over a cell without bit `0x1000`
(`World::landmark_near_buckets`). On `map01_tree_revival_cutscene` the Genesis Tree's
castle has it (`+0x10 = 0x08808880`), and its walls link ten buckets in front of the
revival's additive cloud sheet behind them; without it the sheet washed out the castle's
lower half. The ground cells keep their own `(max SZ >> 5) + 14` bucket
(`FUN_801F89B8`). On the world map the stage's `flags.w` component is used for the
curvature scale, so the draw-order word is in `flags.z` above the occlusion bit, and the
near-bucket shift of `320` `SZ` is multiplied by that scale.

An NPC takes `0x800000` where a seat op samples the floor under it: op `4C 51` calls
`FUN_80019278` on the seated actor (`jal` at `0x801E1938`, on the same `0x20200` gate as
its height write), and the sampler sets or clears the bit from the new tile's cell
(`World::seat_floor_sample_sort_bit`). `dolk2` `P2[7]` seats King Drake in his throne
and draws him there this way: the seated pose's pelvis is inside the throne's back, and
only the ten buckets put him in front of it.

A placement also takes it from its own floor. The field actor tick `FUN_8003BC08` calls
the sampler on every placement it does not cull and whose height it does not hold (`jal`
at `0x8003BC98` for the snap, `0x8003BCBC` for the glide). A walking NPC therefore has
the bit of the cell it stands on, tick by tick (`World::tick_field_npc_heights`): it
draws ten buckets nearer while it crosses a placed object's floor and drops back on a
ground cell.

A placed object takes it the same way: the tick samples it on a bit of `0x20200`, which its
prologue raises with `31 11` (`World::near_bucket_object_records` reads the object's own cell).
The cave wall of `rikuroa_field_cave_exit_arrival`, seated at `(8768, 4800)` with
`+0x10 = 0x08828881`, links every primitive at its farthest corner less the ten buckets, and the
mist sheets pass behind parts of it.

The flag op can name another object. `B1 <id> 1F` is `31 1F` in its cross-context form: the
dispatcher resolves the id among the actors that exist (`FUN_8003C83C`) and raises the bit
there. A bind prologue runs while the objects are being spawned, so it can reach any
placement and the objects of earlier records. If nobody answers, the op returns its own
address (`0x801DE8B4`) and the prologue stops at it. `korb3`'s crater rim is two objects, and
the later one's prologue raises the bit on both: in the retail RAM both hold
`+0x10 = 0x88018881`, and every packet of both links at its farthest corner less ten buckets.
The only other prologue on the disc that addresses another object is `concnow`'s record 41.
Port: `World::pre_run_object_channel_prologues`. Grade `disassembly` + `capture`.

A move-VM part takes it from its own program: op `2F 15` raises `0x800000` in the part's
`+0x10`, and the render dispatcher tests the word on the path every drawing kind
reaches, the draw-kind-4 emitters' included (`effect_ribbon::links_near_buckets`,
`FUN_8001ADA4` `0x8001B204..0x8001B21C`). The steam of `korb2` and the smoke of `garmel`
that have `+0x10 = 0x00844880` link ten entries in front of their corners' mean, over
the grating and the pillars they are behind, and `garmel`'s other sheets, at
`0x00044880`, link on it. The page passes the same order word
(`play_field_fx_part_order`). Grade `disassembly` + `capture` (both rooms' ordering
tables).

The dance hall is drawn by the same path (the decoration pass under game mode
`0x19`, its props through `FUN_80043390`), so PSX mode links it per primitive
too (`camera_frame::prim_link_order` takes `SceneMode::Dance`): the spotlight
beams link nearer than the stage sign behind them and draw over it, where
per-pixel depth cut them at the sign
([retail-compare](../../tooling/retail-compare/divergence.md#the-dance-halls-top-band)). The
hall's records with flag `0x800` link at their farthest corner, as a field
cell's do: the hall bakes in two halves by the flag and draws the second with
`DRAW_ORDER_FAR_CORNER`, which keeps the dancers' drop shadows over the floor.
The play page links its one hall mesh the same way (`singlePrimLink`, with
the far-corner records as a run of their own).

The field draws the order inside one entry too (retail's last-linked-first:
[one entry draws its last link first](#one-entry-draws-its-last-link-first)).
Not modelled: a posed prop's record flag `0x800`.

The Baka Fighter duel, its player select and the fishing pond draw by link too, in
[runs of their own](#the-minigame-venues-draw-by-run).

A clean field frame keeps per-pixel depth with one exception, the near shift. A field
actor with the near-bucket bit (the player on a cell without `0x1000`, an NPC a seat op
or a prologue gave it) tests each vertex's depth ten buckets nearer than its position
(`DRAW_ORDER_NEAR_CLEAN`, staged as `flags.w = -16`; the page's `meanDepth` word `7`).
Those are the cells whose floor is a placed object's mesh, such as a dais, a ledge or a
bridge, and the actor on them overlaps the mesh around it by design. Per-pixel depth
alone buried King Drake in his throne and Vahn in the cliff behind `rikuroa2`'s chest
ledge, where retail's link paints both over it.

A shift moves the depth test, not the clip volume. Within ten buckets of the eye the
shifted key is nearer than the near plane, and on the window's reversed-Z target a depth
past `1` clips the vertex. Under `edbylon`'s close shot the lead's near-shifted hair
would lose its crown on the window alone; the page's log-of-`w` depth never reaches the
clip. Both hosts therefore test such a vertex at the near plane (`keyed_clip_depth` in
`prim_reject.rs`, for every order key the window writes into clip `z`); a vertex nearer
than the plane itself still clips.

<a id="the-battle-sorts-by-each-primitives-link"></a>

## Draw order in battle

A battle has one ordering table too, and every mesh in it goes through the same
per-prim leaves. The bodies are drawn object by object by `FUN_80048A08`
(`jal 0x80043390` at `0x80048ED0`), the effect parts and draw-kind-4 nodes by
the render dispatcher `FUN_8001ADA4`, and the backdrop shell as a background
actor; each leaf links its primitive at the `AVSZ3` / `AVSZ4` mean of its corners
(`ZSF = 0x555 >> 2` / `0x400 >> 2` under the battle shift `2`, so a bucket is `16`
`SZ`). Nothing in the GPU tests depth, so a body and the additive ring around it
sort by link, not by pixel.

In PSX mode both hosts draw every battle mesh primitive at its corners' mean
`w`, the field's machinery: `camera_frame::prim_link_order` raises
`Renderer::set_field_prim_order` in battle as on the field, which stages
`flags.w = -1` on every draw (`prim_mean_depth` over `prim_c0..prim_c3` on the
vertex stage, the blend pass included, since it shares the vertex stage), and
the play page sets `meanDepth` on every battle placement (`primMeanW`). In the
battle units the port draws `SZ` is `w` itself.

| Class | Clean | PSX mode |
|---|---|---|
| Backdrop shell and spun slot | per pixel | corner mean |
| Ground grid | far bucket (`pin_to_far_bucket`, the page's `u_far_slice`) | far bucket |
| Party and monster bodies | per pixel | corner mean |
| After-image ghosts | per pixel, pushed past the body about the eye | corner mean twenty buckets deeper |
| Effect models, parts, draw-kind-4 nodes, ground shadows | per pixel, [over the stage by link](#a-clean-battle-draws-its-effects-over-the-stage-by-link) | corner mean; farthest corner on a `0x10000000` word |
| Effect-pool billboards | per pixel, over the stage by link | corner mean (the quad's centre) |
| Weapon-trail bands | over the 3D frame in their own order, additive | sorted and depth-tested at their own link, each under the [draw mode it inherits](../battle-actor-rendering.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc) |
| Move-FX streak, clip-tag ribbon | over the 3D frame in their own order | depth-tested at their own link |
| Cast-arm ribbons | depth-tested at their link | depth-tested at their link |
| Theeder fan and beam core, charge beam's near half | over the 3D frame in their own order | depth-tested at their fixed entry (`ot + 0x1000`, `ot + 8`) |
| Theeder prongs, charge beam's far half | over the 3D frame in their own order | depth-tested at their two ends' average entry |
| Battle fades past the text's bucket | over the 3D frame | sorted and depth-tested at their layer's entry |
| Cross Beam's beam bodies | over the 3D frame | sorted and depth-tested at entry `0x400` |
| Other screen primitives (value readout, HUD) | over the 3D frame in their own order | unchanged |

A fixed entry is a depth too. Entry `n` contains the leaves whose mean `SZ` is
`16n..16n+15`, so `engine-screens::battle_fx::battle_link_depth` tests a packet linked
there at `w = 16n` (`theeder_prims_by_link`). PROT 0904's retract fan needs it: retail
links its pairs at entry `0x400`, ahead of the summon creature's panels
(`0x23C..=0x2B5`) and the backdrop shell's near panels (down to `0x26`), so neither
framebuffer of the rising frame shows any of its additive blue. A fan composited over
the frame paints it across them.

A fade's layer is an entry as well: `FUN_80024EE4` links its quad at `ot + 4 * layer`.
Cross Beam's subtractive wash links at `128` and its rings and beams at `64` and `63`,
so the beams draw over it untouched (`screen_layers::scene_fade_prim`). The fade also
links a draw mode with the dither bit down (`0xE100004E` on that frame), so retail draws
everything nearer undithered, and the beam builder's own packets at `0x400` and `2` do
the same through arm 3. The port ends the frame's dither at the same point
([shading](../shading.md#a-battle-frame-can-lose-its-dither),
`World::dither_cut`).

A streak ribbon links at the depth its call projected, which can differ from the depth
the drawn camera gives its anchor. `FUN_801E1D98` links every segment at the entry its
anchor's billboard projection `FUN_800195A8` returned (`jal 0x8003D2C4` at `0x801E20D8`
/ `0x801E2278`), through the GTE view the calling pass had loaded. A module arm calls it
ahead of its exit's camera cut, so the pass that cuts to a new framing links its ribbons
at the old one's depth. Ozma's (`0xA0`) arm-7 exit is an example: a `--ribbon-trace`
recording projects that pass's eight calls through arm 7's view (TR `(0, 4936, 3092)`),
and the ordering table of the first arm-8 frame has those ribbons at entries
`342..=570`, behind the close-up's shell (`174..=455`), so no bolt shows on it.

The port keeps each built ribbon's link depth beside its packets
(`BattleState::cast_ribbon_links`, `flight_ribbon_links`, the view depth through the
dealing view), and both hosts test the packets there. The depth tested is one float step
under the near edge of the ribbon's entry, `16n`: on the edge itself the rounding of the
depth lost single pixels to the entry's own first links. The ribbons are linked ahead of
the walk that links the bodies, and an entry paints its first link last, so retail draws
the ribbon over a face that shares its entry (`FUN_801E1D98` takes the entry from the
projector's return, `jal 0x800195A8` at `0x801E1E44`).

A part or node whose colour word has `0x10000000` set links at its farthest corner, the
field's rule for a record flag `0x800`. The dispatcher stages the word's top byte at
`0x1F800043` (`0x800433D8`) and forces a cued bank for any non-zero mode byte
(`ori a2,a2,1` at `0x800433CC`). Every cued leaf tests the byte's `0x10` except bank 3's
split quad leaf `FUN_80045BB4`, whose sixteen `GT3`s link on their own means
(`ColourWord::links_at_far_corner`).

A node that is not drawn by the dispatcher does not take the rule: the table renderer
(`+0x42` raised) and the shatter renderer (`+0x7A` set) link every triangle at its
`AVSZ3` and never read the bit. Shadow Break's bursting fire ring is such a node, and
links over Jette's leg where the far corner would put it behind.

The hosts draw such a draw with `DRAW_ORDER_FAR_CORNER`; the page bakes those parts and
nodes into a separate stream (`play_battle_fx_far_*`, drawn with `meanDepth` `2`).
Inferno's (`0x9E`) tunnel wall is one: word `0x58000000`, `32` quads `2838` units out
whose near corners reach past the camera. By mean they sort in front of the flame sheet
inside them; the retail table has the wall in buckets `828..938` and the flames in
`397..584`.

<a id="one-entry-draws-its-last-link-first"></a>

One entry draws its last link first. Retail's `addPrim` prepends, so of two packets
linked at one entry the later-linked draws first in every blend mode, and the first
linked paints over it. In a battle frame both hosts draw that order
(`Renderer::set_link_entries`, `camera_frame::prim_link_entries`; the page's
`setLinkEntries`):

- Each primitive keys at its integer entry, the leaf's own arithmetic over integer `SZ`
  (`prim_near_reject::ot_entry`: `OTZ & 0xFFFC` as a word index, or the farthest corner's
  `SZ >> shift`), not at its continuous mean.
- A corner's `SZ` floors the rotated vertex apart from the matrix's whole translation, as
  `RTPS` does, in the shaders (`prim_sz`, `primSz`) and on the host's blend list
  (`prim_near_reject::corner_sz`) alike. Where the matrix entries are whole `q3.12` words
  and the vertex is whole, the product runs in integers. In the close of the Korb battle
  (`kor_party_vahn`) four corners of the backdrop wall sum to `40191`, one under the next
  entry; a float margin on each corner linked the wall one entry deeper, and the mist it
  ties with drew over it.
- Inside the entry it steps back by its place in the frame's link order, so the first
  linked is nearest. The place is the number of primitives linked ahead of its draw,
  stored above the `DRAW_ORDER_*` bits of the draw's order word, plus the primitive's
  ordinal in its mesh, the fraction of the corner record's count component
  (`prim_ref_count_lane`).
- Two draws compute the depth of one entry the same way. The places of one entry are a
  few thousandths of an `SZ` apart, and the mesh shader reads the projection's
  `z = a * w + b` back out of each draw's own matrix. Folded through a camera and a
  model in `f32`, the forward depth row is within rounding of the `w` row, and two
  matrices read `a` apart by several units of `SZ`. A draw of an entry-linked frame
  therefore takes the row from the projection's constants (`reverse_z_exact`); the
  page's depth is a log of `w` and needs none. In `kor_shade_strike` the mist and the
  wall behind it tie on entry `843` (the RAM's table has both there), and the rounding
  let the wall through on that pass alone.
- The opaque pass writes that depth and the blend pass tests it, so a semi-transparent
  primitive linked after an opaque one of the same entry loses to it. The blend list keys
  on the same entry and place (`psx_blend::push_linked_draw_prims`).
- Draws link in retail's class order (`camera_frame::BattleLinkClass`): the effect pool's
  billboards, each body and its ground shadow, the backdrop shell, then the effect nodes. A
  packet's address in the frame's arena is its link order, and the captured tables read so.
- The effect nodes link in list order whatever their emitter. `FUN_8001ADA4` walks a
  scene's parts in one list, library meshes, ribbons, sprite quads and procedural
  rings alike, and an entry paints the node walked first last
  (`World::active_effect_kind4_draws`, `fx_walk_rank`); both hosts take
  their parts and nodes from `effect_draws::FxModelDraws::walked`, and the
  page cuts them into mesh streams without changing that order. Jedo's arm 6 ties a
  subtracting spark with an older ring, which stays whole because it is drawn over
  the spark. Grouped by emitter the two swap.
- A part's own first run links ahead of its arm's next record. `FUN_80021B04` runs the
  new part's program before it returns (`jal 0x80023070` at `0x80021DC0`), and the
  allocator links at the list's tail (`FUN_80020454`). A part that an op-`0x20` call in
  that run creates is therefore between the first part and whatever the arm places next
  (`SummonScene::link_seats_at`). Zenoir's floor ring `0x801F869C`, called for by the
  flash `0x801F8584`, is ahead of the two ground sheets its arm places after the flash,
  and brightens them where they share an entry. Grade `disassembly` + `capture`.
- A battle body's textured and untextured packets link in one walk, channel by channel
  (`FUN_80048A08`), and so do each of its after-images'. The window keeps the halves as
  two meshes at the places of that walk (`hybrid_link_walk_in`, `LinkWalk`), each
  after-image on a rank of its own (`battle_ghost_link_rank`); the page draws one mesh
  in walk order. In `jou_noa_hurricane_kick_open` an opaque `G4` of Noa's covers the
  semi-transparent `GT3` linked after it on entry `133`; counted as two blocks, the
  `GT3` blended over it. A body the table renderer draws still links its halves as
  blocks. Grade `capture`.
- The bodies link one battle seat at a time (`camera_frame::battle_body_link_rank`). The
  draw tick `FUN_800480D8` walks a seat's after-images (`jal 0x80049348` at
  `0x80048254`) and then draws its body (`jal 0x80048A08` at `0x800482F8`), whose ground
  shadow follows it and comes ahead of the next seat's body. In a table of
  `battle_dohaty_gola_gola_strike` the second member's shadow darkens the monster's foot
  where the two share entry `703`. The page bakes the shadows into one stream and links
  them behind every body.
- The pool's billboards are the frame's first battle links. The render walk
  `FUN_80016444` hands list `0`, the bodies', to the draw dispatcher ahead of list `1`,
  the effect nodes'. The pool is not a node: the body draw tick `FUN_800480D8` runs the
  pool's walker `FUN_801E0080` in its preamble (`jal` at `0x80048128`, once a frame
  behind the latch `ctx[+0x272]`), ahead of its own body. A billboard therefore paints
  over any body it shares an entry with.

  `gimard_burning_attack`'s table draws each flame puff (`FT4`, code `0x2E`) after every
  packet of Gimard's on its entry (`22` pairs, none the other way), and the Tail Fire
  tables (`battle_gimard_tail_fire_a` / `_b`,
  `battle_bylon_gimard_v2_tail_fire_mid_cast`) read the same of the party and the
  monster. Linked behind the bodies, a puff lost to Gimard's wing on that still, a wedge
  of `107` pixels. A player summon's creature is a body node the cast links behind the
  seats' on list `0` (the state's list reads Vahn, the monster, Gimard), and the table
  draws it ahead of the monster and of the semi-transparent `GT4`s of page `0x5F`
  wherever they share an entry.
- The backdrop links a copy at a time. Each copy's node walks its object slots in
  ascending order (`0x8001AFC4..0x8001B044` in `FUN_8001ADA4`), so the spun slot `1`
  links inside its own copy's walk, behind slot `0` and ahead of slot `2` and the second
  copy's walls. Both hosts bake the fixed slots of both copies into one mesh and draw
  the spun slot on its own, once a copy. Every primitive stores its place in retail's
  walk (`scene_host::BackdropLinkWalk`; `LinkWalk::placed` on the window, the page's
  `linkPlaces`), so the draws count from one base and neither host draws more. Inside a
  slot the textured and untextured packets interleave as the model's walk emits them,
  and a both-sided copy's reversed twin shares its primitive's place. In
  `kor_shade_strike` the first copy's horizon mist covers a second-copy wall it shares
  an entry with (its RAM tables have the mist's packets ahead of that wall's). Grade
  `disassembly` + `capture`.

The overworld draws that order too (`camera_frame::prim_link_entries` takes
`SceneMode::WorldMap`). Its PROT 0901 leaves link as the field's do (`AVSZ3` / `AVSZ4`,
`mfc2 OTZ` / `andi 0xFFFC` onto the table base, `0x801F7704..0x801F77FC`), at shift `3`
(`0x1F8003A4` in `keikoku_chest_preload`), on the walk camera's `SZ` or a scripted
shot's sixth (`camera_frame::prim_link_scale`), with no near reject armed.
`FUN_80016444` hands the actor lists to the draw walk before the decoration sweep: the
lead's list `0x8007C34C` first, then the landmarks' `0x8007C354`. After them comes
`FUN_8001D058` (`0x80016784`), which runs `FUN_801F69D8`'s cell loop (rows outer,
columns inner, both ascending) and the ground emitter last
(`camera_frame::OverworldLinkClass`, `overworld_link_rank`).

Two leaf quads of a tree whose means differ by less than an entry share one, and the one
linked first paints over. When they were keyed by their exact means, the order of such a
pair came from the hosts' float rounding, and the window and the page drew it
differently toward the horizon. The order word and the link base are above `flags.z`'s
occlusion bit on the native host, where the curve uses `flags.w`; the page takes them in
`u_prim_mean_depth` and each placement's `linkClass` (`field_placement_link_ranks`).

<a id="the-field-links-in-the-same-class-order"></a>
The field draws that order as well (`camera_frame::prim_link_entries` takes
`SceneMode::Field`), in the overworld's class order (`OverworldLinkClass`). A packet's
address in the frame's arena is its place in the link order. The field tables read: the
lead's body first, its drop-shadow cells straight after it, then the placed objects and
the NPCs (the actor lists), then the decoration sweep's cells in grid order (rows outer,
columns inner), the ground emitter's cells, and last the fog sheets
(`mei_house_door_pcsx`, `chest_open_trace_pcsx`, `nilboa2_field_door_hop`; inside each
object the packets ascend in the mesh's own primitive order). When a wall quad and the
floor quad under it in one cell's mesh are linked at one entry, the floor (the earlier
primitive) therefore paints over the wall's last row: `s4_rimelm_door_transition` drew
`83` pixels of a ground quad's top row from the wall above it. Several things follow the
entry:

- a mesh primitive keys at its integer entry, stepped back by its place in the order,
  as in battle;
- a body links as retail's walk of its model emits it, untextured and textured packets
  interleaved (`conc3_ceremony_gala_box`'s table). The port holds the two as two
  meshes on neighbouring ranks, the textured one first, and a posed NPC's or the
  lead's halves carry each primitive's place in that one walk
  (`legaia_tmd::mesh::hybrid_link_walk`, `LinkWalk`): the first half adds nothing to
  the frame's link count and the second the walk's total, so both count from one base
  and the pair links as the interleave. The play page draws the body as one hybrid
  mesh in walk order, the same places. A hair facet that paints over the face quad it
  shares an entry with keeps that tie (Vahn and Noa in `conc3_ceremony_gala_box`,
  `.9996`); of the field stills it moves, none falls more than `.00003`. The lead's
  textured half is the one draw of its rank: any other actor the actor pass draws
  links two ranks on (`DrawLists::lead_draw`), so it never shares the lead's base.
  A placed object's and a decoration cell's halves link in one walk too, on two ranks
  by the object's grid cell (`camera_frame::field_object_link_rank`), object by object.
  Their textured half is built through a texture filter, and a primitive the filter
  drops takes no place in the walk (`hybrid_link_walk_filtered`). On
  `retock_inn_stay_prompt` a flat `F4` and two `GT4`s of one wall share entry `352`; the
  `F4`'s group is linked first, so it paints over the seam between the other two. Grade
  `capture`. A vertex morph moves corners and keeps the primitives, so its halves take the
  rest mesh's places;
- a sorted ground cell (`(max SZ >> 5) + 2`) is behind every mesh primitive of its entry
  and ahead of the sheets (`field_sorted_cell_depth`, a quarter of a link short of the
  entry's far edge);
- the lead's drop-shadow cells take the place inside their entry where the lead's own
  primitives end (`World::field_drop_shadows`, the renderer's `link_first_rank_place`):
  under the lead's feet, over a floor primitive or a light shaft linked there after them
  (`rikuroa2_field_door_hop`: the cell and a shaft triangle both on entry `286`). A
  placement's cells link the same way, where its own body's primitives end
  (`ScreenFxState::link_placement_places`). In `urudre1_house_cutscene`'s table a blob's
  cell and its caster's boot quad share entry `138` and the cell is the later link, so
  the boot paints over it. Both hosts stage the places off the frame they last drew (the
  page through `play_set_link_npc_places`);
- a fog sheet stands at the far edge of its entry (`FogQuad::linked_at_entry`), under
  every mesh primitive of it.

<a id="the-placements-list-links-in-node-order"></a>
Inside the actor lists the order is each list's node order. A list is a tail-appended
chain: `FUN_80020454` links a new node after the list's last (`tail->next = node`, then
the head's `+0xC` moves on) and `FUN_800204A4` unlinks one, and the draw walk runs head
to tail. On the placements' list `_DAT_8007C354` the order is therefore:

1. the placements the spawn loop `FUN_8003AEB0` seated, in partition order;
2. the script-bound placed objects (the init sweep `FUN_8003A55C`, `lw a2,-0x3cac` at
   `0x8003A708`);
3. every placement a seat op (`0x23`, `4C 51`: `FUN_801D81E0`) or a `4C D2` re-seat has
   linked back at the tail, oldest first.

`vozz_tree_revival_return`'s list reads flats `5`, `8`, `11..27`, the object nodes, then
flats `9`, `6`, `7`. The revived tree (flat `8`) and the light disc under it (bound
objects `3` and `2`) meet there on entry `314`: a trunk triangle with corners at `SZ`
`9932`, `10126` and `10285` and the disc's near quad at `10062`, `10522`, `9514` and
`10213`. The tree is the earlier node, so its triangle paints over the disc. Both hosts'
ranks follow the list (`camera_frame::field_npc_link_rank`, `FieldListPlace`, off
`FieldNpcState::tail_relinks`; the page reads it through `play_npc_link_rank`). With
every NPC ranked behind the placed objects the disc painted over `288` pixels of the
trunk: the still reads `.9994` from `.9946`.

A placed object no script binds is on another list. The window sweep `FUN_801D7B50` links it on
`_DAT_8007C36C` (`lw a2,0x24(s7)` at `0x801D7D50`), and `FUN_80016444` draws that list after
`_DAT_8007C354` (the calls at `0x80016718` and `0x80016738`), so such an object links behind every
placement, relinked or not (`FieldListPlace::Window`, `field_object_link_rank`).
`conc3_ceremony_zeto_box`'s packet addresses run the same way: the bound prop's, then five
drawn bodies each with its four shadow cells, then the window-owned objects, then the
decoration cells. A shadow cell and a window-owned floor quad share entry `104` there, and the
cell paints over it. Grade `disassembly` (the chain, the two sweeps, the pass order) + `capture`
(the lists, the packet addresses and the pixels).

A frame drawn by entry also takes no coplanar depth lift (`FieldDrawLifts::depth_draw`,
the page's `_stageDepthLift`). The lift is still taken out of the draw's model, and the
link order decides between the two surfaces as it does on the console. With the lift
left in, the Genesis Tree's ray quad on entry `356` came out in front of the ground cell
on `355` (`vozz_tree_revival_return`).

<a id="the-fishing-venue-links-per-primitive"></a>
The fishing venue draws through the same leaves, so PSX mode links it per primitive as
it does the dance hall (`camera_frame::prim_link_order` takes `SceneMode::Fishing`; the
page's `primLink`). The table of `minigame_fishing_retail_shore_displayed` has a row of
the lake bed on entry `159` and the water over it on `149`, so the water covers that row
whole. With per-pixel depth the bed came through wherever it is above the water's plane.
The venue's cross-draw coplanar lift is left out of a PSX-look build as well
(`fishing_scene`, on `coplanar_nudge`), because it put the bed's corners a pixel high.
The shore reads `.9936` from `.9815` and the exchange list `.9996` from `.9888`; all ten
scored fishing stills rise. Grade `capture`.

<a id="the-minigame-venues-draw-by-run"></a>

## The minigame venues draw by run

The dance hall, the Baka Fighter duel and the fishing pond draw each ordering-table
entry in link order, as the field does. The duel and the pond are one mesh each, built
in retail's link order, and a table of runs says where each stretch of its index list
links (`engine-minigame-scenes::venue_link::VenueRunSpan`). Both hosts cut the same
draws out of it: the native window's `VenuePart`, the play page's `singleDraws` off
`play_mg_*_scene_link_runs`.

| Venue | Shift | Runs, in link order |
|---|---|---|
| Baka Fighter | `2` | floor at the deep end; glow at its farthest corner; drop shadows; walls and bodies; impact parts |
| Fishing pond | `3` | sky strip at word `0x400`; the three bodies, ten buckets nearer; map objects; ground cells; clear-colour plate |
| Dance hall | `2` | bodies; the marker block's actors; the hall's cells, a record at a time |

- **The shift** is the scratch byte `0x1F8003A4`, which sets how much depth one entry
  covers (`4 << shift` `SZ`). Every mean-linked packet of
  `minigame_baka_fighter_retail_select` and `minigame_dance_retail_go_out` is on the
  entry shift `2` gives, and the pond's on shift `3`.
- **The duel's floor** (`FUN_801CEB84`) goes to the one slot
  `OT + (0x3FEC >> shift) * 4`, so it draws behind everything else of the frame. The port
  draws it apart under `pin_to_far_bucket` (the page's `u_far_slice`), as it draws the
  battle's ground grid. The glow then needs no pull toward the eye, and the faces of the
  fighters' shoes cover their soles.
- **The pond's bodies** have the floor sampler's `0x800000` in `+0x10`, the near bit of
  [the field's link rules](#draw-order-on-the-field). Their blended primitives key ten
  entries nearer with the opaque ones, on every host and mode that draws by entry.
- **The back faces** of the walls, the bodies and the map's objects do not draw: their
  colour words carry no `0x08000000`, so each leaf's `NCLIP` rejects them. Drawn both
  ways, a back face that shares an entry with a front one linked later paints over it. The
  glow (`0x99000000`), the shadows (`0x8A000000`) and the impact parts (mode byte `0xC9`)
  are double-sided.

A clean frame keeps per-pixel depth, both faces and one draw. Grade `disassembly` +
`capture`: the player select matches every pixel of
`minigame_baka_fighter_retail_select`, and the stills of the pond and the hall read
`.993` and up.

PSX mode also leaves the primitives inside one mesh in place. The clean frame's build
moves a primitive lying on another half a unit off it
(`legaia_tmd::mesh::separate_coplanar_prims`). In PSX mode that half unit puts corners
on the next pixel, shifts texel rows and can lift the primitive an entry; it caused all
but a dozen of the last differing pixels of `keikoku_chest_pre`. Each host's PSX switch
turns the pass off for the meshes built after it (`set_coplanar_nudge`). A host that
switches the look builds its scene's meshes again on the next field frame, and a switch
in a fight or a minigame, whose VRAM is not the scene's, waits for the field to come
back (`rebind_live_npc_models`; the page's `_rebuild` under `_meshPsx`).

The window's blend pass reads the same place off a sheet's or a cell's key
(`Renderer::set_overlay_entry_places`): the whole part of the key's entry coordinate
is the entry and the fraction a count of the frame's links, so a cell draws after the
blended primitives linked behind it and a sheet first. On a battle or the overworld a
scene-sorted screen primitive is its entry's last link, as before.

The page stages the same ranks (`field_terrain_link_ranks`,
`field_placement_link_ranks`, an NPC with the actors), keys its sorted ground cells
and sheets the same way and hands the lead's place back (`play_set_link_lead_place`);
its blend pass still draws a sorted screen primitive as its entry's last link. Grade
`capture` (the tables).

Doomsday's arm `0x0A` (PROT 0965) shows the order clearly. Its blue planet is an opaque
disc (word `0x48000000`, radius `320`) and an additive disc around it (word
`0xC9000000`, radius `384`) on one node point. A retail table of the arm links all `64`
of their packets at entry `692`, the additive ones first in the walk, so the opaque disc
covers the additive one's centre and only the rim glows. Sorted with every
semi-transparent primitive after the opaque ones, the planet reads bright blue
(`cort_evolved_card_pre_doomsday__B6` arm `0x0A` `.906` against `1.000`, arm `0x0B`
`.957` against `1.000`).

On the battle stills the order raises fourteen, the most on a backdrop trunk and a
creature's shadow (`battle_vozz_mushrin_strike` `1.000`, `battle_rikuroa2_golem_strike`
`1.000`), and drops two (`battle_vozz_viguro_thunder_break_mid_cast` by `.002`,
`battle_jou_cort_181_strike` by `.001`). Grade `disassembly` (the leaves) + `capture`
(the table). On such a frame the page draws each actor's ground shadow as a separate
stream (`play_battle_fx_shadow_parts`), linked in its seat after the body it belongs to;
on any other the shadows are part of its effect stream. The host pair's `cast_doomsday`
scene films the cast on both.

The mean is the primitive's, not the triangle's. Retail links a quad at the `AVSZ4` mean
of its four corners with each `SZ` saturated at `0` (`RTPT` and `RTPS` at `0x80043CC4` /
`0x80043D28`, `AVSZ4` at `0x80043D58`, `OTZ & 0xFFFC` at `0x80043D64..0x80043D78` in
`FUN_80043C6C`), so a split quad's two triangles share one key. `SemiPrim::depth_key`
keys each triangle on the corners of the primitive the shared `prim_corner_plan` puts it
in (a quad's four, a lone triangle's three), each corner's `w` floored at `0` before the
mean; the play page keys its own the same way off the plan it binds (`semiPrimKey`).

On most quads a triangle's centroid and the quad's mean agree to a bucket; on a
degenerate fan quad they do not. Mystic Shield's arm-2 pit
(`chitei2_cort_pre_mystic_shield`, a retail table of the arm rasterised with
`ot-raster.py`) is two fans of `GT4`s (code `0x3E`, CLUT `0x7F84`, subtractive) whose
first and third corners are the fan's centre, under `96` additive smoke sprites (`0x2E`,
CLUT `0x76C0`, buckets `84..186`). A near fan quad reaches past the screen's foot and
links at bucket `135`, behind half the smoke. Its one real triangle weights the near rim
`2/3` where the mean weights it `1/2`, so when the port keyed on the triangle it sorted
the quad in front of the smoke and the frame showed the pit's dark wedges over it. Keyed
on the quad's mean, the pit sorts behind the near smoke as retail's table draws it:
`chitei2_cort_pre_mystic_shield` reads `.9889` against `.9830` on both film seats.

Across the retail-compare stills six rise (`conc3_ceremony_mist_pillar` `1.000`,
`battle_tunnelb_nova_scythe_wind_mid_cast` `1.000`, `chitei2_cort_pre_guilty_cross` and
`chitei2_cort_pre_mystic_circle` to `1.000`) and one falls,
`credits_eddoman_fullscreen_pcsx` by `.0009`; no film of the seru, enemy or arts sets
falls more than `.0002`. Grade `disassembly` (the leaf) + `capture` (the table).

The retail table of Dohati's Chaos Breath, arm 1, shows this class of effect
(`ot-raster.py` on a RAM image of the recording). The rings' additive `GT4`s (code
`0x3E`, CLUT `0x7F84`) are in buckets `50..64` with corners from the top of the screen
to below its bottom, and the body's packets (CLUTs `0x7900..0x7905`) in `113..308`, so
the ring paints over the belly. Per pixel the belly is in front of the ring wherever it
reaches past the ring's radius.

Scores on Sol Tower's shell: `battle_kor_dead_bone_strike` `1.000`,
`battle_korb2_kemaro_strike` `1.000`, `battle_kor_spoon_strike` `.998`.

Two primitives at exactly one mean depth, such as Genocidal Cannon's four overlapping
octagon nodes over one side-band page, keep the first one drawn: the opaque pass tests
depth strictly on both hosts (`Greater` on the window's reversed-Z buffer, `LESS` on the
page), and each blend pass keeps the equal test. The page bakes those nodes into one
stream in the window's draw order, so the tie goes to the same node on both
([host drift](../../tooling/host-drift/host-pair-findings.md#what-it-has-found)).

A backdrop wall can be authored once per side, as two faces over one outline with
opposite windings. These tie the same way, and the mirrored copy draws both. Its colour
word `0x48000000` lowers the dispatcher's winding mask to `0x7FFFFFFF`
(`0x80043520..0x80043540`), under which no leaf's two-half `NCLIP` test turns a face
away for its winding (`0x80044E68..0x80044EAC` in `FUN_80044DC8`; a kind-17 quad whose
first half has no area is
[still dropped](../renderer/dispatch.md#the-masked-flat-quad)). Both faces therefore
reach one bucket, and the one linked first paints last, whichever way it winds (a bucket
draws its newest link first).
`backdrop_shell_mesh` contains that copy once per winding and draws it under the cull,
so each face's surviving twin has to be at its face's own place in the list. It runs
each primitive's reversed twin directly after it (a quad's two triangles together, the
pairing its corners are read from), and the face first in the TMD keeps the tie. When
the reversed run was appended whole, a face that winds away in the forward run reached
the frame after every forward face and lost. On `garmel`'s stage the wall band
(`POLY_GT4`, CLUT `0x7643`) then drew its lit face (top colour `87` or `127`) over the
`47` face retail's table draws last (`battle_garmel_party_vahn_tornado_flame_open`
`1.000`, `battle_garmel_party_gala_flying_knee_mid` `.993`). Grade `disassembly` +
`capture`.

<a id="an-arts-ghost-links-farther"></a>
An arts after-image ghost links twenty buckets behind its own corners. The ghost walk
draws each ghost through the body draw `FUN_80048A08` on a node whose `+0x10` has
`0x800000` set, and that arm adds `0x50` bytes to the table base before the leaves link
(`0x80048E60..0x80048E80`) and takes them off after (`0x80048FEC..0x8004900C`): twenty
slots, `320` `SZ` in battle. The live body therefore covers its ghost wherever the two
overlap, and a ghost trailing a caster covers what is more than twenty slots behind it
and no nearer.

In PSX mode both hosts draw a ghost at its own pose with `DRAW_ORDER_FAR_BUCKETS` (the
page's `meanDepth` `9`), and the window keys its semi prims twenty slots deeper too
(`prim_near_reject::ot_buckets_view_depth`). The clean frame keeps an approximation,
each ghost scaled about the eye until it is past its body, because a depth buffer needs
the separation and a link does not. On the battle stills the link rises fifteen and
drops none: `battle_jou_nighto_v3_eye_beam_mid_cast` `1.000`,
`battle_deene_ironman_jagged_earth_mid_cast` `.983`, `battle_vahn_tri_somersault_super`.

The battle's screen-space packets link among the scene's. `FUN_800485BC` links each
weapon-trail band at its four corners' projector depths averaged
(`0x80048950..0x80048980`; an entry is `(SZ >> 2) >> 2`, sixteen `SZ`: the projector
`FUN_800195A8` shifts by the table's shift byte `0x1F8003A4`, `srlv` at `0x80019694`,
which the port's trail placement had left at `0`). `FUN_801E1AB0` / `FUN_801E1D98` link
the move-FX afterimage and each ribbon packet at the projector's return for their
anchor: the launch point (lifted `+0x120` for the single afterimage) or the clip-tag
ribbon's target seat.

In PSX mode both hosts draw those packets depth-tested at that depth
(`battle_fx_prims_by_link`, the screen-prim pass's per-corner depth). The band takes its
entry's near edge, the streak and ribbon the anchor's own depth, so a body linked nearer
covers them and they cover what is linked behind. The bands also sort among the scene's
semi-transparent primitives, as the last of their entry to draw
(`battle_trail::ot_entry_scene_key`): a seat's trail links ahead of its after-images and
body. The streak and the ribbon sort the same way at their anchor's entry
(`screen_passes::ribbon_link`), and so do Deadly Rain's streaks, whose routine
(`FUN_801F7B88`, PROT 0920) the draw tick calls ahead of the bodies (`0x800481A0`): a
shadow disc linked nearer than a streak subtracts from it. The clean frame composites
them all over the 3D frame.

Not modelled: the order of a band against an earlier seat's packets and the effect
pool's on one entry, which draw after it on retail. Clean rendering keeps per-pixel
depth between bodies and effects, because a mean pops as the camera turns. The retail
frame shows that popping, and the clean frame does not have to.

<a id="a-clean-battle-draws-its-effects-over-the-stage-by-link"></a>

### Effects over the stage in clean battles

Retail's table lets an effect that lies in the floor, or reaches a little under
it, paint over the floor whole: the floor panel's mean is farther than the
effect's. A depth buffer cuts it off along the floor. Kemaro's ground ring (cast
`0x90`) dips under the flat far ground of `map01`'s shell, which per-pixel depth
drew over the ring's far half; Gizam's Water Hazard loses its sheet's edge on
`jou`'s rock the same way. The ground grid never hides an effect: it is in the far bucket
on a clean frame too.

A clean battle frame that draws effects therefore applies retail's order, against the
stage alone (`renderer/stage_links.rs`; on the page `webgl-stage-keys.js` and
`stage_fx_w` in `webgl-shaders.js`):

- **The key pass** draws the stage's own draws (the shell and its spun slot) into
  a float target: at each pixel the visible surface's depth, the depth its
  primitive links at, and its plane.
- **An effect fragment the stage would hide** takes a depth just in front of that
  surface when its primitive links nearer than the surface's, by the corners'
  mean or the farthest corner, and the surface gives way: it is a floor (it faces
  up to the eye within 45 degrees of level), or the primitive reaches through it. A
  primitive wholly behind a wall stays behind it whatever the two means say, so
  nothing shows through a wall from a camera retail never had.
- Everything else keeps per-pixel depth. The fragment stands at the stage's
  surface, so a body or a nearer effect in front of that surface still covers it.
  Where retail links the stage in front, the effect stays hidden.

The cast rain's lines and Aluru's bands, screen quads already tested at their link, need
no such rule: no stage surface hides any of them. The rain links a line at
`(depth / 2) >> 2`, its mean `SZ` under the battle's shift, where a mesh leaf links at a
sixteenth. In a recorded table a line of depth `4128` is in entry `516`, so a streak is
four times as deep as a body at its distance (`cast_rain::rain_link_depth`).

PSX mode does not run the rule, and neither does a frame with no effect. The page also
skips the key pass on a frame where no effect triangle has a corner past the plane of a
stage triangle it overlaps on screen (`reaches`): no fragment is hidden there, and most
frames' only effects are ground shadows clear of the shell. The window's key pass draws
the stage only inside the effects' projected boxes (`fx_screen_rect`), since an effect
fragment reads the key at its own pixel alone; a box with a corner at or behind the eye
takes the whole view. `LEGAIA_DIAG_NO_STAGE_LINKS` draws the frame without it, and
`LEGAIA_DIAG_STAGE_EFFECTS=<dir>` counts, per captured frame, the pixels it changes.
Both hosts implement the same rule (`tests/stage_links_parity.rs`).

<a id="sheets-on-one-plane-in-a-clean-battle"></a>

### Sheets on one plane in clean battles

Many cast nodes are flat sprites that face the camera, and several can stand on
one plane. In retail they share an ordering-table entry, where the node the
dispatcher walks first paints last. On a depth buffer the rounding of their
matrices decides instead. Ozma's cast (`0xA0`) throws its stones and its smoke on
one plane, `4838` deep, and a stone is black on half its frames: a stone retail
draws under the smoke showed as a black disc in it.

`effect_draws::order_tied_sheets` gives a clean battle retail's order. Each flat node
moves toward the eye until it is a step in front of every sheet it overlaps that retail
paints under it: one in a farther entry, or one of its own entry walked behind it. It
moves along its own view rays, so it covers the same pixels. A stone walked ahead of the
smoke still paints over it, as in retail. Both hosts draw from this list, and PSX mode,
which sorts by link, skips the step.

A step is `1/1024` of the depth, or eight steps of the depth buffer where those are
wider (`tied_sheet_share`). The buffer stores `1 - near / z` in an `f32`, whose steps
are 16 units of depth at `32768`. Iota's vortex (`0x93`) is at that depth: with steps of
32 units its blue ring lost the depth test to the disc behind it on single frames.

<a id="the-far-bucket-under-the-cast-wash"></a>

<a id="the-entry-sz-saturates-at"></a>
### The entry `SZ` saturates at

A triangle whose corners are all past `SZ = 0xFFFF` links at entry `0xFFB`
(`ZSF3 = 0x555 >> 2`), and the ground grid's own word is the same entry (`0x3FEC >> 2`).
Thousands of a cast's far glints can tie there, drawn last link first. An `f32` depth
can hardly separate one link from the next at that distance, so from that entry on the
port gives each entry the room of `256` (`prim_entry_w`, the page's `primEntryW`). In a
frame drawn by entry the grid takes the depth of its own entry too
(`far_pinned_entry_depth`), so a quad linked past it paints first and the grid covers
it. The grid links ahead of every body and part, so within the entry it is drawn last and
covers them: its tiles are in the near half of the entry's room, and the first tile linked
is the nearest. The ordering tables of a Spikefish Flute and of a Mega Tail Fire film hold
`232` and `468` tiles in entry `0xFFB`, all of them behind the last of the far triangles
in the order the GPU walks.
Both apply in PSX mode only: a clean battle keeps the grid behind everything.

### Backdrops in the far bucket

The table has `4096` words and `SZ` saturates at `0xFFFF`, so a quad whose four corners
are past that depth links in the last word: `AVSZ4` under `ZSF4 = 0x400 >> 2` is the sum
over `16`, `0x3FFF`, and `& 0xFFFC` gives `ot + 0x3FFC`. No triangle reaches it
(`ZSF3 = 0x555 >> 2`). The GPU walks that bucket first, last-linked first. While a cast
module holds its band wash, the dispatchers' tail links the wash's opaque `G4`s there
before the actor walk draws the scene (`FUN_801F2410`,
[`cast_colour_wash`](../../../crates/render-kernels/src/cast_colour_wash.rs)). Every
scene quad linked there later is therefore painted first and covered, and nothing of it
shows.

The scanline modes link their textured strips in that bucket too, and a clear texel shows
what is linked there after them: a table of the evolved Songi's Genocidal Cannon has its
`576` strips at entry `4095` over two backdrop quads of the stage sky.

In a frame drawn by link, both hosts place the wash inside the bucket: behind every nearer
entry, over the bucket's other quads, and ahead of the scene's blended primitives
(`cast_colour_wash::linked_last`). In a clean frame the wash is a far-plane layer under the
whole scene, so a quad of that bucket draws over it at its own depth. The shared effect-draw
list drops such quads from a draw-kind-4 node's mesh while the band wash covers the bucket
(`effect_draws::drop_far_bucket_quads`, `World::cast_wash_covers_far_bucket`), in both
modes. Kemaro's arm-17 discs are an example
([cast module](../cast-module/notes-summon-creatures.md)): a retail table of arm `0x12`
rasterised with and without their `32` packets is the same picture.
