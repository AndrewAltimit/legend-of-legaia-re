# Cast-sequence oracle: the engine child's seeds

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the values that the engine child
(the engine process that plays a film) copies from the saved state, and the ones it leaves out.

The engine stage reads the recording state's RAM through `pcsxr-state`: the frame-cost ring, the
guard stance, and the push of the frame the state was saved inside. It stops if that binary is not
built, and `--no-build` does not build it. Without those values the child prices its opening pass
on the lead-in's table, runs its first sixteen frames one step slow, and the enemy films read
`.03` to `.10` lower under the image table.

Every seat described on this page (a value that the film sets on the engine) belongs to the test
harness. Play never sets one.

<a id="what-the-child-drops"></a>

## Seeds the child leaves out

The engine child does not use the state's own capture seeds, its gate and its drive, including the
drive's re-seat, because a strike state's re-seat puts the caster `3500` units from the ground
retail recorded. It also ignores the still's pin to the default step
(`LEGAIA_BATTLE_PARTY_STEP=0`, for a replay whose gate counts passes): a film plays the whole cast
on the party's step, which `chitei2_cort_pre_mystic_circle`'s recording runs from its first frame.
The two Death Game films and `jou_cort_181_strike` score lower without the pin, because their
bodies were tuned to its step ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#the-capture-band-against-the-films)).

There is one fallback. A `--physical` film replays the round that the seed found with the pin. On
the party's step the walk up to the gate draws other `rand()` words, and the round can differ from
the capture's before the gate: in `battle_taiku_topaz_strike`, Topaz picks seat `0` where the
drive waits for a swing at seat `2`, and the film runs to its deadline with no frame. A physical
film that records nothing without the pin is recorded again with it, and `engine-pin.txt` in the
film directory keeps that choice for the next run. The pin is not used for every strike film that
has one, because the films that reach their gate without it score higher that way.

<a id="the-capture-left-in-the-party-pages"></a>

## The field capture in the party's pages

