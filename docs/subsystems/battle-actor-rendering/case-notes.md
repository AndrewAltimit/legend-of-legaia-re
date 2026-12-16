# Battle actor rendering: case notes

Recordings and save states behind the rules in [`battle-actor-rendering.md`](../battle-actor-rendering.md), grouped by topic. A **film** is a frame-by-frame recording of a save state played on, and a **pass** is one battle frame. A score such as `.995` is the fraction of the picture that matches retail.

## End of a walk loop

A monster that arrives on a locked walk commits its first swing at the end of the walk loop, and the commit moves it to the edge of its reach. `battle_tunnelb_warman_strike`'s Warman goes from `(116, 289)` to `(140, 337)` on the snap and `(136, 325)` on the swing's step, as the recording holds. Counting the end of the loop as two commits (the walk's and then the swing's) runs the snap twice, back and then forward onto the edge, and the back-off and root step then cancel. Warman would strike from `(138, 333)`, Warhalf from `(-110, 338)` instead of `(-106, 331)`, and Mad Ogre from `(81, 293)` instead of `(79, 285)`. Grade `disassembly` + `capture`.

## End of a one-shot

`battle_jou_nighto_v3_eye_beam_mid_cast`'s retail film reads Nighto on clip `0` at cursor `0` on the pass its Eye Beam clip `0x0A` ends, with `+0x1DC` bit 2 (raised by `0x2A`'s terminator) staging the idle.

Taking the end at the head of the next slice instead would hold the clip's last keyframe a pass longer. Taking it in its own pass lifts the mean over the strike films (`--retail-steps`), the frogs' most (`battle_map01_frog_strike` `1.000`), and the Seru set's `0x9F` reads `1.000`. Grade `disassembly` + `capture`.

The summon band's `0x34` waits on the same event. It leaves once the caster's `+0x1D9` reads `0` (`lbu v0,0x1d9` / `bne` at `0x801E4AD4..0x801E4ADC`), and `0x33`'s `sb zero,0x1da` (`0x801E4ABC`) leaves idle staged behind the invoke clip `9`. The PCSX-Redux film of Seru `0x86` reads clip `9` at cursor `204` on its last `0x34` pass, clip `0` at cursor `0` on the next with the state still `0x34`, and `0x35` on the pass after. The port's `0x34` runs the film's `60` vsyncs (`61` with the end a pass late).

The side-band read's first-slot seek is fitted against arm 1 of the summon module, which follows that state (`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`, `7`). With a seek of `9` the mednafen stills placed on the flash-out's age are a pass off their arm's step change: `zenoir_summon_mid_cast` camera `.980`, `slippery_summon_mid_cast` `.997`. With `7` both read `1.000`.

## Loop wrap pose

`noaru_barra_v2_strike`'s Vahn idles at step `3` and wraps from `136` on the pass Barra's swing lands. The body-pair store (`0x8004A4CC` / `0x8004A538`, read at `0x8004A5FC` by `autorun_cast_sequence.lua` under `LEGAIA_BODY_DECODE=1`) reads clip `0` at cursor `0` with the centroid `(-5, -60)`, keyframe 0's, where the advance's `148` would blend to `(-5, -61)`.

That unit is enough to change the separation pass. With `148`, the pair angle between Barra's body and Vahn's crosses a `sin >> 10` step, and the pass pushes Vahn `(+3, -7)` and Barra `(-3, +7)` where retail's push is `(+1, -7)` / `(-1, +7)`. Barra's strike heading is then seven units off retail's, and case 7's yaw runs `+5..+9` ahead for the rest of the string. Grade `capture` (the decode trace) on the cursor store (`disassembly`). The field path needs no such change, and the field retail-compare corpus holds its baseline with the battle law in.

## Pose on the commit pass

**Next swing.** `battle_ropeway_party_gala_flying_knee_mid`'s retail film holds Gala on clip `0x0F` at cursor `0` with his body pair at `(-260, -133)`, the keyframe-0 centroid, about `150` units behind where the outgoing swing left it. Drawn on the outgoing pose, the pair would be beside the Killer Bee for a pass. The separation pass `FUN_80050BB8` would then push the target `(+7, -3)` on that pass, where retail's does not move, and the range law would step Gala in after it. The strike framing's yaw, which reads the attacker's heading, would run `30` to `40` units off retail's for the rest of the action. Grade `capture` (the film's body ring).

**Arrival idle.** `battle_jou_party_noa_dragon_fangs_super_open`'s Noa holds clip `0` at cursor `0` in the ring slot of the pass she arrives on, over the walk's `96`, and her body pair is at the idle's keyframe-0 centroid. Drawing that pass on the walk's advanced pose leaves the body pair a pass behind retail's.

