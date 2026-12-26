# Do not re-walk: Battle / arts / level-up - the HUD, camera, dome and sound

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers what the player sees and hears in a fight: the HUD and banners, the camera, the
Muscle Dome and Baka Fighter screens, shadows and after-images, sound cues and voices.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [The flash ramp](#the-flash-ramp)
- [Fill of the battle message banner](#fill-of-the-battle-message-banner)
- [Widget kinds named after the wrong record](#widget-kinds-named-after-the-wrong-record)
- [`FUN_801DBC30`](#fun_801dbc30)
- [Muscle Dome as a card battle](#muscle-dome-as-a-card-battle)
- [The attack camera](#the-attack-camera)
- [The case-6 party arm](#the-case-6-party-arm)
- [The Done band](#the-done-band)
- [Placement of the battle-intro banner](#placement-of-the-battle-intro-banner)
- [`_DAT_8007BD84`](#_dat_8007bd84)
- [The arena's object-1 dust decal](#the-arenas-object-1-dust-decal)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The Hyper Art speed lines are placed afresh each pass with `rand()`, so no replay can match them | falsified (a fixed fan of rays that the replay put in the wrong place) | Plausible: the rays differed between retail's two framebuffers, and the battle draw does use `rand()` to place its jittered rings. The rays are a library-mesh part whose program never moves it (record `0x801F5628`). The two buffers contain the same fan seen from two camera depths. With the position and banks taken from RAM, `minigame_muscle_dome_retail_skeleton_hyper_arts` reads `.980` ([settled](../re-settled-threads/battle.md)). |
| `FUN_801EFE44` computes battle camera bounds (min / max X and Z over the actor table) | falsified (it recentres the formation and rewrites every included position) | Plausible: the first half computes extents over the actor table, as a camera-bounds helper would, and it runs at the start of an action next to the camera calls. The second half subtracts the centre of the box from each included slot's `+0x34` / `+0x38` and adds it to the camera focus. A retail position capture of the Cort fight confirms the move ([settled](../re-settled-threads/battle.md)). |
| The port does not model the battle ground shadow's `+0x6A` skip flag, and so differs from retail | falsified (the port already drew what retail draws) | `FUN_800480D8` sets the flag only while it draws the after-images (`0x80048258`) and clears it before the body draw unless `+0x5A == 7`. A battle body's `+0x5A` is its pool slot (0..6), so bodies always cast a shadow and after-images never do. The port has this as `body_shadow_skip`. |
| The after-image pass sometimes skips its recompute because of the driver's `gp+0x330` test | falsified (the test passes on every frame) | The byte is the battle-load stage `0x8007B648`. It reads `0xFF` in 59 and `0x84` in 1 of 60 battle states, and both are negative for the `lb` at `0x800470EC`. The two skipped recomputes remain unexplained. |
| The battle ground shadow is `FUN_80028158` case 1 | falsified (mode word 1: shape 0 in the XZ plane) | Plausible: the call passes `1`. `FUN_80048A08` passes `a1 = 1` (`0x80049234`) and `a2 = 0x18`. The shape index is `(a1 >> 3) & 0xF = 0`, and the `1` selects the plane. All 73 of 73 captured shadow blocks are reproduced by the ordinary shape-0 ring with inner radius 0. |
| The battle-intro label's X is a GTE projection that the renderer computes | falsified (the monster's battle world X) | Plausible: the label appears over its monster on screen. `FUN_801D9D3C` reads `lhu a0,0x34(v0)` at `0x801D9E00` / `0x801D9ED4` from the monster's pool actor. This is world X, which the engine already had. |
| The Baka Fighter impact pair draws no sprite, and runs on the ambient effect runtime | falsified (template A draws a sprite, on the `0x4000` branch; the duel creates its own parts) | Plausible: templates B are stage meshes, and the ambient runtime creates move-VM records. Template A's op `0x23` makes a draw-kind-4 node on the sprite branch of `FUN_8002A5A4` (a `0xA0`-square quad that steps through 16 cells). `FUN_801D4DF8` passes rodata addresses directly to `FUN_80021B04`; the ambient runtime sees only parts from the scene stager, so it does not receive these. |
| The first draw of the code that inserts arts is `rand() % 10` | falsified (`rand() % 5`) | Plausible: the division uses the reciprocal `0x66666667`, which usually means `/10`. Here the high word is shifted by one bit (`sra a0,t4,1` at `0x801F0BB0`), which makes it `/5`. The search starts at bank record `rand() % 5 + 0xB`. |
| Cases 4 / 5 / 6 of the hub draw the ROUND banner when a dome leg opens | falsified (they draw the course card and title art; only case `0x15` draws the banner) | Plausible: the fade has the banner's shape and timing. Cases 4 / 5 call `FUN_801D042C`, and case 6 only fades the backdrop out and starts the load. |
| It is not known which routine draws the ringside still in retail | falsified (`FUN_801D00F8`, two `POLY_FT4` packets at texture pages `0x106` / `0x109`, measured live) | Plausible: the still's loader (`FUN_801F6B24`, PROT 0978) can be traced without finding the code that uses the image. The contest hub's `FUN_801D00F8` (PROT 0977) draws it. The port is `engine_ui::ringside_backdrop` ([`ringside-still.md`](../../formats/ringside-still.md)). |
| `FUN_801D65F8` is a positional SFX helper | falsified (it is a VRAM blit) | Plausible: Baka Fighter's round state machine passes it a small packed argument. It copies a `6 x 0x18` VRAM `RECT` from `(0x340 + (byte0 >> 2), 0x80 + byte1)` to `(0x340, 0x86)` through `MoveImage`. The same mistake was made with `FUN_80058490`: a graphics routine whose argument looks like an id. |
| No dome round sets the magic bit, so magic is *not* forbidden on the Master course | falsified (`FUN_801CEA6C` sets the word per course) | Plausible: the SCUS code that writes the `0x200` bit depends on the first enemy's monster id, the highest id in the dome is `0xAA`, and `FUN_801D0088` writes only the low byte. All of that is true, but there is another writer. `FUN_801CEA6C` stores `0x101` / `0x111` / `0x321` over a zero at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` on story flags `0x536` / `0x537` / `0x538`, and the last match applies. Retail therefore forbids Item on each of these courses and crosses out the Ra-Seru chip on the top one. |
| The battle exit (the `0x66` escape teardown, or frame `+335` of the results sequence) is a **white-out** | falsified (a fade to black) | Plausible: the fade template ramps black -> white. The template is kind `2`, and the fade actor's tick passes the kind as the second argument of `FUN_80024EE4`, which puts it into the ABR bits of the draw-mode packet (`sll a3,a1,0x5; ori a3,a3,0xe` at `0x80024FB0`). The intro styles follow the same rule (`abr == 1` white-out, `abr == 2` to black). Kind 2 is `B - F`, so a rising ramp subtracts more each frame, and the scene darkens to black together with the result windows. |
| Retail plays a victory **fanfare BGM** when a battle is won | falsified (the battle theme plays on through the results; the only jingle is cue `0x50` on a level-up) | Plausible: `FUN_8003CE08(0x35)` at `0x8004EECC`, in the results frame of `FUN_8004E568`, looks like a music start. It sets a story flag (`DAT_80085758[idx >> 3] \|= 0x80 >> (idx & 7)`). The only cue in that frame is `FUN_8004FCC8(0x50)`, after the level-up test. The hero's "fanfare" is a voice clip from `monster.snd` streamed into slot 7. |
| A strike recording's low cue score means the port plays the wrong cues | falsified (the replay had different random inputs) | Plausible: plain strikes read about `.6` where casts read about `.97`, with ids missing on both sides. When the replay is given retail's action queue, approach terms, ATK and hit random words, most of the same recordings match cue for cue: [the oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack). |
| A heal's voice `0x20C` is late | falsified (the actor's idle clip started at a different point) | Plausible: it reads `+6..+49` vsyncs where other lines read `+1`. The line plays on the commit that state `0x3D` waits for, and the state waits for the idle clip to end. The recording and the replay start at different cursors in that clip (`256` and `16`). The voice clip is the same: [the oracle](../../tooling/cast-sequence-oracle.md#the-sound-channel). |
| A party melee's whole sound is the `XA27` channel-4 sting (`0x10C`) | falsified (an ordinary swing is the `XA30` grunt; the sting needs `_DAT_8007BD84 != 0`) | Plausible: the sting is the loudest cue on a strike, and the decompiled C turns the branch into "grunt first, sting dropped behind its CD read". `FUN_801EC3E4` plays **one** of the two, depending on `_DAT_8007BD84`. Zero plays the grunt at `0x801EEB44`, and the second read at `0x801EEB60` then skips the cue. Non-zero jumps over the grunt to the `0x10C` path (`bne v0,zero,0x801EEB70` at `0x801EEAC8`). The word is an effect handle. The battle-start clear and the round reset set it to zero, and only PROT 0940's stager sets it ([details ↓](#_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on)). |
| An art whose attack camera looks static has the wrong **arm** (camera script), so the fix is to select a better one | falsified (every arm is timed for a ~20-frame swing, and none is unused) | [details ↓](#the-attack-camera-was-never-an-arm-choice) |
| Case 6 of `FUN_801D5854` has a `0x801D5CFC` branch that frames the **party** for each action, taken when `DAT_8007BD71 == 0xFE`, "the in-battle state" | falsified (`0xFE` means the battle has ENDED; a running fight takes the `0x801D64C4` branch for everyone) | [details ↓](#the-case-6-party-arm-is-the-battle-over-framing) |
| The camera does nothing in the Done states (`0x50` / `0x51`), so they should use the far framing; otherwise the "per-action close-up" fills half the fight | falsified (retail sets case `6` / `8` again there, by command category; the close-up was the wrong branch) | [details ↓](#the-done-band-is-not-idle) |
| A monster's after-image ghosts (`FUN_80049348`) fire on **any non-idle clip tag** | falsified (two record bytes decide it, `+0x77` and `+0x87`) | Plausible: for the party the test is a committed slot `>= 0x11` ("an art is playing"), and "ring id = clip tag + 0x10" looks like the same idea. The anim tick writes `record[+0x77] + 0x10` (`+0x87 == 1` forces `0x11`). `+0x77` is the attach-key byte, which is zero on almost every monster entry, and no idle entry on the disc qualifies. A port that tests "a clip is staged" draws after-images on every monster while it approaches and while it idles ([battle-actor-rendering.md](../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)). |
| Muscle Dome as a **card battle** with a per-fighter "score out of 108" | falsified (it is a 4-turn battle; the readout is the opponent's HP percentage) | [details ↓](#muscle-dome-was-never-a-card-battle) |
| `FUN_801DBC30` draws the name plate of the party panels | falsified (its page + CLUT resolve to the `etim` red cross-out X) | [details ↓](#fun_801dbc30-is-not-the-battle-name-plate) |
| The retail party HUD has HP / MP gauge bars | falsified (neither readout draws a bar primitive) | [details](../../subsystems/battle.md#the-party-status-readout---and-it-has-no-gauge) |
| Screen-element kinds can be named by what appears at their position (`0x32`/`0x33` = "the roster panels") | falsified (this gave a name to the wrong record) | [details ↓](#widget-kinds-named-after-the-wrong-record) |
| The battle message banner (and every class-0 frame) has no interior fill | falsified (a marbled `POLY_GT4` fill covers the frame; a search for `SPRT` packets alone misses it) | [details ↓](#the-battle-message-banner-has-no-interior-fill) |
| `FUN_801E2524` / `FUN_801E2650` are a full-screen flash / fade ramp | falsified (they are the **Arts announcement banner**) | [details ↓](#the-flash-ramp-is-the-arts-announcement-banner) |
| Variant `2` of `ctx[+0xD]` applies a `0x400` camera **roll** | falsified (it is the translation `TR.y`, not a rotation) | Plausible because variant `1` is a `0x800` yaw. The byte is compared with `1`, `2` and `3`. Any of the three sets `TR.y` to the fixed `0x400`, `1` and `3` add `0x800` of yaw, and `2` and `3` add `0x80` of pitch (`0x801D6510..0x801D6570`). Nothing in this code writes a Z angle. See [`battle-action.md`](../../subsystems/battle-action.md#the-three-movers). |
| An attack made with a direction command in the dome takes its damage from `FUN_801E09F8` -> `FUN_801DD0AC` | falsified (that chain passes a move-power **index**, and the dome's rows are zero) | The chain exists: it is the damage path of monster specials. It passes an index into the move-power table. The dome's four direction commands map `0x0C..0x0F` to row `0`, whose power bytes are zero. The dome computes its own damage; see [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#the-dd0ac-chain-is-not-a-direction-swings). |
| `^H` is an exception in the mapping between element badges and caret codes (Cort has no badge letter) | falsified (the mapping is one-to-one with no exceptions) | The exception came from a survey of the monster names on the disc, none of which contains `^H`. That shows only that no name uses the code. The escape decoder has no special case: badge index = `letter - 'A'` for the whole `0x8B..=0x92` strip, and element -> caret is the fixed permutation `[4, 3, 0, 2, 1, 5, 6, 7]`. The parser is `MonsterRecord::plaque_badge`. |
| The dome tally screen draws its four score rows, then the totals | falsified (the HP total sits between rows 2 and 3) | Plausible: the rows in order with totals underneath is the expected layout. Retail's six rows are `[lane0, lane1, lane2, the HP accumulator 0x801D1AC8, lane3, the running tally 0x80084440]`, at brightnesses `[0, 1, 2, 0, 3, 3]`, which are four brightness levels for six rows. `FUN_801D1184` recomputes the `0x801D` base into a different register between the multiplication and the store, which makes it easy to assign a value to the wrong row. |
| `FUN_801D0748` is the Muscle Dome's match state machine | falsified (it is the round state machine that **every** battle runs) | Plausible: every capture that catches it is a dome one, five dumps of it under different prefixes have the dome label, and its cases are those a dome round needs. The routine has exactly one `jal` on the disc, at `0x80047014` in the SCUS battle frame driver `FUN_80046A20`, with no test before it. Every battle frame therefore runs it. Three non-dome battle states enter it hundreds of times over 700 vsyncs each ([settled](../re-settled-threads/battle.md)). |
| No code draws the dome panel still at VRAM `(384, 0)` | falsified (the drawing code never uses the constant `384`) | Plausible: 33 sites on the disc form `0x180`, and none pairs it with `y = 0`. A textured primitive addresses VRAM through the packed `tpage` halfword, where the x coordinate is a **page index** (`384 / 64 = 6`). The constants in the code are therefore `0x106` and `0x109`, and a search for the pixel column finds neither. The code is `FUN_801D00F8` in the contest hub PROT 0977, an image that is not resident when the upload runs ([settled](../re-settled-threads/battle.md)). |
| The Arts banner selector `ctx[+0x28B]` is set in the battle overlay, so if a search of the overlays finds no writer there is none | falsified (all four stores that set it are in SCUS `FUN_8004AD80`) | Plausible: the banner's reader `FUN_801E2524` and everything around it are overlay code. The stores that set it are at `0x8004ADDC` / `0x8004B774` / `0x8004B80C` / `0x8004B87C`. The one overlay store, `0x801E263C` in the reader itself, clears it. |
| `FUN_801D84C0` builds the four battle party-name labels and measures each with `FUN_8003CBF8` | falsified (it builds the four **battle-result messages**; `FUN_8003CBF8(buf, 0xC1, 1)` finds the position of the name escape) | Plausible: the four buffers are text, one per display slot, and the routine is paired with one that opens a panel. The pool strings its two branches copy and append (`0x801F4C38..0x801F4CC4`) are a victory line with spoils, a defeat line and the two escape outcomes. The `0xC1` call returns an offset, not a width, and the roster branch writes a participant id there. Every such write reads the **first** seat, so reading the caption ids as one per seat is also wrong. |
| The six NOT WIRED anchors of `baka_fighter_chrome` are the duel's digit strips | falsified (they are the keyframe-editor code and sprite passes) | Plausible: the digit strips are visibly missing, and the group is in the same image. The anchors are `anim_slot_install` / `delete` over `DAT_801DBF44`, `impact_effect_pair` (`FUN_801D4DF8`), `sprite_blit` (`FUN_801D65F8`, a `MoveImage`), `mirrored_sprite_pass` (`FUN_801D49E8`) and `editor_tick` (`FUN_801D4FC8`). They need an eight-slot key array, keyframe TRS per action and an actor pool. None of them needs digit art. |
| Two of those six anchors are "sprite passes" | falsified (they are model passes) | Plausible: the anchor names say "sprite", and the rows are next to `MoveImage` copies. `FUN_801D49E8` draws the after-image of a 3D fighter, and `FUN_801D6310` a 3D character who walks on. The editor rows cannot be reached on a retail disc and are tagged `REPLACED-BY` ([`minigame-baka-fighter.md`](../../subsystems/minigame-baka-fighter.md#the-developer-keyframe-editor)). |
| The battle action state machine's writes to `0x8007B790` / `0x8007B792` / `0x800840BC` are a screen shake | falsified (they are the orbit camera's pitch, yaw and eye Y) | Plausible: they are short nudges in the run and spell-exit states. The words are the pitch and yaw of the GTE rotation and the Y of the eye position ([`memory-map.md`](../memory-map.md)). A failed run (`0x65`) and the run branch of the Done state (`0x50`) turn the yaw by `2 * step` a pass. The escape moves the eye Z back by `32 * step`. The spell exit (`0x2E`) resets a camera pitched past `400` to pitch `0`, eye Y `0x500` ([`battle-action/state-table.md`](../../subsystems/battle-action/state-table.md#state-table)). |
| `_DAT_8007B888` / `_DAT_8007B840` are Baka Fighter's sprite archives, and `FUN_801D49E8` is a mirrored sprite pass with a yaw at `+0x78` | falsified (they are ANM clip banks, and the special's after-image) | Plausible: the rows are next to `MoveImage` copies, and a pair of copies looks like a mirror. The two words are the scene's type-`0x05` / `0x0B` clip banks, which the clip selector `FUN_800204F8` reads, so every one of these rows drives a 3D model. `+0x78` is a depth-cue level that `FUN_8001B964` reads at `0x8001BC7C`. The two copies are after-images three and six frames behind the thrower ([settled](../re-settled-threads/field.md)). |
| Baka Fighter's round-start cameo is a party model, scene model `0` | falsified (scene model 3, the ring girl) | Plausible: the `+0x04` half of the prototype record is `0` on the disc, and `FUN_80020DE0` copies it into the model word. At runtime the cabinet init writes scene-bank base `+ 3` into that half (`0x801CF2C8..0x801CF2D8`). A capture with Triangle held sees the spawn store at `0x80020E70` write `3`, which is PROT 1203's fourth TMD: a ring girl whose texture copy is a wink. The reading of `FUN_801D6310` as an "effect-actor arc" is wrong for the same reason ([settled](../re-settled-threads/field.md)). |
| Baka Fighter's block `+0x0C` is `0` idle / `1` windup / `2` committed | falsified (strike state: armed / landed / consumed) | Plausible: three values over the course of a move look like its phases. The resolver requires `1` before it counts an exchange (`0x801D36DC`, `0x801D3730`, `0x801D378C`), the damage code writes `2` (`0x801D3EB0`), and a commit sets it to zero. `1` means that the winner's strike keyframe has been passed ([settled](../re-settled-threads/field.md)). |
| Retail shows an art-learned text banner | falsified | Plausible: learning an art is the kind of event a text line would announce. The build loop marks every accepted art (`0x801EF788`), and the learn result only becomes queue byte `0x19` / `0x1A` (`0x801EF6F0`). When `0x1A` is committed, the `NEW ARTS!!` sprite banner appears. Retail has no "Learned X!" string. |
| `FUN_801D5778` moves the commit log off-screen at round start | falsified (leaving or re-entering the command ring moves it) | Plausible: the log disappears around the start of the round. The table at `0x801CE948` calls the copy loops on steps `5 / 7 / 9 / 0x2A / 0x30` (out) and `0x2B / 0x31 / 8` (in). Begin exits without one. |
| The intro banner marks repeated monster names by overwriting one glyph | falsified (it drops a character and appends `* N`) | Plausible: the label keeps its visual width. The routine cuts off the instance letter and appends the rodata string at `0x801CECA8` with `strcat` (`0x801D9E60`). |
| The magic-capture fade `0x6F` sets no framing, so its camera continues the move that `0x6E` left, at that move's own increment | falsified (it sets case 6 again every pass) | Plausible: if only the widening caused by the repeated set-up is modelled, the displayed TR z of `zora_glare_petrify_pre` is further off than with the table's increment. The state calls `FUN_801D5854(actor, 6)` at `0x801E501C`, directly after it lowers `ctx[+0x6D0]` by `16 * step`. That ramp moves the endpoint. With the moving endpoint included, the model places both zora and `battle_map01_gomboo_steal_mid_cast` ([retail-compare.md](../../tooling/retail-compare/battle-camera-ease.md)). |
| The purple band across the party Tactical Arts captures is drawn outside the ordering tables (another table, a DMA chain, a screen effect, an art spawn) | falsified (a semi-transparent body in the tables) | Plausible: the band moves between the framebuffers, and the packets at one of its pixels are cave wall. The tables contain it as textured ABR-`3` packets of a mesh whose owner `+0x230` identifies: the second monster's semi-transparent wing panels in `battle_rikuroa_party_vahn_chain_open`, and Gala's body in `battle_ropeway_party_vahn_slash_kick_mid`, each with `+0x08 = 0x83000000`. It moves because the returning camera turns `70` yaw a pass ([battle-actor-rendering.md](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)). |
| Charging the CD cost of an arts shout to the pass that issues it fixes Tri-Somersault's late cue | falsified as a fix on its own (Super Ironhead loses four cues) | Plausible: in Tri-Somersault's `--cd-trace` recording the shout's `SeekL` is issued inside two frames over the `0x2D0` clamp, and with the cost charged there cue `0x019` falls in its window. The same charge drops Super Ironhead to `14` of `18` cues, because of the base frame cost under its close shot. With that base cost measured and the seek time charged to the shout's own pass, both films play every cue without this fix ([the party arts' frame cost](../../subsystems/battle-stage-camera/frame-cost-arts-films.md)). |
| A voice line stops slowing the frames once the action reaches its Done states | falsified as a rule for every line (only a line that has finished stops) | Plausible: of the film recordings' `2144` full-party `0x51` frames only `17` reach the ring's clamp, and with the load applied the port pans at step `4` where retail runs `3` or `2`. Ending every line at the Done states makes the replays fall behind in four strike films, including `noaru_gilium_lv2_strike`: in retail, a line started a few passes before the state still slows it. The load lasts for the remainder of the line, counted on retail's frames ([a spent voice line](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)). |
| The command cluster's D-pad glyph is drawn as a one-to-one fifteen-texel crop of its cell | not shown (the two emulators disagree) | Plausible: `FUN_801DB8F4` draws the 16-texel cell into a 15 x 15 rectangle, and the commit-confirm frame from PCSX-Redux matches a crop (`209` of `225` pixels, `128` for a squeeze). The two command-menu frames from Mednafen match a squeeze (`222` and `220`, against `144` and `140` for the crop). The same routine draws both, so the difference comes from the emulators' rasterisers. The port keeps the squeeze ([the command chips](../../subsystems/battle-hud/chrome.md#the-command-chips)). |
| On entry to a Muscle Dome fight, retail waits for a timer in game mode `0x14` that the port skips | falsified (it is CD drive time) | Plausible: the hub film agrees with retail on every game frame up to that point. Retail then spends `48` vsyncs in mode `0x14` before the fight's `0x15`, and the engine enters at once. Retail's `BattleInit` (`FUN_80055B6C`) waits on CD loads, the loader state machine `FUN_80052770` and the drive-status test `FUN_8003DE7C`. The vsyncs are the time to read the battle overlay's `81` sectors. The port also waits for them when it is set to keep retail's load times ([Muscle Dome](../../subsystems/minigame-muscle-dome.md#the-legs-load), [minigame film](../../tooling/minigame-film.md#what-the-hub-film-pins)). |

<a id="the-flash-ramp-is-the-arts-announcement-banner"></a>

### The flash ramp

**The reading.** `FUN_801E2650` scales a percentage into grey, copies it into RGB, picks GP0
`0x2C` or `0x2E`, and draws quads whose size depends on a level byte. From the arithmetic alone
this looks like a full-screen flash or fade driven by a "brightness level".

**Why it is wrong.** The quads are **textured**. Every branch writes texpage `0x27` = `(448, 0)`
with CBA `0x7703`. Decoding that page at 4bpp through that sub-palette shows that the three
24-pixel-tall rows are the words `SUPER`, `HYPER`, and `MIRACLE` + `NEW`, directly above the
`DAMAGE` / `HIT` / `TOTAL` labels on the same sheet. The second quad's texel rect is the same for
every position and reads `ARTS!!`.

**What is true.** The four `ctx[+0x28B]` values produce `NEW ARTS!!` / `HYPER ARTS!!` /
`MIRACLE ARTS!!` / `SUPER ARTS!!`. Each banner is two halves that slide in from opposite sides of
the screen and meet at a position set per banner. `ctx[+0x28C]` is the slide's clock, and the four
"layers" are after-images behind the moving word. Geometry:
[`battle-hud.md`](../../subsystems/battle-hud.md#arts-announcement-banner-fun_801e2524--fun_801e2650);
sheet layout:
[`effect.md`](../../formats/effect.md#the-battle-value-readouts-glyph-sheet-lives-here-too).

<a id="the-battle-message-banner-has-no-interior-fill"></a>

### Fill of the battle message banner

**The reading.** In the `rim_elm_gimard_seru_capture_after` and `noa_levelup_banner` display
lists, only the class-0 border sprites and the text glyphs are inside the frame rect. The scene
would then show through the banner, and through the battle-intro enemy-name labels, which use the
same frame.

**Why it is wrong.** That search kept only `SPRT` packets. Before the border, both states have
opaque gouraud textured quads (`POLY_GT4`, code `0x3C`) over the whole frame rect. They draw
widget record `3`'s 32x32 blue-marbled patch at texels `(128, 0)` on CLUT `(32, 511)`, tiled in
32-pixel columns from the frame origin, with grey `0x40` at the top edge and `0x88` at the bottom.
`FUN_8002BDC4` draws them, called for every class-0 node from `0x8002D7E8`. The framebuffer of
each state shows the navy fill under the text.

**What is true.** The banner has a gold border over a blue marbled interior. To claim that nothing
else is drawn, check every GP0 code. Geometry and the tiling rule:
[`battle.md`](../../subsystems/battle.md#the-full-width-message-banner).

<a id="a-kind-named-by-its-seat-can-name-the-wrong-record"></a>

### Widget kinds named after the wrong record

**The reading.** Name each undecoded `+0x0E` kind value after the part of the screen where it
appears: `0x0303` "full-width message rows", `0x0404` "framed windows", `0x2B2B` "the status bar",
`0x32`/`0x33` "the roster panels".

**Why it is wrong.** The three placement records for the roster panels (6, 78, 79) have kind
`0x07`. `0x33`/`0x34`/`0x35` are related kinds that add the level / status marker on top of the
same panel chain. Different kinds end in the same drawing: `0x33`'s chain follows `+0x0E` and then
goes to `0x08` -> `0x09`, the panel plate that `0x07`'s chain also ends on. A name based on
position cannot separate two records that draw the same pixels, and more captures would not help.

**What is true.** The kind is a table index: `0x800732A4 + kind * 0x0C` (`FUN_8002C69C` at
`0x8002C7A0`). The other names are correct after the decode. Resolution:
[`re-settled-threads.md`](../re-settled-threads/battle/hud.md#the-chrome-kind-byte-is-an-index-into-the-widget-class-table).

<a id="fun_801dbc30-is-not-the-battle-name-plate"></a>

### `FUN_801DBC30`

**The reading.** `FUN_801DBC30` is next to the routines that open and close the party-name panel,
takes an `(x, y)`, and draws one `0x40 x 0x10` textured quad: a strip of fixed size at a position
the caller chooses. Its `x-8` bias even seems to explain why the panels' text is inset by 8
pixels.

**Why it is wrong.** `tpage 7` is VRAM page `(448, 0)` and CLUT `0x7704` is `(64, 476)`. That is
the `etim` effect page, not the system-UI sheet that the battle HUD uses. Decoded from a battle
VRAM dump, texels `(0, 96)`-`(63, 111)` are the **red cross-out X**, which retail draws over a
command chip the actor cannot choose. The same rect is documented under that name for the Muscle
Dome's forbidden Item chip.

**What is true.** The name plates are three-part strips from page `(896, 256)` of the resident
system-UI sheet, and the party readout draws no bar. See
[battle.md](../../subsystems/battle.md#battle-screen-chrome-packet-pinned).

<a id="muscle-dome-was-never-a-card-battle"></a>

### Muscle Dome as a card battle

Four separate readings were wrong.

- **"A hand of four cards."** *The reading:* `FUN_801d388c` case `9` builds four slots in a
  `do { } while (< 4)` loop, which looks like dealing cards. *True:* the four slots are the four
  **d-pad directions**, always command ids `0xC..=0xF`, each with that fighter's own AP cost.
  Nothing is drawn, discarded or reshuffled. The arena is an ordinary battle: the command string
  is limited by AP and is entered through the standard battle command display.
- **"A score of `hp * 0x6C / max`."** *The reading:* the compiler writes `x 100` as a chain of
  shifts and adds, `sll 1` (2x), `addu` (3x), `sll 3` (24x), `addu` (25x), `sll 2` (**100x**), at
  `0x801d0f38..0x801d0f4c`. Stopping at the fourth instruction gives 25, and combining the wrong
  pair gives `0x6C` (108). *True:* the factor is `x 100`. Ghidra's C prints `* 100`, and a second
  dump of the same code at another load base (`overlay_0896_801f04b0.txt`) shows the same.
- **"Rendered in phase `0x6e`, per fighter."** *True:* the value is computed in phase `0x14`, and
  `0x6e` only writes the two globals from `0x14` again. The record it reads is `DAT_801c937c`,
  actor-table index 3, the first **enemy** slot. There is therefore one number on screen, the
  opponent's. The match state machine contains exactly two ratio computations, and both are that
  `x 100`.
- **"Four turns is the whole dome leg."** *The reading:* the code draws a `Turns Left / HP Left`
  strip (format string at PROT 0898 file offset `0x0`): `4 - ctx[+0x28a]` (the shared battle turn
  counter, incremented by `FUN_801e295c` case `0xff`) and the first enemy's HP percentage. *True:*
  the code runs only when `*(u8*)0x8007BD0C == 0xB6`, and `0x8007BD0C` is the four-slot
  **monster-id formation cell**, not a battle-type byte. The dome writes its opponents into that
  cell from a 29-round table whose highest id is `0xAA`, so no dome round draws the strip. It
  belongs to monster `0xB6`, Koru, whose four-turn time limit is also in the curated boss table.
  See
  [minigame-muscle-dome.md](../../subsystems/minigame-muscle-dome.md#the-four-turn-strip-belongs-to-koru-not-the-dome).

Do not confuse this strip with `FUN_801d8de8`, the **shared battle status plate** (dumped under
ten overlays). It draws each fighter's own HP/MP `cur`/`max` numerals from `+0x172`/`+0x14e` and
`+0x174`/`+0x152`. It computes no percentage and is not specific to the dome.

<a id="the-attack-camera-was-never-an-arm-choice"></a>

### The attack camera

**The reading.** `FUN_801D71B8` selects the attack camera of each art through three jump tables,
one per character. Each entry (an *arm*) is a small camera script. Some keep one framing for the
whole swing, and others change shot two or three times. 37 of the tables' 54 slots point at a bare
return. An art whose camera stays still therefore looks fixable by pointing its slot at an arm
with more shots.

**Why it is wrong.**

- **Every arm is timed.** A shot change is an `slti` test of the animation cursor
  `actor[+0x22C][+0x68]` (in sixteenths of a keyframe) against an immediate. The thirteen tests
  use `64` / `97` / `112` / `144` / `160` / `176` / `192` / `224` / `240` / `272`, which is
  keyframe 4 through 17, for swings of ~20 frames. On a clip of 46-100 frames any arm finishes
  during the wind-up and then keeps one shot.
- **No arm is unused.** The 37 empty slots all point at one shared epilogue (`0x801D828C`). The 17
  live slots reach 13 distinct arms, none of which appears in more than one character's table, and
  each is already the camera of some art. Pointing another slot at an arm makes two arts share it,
  and re-timing it then affects both.

**What is true.** An arm can be re-timed in place: scale its immediates, and its shots change at
the same relative points of the longer swing. If the art's own arm has no cursor test, there is
nothing to scale. In that case **swap** two slots inside one character's table. The set of live
arms stays the same and the borrowed arm is still reached from exactly one slot, so re-timing it
is safe. The arms differ in the number of shots but all assume the same clip length, so choosing
another arm does not fix the problem. Full account in
[`randomizer/added-mechanics.md`](../../tooling/randomizer/added-mechanics.md#delilas-party-swap).

<a id="the-case-6-party-arm-is-the-battle-over-framing"></a>

### The case-6 party arm

**The reading.** Case 6 of `FUN_801D5854` branches at `0x801D5CF4` on `DAT_8007BD71 == 0xFE` and
at `0x801D5CFC` on `ctx[+0x13] < 3`. The second test selects a party seat. The code at
`0x801D5CFC` reads the acting actor's anim id (`actor[+0x1DB]`) through a per-character script,
with the eye at `prescale(0x500)` directly behind the actor at `-5 x actor[+0x3E]`. `0xFE` next to
`0xFF` looks like one of two states of a running fight. Together this looks like the party framing
for each action.

**Why it is wrong.** `DAT_8007BD71` is the **battle-end signal**. It is written by the party and
monster wipe checks in state `0x5A` of the action state machine (`0x801E65D8` party wipe,
`0x801E6674` monster wipe, next to the cause in `_DAT_8007BD2C`), by the `0x66` escape teardown
(`0x801E5A94`, directly after `ctx[7] = 0x67`) and by the capture-effect module (`0x801F7318`).
SCUS `0x80056014` sets it to zero at battle init, and the effect VM's update (`FUN_801E0088`) runs
only while it reads `0xFF`. Twelve save states taken during fights (prompts, close-ups, strikes,
three `ctx[7] == 0x19` approaches) all read `0xFF`.

**What is true.** During a fight no actor can reach the `0x801D5CFC` branch. The anim ids its
script uses (`0x11..=0x18`) are the win poses, so it is the end-of-battle framing
(`ActionFraming::battle_over`, `false` while a fight runs). The three `0x19` states with Gaza
acting match the `0x801D64C4` branch byte for byte: `TR (0, 0x500, prescale(ctx[+0x6D0]))`, yaw
`ctx[+0x6DA] - actor[+0x46]`, focus the negated `+0x34/+0x38` pair. Applied to a running fight,
the end-of-battle branch puts the eye 2048 projection units behind the actor. At melee range that
is inside a combatant, and the other actor has `ndc.y` past `-2`. See
[battle.md](../../subsystems/battle.md#battle-camera-exact).

<a id="the-done-band-is-not-idle"></a>

### The Done band

**The reading.** The Done states of `FUN_801E295C` (`0x50` cleanup, `0x51` fade-down) take about
half the frames of an auto-resolved fight. If they count as "an action is executing", the
per-action close-up stays on screen that long. The states therefore look idle, and the far framing
(case 9) seems right for them.

**Why it is wrong.** That close-up is the end-of-battle branch applied to a running fight
([above](#the-case-6-party-arm-is-the-battle-over-framing)). During a fight, case 6 is at
`prescale(ctx[+0x6D0])`, `4915` for a `0xC00` depth, with both combatants in frame. The far
framing, over a formation drawn together for melee, is at its `0x800` minimum, `3276`, which is
closer.

**What is true.** Retail's `0x50` / `0x51` code branches on the command category
(`0x801E5E90..0x801E5EF4`, `0x801E5FC0..0x801E6018`): Run -> orbit, Attack -> case 8, party slot
over a dead target -> case 8, else case 6. It sets the framing again every pass.
`zora_glare_petrify_post` (`ctx[7] == 0x51`) reads case 6's pose on the caster, and
`evil_medallion_rage_battle` (`ctx[7] == 0x0A`, a round's first actor) reads the prompt's far
framing. See [battle.md](../../subsystems/battle.md#battle-camera-exact) and
[re-settled-threads.md](../re-settled-threads/battle/camera-stage.md#the-done-band-framing-and-the-two-orbit-writers).

<a id="the-battle-intro-banner-is-raised-from-a-top-seated-0x0303-placement-record"></a>

### Placement of the battle-intro banner

*Falsified by capture.*

**The reading.** The intro banner is one of the kind-`0x0303` placement records that wait at
`(16, -24)` and are displayed at `(16, 14)` (records 67, 69..75, 89, 101, 102). The runtime would
replace the disc width with the measured width of the enemy name and slide the banner down from
the waiting position. Every other battle-HUD element does come from that table through
`FUN_801D8DE8`, which slides it into place, and the width of record 68 is overwritten at runtime
(disc `w = 0`).

**Why it is wrong.** `FUN_801D9D3C` places the intro labels with immediates and never reads the
table.

**What is true.** The width is a call argument, not a table write, and there is no slide: the
labels appear and vanish in one position. See
[`battle.md`](../../subsystems/battle.md#the-battle-intro-enemy-name-banner) and
[`re-settled-threads.md`](../re-settled-threads/battle/hud.md#the-battle-intro-enemy-name-banner).

<a id="_dat_8007bd84-is-a-mode-word-the-melee-kernel-branches-on"></a>

### `_DAT_8007BD84`

*Falsified by disassembly.*

**The reading.** The melee code tests the word against zero and branches on it, so it looks like a
mode flag. A second claim was that "the grunt's `s7` latch always passes".

**Why it is wrong.** The only code on the disc that writes a non-zero value is PROT 0940's stager
for Cort's "Mystic Shield" at `0x801F7678`, which stores the return of `FUN_80021B04`.
`FUN_8004CE2C` dereferences the word at `+0x10` / `+0x56` / `+0x72` and clears it when it plays
cue `0x10D`. The two SCUS writers only set it to zero. The latch does not always pass either: `s7`
must equal `actor[+0x1F3]`, and only one of the fourteen definitions that reach the test loads it.

**What is true.** The word is an **effect-instance handle**. Code that seems to read it as a flag
is testing the handle for null. See
[`re-settled-threads.md`](../re-settled-threads/battle/camera-stage.md#what-a-normal-party-attack-sounds-like).

<a id="a-phase-gated-effect-draw-is-the-candidate-for-the-arenas-object-1-dust-decal"></a>

### The arena's object-1 dust decal

*Falsified by disassembly.*

**The reading.** The decal is missing from an arena capture without mist, so an effect that draws
only in some battle phase must put it there.

**Why it is wrong.** No effect code touches it.

**What is true.** Object 1 is ordinary backdrop geometry. The SCUS battle loader `FUN_800513F0`
removes it from the part lists of both backdrop actors when `_DAT_8007B64B` is zero, so a capture
without mist shows the default. See
[`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md).