The battle intro lands the field it captured at VRAM `(320, 256)`, `320 x 232`, and clears four rows
above it (`FUN_801CE8CC`, `LoadImage` at `0x801CEC4C`;
[field capture](../../subsystems/battle-stage-camera/intro.md#where-the-capture-lands-in-the-page)).
The battle's atlases load over it. A party member's covers the left half of its page, so the right
halves (`x` `352`, `416` and `480`, `32` halfwords each) keep the field for the whole battle. A face
whose corner texel stands at `u = 128`, or steps to `u = -1`, reads it.

The replay's battle did not begin on the recording's field, so those texels are clear in the port and
the face loses a pixel. The driver reads the three strips off the recording's own state
(`state_capture_residue`) and the child stands them ahead of its battle uploads
(`LEGAIA_SEAT_VRAM_RESIDUE`), so whatever the port uploads there wins. A harness seat. Grade
`disassembly` + `capture`.

<a id="the-scroller-seeds"></a>

## Scroller seeds

The child does use the state's scroller rects (`LEGAIA_SEAT_VRAM_RECTS`). A scroller is a stage
effect that shifts the rows of a texture page in VRAM on every pass, so the page's phase depends
on the time since the scroller started. A pre-cast state holds that phase and the engine's fresh
battle does not. The Cort states whose shield was raised a turn earlier need the seed so that the
sphere's bands start where retail's do.

### When the seed is applied

The child holds the rects until the cast's first action pass
(`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`) and then lets them roll. The hold lasts through the fresh
fight's intro timer `0x0A` / `0x0B` (the plates and the banner), which the engine runs ahead of
the cast. Released on `0x0B`, the shield's page rolls through the whole intro and is `72` rows
ahead at the cast's `0x28`; released on `0x0C` it is `3` rows ahead.

Retail rolls the page on every pass from the moment of the save. The recording opens in the inject
state `0x0A` and runs it and `0x0C` before the cast's `0x28`, with one roll in each. The driver
therefore passes the child the action state of the recording's first row
(`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`), and the seed is written once, on the engine's first pass
in that state, before that pass's rolls (`AmbientFxState::vram_rect_seed_until_state`). If the
seed were rewritten over those two passes, the engine's page would be two rolls behind (`6` rows
at step `3`), and the bands in Evil Seru Magic's arms 1 and 2, where the camera is inside the
sphere, would be a few lines off retail's.

### Which frame's texels are used

The seed's texels are taken back by one frame from the state's VRAM. A state's VRAM already holds
the roll of the pass that its CPU is building. Drawn by
[`ot-soft`](../pixel-reasons.md#drawing-the-ordering-table-of-a-state), the table the GPU has just filled
reproduces its frame only with the dome page taken back by one roll (`4` rows at step `4` on a
Mystic Circle state at vsync `488`). The displayed frame is the older buffer and is two rolls
back.

A still compares the displayed frame, so its seed is taken back by two (`retail_scroll_rects`). A
film's child applies the seed on its first pass and rolls it there, so it uses the drawn table's,
one back (`LEGAIA_RC_SCROLL_LAG=1`, which the driver passes to the retail-compare run that it
seeds from, `retail_scroll_rects_lagged`). Taken back by two, Cort's dome page is one step-`3`
roll behind retail's through all three chitei2 films, and so is Doomsday's flame-streak backdrop
(`cort_evolved_card_pre_doomsday__B6`).

### Finished scrollers

When a fight removes a scroller, its rows stay rolled and no live part describes them. Rogue's
element change (PROT 0964) runs one over the 4-bit page `(504, 112, 8, 128)` (op `0x1E`, period
`0`, `dy 4`), and the Rogue Wind and Rogue Thunder states hold that page four rows on from what
the disc loads, under the full-screen layer that both casts draw from it.

The part's node is back on the pool's free stack (`0x8007C348`, top index `+0x00`, slots from
`+0x28`) and still holds its rect at `+0xD0`. The seed therefore also takes the part-tick rect of
every free slot, with the texels the state holds there (`retail_retired_scroll_rects`,
`LEGAIA_RC_RETIRED_SCROLLS=1`). A rect qualifies if it is off the display buffers (`x >= 320`), at
least `8 x 8`, and not covered by a live part's rect.

<a id="the-inject-and-the-gate-stand-on-the-captures-bodies"></a>

## Seats at the inject and the gate

A film plays a short fight of its own before it records: up to the cast's inject, or up to the
gate (the action state at which a `--physical` film starts recording). The seats in this section
remove what that fight leaves behind.

### Dohati's gauge at the cast

Dohati's body, size class and radius follow his Spirit gauge
([Dohati's arm](../../subsystems/battle.md)). The bar seed carries the save state's gauge
(`:g`), and the turns a recording plays before its cast fill it further: a state on `8` begins
its cast on `16`, `0x148` of scale larger. The driver replaces the seed with the gauge `+0x170`
in the RAM image at the cast begin. A recording with no image keeps the state's gauge.

### Body pairs at the inject

At a film's inject the combatants are placed on the recording's ground at the cast begin. In
retail that is the action seed's recentre `FUN_801EFE44`, which squashes and centres the live
pairs `+0x34` / `+0x38` and leaves the body pairs `+0x3C` / `+0x40` where the last draw stored
them, a pose offset from each body. That frame's separation pass measures the body pairs.

The ground seat puts a body pair on its live pair, and a body that the lead-in's prompt camera
never drew keeps it there. The inject therefore recomputes every body pair from the pose
(`World::dispatch_inflight_seed` under `seed_mp_unpaid`). In play the port's recentre moves the
pair with the body (`move_battle_pool`).

Example: in the eight heal films on `battle_jou_party_vahn_power_punch_open` whose patient is the
third member, the old pairs pushed him and the monster beside him `(5, 7)` apart on the seed pass
(live gap `(82, 112)` against a drawn `(90, 170)` and a window of `181`). Retail pushes them
`(1, 3)` once, `29` vsyncs into the cast. The patient's close-up kept the difference through the
whole effect, which cost `.053` of `exact`; with the recomputed pairs the films read `.998`.

### Separation before the action seed

The inject holds the separation pass until the action seed's own pass has run
(`BattleState::inject_separation_held`). The replay injects at its first prompt, about twenty
passes before the seed, and each of those passes would measure the bodies on ground that retail
reaches only on the seed's pass. In `spirit_gala` the caster was pushed `(1, 3)` there and her
close-up opened three units of focus off (`exact` `.953`; `.999` with the hold).

### Camera of the pass before

Retail's near-camera ghost pass tests a body against the camera of the previous pass. An injected
film has no previous pass, so the driver gives the engine the recording's camera
(`LEGAIA_DIAG_FILM_GHOST_POSE`, `retail_ghost_pose` in `cast-sequence.py`), with its focus moved
by the action seed's recentre `FUN_801EFE44`. Without it a member beside the camera was drawn
solid on the film's first frames. The camera worked back this way is off by whatever the body
separation pushed the seat the shift is read from, so a recording with a RAM image at its cast
begin gives the ghost bits themselves instead (`LEGAIA_FILM_GHOSTS`, `state_ghosts`).

### Ailments at the gate

A hit that lands in the replay's own fight removes Sleep or Numb, as it does in play. The state's
status word is the gate's, so the gate sets each seeded seat's ailments back to the bar seed's
word without announcing a cure (`bar_seeds::reseat_bar_status`).

Example: `battle_map02_lip_kid_strike` holds Numb `0x400` on the third member, who stands beside
the camera and is drawn as its near ghost. Retail's anim tick skips a Numb idle
(`0x80047638..0x800476D4`), so his panels hold one pose through the strike (cursor `92` on every
row of `pairs.csv`). A replay that had woken him moved them across the sky.

### Make-way step at the gate

State `0x14` writes each bystander's heading `ctx[+0x6E6 + slot*2]` and the countdown
`ctx[+0x6D6]` from the attacker's position, and the tail of the state machine steps the bystanders
until the countdown reaches zero. A replay that armed on another pass reaches the gate with other
words. A `--physical` film sets both words on the action context at the gate
(`LEGAIA_DIAG_FILM_MAKE_WAY`, read off the state by `state_make_way`).

| State | State's words | Replay without the seat | Effect |
|---|---|---|---|
| `battle_cave01_blue_piura_strike` | one step due along `0x400` | three due along `1043` | second monster `29` units off retail's through the strike |
| `battle_jou_party_noa_super_tempest_open` | two passes due | already spent | every bystander `(44, 22)` short, and the body beside the camera misplaced for the opening's seventeen passes |

### Flashes at the gate

The decay arm of the tint state machine reduces a flash's blend `+0x0C` by `0x20` a vsync. While
any blend is left, the tint pass skips the distance fade (`0x8004AA04`), so a far body is drawn at
its own colour. The still's seat (`LEGAIA_SEAT_TINT_BLENDS`) is applied at the settle tick, and
the replay's walk to the gate uses it up. A `--physical` film therefore sets the state's blend and
lanes on every decay-arm seat at the gate (`LEGAIA_DIAG_FILM_TINT`, read off the state by
`state_tint_blends`).

The same seat covers three related cases:

- **A flash that has ended.** A decay-arm seat with blend `0` is set too, because the replay can
  reach the gate inside a flash of its own.
- **A dimmed bystander** (`+0x21C == 1`, the field's fourth value `1`, `World::seat_battle_dim`).
  The replay's gate pass eases the lanes on its own step, where the state's RAM eased them on
  retail's.
- **A spell film**, which has no gate. The decay-arm seats are set at its cast begin, advanced
  from the state by `0x20` times the step of every pass between (`cast_tint_blends`). A recording
  that kept its RAM at the cast begin (`LEGAIA_RAM_AT=0`) is read there instead, because the rounds
  it plays first raise flashes that the state does not hold.

| State | State's blend | Without the seat | `exact`, with / without |
|---|---|---|---|
| `battle_taiku_terror_face_strike` | `0xD00` on all three party seats, `104` vsyncs of the film | party drawn under the fade from the first pass, one colour step dark over the whole `0x1F` band | `.9949` / `.9855` |
| `deene_lapis_strike` | | | `.9987` / `.9807` |
| `battle_nilboa_aluru_v2_strike` | Aluru at `+0x0C = 0`, node at `0x707070` / `0x3CC` (the distance fade at `+0x34 = 4652`) | replay's own blend of `0x8E0` still draining: Aluru one level bright on red texels for the first `35` passes | `.9989` / `.9801` |
| `nilboa_aluru_v2_aluru_cannon` | `0x180` on the dimmed lanes | two dimmed monsters drawn at `0x1C0` on the gate; their near-camera ghosts (`B + F/4`) vanish one pass after retail's | |
| `taiku_topaz_pre_hyper_heal` | `0x17C0` on the party, the recording `0x1700` at the begin | drained to `0`: party one colour step dark through `0x3D` and `0x3E` | |

<a id="a-gate-films-seed"></a>

### Turn keys at the gate

The Done band's re-pick (`FUN_801DABA4`, state `0x50`) takes the highest initiative key `+0x16C` left and draws a `rand()` word to break a tie. A monster's pick then draws about twenty-five more, and a party member's none, so the words every later effect reads depend on who is picked. The driver reads the seven keys off the state (`LEGAIA_DIAG_FILM_TURN_KEYS`). In `battle_tunnelc_party_vahn_2143_vs_139_m139` Gala and Xain are tied at `107`.

### The rest of the round

A film of several actions (`--actions`) goes on into turns whose inputs the replay's own fight did not produce. The driver reads them off the state (`LEGAIA_DIAG_FILM_TURNS`): the round counter `ctx[+0x28A]`, which the monster picker forks on, each seat's live AGL `+0x154`, which a monster's swings spend, the command of each party member still to act (`+0x1DE`, `+0x1DD`, `+0x1DF..+0x1EE`), and each member's AP `+0x170`. A member whose initiative key is spent keeps no command. A film that begins on a cast reads them off the RAM its recording kept at the cast begin, because the state was saved earlier in the round.

### Elements and stolen items at the gate

Two values a fight changes are not in a fresh one. Rogue's Element Change rewrites the element of his record copy (`0x801C9348[m] + 0x1D`), which sets the affinity of every hit on him: `96` percent for Noa in `battle_rugi_party_noa_1243_vs_168_m168`. A thief's loot sits in the stolen band at `0x801C8FE0`, and his death returns it with a caption that covers the bottom of the frame (`battle_geremi_party_gala_2143_vs_107_67_m107`). The driver reads both off the state (`LEGAIA_DIAG_FILM_MONSTERS`).

### The cue ring at the gate

A state can be saved between a sound cue's push and its drain. Retail then plays the cue on the film's first vsync, while the replay reached the gate on its own clock and has either played it already (`battle_map02_lip_kid_strike`, cue `0x0F`) or still holds one retail had drained (`battle_map03_scale_lizard_strike`, cue `0x13`). The driver reads the four ids `0x8007B6D8` and countdowns `0x8007C338` off the state (`LEGAIA_DIAG_FILM_CUE_RING`, `World::seat_sfx_ring`) and writes all four slots, the empty ones included.

### Seats the lead-in felled

The replay fights its own round before the gate and can bring a seat there at zero HP that the state holds alive. The gate stands it up on the state's HP and MP (`bar_seeds::revive_felled_seats`). A monster also leaves its defeat fade and comes back up from the floor the fade sank it under (`World::stand_felled_monster`), as the second monster of `battle_taiku_approach_m112_06` does.

A member can also be alive on the downed kneel: `battle_noaru_approach_m179_06040405` holds Gala at full HP on clip `8`. The clip seat puts him there whatever his HP.

## A state saved ahead of its cast

A state on the round prompt or in the fight's intro (`0x00`, `0x0A..0x0C`) stands on an action
state the engine's fresh fight passes too, so a seed landed on that state's first pass rolls
through the whole intro. `pre_cast_lead` reads the recording's step track instead. The rects land
on the pass that opens the cast (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`), rolled on by the vsyncs
the recording runs up to it (`LEGAIA_SEAT_VRAM_RECTS_LEAD`, with the shortest pass in
`LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP`). The colour bands of Cort's Mystic Shield are such a page: with
the rects landed this way the three films that hit the shielded Cort (Mushura, Swordie, Theeder)
match retail on every frame.

A recording that waits for its actor's turn (`--monster-pick`) opens on the end of the action
before it (`0x50`, `0x51`, `0x5A`). The engine's film reaches those states only after its own
cast, so a seed waiting for them would hold the page still through the whole cast.
`turn_wait_lead` lands it on the pass that opens the cast, as above. Its lead is counted on the
recording's vsyncs, because the step track starts at the turn the recording waited for. Thunder
Storm's scrolling page `(640, 0, 64, 255)` is one such page. Grade `capture`.

The turns played before the cast can also raise or cure an ailment. Each living seat's ailment bits
(`+0x16E`) come from the RAM image at the cast begin where the recording has one
(`bars_with_status`). In `tunnelb_approach_m024_07_death_m024` the Mush Mush curse Vahn, and a cursed
seat's idle advances at half rate (`FUN_80047430`, `andi 0x1000`).

Three more seats come from what the turns before the cast left:

- **A fallen member.** A party seat with HP `0` at the cast begin stands at `0` on the engine's side
  (`retail_cast_hp`).
- **A shield raised after the state.** Cort's Mystic Shield can go up between the state and the cast.
  `raised_shield_seat` reads the raise off the image and lands the shield and its texture page,
  rolled on by the passes since.
  A state that holds the shield up itself takes the page the same way when the recording has the
  image: the page does not roll on every vsync between the state and the cast.
- **The colour wash.** A cast clears neither the scroll `ctx[+0x32A]` nor the rest of the wash block,
  so the second cast of a fight that uses the wash starts on the scroll the first one left. The
  image's block lands with the puff accumulator (`LEGAIA_SEAT_CAST_WASH`).
- **What the thieves hold.** A monster that stole keeps the item in the band at `0x801C8FE0` and gives
  it back when it dies, under the caption "Recovered the stolen". The band lands at the same point
  (`LEGAIA_SEAT_STOLEN`).

The members' MP comes off the same image, the caster's aside (`LEGAIA_SEAT_PARTY_MP`). The recorder
tops up the live word `+0x150` and leaves the shown one `+0x174`: the battle readout keeps the state's
figure, and the one back in the field shows what the battle handed over.

A film that runs on to the field also takes the number of live fog sheets `_DAT_8007BCA8` from the
state (`LEGAIA_SEAT_RETURN_FOG_LIVE`). Only the field's render walk writes the word, and the first
pass back in the field compares it with the cap before it accepts a sheet.

A `--monster-hp` write lands as the recording opens. A monster it lowers keeps the state's HP until
that pass (`LEGAIA_SEAT_CAST_MONSTER_HP`), because a rule can read the drop: Cort's Mystic Shield
breaks, and sounds its cue, on the pass that finds his HP at half its maximum or under.

## Scroller seed of a gate film

A gate film (`--physical`) starts on the capture's gate. A state saved partway into its action
state reaches that gate many passes after the engine's first pass in the state, so the scroller
seed is held until the gate and applied there (`LEGAIA_SEAT_VRAM_RECTS_ON_OPENING`,
`World::land_vram_rect_seed_at_opening`). It is not taken back by any frame
(`LEGAIA_RC_SCROLL_LAG=0`), because the gate frame shows the moment the state was saved. A phase
sweep of the seeded page scores highest at that setting.

Example: Genocidal Cannon's state (`battle_noaru_songi_genocidal_cannon_mid_cast`) is saved `40`
vsyncs into `0x70`, and its sphere (node `0x80081F1C`, word `0xE9000000`, mode `0x300`) samples
the scroller `(512, 0, 128, 256)` (`dy 1`). Seeded on the engine's first pass in `0x70`, the page
rolls `23` rows before the gate and is `20` rows ahead of retail's through arm 3. The sphere's
packets themselves match: against the state's record-0 table (`ot-soft`, `848` `GT3`s on page
`0xA8`, CLUT `0x7A00`) the census of the engine's first frame gives every corner, `UV` and
depth-cued colour.

If a finished scroller's rect overlaps a live one, it is an older rect of the same page, and the
seed leaves it out. Written after the live rect, Genocidal Cannon's `(512, 0, 64, 255)` gives the
sphere's left half texels that are not taken back, three rows ahead of its right half. No other
state of the Seru and enemy sets holds an overlapping rect of this kind.
