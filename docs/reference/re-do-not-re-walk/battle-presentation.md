# Do not re-walk: Battle / arts / level-up - the HUD, camera, dome and sound

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

What a fight shows and sounds: the HUD and banners, the camera, the Muscle Dome and Baka Fighter screens, shadows and ghosts, cues and voices.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [The flash ramp is the Arts announcement banner](#the-flash-ramp-is-the-arts-announcement-banner)
- [The battle message banner has no interior fill](#the-battle-message-banner-has-no-interior-fill)
- [A kind named by its seat can name the wrong record](#a-kind-named-by-its-seat-can-name-the-wrong-record)
- [`FUN_801DBC30` is not the battle name plate](#fun_801dbc30-is-not-the-battle-name-plate)
- [Muscle Dome was never a card battle](#muscle-dome-was-never-a-card-battle)
- [The attack camera was never an arm choice](#the-attack-camera-was-never-an-arm-choice)
- [The case-6 party arm is the battle-over framing](#the-case-6-party-arm-is-the-battle-over-framing)
- [The Done band is not idle](#the-done-band-is-not-idle)
- [The battle-intro banner is raised from a top-seated `0x0303` placement record](#the-battle-intro-banner-is-raised-from-a-top-seated-0x0303-placement-record)
- [`_DAT_8007BD84` is a mode word the melee kernel branches on](#_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on)
- [A phase-gated effect draw is the candidate for the arena's object-1 dust decal](#a-phase-gated-effect-draw-is-the-candidate-for-the-arenas-object-1-dust-decal)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The Hyper Art speed lines are dealt afresh each pass off `rand()`, so no seat can match them | falsified (a static fan the replay seated elsewhere) | Plausible: the rays differed between retail's two framebuffers, and the battle draw does deal `rand()` words to jittered rings. The rays are a library-mesh part whose program never moves it (record `0x801F5628`); the two buffers hold the same fan under two camera depths. Seated on the RAM's position and banks, `minigame_muscle_dome_retail_skeleton_hyper_arts` reads `.980` (`.874` unseated) ([settled](../re-settled-threads/battle.md)). |
| `FUN_801EFE44` is a battle camera-bounds walk (min / max X and Z over the actor table) | falsified (it recentres the formation and rewrites every included pair) | Plausible: its first half takes extents over the actor table, the shape a camera-bounds helper has, and it runs at the action seed beside the framing calls. The second half subtracts the box's centroid from each included slot's `+0x34` / `+0x38` and adds it onto the focus pair; the port that carried it as an inert event let a melee open off retail's ground. A retail position capture of the Cort fight pins the move ([settled](../re-settled-threads/battle.md)). |
| The battle ground shadow's `+0x6A` skip flag is an unmodelled divergence | falsified (the port already drew what retail draws) | `FUN_800480D8` raises it only around the after-image walk (`0x80048258`) and clears it before the body draw unless `+0x5A == 7`; a battle body's `+0x5A` is its pool slot (0..6), so bodies always cast a shadow and ghosts never do. Ported as `body_shadow_skip`. |
| The ghost pass's recompute misses come from the driver's `gp+0x330` gate | falsified (the gate passes on every frame) | The byte is the battle-load stage `0x8007B648`; it reads `0xFF` in 59 and `0x84` in 1 of 60 battle states, negative for the `lb` at `0x800470EC` in all of them. The two misses remain unexplained. |
| The battle ground shadow is `FUN_80028158` case 1 | falsified (mode word 1: shape 0 in the XZ plane) | Plausible: the call passes `1`. `FUN_80048A08` passes `a1 = 1` (`0x80049234`) and `a2 = 0x18`; the shape index is `(a1 >> 3) & 0xF = 0` and the `1` is the plane. 73 of 73 captured shadow blocks reproduce as the ordinary shape-0 ring with inner radius 0. |
| The battle-intro label's X is a GTE projection the renderer owns | falsified (the monster's battle world X) | Plausible: the label sits over its monster on screen. `FUN_801D9D3C` reads `lhu a0,0x34(v0)` at `0x801D9E00` / `0x801D9ED4` on the monster's pool actor - world X, which the engine already had. |
| The Baka Fighter impact pair draws no sprite, and runs on the ambient effect runtime | falsified (template A is the `0x4000` sprite arm; the duel seats its own parts) | Plausible: templates B are stage meshes and the ambient runtime seats move-VM records. Template A's op `0x23` makes a draw-kind-4 node on `FUN_8002A5A4`'s sprite arm (a `0xA0`-square quad stepping 16 cells), and `FUN_801D4DF8` passes rodata addresses straight to `FUN_80021B04`, which the scene-stager-only ambient runtime never sees. |
| The art insertion tail's first draw is `rand() % 10` | falsified (`rand() % 5`) | Plausible: the divide is the `0x66666667` reciprocal, which is `/10` in its usual form. Here the high word is shifted by one more (`sra a0,t4,1` at `0x801F0BB0`), which makes it `/5`; the walk starts at bank record `rand() % 5 + 0xB`. |
| Hub arms 4 / 5 / 6 draw the ROUND banner when a dome leg opens | falsified (course card + title art; the banner is arm `0x15` only) | Plausible: the envelope has the banner's shape and timing. Arms 4 / 5 call `FUN_801D042C`; arm 6 only drains the backdrop and starts the load. |
| Which pass draws the ringside still is unsettled on the retail side | falsified (`FUN_801D00F8`, two `POLY_FT4` packets at texture pages `0x106` / `0x109`, measured live) | Plausible: the still's loader (`FUN_801F6B24`, PROT 0978) is traceable without its consumer. The draw is the contest hub's `FUN_801D00F8` (PROT 0977); port `engine_ui::ringside_backdrop` ([`ringside-still.md`](../../formats/ringside-still.md)). |
| `FUN_801D65F8` is a positional SFX helper | falsified (it is a VRAM blit) | Plausible: it takes a small packed argument and is called from the Baka Fighter round SM, where a positional cue would fit. It blits a `6 x 0x18` VRAM `RECT` from `(0x340 + (byte0 >> 2), 0x80 + byte1)` to `(0x340, 0x86)` through `MoveImage` - the same error class as `FUN_80058490`: an id-shaped argument into a graphics routine. |
| No dome round raises the magic bit, so magic is *not* forbidden on the Master course | falsified (`FUN_801CEA6C` seeds the word per course) | Plausible: the `0x200` bit's SCUS writers key on the first enemy monster id, the dome ladder tops out at monster `0xAA`, and `FUN_801D0088` writes only the low byte - all true, and not the whole writer set. `FUN_801CEA6C` seeds the word itself - `0x101` / `0x111` / `0x321` over a zero at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` on story flags `0x536` / `0x537` / `0x538`, last match winning - so retail bars Item on every seeded course and crosses out the Ra-Seru chip on the top one. Enumerating one bit's writers is not enumerating the word's. |
| The battle exit (the `0x66` escape teardown / the results sequencer's `+335` frame) is a **white-out** | falsified (a fade to black) | Plausible: the fade template ramps black -> white, and the ramp's end colour reads as the screen's. The template is kind `2`, and the fade actor's tick passes the kind as `FUN_80024EE4`'s second argument, which the emitter folds into the draw-mode packet's ABR bits (`sll a3,a1,0x5; ori a3,a3,0xe` at `0x80024FB0`) - the law the intro styles obey (`abr == 1` white-out, `abr == 2` to black). Kind 2 is `B - F`, so a rising ramp subtracts more each frame and the scene, result windows included, darkens to black. |
| Retail plays a victory **fanfare BGM** when a battle is won | falsified (the battle theme runs through the results; the only jingle is cue `0x50` on a level-up) | Plausible: `FUN_8003CE08(0x35)` at `0x8004EECC` in `FUN_8004E568`'s results frame looks like a music start. It is the story-flag setter (`DAT_80085758[idx >> 3] \|= 0x80 >> (idx & 7)`). The frame's only cue is `FUN_8004FCC8(0x50)` behind the level-up test; the hero's "fanfare" is a `monster.snd` voice clip streamed into slot 7. |
| A strike recording's low cue score is wrong cues | falsified (it is the deal) | Plausible: plain strikes read about `.6` where casts read about `.97`, with ids missing on both sides. Dealt retail's queue, approach terms, ATK and hit words, most of the same recordings match cue for cue: [the oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack). |
| A heal's voice `0x20C` is late | falsified (the seat's idle phase) | Plausible: it reads `+6..+49` while other lines read `+1`. It fires on the commit state `0x3D` waits for, and that waits out the idle clip; the recording's cursor and the child's start apart (`256` and `16`), and the clip is the same: [the oracle](../../tooling/cast-sequence-oracle.md#the-sound-channel). |
| A party melee's whole sound is the `XA27` channel-4 sting (`0x10C`) | falsified (an ordinary swing is the `XA30` grunt; the sting needs `_DAT_8007BD84 != 0`) | Plausible: the sting is the loudest cue on a strike, and the decompiled C flattens the fork into "grunt first, sting dropped behind its CD read". `FUN_801EC3E4` selects **one** of the two on `_DAT_8007BD84`: zero takes the grunt at `0x801EEB44` and the re-read at `0x801EEB60` then skips the cue; non-zero branches over the grunt into the `0x10C` path (`bne v0,zero,0x801EEB70` at `0x801EEAC8`). The word is an effect handle, zeroed by the battle-start sweep and the round reset and set only by PROT 0940's stager ([details ↓](#_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on)). |
| An art whose attack camera films flat has the wrong **arm**, so the fix is to select a better-choreographed one | falsified (every arm is timed for a ~20-frame swing, and not one is spare) | [details ↓](#the-attack-camera-was-never-an-arm-choice) |
| `FUN_801D5854` case 6's `0x801D5CFC` arm is the per-action **party** framing, gated on `DAT_8007BD71 == 0xFE` as "the in-battle state" | falsified (`0xFE` is the battle-END signal; a running fight takes the `0x801D64C4` arm for everyone) | [details ↓](#the-case-6-party-arm-is-the-battle-over-framing) |
| The Done band (`0x50` / `0x51`) is idle for the camera - keep it on the far framing so the "per-action close-up" does not own half the fight | falsified (retail re-arms case `6` / `8` per category there; the close-up was the wrong arm) | [details ↓](#the-done-band-is-not-idle) |
| A monster's after-image ghosts (`FUN_80049348`) fire on **any non-idle clip tag** | falsified (the gate is two record bytes, `+0x77` and `+0x87`) | Plausible: the party gate is committed slot `>= 0x11` ("an art is playing"), so "ring id = clip tag + 0x10" reads as the same idea. The anim tick stamps `record[+0x77] + 0x10` (`+0x87 == 1` forces `0x11`); `+0x77` is the attach-key byte, zero on almost every monster entry, and no idle entry on the disc qualifies. Gating on "a clip is staged" ghosts every monster through its approach walk and idle loop. When retail reads a record byte, port the byte, not the state that usually accompanies it ([battle-action.md](../../subsystems/battle-action.md#the-after-image-ghost-walk-fun_80049348)). |
| Muscle Dome as a **card battle** with a per-fighter "score out of 108" | falsified (it is a 4-turn battle; the readout is the opponent's HP percentage) | [details ↓](#muscle-dome-was-never-a-card-battle) |
| `FUN_801DBC30` blits the party panels' name plate | falsified (its page + CLUT resolve to the `etim` red cross-out X) | [details ↓](#fun_801dbc30-is-not-the-battle-name-plate) |
| The retail party HUD carries HP / MP gauge bars | falsified (no bar primitive in either readout's packet run) | [details](../../subsystems/battle.md#the-party-status-readout---and-it-has-no-gauge) |
| Screen-element kinds named by what sits at their seat (`0x32`/`0x33` = "the roster panels") | falsified (naming by seat named the wrong record) | [details ↓](#a-kind-named-by-its-seat-can-name-the-wrong-record) |
| The battle message banner (and every class-0 frame) has no interior fill | falsified (a `POLY_GT4` marbled fill covers the frame; only a `SPRT`-only sweep misses it) | [details ↓](#the-battle-message-banner-has-no-interior-fill) |
| `FUN_801E2524` / `FUN_801E2650` are a full-screen flash / fade ramp | falsified (they are the **Arts announcement banner**) | [details ↓](#the-flash-ramp-is-the-arts-announcement-banner) |
| `ctx[+0xD]` variant `2` stamps a `0x400` camera **roll** | falsified (it is the translation `TR.y`, not a rotation) | Plausible because variant `1` is a `0x800` yaw and a per-action camera that yaws would naturally also roll. The byte is two independent bits, not an enum: bit 0 adds `0x800` of yaw and bit 1 adds `0x80` of pitch **and** drops `TR.y` by `0x100`. Nothing in the arm writes a Z angle. See [`battle-action.md`](../../subsystems/battle-action.md#the-three-movers). |
| A dome direction swing takes its damage from `FUN_801E09F8` -> `FUN_801DD0AC` | falsified (that chain carries a move-power **index**, and the dome's rows are zero) | The chain is real and it is the monster-special damage path, so a dome swing entering it looks like the answer. What travels is an index into the move-power table, and the dome's four direction commands map `0x0C..0x0F` to row `0`, whose power bytes are zero - the chain would deal nothing. The dome resolves its own exchange; see [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#the-dd0ac-chain-is-not-a-direction-swings). |
| `^H` is an exception to the element-badge caret bijection (Cort has no badge letter) | falsified (the map is a zero-exception bijection) | The census that produced the exception was over shipped monster **names**, and no shipped name happens to carry `^H`; absence from the corpus read as absence from the encoding. The escape decoder has no special case: badge index = `letter - 'A'` for the whole `0x8B..=0x92` strip, and element -> caret is the fixed permutation `[4, 3, 0, 2, 1, 5, 6, 7]`. Parser `MonsterRecord::plaque_badge`. |
| The dome tally screen draws its four lanes, then the totals | falsified (the HP accumulator sits between lanes 2 and 3) | Plausible: a scoreboard that lists its lanes in order and totals underneath is the expected shape. Retail's six rows are `[lane0, lane1, lane2, the HP accumulator 0x801D1AC8, lane3, the running tally 0x80084440]`, at brightnesses `[0, 1, 2, 0, 3, 3]` - four steps, not six. `FUN_801D1184` re-forms the `0x801D` base into a different register between the product and the store, which is what mis-attributes the lanes. |
| `FUN_801D0748` is the Muscle Dome's match state machine | falsified (it is the round SM **every** battle runs) | Plausible: every capture that catches it is a dome one, five differently-prefixed dumps of it carry the dome label, and its arms are the arms a dome round needs. The routine has exactly one `jal` disc-wide - `0x80047014` in the SCUS battle frame driver `FUN_80046A20`, with no test in front of it - so every battle frame steps it, and three non-dome battle states enter it hundreds of times over 700 vsyncs each. A routine named from the contexts of its captures is named after its callers ([settled](../re-settled-threads/battle.md)). |
| No draw site exists for the dome panel still at VRAM `(384, 0)` | falsified (the emitter never materialises `384`) | Plausible: 33 sites disc-wide form `0x180`, none paired with `y = 0`. A textured primitive addresses VRAM through the packed `tpage` halfword, where the x coordinate is a **page index** - `384 / 64 = 6` - so the emitter's constants are `0x106` and `0x109`, and no search for the pixel column can hit it. It is `FUN_801D00F8` in the contest hub PROT 0977, an image that is not resident when the upload runs ([settled](../re-settled-threads/battle.md)). |
| The Arts banner selector `ctx[+0x28B]` is raised in the battle overlay, and an overlay sweep finding no writer means there is none | falsified (all four writers are in SCUS `FUN_8004AD80`) | Plausible: the banner's reader `FUN_801E2524` and everything around it are overlay code, so the overlay is where a raiser is looked for. Every `sb ...,0x28b` on the disc is at `0x8004ADDC` / `0x8004B774` / `0x8004B80C` / `0x8004B87C`. "Unfound in X" is a statement about where the search ran, not "no raiser". |
| `FUN_801D84C0` builds the four battle party-name panel labels, measuring each with `FUN_8003CBF8` | falsified (it builds the four **battle-result messages**; `FUN_8003CBF8(buf, 0xC1, 1)` locates the name escape) | Plausible: the four buffers are text, one per display slot, and the routine pairs with a panel opener. Resolving the pool strings its two arms copy and append (`0x801F4C38..0x801F4CC4`) gives a victory line with spoils, a defeat line and the two escape outcomes; the `0xC1` call returns an offset the roster arm then patches with a participant id, not a width. Every patch reads the **first** seat, so a per-seat reading of the caption ids is wrong too. |
| The six `baka_fighter_chrome` NOT WIRED anchors are the duel's digit strips | falsified (they are the keyframe-editor band and sprite passes) | Plausible: the digit strips were the visible gap and the cluster sits in the same image. The anchors are `anim_slot_install` / `delete` over `DAT_801DBF44`, `impact_effect_pair` (`FUN_801D4DF8`), `sprite_blit` (`FUN_801D65F8`, a `MoveImage`), `mirrored_sprite_pass` (`FUN_801D49E8`) and `editor_tick` (`FUN_801D4FC8`); they need an eight-slot key array, per-action keyframe TRS and an actor pool, not digit art. |
| ... and the six-anchor row's "sprite passes" | falsified (they are model passes) | Plausible: the anchor names say "sprite" and the rows sit beside `MoveImage` blits. `FUN_801D49E8` is the afterimage of a 3D fighter and `FUN_801D6310` a 3D walk-on. The editor rows are unreachable on a retail disc and tagged `REPLACED-BY` ([`minigame-baka-fighter.md`](../../subsystems/minigame-baka-fighter.md#the-developer-keyframe-editor)). |
| The battle action SM's writes to `0x8007B790` / `0x8007B792` / `0x800840BC` are a screen shake | falsified (they are the orbit camera's pitch, yaw and eye Y) | Plausible: they are short nudges in the run and spell-exit states, and the failed-run message wobbles the view. The words are the GTE rotation trio's pitch and yaw and the eye trio's Y ([`memory-map.md`](../memory-map.md)): the failed run (`0x65`) and the run's Done arm (`0x50`) turn the yaw `2 * step` a pass, the escape backs the eye Z off `32 * step`, and the spell exit (`0x2E`) snaps a camera left pitched past `400` back to pitch `0`, eye Y `0x500` ([`battle-action.md`](../../subsystems/battle-action.md#state-table)). |
| `_DAT_8007B888` / `_DAT_8007B840` are Baka Fighter's sprite archives, and `FUN_801D49E8` is a mirrored sprite pass with a yaw at `+0x78` | falsified (ANM clip banks, and the special's afterimage) | Plausible: the rows sit beside `MoveImage` blits and a pair of copies reads as a mirror. The two words are the scene's type-`0x05` / `0x0B` clip banks the clip selector `FUN_800204F8` reads, so every one of these rows drives a 3D model; `+0x78` is a depth-cue level `FUN_8001B964` reads at `0x8001BC7C`, and the two copies are ghosts three and six frames behind the thrower ([settled](../re-settled-threads/field.md)). |
| Baka Fighter's round-start cameo is a party model, scene model `0` | falsified (scene model 3, the ring girl) | Plausible: the prototype record's `+0x04` half is `0` on the disc, and `FUN_80020DE0` copies it into the model word. The cabinet init stamps scene-bank base `+ 3` into that half at runtime (`0x801CF2C8..0x801CF2D8`), and a Triangle-held capture sees the spawn store at `0x80020E70` write `3`: PROT 1203's fourth TMD, a ring girl whose cell blit is a wink. The earlier "effect-actor arc" reading of `FUN_801D6310` falls with it ([settled](../re-settled-threads/field.md)). |
| Baka Fighter's block `+0x0C` is `0` idle / `1` windup / `2` committed | falsified (strike state: armed / landed / consumed) | Plausible: three values on a move's lifecycle read as its phases. The resolver's arms require `1` before booking an exchange (`0x801D36DC`, `0x801D3730`, `0x801D378C`), the damage kernel writes `2` (`0x801D3EB0`), and a commit zeroes it; `1` means the winner's strike keyframe has been crossed ([settled](../re-settled-threads/field.md)). |
| Retail shows an art-learned text banner | falsified | Plausible: a learn is the kind of event a text line announces. The build loop marks every accepted art (`0x801EF788`) and the learn result only becomes queue byte `0x19` / `0x1A` (`0x801EF6F0`); a `0x1A` commit raises the `NEW ARTS!!` sprite banner. A "Learned X!" string has no retail source. |
| `FUN_801D5778` launches the commit log off-screen at round start | falsified (a ring exit or return launches it) | Plausible: the log disappears around the round's start. The flow tail table at `0x801CE948` calls the copy loops on steps `5 / 7 / 9 / 0x2A / 0x30` (out) and `0x2B / 0x31 / 8` (in); Begin exits without one. |
| The intro banner dedups a monster name by overwriting one glyph | falsified (it drops a character and appends `* N`) | Plausible: the label keeps its visual width. The routine truncates the instance letter and `strcat`s the rodata string at `0x801CECA8` (`0x801D9E60`). |
| The magic-capture fade `0x6F` arms no framing, so its camera walks the table `0x6E` left on its own increment | falsified (it re-arms case 6 every pass) | Plausible: walked back on the re-arm's widening share, `zora_glare_petrify_pre`'s displayed TR z read worse than on the table's increment. The state calls `FUN_801D5854(actor, 6)` at `0x801E501C`, right after it ramps `ctx[+0x6D0]` down by `16 * step`; the zora miss was the endpoint the ramp moves, and the re-arm walk with that endpoint shift places both zora and `battle_map01_gomboo_steal_mid_cast` ([retail-compare.md](../../tooling/retail-compare/battle-camera-ease.md)). |
| The purple band across the party Tactical Arts captures is drawn outside the ordering tables (another OT, a DMA chain, a screen effect, an art spawn) | falsified (a ghosted body in the tables) | Plausible: the band moves between the framebuffers and the packets at one of its pixels were cave wall. Rasterised whole, the tables carry it as textured ABR-`3` packets of a mesh whose owner `+0x230` names: the second monster's semi-transparent wing panels in `battle_rikuroa_party_vahn_chain_open`, Gala's body in `battle_ropeway_party_vahn_slash_kick_mid`, each with `+0x08 = 0x83000000`. It moves because the recover glide turns the camera `70` yaw a pass beside it ([battle-actor-rendering.md](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)). |
| Charging an arts shout's cost on the pass that issues it closes Tri-Somersault's late cue | falsified as a fix on its own (it costs Super Ironhead four cues) | Plausible: Tri-Somersault's `--cd-trace` recording issues the shout's `SeekL` inside two frames over the `0x2D0` clamp, and charged there the film reads `.843` for `.798` with cue `0x019` back in its window. Tried twice, the charge lowered Super Ironhead's cues (to `14` of `18`) through the base under its close shot. The census prices that base, and the seek timing loads the shout's own pass, so both films play every cue without the charge ([the party arts' frame cost](../open-rev-eng-threads.md#the-party-arts-frame-cost)). |
| A voice line stops loading the frames once the action reaches its Done band | falsified as a rule for every line (only a spent line stops) | Plausible: of the film recordings' `2144` full-party `0x51` frames only `17` read the ring's clamp, and the port's loaded settles panned at step `4` where retail's run `3` or `2`. Cutting every line at the Done band moved the replays behind four strike films (`noaru_gilium_lv2_strike` `.989` to `.871`): a line cued a few passes before the settle still loads it in retail. The port cuts the load to what the line has left counted on retail's frames ([a spent voice line](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)). |
| The command cluster's D-pad glyph is drawn as a one-to-one fifteen-texel crop of its cell | not shown (the two emulators disagree) | Plausible: the leaf `FUN_801DB8F4` draws the 16-texel cell into a 15 x 15 seat, and the PCSX-Redux commit-confirm frame matches the crop (`209` of `225` pixels, `128` for the squeeze). The two Mednafen command-menu frames go the other way (`222` and `220` for the squeeze, `144` and `140` for the crop). One leaf draws both seats, so the split is the emulators' rasterisers; the clusters keep the squeeze ([the command chips](../../subsystems/battle-hud.md#the-command-chips)). |
| The Muscle Dome's hand-over waits out a timer in game mode `0x14` that the port skips | falsified (it is drive time) | Plausible: the hub film agrees with retail on every game frame through the hand-over, and then retail spends `48` vsyncs in mode `0x14` before the fight's `0x15` where the engine enters the fight at once. Retail's `BattleInit` (`FUN_80055B6C`) stands on CD loads, the loader machine `FUN_80052770` and the drive-status test `FUN_8003DE7C`, so those vsyncs are the drive's; the port's loads are synchronous ([Muscle Dome](../../subsystems/minigame-muscle-dome.md), [minigame film](../../tooling/minigame-film.md#what-the-hub-film-pins)). |

### The flash ramp is the Arts announcement banner

**Tempting reading.** `FUN_801E2650` scales a percent into grey, replicates it into RGB, picks GP0
`0x2C` or `0x2E`, and emits quads whose extent is driven by a level byte. On the arithmetic alone
that is a full-screen flash / fade overlay walked by a "brightness level".

**Why it is wrong.** The quads are **textured**. Every arm writes texpage `0x27` = `(448, 0)` under
CBA `0x7703`; decoding that page at 4bpp through that sub-palette shows the emitter's three 24-tall
rows are the words `SUPER`, `HYPER`, and `MIRACLE` + `NEW`, directly above the `DAMAGE` / `HIT` /
`TOTAL` labels on the same sheet. The second quad's texel rect is fixed for every position and reads
`ARTS!!`.

**What is true.** The four `ctx[+0x28B]` values compose `NEW ARTS!!` / `HYPER ARTS!!` /
`MIRACLE ARTS!!` / `SUPER ARTS!!`, each as two halves sliding in from opposite screen sides to a
per-banner seam. `ctx[+0x28C]` is the slide's clock, and the four "layers" are a ghost trail behind
the moving word. A routine that emits textured primitives is not characterised until its texels are
decoded. Geometry:
[`battle-action.md`](../../subsystems/battle-action.md#arts-announcement-banner-fun_801e2524--fun_801e2650);
sheet layout: [`effect.md`](../../formats/effect.md#the-battle-value-readouts-glyph-sheet-lives-here-too).

### The battle message banner has no interior fill

**Tempting reading.** A walk of the `rim_elm_gimard_seru_capture_after` and `noa_levelup_banner`
display lists finds the class-0 border sprites and the glyph run and nothing else inside the frame
rect, so the scene shows through the banner - and through the battle-intro enemy-name labels, which
share the frame.

**Why it is wrong.** That walk keeps only `SPRT` packets. The same two states carry, ahead of the
border, a run of opaque gouraud textured quads (`POLY_GT4`, code `0x3C`) over the whole frame rect:
widget record `3`'s 32x32 blue-marbled patch at texels `(128, 0)` on CLUT `(32, 511)`, tiled in
32-pixel columns from the frame origin, grey `0x40` at the top edge and `0x88` at the bottom. The
emitter is `FUN_8002BDC4`, called for every class-0 node from `0x8002D7E8`, and each state's
framebuffer shows the navy fill under the text.

**What is true.** A gold border over a blue marbled interior. A primitive-type filter on an
ordering-table walk is a claim about which primitives exist; "nothing else" needs every GP0 code
checked. Geometry and the band law:
[`battle.md`](../../subsystems/battle.md#the-full-width-message-banner).

### A kind named by its seat can name the wrong record

**Tempting reading.** Name each undecoded `+0x0E` kind value by the surface it sits under: `0x0303`
"full-width message rows", `0x0404` "framed windows", `0x2B2B` "the status bar", `0x32`/`0x33` "the
roster panels".

**Why it is wrong.** The three roster-panel placement records (6, 78, 79) carry kind `0x07`;
`0x33`/`0x34`/`0x35` are sibling kinds that add the level / status marker on top of the same panel
chain. The kinds converge - `0x33`'s chain hops `+0x0E` and then walks into `0x08` -> `0x09`, the
panel plate `0x07`'s chain ends on - so a seat-based name cannot separate two records that draw the
same pixels, and no further capture can either.

**What is true.** The kind is a table index: `0x800732A4 + kind * 0x0C` (`FUN_8002C69C` at
`0x8002C7A0`). The other seat names survive the decode. Resolution:
[`re-settled-threads.md`](../re-settled-threads/battle/hud.md#the-chrome-kind-byte-is-an-index-into-the-widget-class-table).

### `FUN_801DBC30` is not the battle name plate

**Tempting reading.** `FUN_801DBC30` sits in the battle overlay next to the party-name panel's open
and teardown leaves, takes an `(x, y)`, and lays down one `0x40 x 0x10` textured quad: a fixed-size
strip at a caller-supplied seat, in the function group that builds the name buffers. Its `x-8` bias
even seems to explain the panels' 8-pixel text inset.

**Why it is wrong.** `tpage 7` resolves to VRAM page `(448, 0)` and CLUT `0x7704` to `(64, 476)` -
the `etim` effect page, not the system-UI sheet the battle chrome samples. The texel span
`(0, 96)`-`(63, 111)` decodes out of a battle VRAM dump as the **red cross-out X**, the mark retail
lays over a command chip the actor cannot pick; the same rect is pinned under that name for the
Muscle Dome's forbidden Item chip.

**What is true.** The name plates are 3-slice runs off the resident system-UI sheet's page
`(896, 256)`, and the party readout draws no bar at all. A primitive builder is identified by the
page and palette it samples, not by the neighbourhood it is compiled into. See
[battle.md](../../subsystems/battle.md#battle-screen-chrome-packet-pinned).

### Muscle Dome was never a card battle

Four readings, each wrong for a different reason.

- **"A hand of four cards."** *Tempting:* `FUN_801d388c` case `9` builds four slots in a
  `do { } while (< 4)` loop, which reads like a deal. *True:* the four slots are the four **d-pad
  directions**, always command ids `0xC..=0xF`, each carrying that fighter's own AP cost. Nothing is
  drawn, discarded or reshuffled; the arena is an ordinary battle whose command string is bounded by
  AP, and its presentation is the standard battle command cluster.
- **"A score of `hp * 0x6C / max`."** *Tempting:* the compiler renders `x 100` as a shift-add chain -
  `sll 1` (2x), `addu` (3x), `sll 3` (24x), `addu` (25x), `sll 2` (**100x**) at
  `0x801d0f38..0x801d0f4c` - and stopping at the fourth instruction yields 25, folding the wrong
  pair `0x6C` (108). *True:* `x 100`. A multiplier read off a shift-add chain is correct only if the
  whole chain is consumed; Ghidra's C prints `* 100`, and a second dump of the same code at another
  load base (`overlay_0896_801f04b0.txt`) reproduces it.
- **"Rendered in phase `0x6e`, per fighter."** *True:* the computation lives in the phase-`0x14` arm;
  `0x6e` only re-stamps the two globals `0x14` wrote. The record read is `DAT_801c937c` - actor-table
  index 3, the first **enemy** slot - so there is one number on screen, the opponent's. The match SM
  contains exactly two ratio computations and both are that `x 100`.
- **"Four turns is the whole dome leg."** *Tempting:* the arm draws a `Turns Left / HP Left` strip
  (format string at PROT 0898 file offset `0x0`): `4 - ctx[+0x28a]` (the shared battle turn counter,
  bumped by `FUN_801e295c` case `0xff`) and the first enemy's HP percentage. *True:* the arm is gated
  on `*(u8*)0x8007BD0C == 0xB6`, and `0x8007BD0C` is the four-slot **monster-id formation cell**, not
  a battle-type byte. The dome stages its opponents into that cell out of a 29-round table topping
  out at id `0xAA`, so no dome round reaches the strip; it belongs to monster `0xB6`, Koru, whose
  four-turn timed kill the curated boss table records independently. A byte compared against a small
  constant is not a mode tag until its writer is found. See
  [minigame-muscle-dome.md](../../subsystems/minigame-muscle-dome.md#the-four-turn-strip-belongs-to-koru-not-the-dome).

A separate widget must not be folded into this one: `FUN_801d8de8` is the **shared battle status
plate** (dumped under ten overlays), drawing each fighter's own HP/MP `cur`/`max` numerals from
`+0x172`/`+0x14e` and `+0x174`/`+0x152`. It computes no percentage and is not dome-specific.

### The attack camera was never an arm choice

**Tempting reading.** `FUN_801D71B8` dispatches the per-art attack camera through three
per-character jump tables. The arms visibly differ in choreography - one commits a single framing
for the whole swing, others change shot two or three times - and 37 of the tables' 54 slots point at
a bare return. So an art that films flat has a poor arm, and the fix is to point its slot at a
richer one.

**Why it is wrong.**

- **Every arm is timed, not merely shaped.** A shot change is an `slti` immediate against the
  animation cursor `actor[+0x22C][+0x68]`, which counts sixteenths of a keyframe. The arm span
  carries thirteen such tests with immediates `64` / `97` / `112` / `144` / `160` / `176` / `192` /
  `224` / `240` / `272` - keyframe 4 through **17**, sized for retail's ~20-frame swings. On a
  46-100 frame clip any arm finishes its choreography inside the wind-up and holds one shot for the
  rest of the move.
- **Not one arm is spare.** The 37 dead slots all point at one shared epilogue (`0x801D828C`), a
  return. The 17 live slots reach 13 distinct arms, no arm is live in more than one character's
  table, and each of the 13 is already some art's camera. A retarget can only alias an arm another
  art uses, and a re-time then mistunes that art too.

**What is true.** The arms admit re-timing in place: scale an arm's immediates and its shots land at
the same beats of the longer swing. Where a host art's own arm carries no cursor test there is
nothing to scale, and the move is a **swap** of two slots inside one character's table - it leaves
the set of live arms unchanged and the borrowed arm reachable from exactly one slot, which makes
re-timing it safe. The arms differ in shot *count* and agree on clip *length*, so the choice axis is
orthogonal to the defect; empty slots in an index are not slack in what it indexes. Full account in
[`randomizer.md`](../../tooling/randomizer.md#delilas-party-swap).

### The case-6 party arm is the battle-over framing

**Tempting reading.** `FUN_801D5854` case 6 forks at `0x801D5CF4` on `DAT_8007BD71 == 0xFE` and at
`0x801D5CFC` on `ctx[+0x13] < 3`. The fork is keyed on a party seat, the `0x801D5CFC` arm reads the
acting actor's anim id (`actor[+0x1DB]`) through a per-character script - eye `prescale(0x500)`
straight behind the actor at `-5 x actor[+0x3E]` - and `0xFE` beside `0xFF` reads as one live state
beside another. So it is the per-action party framing, and everything else takes `0x801D64C4`.

**Why it is wrong.** `DAT_8007BD71` is the **battle-end signal**. Its writers are the action SM's
`0x5A` wipe scans (`0x801E65D8` party wipe, `0x801E6674` monster wipe, beside the cause in
`_DAT_8007BD2C`), the `0x66` escape teardown (`0x801E5A94`, right after `ctx[7] = 0x67`) and the
capture-effect module (`0x801F7318`); SCUS `0x80056014` zeroes it at battle init, and the effect-VM
walker (`FUN_801E0088`) runs only while it reads `0xFF`. Twelve battle save states - five Begin/Run
prompts, the arts-input close-up, the tutorial open, two mid-strike frames and three
`ctx[7] == 0x19` approach parks - all read `0xFF`.

**What is true.** During a fight the `0x801D5CFC` arm is unreachable for anyone; the anim band its
script keys on (`0x11..=0x18`) is the win-pose band, so it is the end-of-battle framing
(`ActionFraming::battle_over`, `false` while a fight runs). The three `0x19` parks with Gaza acting
confirm the `0x801D64C4` arm byte-exact: `TR (0, 0x500, prescale(ctx[+0x6D0]))`, yaw
`ctx[+0x6DA] - actor[+0x46]`, focus the negated `+0x34/+0x38` pair. Applied to a running fight, the
wrong arm puts the eye 2048 projection units behind the actor - inside whichever combatant has closed
to melee range - with `ndc.y` past `-2` for the other actor. See
[battle.md](../../subsystems/battle.md#battle-camera-exact).

### The Done band is not idle

**Tempting reading.** `FUN_801E295C`'s Done band (`0x50` cleanup, `0x51` fade-down) is where a fight
rests - an auto-resolved fight spends about half its frames there - so treating it as "an action is
executing" keeps the per-action close-up up for half the fight. Hence: the band is idle, and belongs
on the far framing (case 9), where the formation and the idle orbit live.

**Why it is wrong.** The close-up it argues from is the battle-over arm applied to a running fight
(see [above](#the-case-6-party-arm-is-the-battle-over-framing)). With the in-fight arm, case 6 sits
at `prescale(ctx[+0x6D0])` - `4915` for a `0xC00` depth - with both combatants in frame, while the
far framing over a formation collapsed by a melee sits at its `0x800` floor, `3276`: closer than the
arm it stands in for.

**What is true.** Retail's `0x50` / `0x51` arms fork on the category
(`0x801E5E90..0x801E5EF4`, `0x801E5FC0..0x801E6018`): Run -> orbit, Attack -> case 8, party slot
over a dead target -> case 8, else case 6, re-armed every pass. `zora_glare_petrify_post`
(`ctx[7] == 0x51`) reads case 6's pose on the caster and `evil_medallion_rage_battle`
(`ctx[7] == 0x0A`, a round's first actor) reads the prompt's far framing. See
[battle.md](../../subsystems/battle.md#battle-camera-exact) and
[re-settled-threads.md](../re-settled-threads/battle/camera-stage.md#the-done-band-framing-and-the-two-orbit-writers).

### The battle-intro banner is raised from a top-seated `0x0303` placement record

*Falsified by capture.*

**Tempting reading.** The intro banner is one of the placement records that park at `(16, -24)` and
live at `(16, 14)` with kind `0x0303` - records 67, 69..75, 89, 101, 102 - with the runtime
overwriting the disc width with the measured enemy name and sliding the element down from the park
seat. Every *other* battle-HUD element does come from that table through `FUN_801D8DE8`, which
forwards the record field for field and glides it park-to-live, and record 68 really does get its
width overwritten at runtime (disc `w = 0`, spawned at the measured name width).

**Why it is wrong.** `FUN_801D9D3C` places the intro labels itself with immediates and never reads
the table.

**What is true.** The width is a call argument, not a table write, and there is no slide: the labels
appear and vanish at one seat. See
[`battle.md`](../../subsystems/battle.md#the-battle-intro-enemy-name-banner) and
[`re-settled-threads.md`](../re-settled-threads/battle/hud.md#the-battle-intro-enemy-name-banner).

### `_DAT_8007BD84` is a mode word the melee kernel branches on

*Falsified by disassembly.*

**Tempting reading.** The melee kernel tests the word against zero and forks on it, so it reads as a
mode flag; and "the grunt's `s7` latch always passes".

**Why it is wrong.** Its only non-zero writer disc-wide is PROT 0940's Cort "Mystic Shield" stager
at `0x801F7678`, storing a `FUN_80021B04` return; `FUN_8004CE2C` dereferences it at `+0x10` / `+0x56`
/ `+0x72` and clears it when it fires cue `0x10D`. The two SCUS writers only zero it. The latch does
not always pass either: `s7` must equal `actor[+0x1F3]`, and only one of fourteen reaching
definitions loads it.

**What is true.** It is an **effect-instance handle**; callers that read it as a flag are testing the
handle for null. See
[`re-settled-threads.md`](../re-settled-threads/battle/camera-stage.md#what-a-normal-party-attack-sounds-like).

### A phase-gated effect draw is the candidate for the arena's object-1 dust decal

*Falsified by disassembly.*

**Tempting reading.** The decal is absent from a mist-free arena capture, so an effect draw gated on
a battle phase puts it there.

**Why it is wrong.** No effect path touches it.

**What is true.** Object 1 is ordinary backdrop geometry that the SCUS battle loader `FUN_800513F0`
trims from both backdrop actors' part lists when `_DAT_8007B64B` is zero; the mist-free capture is
the default, not a phase gate. See
[`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md).
