# Cast modules: Seru films on retail's steps

Part of [cast modules](../cast-module.md). Case notes on the player's Seru casts, replayed on the frame steps and `rand()` words of their recordings.

Run that way the pacing is out of the comparison, so an *arm* (one state of the cast module's script) that scores below the rest is a drawing error in the port, a fault of the recording, or a fault of the comparison. This page records which it was for each arm that was low.

## Summary by arm

Most of the low arms are explained. In the table, *cause* says whether the difference is in the port, in the recording or in how frames are paired. Scores are per pair of frames, with `1.000` identical.

| Cast and arm | Cause | State |
|---|---|---|
| Kemaro (PROT 0918, `0x90` film), arm 13 | Spear and ring on retail's pass | fixed |
| Kemaro, arm 19 | Reads `1.000`, lowest pair `.9996` | settled |
| Ozma, arms 8 and 9 | Frame pairing | explained |
| Ozma, arms 7 and 8, body close-up | The port cut the creature's quads on the wrong diagonal | fixed |
| Zenoir, arms 7 and 8 | The port placed the ray groups a pass ahead; the camera's focus | fixed |
| Freed (`0x8A`), arms 8 and 9 | The port scaled the rings before shattering them | fixed |
| Freed, arm 4 | The scoring instrument | fixed |
| Slippery, arm 10 | The recording emulator's line drawing | explained |
| Viguro, arm 12 | Rasteriser edges, under a pixel | explained |
| Theeder (`0x82`), first sweep frame | The port did not wrap the core glow's vertex to the GPU's 11 bits | fixed |
| Done band close-up, `0x90` film and Rogue Thunder | The port's floor did not follow the focus height | fixed |
| `s84`, Done band | Camera yaw | fixed |

An arm that is low only on the plain run reflects the recording's pacing and not the director ([the image table](../../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`. The arms that closed are also in the settled register ([battle](../../reference/re-settled-threads/battle.md)) and on the [cast module](notes-summon-creatures.md) page.

## Kemaro's bite

The bite is on retail's pass. A `--retail-parts` recording of the `0x90` film (`captures/film-retail/_w84-s5/s90_parts`) and the engine's `LEGAIA_DIAG_CAST_PARTS` on retail's steps and words both make the spear's first move (`z` `0` to `-1024`, then `-2048`) on the pass that seats the ring and cross (retail vsync `2293`, engine tick `2201`), as arm 13's shared gate on the undrained word requires (`0x801F7C2C..0x801F7D38`). Arm 13 reads `1.000` and the film `.9997` strict on the new recording and on the cached one.

Arm 19, the stage fading back in, reads `1.000` over its `46` strict pairs on retail's steps and words, and no pair is under `.9996`. Grade `capture`.

## Ozma

Arms 7 to 9, the bolts, read about `.98` with the `rand()` stream intact. The bolts of arms 8 and 9 match retail's packet for packet. RAM images of arm 8 (vsyncs `1450`, `1460`, `1480`), read against the engine's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS_TICKS`), pair all `36..39` of each table's bolt packets with none moved, on the ticks that table was built on (record 1 of `1460` with ticks `1004..1006`, record 0 with `1008..1010`). What lowers the score is which pass's ring the paired frame shows.

The body close-up (`sA0` arms 7 and 8) read `.82` a pair because the port cut the creature's quads along the wrong diagonal. The creature's node raises `+0x42`, which sends its objects through the table renderer. That renderer fans each quad from its first corner as two `GT3`s on `v0`-`v3`, each in its own bucket ([a raised actor's quads](../renderer/mesh-leaf.md#what-a-raised-0x42-draws)), and the port drew them as the dispatcher's `GT4`, cut on `v1`-`v2`.
A RAM image of the arm, drawn by `ot-soft`, reproduces retail's frame to the pixel and holds `169` of the creature's quads as such pairs. A `--watch` on one packet finds the fan's stores (`0x80027CD8`, `0x80027E68`).

With the quads cut retail's way on both hosts, every Seru film whose creature raises `+0x42` rises and no film falls: `sA0`, `s9E` `.9987`, `s8D` `.9973`, `s8B` `.9982`, `s99` (with its row's clip and shadow radius since ported) `.9998`, Thunder Needle `.9914`. Grade `disassembly` + `capture`.

## Zenoir

Arm 7's difference was the position of its rays. A RAM image inside the arm (`captures/film-retail/_w81-s5d/s86_arm7_ram`, retail vsync `1101`) holds the two live ray groups with the engine's own words on the same clip cursor. Each ray's radii, spin and phase are equal (`(45, 549)` at `371`, phase `256`), so the `rand()` draws are retail's. The groups' positions differed:

| Group | Retail | Port |
|---|---|---|
| First | `(278, -334, -2540)` | `(278, -336, -2542)` |
| Second | `(278, -338, -2546)` | `(278, -339, -2546)` |

The stager places them on the creature's display position `+0x3C..+0x40`. Only the draw's pose decode `FUN_8004998C` stores those words, and the stager runs in a part's tick ahead of that pass's draw. Retail's point is therefore the centroid of the clip cursor one pass back (`-334` at cursor `544`, where the port read `560`'s `-336`). Placed on the position the previous pass drew with, the arm reads `.994` and the film `.9953`; a position one pass ahead costs the arm `.06`. Gizam's stager arms 4 and 5 read the same point (`s84` `.9905`). Grade `disassembly` + `capture`.

The arm's last frame and arm 8's six pairs were the camera's focus, which arm 7 cuts to the creature's body pair. The creature's last frame blends toward the clip queued behind it ([the HP word](damage-draws.md#the-creatures-hp-word-opens-its-last-frames-blend)), and with that the film reads `.9984`. Grade `disassembly` + `capture`.

## Freed's assembly

In `0x8A` arms 8 and 9 the port did two steps in the wrong order. A RAM image of arm 8 (`captures/film-retail/_w81-s5g/s8A_arm8_ram`, vsync `869`) draws, through `ot-soft`, the frame retail shows at `879` to the pixel. Its packets are `422` semi-transparent `GT3` shards (page `0xA8`, CLUT `0x7A00`) from fourteen ring nodes on one seat, with deformation row `0`, `+0x7A` at `640` rising `64` a pass, and render scale `+0x72` at `0xE00` falling `0x100` a pass.

The port built each ring already scaled and shattered that, so every corner rounded once more ahead of a push of six centroids, and `288` of the `422` shards were a pixel off. Shattered in the build's halfwords and scaled after ([the shatter port](../renderer/shatter.md#port)), `398` are on retail's corners, the paired frame differs in `12` pixels of one step, arm 8 reads `.9997` and arm 9 `.9962`. The creature's own re-forming body (`536` `FT3`, page `0x17`) takes its shards on the GTE's eye points. Grade `capture`.

## Freed's arm 4

The scoring instrument caused this one (`0x8A` film, `.906` at its lowest, retail vsync `653`, engine tick `677`). Under the PCSX-Redux instrument (`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`) the engine drew one-pixel dark and bright lines along the crystals' quad seams, which neither the recording nor the engine's console-rule frame shows (`(2, 2, 2)` in 5-bit where retail reads `(24, 31, 31)`).

The crystals are a raised node's far-arm mesh, which retail links as two `GT3` packets fanned on `v0`-`v3`. Emitted as a fan on shared corners, the primitive plan read each pair as one `GT4` in packet order. The instrument then took the quad as folded, and its widening margins pointed inward ([the fan's record](../renderer-port/gpu-rules.md#a-far-arm-fan-is-two-triangles)).
Drawn as two triangles under the instrument, the seams close on the `0x8A` film, on the `0x90` film, whose creature and floor slab take the same arm, and on the enemy set's `teien_berserker_pre_stone_circle__B9` (`.9973`). No film and no battle still falls. Grade `disassembly` + `capture`.

## Slippery and Viguro

Slippery's arm 10 (`.977`) has retail's `rand()` words, damage and camera. The recording lacks the rain streaks that lean one way. PCSX-Redux's shaded-line routine leaves them out, and the game draws them ([its notes](notes-summon-holds.md#prot-0920-slippery)).

Viguro's arm-12 bolts use the same ribbon call and land on retail's stroke for stroke and pass for pass, leaving one-pixel fringes along each segment. A RAM image of its lowest frame (vsync `1289`) pairs every bolt packet and all `172` of the green streak packets with the census of the paired tick (`1356`) at a median offset under a pixel, none moved. The residual is in the rasteriser's edges and not in the geometry.

## Theeder's first sweep frame

On this frame retail shows a screen-wide wedge ([its notes](notes-seru.md#prot-0904-theeder)). It is the exit pass's own packet and not a fan pair of the next pass. Arm 11's exit pass draws the core alone, from the root `(182, 132)` to the rest tip, which is behind the eye and saturates to `(-1024, 1023)`. The core's left glow is the quad `[a - 2, a, b - 2, b]`: its third corner is `x = -1026`, which the GPU reads as a signed 11-bit `1022`. The quad's second half is the triangle from the root to both bottom corners of the coordinate space, the wedge.

The recording's pixels carry the packet's Gouraud: the core colour `(8, 8, 24)` in 5-bit over the ground at the apex and the left, falling to `(7, 7, 20)` at the right edge, toward the wrapped corner's black. PCSX-Redux draws the quad because its `checkCoord4` tests the last corner's span only where the first corner is negative too; a console's span limit skips it, so the wedge is the recording emulator's picture of a packet the game does emit.

The port wraps every screen packet's vertices and keeps the quad under the emulator's rule (`screen_prim::gpu_wrap_packets`), and the frame reads `exact` `.993` (`.866` before). Where the folded quad's two halves overlap, each adds its own colour, and the overlay shader shades each fragment as the half it was rasterised for. The earlier reading, that the paired frames belonged to different passes, is withdrawn: with the wedge drawn on the exit pass's tick the pairing holds. Grade `disassembly` + `capture`.

## The Done band's close-up

The `0x90` film's lowest run is in the Done band, in the close-up under the magic-level banner (state `0x51`, retail vsyncs `2611..2647`). It read `.75` a pair with the camera equal on every channel the film compares, and the pixels differed only on the near floor below row `141`. The band eases the focus height back to `0` from where the cast left it. Retail's floor stays at the focus height and the port's stayed below it ([the grid follows the focus](../battle-stage-camera/background.md#the-grid-follows-the-focus)).

With the floor lifted the run reads `1.000` and the film rises on retail's steps and words. Rogue Thunder's capture arm `0x6A` band (`.806` over `53` passes) had the same cause, and its film rises with it. No other film of the Seru and enemy sets moves. Grade `disassembly` + `capture`.

`s84`'s Done band (`.66` a pair over `28` passes) was the [camera's](../battle-stage-camera/camera-film-notes.md) yaw, from the pass at the end of Gizam's release being priced on the wrong arm. Priced on the right one, the band reads `.99` and up and the film `.9989`. Grade `disassembly` + `capture`.

## Arms settled by their packets

Each of these was found by pairing the film's lowest frame with a RAM image of the same pass and comparing the two ordering tables. Grade `disassembly` + `capture`.

| Film | What differed | Cause |
|---|---|---|
| `s85`, `s84` | Raised parts' texels | The table renderer's clip runs in integers |
| `s83` | Vera's victim dark under the flash | [Arm 1 gives it its own colours at once](notes-seru.md#prot-0905-vera) |
| `s86` | One step of colour on Zenoir's shards | [The shatter renderer has no flat bank](../battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68) |
| `s99` | One step of colour on the raised body's cut edges | [The clip steps between cued colours](../renderer/mesh-leaf.md) |
| `s87`, `sA0` | Bolt and ribbon segments | [The emulator walks a screen quad whole](../renderer-port/native-target.md) |
| `s8B` | The whirlwind's texture on its first frame | Nova's rings are spawned on a random yaw (`0x801F7BBC..0x801F7C5C`), not given it a pass later |
| `s88`, `s89` | The creature's colour as it lands | [The arm's colour word behind the installer](notes-seru-late.md#the-creatures-first-colour) |
| `s8B` | Nova's creature dark on its first passes | Its arm stores no colour word, so the installer's white eases down |
| `s8C` | One step of colour on a broken body's after-images | [A ghost's shards take the weight as stored](../renderer/shatter.md) |
| `s8D` | Paired puffs flipped the other way | [Two spawns of one frame share the walk](../effect-vm.md#a-spawn-ahead-of-the-walk) |
| `s8E` | The foe's shadow under Aluru's bands | The bands sort among blended primitives at their entry |
| `s8E` | A white shard at the lens during the assembly | [The shatter's depth window](../renderer/shatter.md) |
| `s93` | A lit column beside each of Iota's sparkles | The instrument: a fragment on a split quad's shared edge took the other half's plane |
| `s9C` | One row of the floor's far edge | [The floor's cue past the far cull](../battle-stage-camera/background.md) |
| `sA0` | A lightning ribbon cut by a face of the creature | [A ribbon sorts at its entry's near edge](../renderer-port/link-order.md) |
| `s91` | Spoon's sparkles | [A spawn ahead of the pool's walk](../effect-vm.md#a-spawn-ahead-of-the-walk) |
| `s92` | Rain over the creature | [A streak's entry](../renderer-port/link-order.md) |
| `s93` | The dying foe | [Iota shrinks its size class](notes-seru.md#struck-seats-facing) |
| `s94` | The crystal ring | [Puera's arm `0x13` widens it](notes-summon-holds.md#pueras-ring) |
| `s9A` | Arm 5's curtain, the meteors' edges | [Shard corners](../renderer/shatter.md), and faces judged on the saturated screen words |
| `s82` | Single pixels along a ribbon's joints | [A ribbon stands under its entry's near edge](../renderer-port/link-order.md) |
| `s90` | Kemaro's victim standing still in the light | Arms `0x12` and `0x13` quiver it (`0x801F86E4..0x801F8758`) |
| `s9A`, `s95`, `s8C` | Pixels among far glints and on the floor's far edge | [The entry `SZ` saturates at](../renderer-port/link-order.md#the-entry-sz-saturates-at) |
| `s9D` | Sparks and rings | The spark's `z`, and one walk order across emitters |

## Changes that were tried and rejected

- Landing Theeder's camera shots a pass later in the engine. Tried on every shot of `0x82`, it lowered the film from `.998` to `.988`, because every other frame of the film pairs on the cut as the engine lands it. Grade `disassembly` + `capture`.
- Giving a module arm's own spawn on the body point (`SpawnAnchor::CreatureBody`, `CreatureBodyFacing`) the one-pass delay that Zenoir's ray groups need. Placed on the position the previous pass drew with, Mule's arms 14 and 15 (PROT 0929) fall `.13` and `.37` a pair and Viguro's arm-7 spawns `.017`, while Gizam's arm 7 and Kemaro's films do not move. Those anchors keep the live position. Grade `capture`.

<a id="next-step"></a>

## Scattered pixels

The seated films hold no missing element. What differed was a few pixels a frame on texel and polygon edges. Frames were paired corner for corner, retail's ordering table against the port's packets of the same pass. In each the pose is retail's, and the difference has a cause of its own:

| Film | What differed | Cause |
|---|---|---|
| `s95` | The backdrop's wave, three lines off | [The wash scroll of the pass that arms it](port-presentation.md#firing-order) |
| `s9F` | A blended sheet drawn once where retail draws it twice | [A `GT4` with an edge-on half is always linked](../renderer/dispatch.md#winding-test) (packets `608` and `609`) |
| `s9C`, `noaru_songi_genocidal_cannon` | Pixels along thin rays, and one bright or dark pixel at a sliver's end | The comparison's rasteriser: [a colour stepped below zero](../renderer-port/native-target.md#a-colour-stepped-below-zero) |
| `map01_party_gala_2143_vs_43_37`, `s86` | One pixel of an opaque quad missing | The recording's VRAM: [the intro's capture in a party page](../../tooling/cast-sequence-oracle/engine-seeds.md#the-capture-left-in-the-party-pages) |
| `noaru_songi_genocidal_cannon` | A ray's tip under a ring it should cover | [The order arm 2 seats its records in](notes-enemy-casts-late.md#seat-order) |
| `noaru_songi_genocidal_cannon`, `noaru_songi_pre_genocidal_cannon__B3` | Up to 118 pixels among the furthest glints | The cast wash's strips link in the far bucket, between the packets of entries `4094` and `4095` |

The first two and the last two are corrected in the port. The others are the comparison's and the recording's own, and no player sees them. Grade `disassembly` + `capture`.

`s86`, `s94`, `s99`, `s9C`, `sA0`, both Genocidal Cannon films, `geremi_kabuki_rat_steal` and `map03_scale_lizard_earthquake` are identical to retail on every compared frame. So are `s95`, `s9F` and `jou_noa_triple_lizard_open`. `geremi_kabuki_rat_steal` and `map03_scale_lizard_earthquake` needed an untextured face to [carry the mode of the packet before it](../renderer-port/psx-rendering.md#untextured-half-of-a-battle-body). 

The last three films had these causes, all corrected:

| Film | What differed | Cause |
|---|---|---|
| `jou_noa_triple_lizard_open` | 5 pixels on the edge of a weapon trail's bands | A folded band covers them with both halves, and the emulator [draws the halves in the opposite order](../renderer-port/native-target.md) |
| `s9F` | 4 pixels beside a sliver of a body | A corner came back [one eye unit short](../renderer-port/native-target.md#corners-inside-their-eye-unit) from the vertex stage |
| `s95` | A ring of 288 pixels, one colour step too bright, in the near-white flash | Three ray fans drawn one pass too long: [the stager's arm 1 halts them](notes-summon-spawns.md) on the pass that calls it |

Grade `disassembly` + `capture`.

`tunnelc_xain_strike__5C` is the recording's own case: it kept no RAM image at its cast begin. Its sibling film that did is identical on every frame.