**Cast modules.** `chitei2_cort_pre_mystic_circle`'s recording holds Vahn's idle at `0` for the pass after his reaction's `368`, then `8`. Evil Seru Magic's arm `21` shows Cort and stages his idle with the bump, and the recording holds clip `0` at cursor `0` on that pass, `8` the pass after *(disassembly + capture)*. If the cut does not count as a commit, the idle advances on the pass it goes in, and every party idle is a pass ahead of retail's for the rest of the cast. The film's arm `26`, which frames the party close in a white flash, shows it on every body. Grade `capture` (the recording's `rates.csv` cursors), on the routine's cut and commit (`disassembly`).

## After-image ghosts

**Colour.** The red figures in `battle_melee_hit_spark` are Vahn's ghosts, not a hit tint. Its ordering table carries his two ghosts as `POLY_FT4` packets of code `0x2E` (semi-transparent, modulated) on texpages `0x38` / `0x39` (ABR `1`), coloured `(0x60, 0x30, 0x30)` and `(0x50, 0x20, 0x20)` after the DPCS rounding. The struck Gimard's tint words read neutral (`+0x04 = 0x20080200`, `+0x0C = 0`, `+0x21C = +0x21F = 0`, node `+0x74 = 0x808080` with the distance fade's `+0x78 = 0x350`).

A replay's ring runs on its own frame step, so the depth a ghost is read at names another keyframe than the capture's (the capture's passes ran step `3`). The retail comparison therefore takes the displayed frame's ghosts from the capture's ring ([retail-compare](../../tooling/retail-compare.md#battle-states)).

**Depth.** In `cort_guilty_cross_mid_cast`, Cort's ring holds cursors `142, 136, 130, ..` six apart a frame, and his two ghosts are `4` and `8` frames back. Reading the port's ring by the vsync instead of the battle frame spreads the ghosts' claws out past the body, where retail's are inside it.

**Shattered body.** PROT 0914's creature shatters through arm 14 with its after-images on. A ghost drawn whole would appear as an olive copy of Gola Gola across the shot, where retail's shards have flown off it.

## Near-camera ghost pass

**Pose used.** Over the captured strike band, 24 bodies have a test that gives different results on the RAM's pose and on the pose one increment back, and `+0x08` follows the older pose on all 24. `battle_map01_frog_strike`'s left Lippian draws opaque on the displayed pose, which alone would ghost it (reach `1214`, radius `1228`), and is ghosted by the two tables after it.

**Summon target.** A RAM read on `party_basic_attack_vs_gobu_gobu`'s `0x86` film (flow `0xFF`, state `0x34`, Vahn `+0x1DE = 2` on target `3`) holds the monster's `+0x8` clear and its colour word neutral, so the target rule keeps it solid. The dispatcher's near reject removes it once its view depth falls under `0xA1` (about `24` on that read's pose). The port computes the same depths (`110`, then `24` on retail's two poses), so a film frame that still shows the monster is the pose a pass behind, not a ghost-pass defect.

### Noa in Bloody Horns

`battle_tunnelc_xain_bloody_horns_mid_cast` shows Noa ghosted where the engine draws her solid, because she is within a few units of the `dist / 4` radius and one pass's pose decides her.

A breakpoint probe on the pass (entry `0x8004DC68`, and `0x8004712C` after it) holds her `+0x8` clear in the state's RAM. The first pass after the state, which reads the RAM's own pose (yaw `2986`), sets it, and so does every pass after that as the cast camera swings on. The displayed frame is older than both and shows her ghosted, so its bits were computed on a pose that the RAM no longer holds. Walked back along the RAM's tween table, that pose reads yaw `2578`, where she clears. The walker tasks that the actor pool still holds identify it instead: chained one pass past the displayed pose (`3100`) they give yaw `3090`, where she ghosts ([retail-compare](../../tooling/retail-compare/divergence.md#which-pose-names-a-strike-captures-ghost-bits)). Grade `capture`.

The draw itself agrees with retail. The engine's frame ghosts the body its pass flags, Vahn (pool slot `0`, `+0x08 = 0x83000000` in the RAM and in the engine), as retail's ordering table does (his packets on CLUT row `481`, texpage `0x79`, ABR `3`, flat codes `0x2E` / `0x26`). Noa's packets are on row `482` (slot `1`), ghosted in the displayed table (`0x7A` / `0x7B`, flat) and opaque in the one the CPU is still building (`0x3A`, `0x34`).

Her bit changes from pass to pass because the walk-arm follow is set every pass with a new endpoint, so the yaw does not run one way: a retail film of the same cast (`tunnelc_xain_strike__5C`, `cam.csv`) steps it `3331`, `2974`, `3226`. Walking the RAM's table back (`2578`) gives a pose the follow never held. A pose near `3070` puts her `43` units inside the radius, as the displayed table has her, and so does the walker tasks' `3090`. The overlay code holds no other writer of the mode word: every resident and on-disc image stores `0x83000000` only from `FUN_8004DC68`. Grade `capture`.

### Purple band in the party arts

In the party Tactical Arts captures a large translucent purple band crosses the frame, in a different place in each of the two framebuffers. It is a body beside the camera drawn ghosted by this pass, not an effect. Rasterising the state's ordering tables (`scripts/mednafen/ot-raster.py`) shows the band as textured packets of the body's own mesh on texpage `0x75` / `0x7C` (ABR `3`):

- `battle_rikuroa_party_vahn_chain_open`: the second monster (`0x1C`, pool slot 4, `+0x08 = 0x83000000`, mesh `+0x230` on its battle TMD). Its purple band is the TMD's own semi-transparent wing panels (codes `0x26` / `0x2E`, palette `0x7902` on CLUT row `484`), with the opaque body faces (`0x7900` / `0x7901`) ghosted beside them as the dark red strip along the band's edge.
- `battle_ropeway_party_vahn_slash_kick_mid`: Gala's body (pool slot 2, CLUT row `483`) behind the camera, a fan of large panels over the sky. They cover most of the frame on both sides: none of them fails the polygon-size limit or the near cut on the engine's seat of the displayed pose, and the retail frame carries their light over the same region, in flat colours ([flat colours](../battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).

The band moves from one buffer to the next because the strike's recover glide turns the camera about `70` yaw units a pass while the panels are within a few hundred units of the eye, so a pass of yaw moves them a third of the screen. The panels' corners are also hundreds of pixels apart, so the GPU's polygon-size limit decides which of them draw, and a corner a few units off retail's drops a whole panel. Grade `capture` (ordering tables, packet CLUT / texpage, mesh owner by `+0x230`, the forward walker read by a PCSX-Redux probe).

### Missing panels in `chain_open`

On `battle_rikuroa_party_vahn_chain_open`, the engine leaves some panels out of the displayed frame because the body was at a different position on that pass, not because a different size rule runs. The panels are `POLY_FT3` packets, so the quad halves never arise. The one that would cover the band's top-left corner has a corner at view depth `84`, under the divide's cap (`H / 2 = 128`), which lands at `SX = -1024` against its neighbours at `35` and `-199`. That is `1059` px across and `614` down, past the console's limit and past PCSX-Redux's corner-pair test (`SoftRenderer::checkCoord3`) alike.

The capture is two passes into Vahn's walk-in, with the make-way countdown `ctx[+0x6D6]` still at `10`, and the action SM's tail steps the second monster `(14, -8)` a pass along its make-way heading ([the make-way step](../battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)). Its position ring holds `(533, -42)`, `(519, -34)`, `(505, -26)`. Placed at ring slot `2`, the displayed frame's pair, the whole band draws and the still reads `.986` against `.882` ([retail-compare](../../tooling/retail-compare/divergence-field.md#bystanders-the-make-way-step-is-still-moving)). A camera eight yaw units off the walk back draws most of it (`.938`) by moving the eye where the body had not moved. Grade `capture`.

### Band position in `flying_knee_late`

`battle_ropeway_party_gala_flying_knee_late`'s band is the second monster (pool slot 4, CLUT row `485`, `0x2E` panels in the state's older table), and its offset on screen comes from the displayed pass's camera, not from the body. Hiding seat 4 removes the engine's whole band. Placing that body on the RAM's heading or other idle cursors moves the score by a point at most. A grid over the displayed camera finds a ridge (three yaw units trade for about five units of focus) whose best point, yaw `2152` on the walk back's focus `(-71, -45)`, reads `.985` against the walk back's `2143` at `.877`, with the band's edge then on retail's to the block.

The walk back gives `2152` when the arm before the RAM's reads the heading `822` that a retail film shows, an endpoint of `2146`, which the yaw was above and moved down to `2149`. The walk back keeps the RAM's heading there instead. The ring pose it would rebuild that heading from decodes on the Killer Bee's heading after the hit's turn (`0x801EEC34..0x801EECBC`), and no ring slot reaches the heading before it, because the Bee idles on one looping clip through every record slot the ring keeps. Grade `capture`.
