# Battle stage and camera: case notes

Part of [battle stage and camera](../battle-stage-camera.md): measurements from individual films
and save states that support the rules on the topic pages. Scores such as `.93` measure agreement
with retail from 0 to 1, for the image, the cues the action fires or the frame step. The site's
[case-notes page](../../../site/_content/subsystems/battle-stage-camera-case-notes.html) describes
some of the same cases.

## Index

| Cases | Rule |
|---|---|
| [The completion frame](#the-completion-frame), [opening `rand()` streams](#opening-rand-streams) | [`rand()` order of the opening](camera-opening.md#rand-order-of-the-opening) |
| [Entry sweep captures](#entry-sweep-captures) | [battle-entry sweep](camera-framing.md#battle-entry-sweep) |
| [Shot held between actors](#shot-held-between-actors) | [choice of the frame's camera](camera-framing.md#choice-of-the-frames-camera) |
| [Zeto's Poisonous Bubbles](#zetos-poisonous-bubbles) | [yaw counter](camera-action-shots.md#yaw-counter) |
| [Case 7 pull-in](#case-7-pull-in), [heading kept for the camera](#heading-kept-for-the-camera), [case 7 yaw endpoint](#case-7-yaw-endpoint) | [post-strike shots](camera-action-shots.md#post-strike-shots) |
| [Done band after a strike](#done-band-after-a-strike), [falling arm](#falling-arm), [Water Column](#water-column), [Done band captures](#done-band-captures), [Caruban's Fire Breath](#carubans-fire-breath) | [Done band](camera-action-shots.md#done-band-0x500x52) |
| [Camera through a party member](#camera-through-a-party-member), [art-end jitter](#art-end-jitter), [cut sizes](#cut-sizes), [part turns](#part-turns), [smoothness over an art](#smoothness-over-an-art) | [smooth battle camera](camera-shake-smooth.md#smooth-battle-camera-enhancement) |
| [Floor position](#floor-position), [geometry below the floor](#geometry-below-the-floor) | [ground grid](background.md) |
| [Mist band](#mist-band-on-nilboas-stage) and [ice crystals](#ice-crystals-on-nilboas-stage) on `nilboa`'s stage | [backdrop shell](background-backdrop.md) |
| [Voice clip onset](#voice-clip-onset), [capture-band lines](#capture-band-lines), [summon voice clips](#summon-voice-clips), [poll share traces](#poll-share-traces), [span law on the film sets](#span-law-on-the-film-sets), [poll ratio on module lines](#poll-ratio-on-module-lines) | [frame step](frame-step.md) |

## Opening of a fight

### The completion frame

The attach and the intro's own work make up the cost of the transition's last frame. On the retail
interpreter (`crates/retail-exec`, resumed from `noaru_field_card_walk` on its walked pad), the
completion frame of the `noaru` random fight reads `224` hblanks: `126.9` in the completion arm,
`117.2` of them the copies of bundle `0x36F`'s `17964` header and score bytes, and the rest the
intro's own work, as its last whole frame reads `108`. PCSX-Redux reads `233` and `110`. Grade
`disassembly` + `capture`.

On the same interpreter (the walked `noaru` fight) a drawn record of the tile shatter costs
`2343..2350` PCSX-Redux cycles on every step-`1` frame (`1013` the build, `1336` the dispatch) and
a retired one `48`; every step-`1` intro frame less its records reads `53.7..54.9` hblanks.
Replayed off the seeder's stream word (`0xF811322C`), the kernel's walk draws `35` records at
clock `133`, the interpreter's count, and on retail's own clock sequence its last dozen frames'
counts match as well. Grade `disassembly` + `capture`.

The Queen Bee's completion frame reads `43` hblanks over its price (`437` against `394`), and most
of it is one interrupt. A PCSX-Redux profile (`autorun_field_frame_profile.lua` on `FUN_801CF5BC`,
`FUN_801D0D24`, `FUN_8001E54C` and `FUN_80026478`) puts `39.8` hblanks of that frame in the
exception handler, `37.3` of them in one vblank: the first after the attach, whose sequencer tick
plays the new score's opening events, where an ordinary vblank takes `12` and a shatter frame
under `263` takes none. The attach itself is `223.7` of its own work against `220` priced, and the
shatter `163` beside `9` for the frame around it. The step holds either way: `394` and `437` both
read `2`. Grade `capture`.

The spin-up's walk was profiled (`autorun_field_frame_profile.lua` through
`vozz_genesis_tree_songi`'s trigger, recordings in `captures/film-retail/_w76-s4c/`): it costs
`394..482` hblanks a frame and `413.5` on the completion frame, beside the attach's `179.7` and
about `157` for the rest of the frame driver's work, which is the `575` the engine prices the
spin-up's work at. The retail interpreter run on the seeder's own grid at that pace
(`intro_particles::the_spin_up_walk_prices_its_completion_frame`) reads the same rise and fall and
`431..433` on the completion frame over four seeds, about a third of the records expired: the walk
does not move with the fight's draws, so one constant prices it. Grade `disassembly` + `capture`.

### Opening `rand()` streams

- With the step and the three parts in, the Queen Bee's `--rand-callers` recording draws site for
  site from the species order (vsync `233`) through the round start (`545`) and its first round's
  picks to vsync `615` (`167` draws, `9` with the parts lowered), where a later, unrelated draw
  parts; the walk film's rand ratchet reads `8` of `10` (`4`).
- The `noaru` fight deals its five discards, the loader's five words and the round start's three
  initiative rolls to retail's sites, in retail's order.
- The Queen Bee's sound set is `4`: its ambush record, `town0c` `P1[21]`, runs `35 04 00 07` (op
  `0x35` sub-op `7`, the set's only script writer, `0x801E01DC..0x801E0208`) and then `50 00` and
  `3E FF 03`, and the intro's phase 2 reads the set after it. The library's in-battle
  `battle_town01_queen_bee_strike` holds `0` because it is another path to the same monsters: a
  `town01` region row the battle harvest forced (`autorun_battle_harvest.lua` `LEGAIA_WANT`), on
  which no record ran after the scene entry zeroed the set (`0x8003B4F8`). Grade `disassembly`.
- `vozz_genesis_tree_songi` draws site for site from the trigger through its round start: an
  op-`3E` entry stores mode `8` on the frame after its arm, as a walked roll does, since the arm
  only points the SYSTEM entity at the row and the entity SM's state-`1` arm stores the mode
  (`0x801DA724`), and the field walks its lists on that frame (the Genesis tree's ambient emitter
  draws its `84` words at vsync `1852..1854`). The engine takes that lead for an op-`3E` entry and
  runs the field's lists through it (`EncounterState::scripted_store_lead`,
  `World::battle_intro_owns_frame`). Grade `disassembly` + `capture`.

### Entry sweep captures

A walked encounter filmed a vsync at a time (`autorun_battle_intro_rand.lua`) reads the counter
`0x80`, `0x82`, `0x83`, `0x84`, the loader's pass, `0x85`, and from there `+3` a pass; both
PCSX-Redux openings stand on `0x97` at `TR (0, 2384, 5696)`, a whole number of steps past `0x85`
on a step of `2` and on a step of `3`. The passes ahead of the loader read `95..98` hblanks on
every filmed opening, and a full party's first fifteen after it `549..617`, so the pacer's ring
holds step `3` for about thirty passes.

Two captures of the sparring fight's entry pin it. `v0_1_battle_loading_tetsu` (counter `0x84`)
reads pitch `60`, `TR (0, 1472, 6912)` - four frames of drift from `(0, 1280, 7168)` - with an
empty step table. `s5_tetsu_battle` (`0xAF`) reads pitch `16`, `TR (0, 2010, 3552)` under a case-2
step table whose endpoints are `(0, 1536, 2867)`. After the sweep, `gaza2_card_battle_init` at
`+59` vsyncs past the park shows Gaza under its label.

## Shots and framings

### Shot held between actors

The Done band frames the seat that has just acted. Framed on the incoming seat instead, the Done
band's case 6 tweened onto that seat for three setup passes and the seed `0x0C` set out from
there: `battle_tunnelc_xain_bloody_horns_mid_cast` then reached Bloody Horns' walk-in turning down
from yaw `1012` through `0`, where retail's camera turns up onto the same endpoint (RAM at arm 0:
yaw `2850` rising at `68` a vsync). A retail film of an injected Bloody Horns shows the same hold:
through `0x5A`, `0x0A` and `0x0C`'s first vsyncs the table is the finished actor's (`yaw_end`
drifting `+4` a pass with the counter), and the next end appears with `0x28` (grade `capture`). A
film played on from `dohaty_nova_v2_pre_scythe_wind` (parked in `0x0A` behind a Spirit) reads the
same: `0x0A` and `0x0C` hold the Spirit member's endpoint (yaw `2309`, TR z `3276`), and the first
new one (yaw `2048`, TR z `4915`) is on screen with `0x28`.

### Zeto's Poisonous Bubbles

Zeto's Poisonous Bubbles opens its `0x29` turn at yaw `1205` with the endpoint
`0x800 + 2 - facing`, `0x800` away, and the tween builder adds the full turn only past `0x800`
(`build_camera_angle_tween`), so retail turns the positive way. The `2` is the `0x28` pass's drift
at step `2`: the garmel fight's frames cost about `355` hblanks there, under the full-party rows
of [the frame step](frame-step.md), and a pass at step `3` adds `4` and turns the camera the other
way.

### Case 7 pull-in

With the latch read live after the pass, a monster's two-shot let go of the pull-in a pass early
on every strike film that pulls in: TR z `3440` on `chitei2_kemaro_lv2_strike`'s first `0x20` pass
where retail holds `2948`, and Gi Delilas' `0x1E` release `3561` against `3066`.

### Heading kept for the camera

- `ropeway_party_gala_flying_knee_mid` reads `camera` `.985`, `image` `.952`; without the kept
  heading, `.981` and `.910`.
- The last swing of `battle_jou_party_noa_ark_open` cuts to a shot aimed at `z` `822`, where Noa
  stood, not `819`, where the drift left her.
- `battle_nilboa_lu_delilas_strike` arms yaw `564` on counter `564` over the walk's `2048` where
  the RAM holds `2080` (`camera` `1.000`, `.992` without the kept heading), with
  `battle_cave01_theeder_strike` and `battle_jou_slippery_forced_strike` (`1.000`, against `.998`
  / `.993`).

### Case 7 yaw endpoint

PCSX-Redux films of three party strikes read the endpoint formula exactly on every pass: Gala's
chain on the jou stage arms `2821` on counter `646` over a stored `129` while the pass stores
`157`, Vahn's on `3185` over `3857`, and the stored heading is the bearing from the attacker's
live pair onto the target's body pair on that pass. The largest re-face a pass is Gala's, on a
swing that knocks the target back.

### Done band after a strike

With the target's clip read after the tick, `battle_garmel_party_vahn_hyper_elbow_mid` stands at
`TR.y 832`, `TR.z 3809` on the Done arm's pass where retail's film holds `768` / `3440`
throughout. Over the arts films the Done band's camera reads retail's to the unit, and the films
read Sonic Javelin `.881` (`.832` with the clip read after the tick), Hyper Elbow `.852` (`.820`),
Lizard Tail `.909` (`.882`), Noa's chain `.886` (`.874`). Grade `capture`: the films' target clip
and camera rows, beside the same read order the cast driver's case `0xA` shows ([the clip
clock](camera-action-shots.md#the-cast-drivers-clip-clock)).

With the framing re-armed on the exit pass, on the Flying Knee that kills the Killer Bee, the
stand-off arm for the gone node pulled the pitch from `84` to `63` on the exit pass, where
retail's film holds `84` and moves on the Done arm's pass. Over the party-strike films the Done
band's first pair reads `.980` with the hold against `.668` without (Gala's Flying Knee), `.824`
against `.677` (Vahn's chain) and `.729` against `.713` (Noa's Lizard Tail).

`player_steal_skeleton_pre` (`0x1E`) reads case 7's tween targets; `player_steal_skeleton_banner`
(`0x20`, the skeleton on its knockdown at HP `0`) reads case 8's death re-frame at the ramp cap.

### Falling arm

A `--watch` on Thunder Punch's killed target (`battle_garmel_party_gala_thunder_punch_open`) reads
the death arm's `+0x21C = 2` at `0x8004B66C` inside the knockdown's natural-end commit, the first
sink (`+0x36 = 13`, `0x800504A8`) on the next pass. Where a film opens the ramp a pass early the
knockdown ended a pass early: Thunder Punch's replay kept a step-`4` frame where retail's dropped
to `3` (`into` 124), its knockdown cursor ran `8` ahead, and the clip ended a pass sooner. Slash
Kick's lead is one vsync of pass phase, left by two such step-`4` frames, and its ramp opens on
the pass after the killing hit as retail's does. Both are the frame step's cost, not the fade's
order.

### Water Column

`vozz_gizam_water_column` reads TR z increments `615`, `410`, `273` on gaps of `7373`, `4913`,
`3273`. The table's yaw endpoint is built on the pass's own counter (`2219` on the pass the
counter stands at `2699`).

### Done band captures

- `shiny_refactor_gimard_levelup` has a dead target in slot `3` at `0` HP, step-table endpoints
  case 6's; a patched-disc capture - the `shiny-seru` build also rewrites PROT 0898 - so it
  illustrates the disassembly's reading rather than grounding it.
- `zora_glare_petrify_post` (`ctx[7] == 0x51` after a monster's spell) reads pitch `0`,
  `TR (0, 1275, 4820)` - one tween step short of case 6's `(0, 0x500, prescale(0xC00) = 4915)` -
  with the focus on the caster's own seat and the yaw `ctx[+0x6DA] − actor[+0x46]`.

### Caruban's Fire Breath

A six-frame shot covers two thirds of its gap on a step-`4` pass. Caruban's Fire Breath on a full
party shows it: case `0xA` hands on to the group shot `0xB` on the first hit, on step `4`, and
retail's table reads yaw `26` and TR z `825` a vsync over gaps of `156` and `4950`, the camera
landing four passes later (`battle_rugi_caruban_2_fire_breath_mid_cast`'s film). Stepped as a
glide over `frames / step` passes, the step-`4` pass halved six frames to one step and cut
straight to the group shot.

## Smooth battle camera

### Camera through a party member

Confirming a spell that asks for a target turns the command shot half round in four battle frames,
and the line between the two shots crosses the seat beside the caster. Retail takes the same turn
and draws only its stored poses, none of them inside the body (filmed from
`gaza2_card_first_menu`: yaw `2288`, `2741`, `3194`, `3647`, `4096`).

### Art-end jitter

With the live state read, each part that hangs off a body stood still for a frame and jumped while
the body glided, and at the end of an art, where the last strike's reaction, the numerals, the
after-images and the return all move at once, that read as the meshes and the damage number
jittering.

- Shadow: off the live pose, a clip that re-centres its body on the node (a knocked-down monster
  standing up: the root steps one way and the centroid the other while the body stays put) threw
  the disc off the body by the whole step on the vsync the frame opened, and walked it back across
  the frame.
- Numeral: its height is the pose centroid's, so a hit reaction bobbed a numeral by up to `160`
  units in one vsync and held it there for the frame. Rounded to whole view units, a fast-moving
  body's numeral stepped `1`, `3`, `1` pixels where it glides at `2`.

### Cut sizes

Size alone does not tell a cut from a glide. The recordings carry the walker's increments and
endpoints beside the pose, so each step can be read against its own tween. Over the `26000` pose
changes of `233` recordings, `50` steps past the cut size are a tween's own (the increment times
the frame step) with the rest of the way still to go, `87` land on their endpoint and the rest are
stores no tween made. The first kind is the opening of a glide: the return from spell `0x82`'s wide
shot opens on TR steps of `3910` and `3908`, and Lightning Storm's attack shot on one of `2552`.
Under the size, four steps land at once and are cuts: Lightning Storm's turn of `460`, two of
`256` in spell `0x82` and a pull-in of `1349` in spell `0x83`. The engine's tweens sort its own
steps the same way on those films but for the first step of spell `0x82`'s return: state `0x37`
places the camera there with no tween, so it is drawn as a cut, on the frame the caster is shown
again. Grade `disassembly` (the walker and the builder) + `capture`.

Drawn on the line, the formation slid across the floor for a frame while the camera stepped on the
line between two focuses `800` units apart; landing the bodies alone drew the new ground under the
old camera, the attacker off the edge of the shot.

### Part turns

An art chain throws the body through a quarter turn between one clip's last frame and the next
clip's first (Vahn's root part turns about `1100` units from clip `15` to clip `14`), and spin
kicks turn a hand up to `1730` units a frame inside a clip. Stepped per Euler axis, every such
turn past `1024` landed the whole body while its root still stepped, so the drawn body was the new
pose at the old spot for a vsync, `130` units off the place either frame stood.

Read per axis, Vahn's flinch (clip `2`) crossed the snap on one part every keyframe: that part
drew its landing for a vsync while the body trailed a frame behind, a jerk of up to `67` degrees
in one vsync followed by a hold.

### Smoothness over an art

Measured over a Tactical Art (`engine-session`'s disc-gated `battle_art_walk_smooth_disc`: each
body's parts posed into world-space probe points every vsync, the jitter the mean length of their
per-vsync second difference while the body moves through states `0x14..0x28`, cuts and placements
left out), the stored poses read `26` to `40`; the drawn bodies read `8.5` to `12`, with the 95th
percentile at `35` to `50` against the stored `124` to `169`. On the 320x240 screen, through the
camera each vsync draws with, the stepped draw reads `7` to `10` pixels (95th percentile `24` to
`33`) and the drawn bodies `0.7` to `1.7` (`3` to `8`). What remains is the clips' own motion: a
strike's keyframes change speed from one frame to the next, and a frame the cost model stretches
past its step (a span of `5` to `9` vsyncs on a heavy frame) draws its step over more vsyncs. The
chain's clip boundaries are a property of the stored motion too: Vahn's body moves about `100`
units back across clip `15`'s end into clip `14` in the stored poses, and the draw spreads that
over the frame rather than removing it.

## Floor and backdrop

### Floor position

- The two load-window states hold the words `35` / `-63` and `0x1F80030C` reads `35, 0, 449`: one
  cell along Z. With the grid drawn unshifted, on `rim_elm_gimard_victory_load_window_late` the
  right half of the floor stood a row low.
- The Done band's camera eases its focus height to `0` from wherever a cast left it, and with the
  grid on the world plane instead of the focus height the near rows sampled other texels for that
  whole ease: `s90`'s level-up close-up read `.75` a pair until the focus reached `0`, and `1.000`
  with the grid at the focus height. The page places its grid draw at the shift
  (`play_battle_ground_shift_x` / `_y` / `_z`), so a shift re-sends no vertices.

### Geometry below the floor

PROT 0946's Call Wave rays show the difference. `zeto_call_wave_mid_cast` holds sixteen ray parts
(record `0x801F7970`, `+0x52 = 0x380`, so each is a screen-aligned billboard rolled by `+0x28`).
Retail's frame fans them all the way round Zeto over the floor, which a depth-tested grid cut to
the half pointing up.

Retail's grid hides nothing, so engine geometry a depth-tested floor would cover shows.
`rim_elm_gimard_seru_capture_before` showed this at the Gimard's feet: a bright patch was eight
live effect-pool dust puffs. The replay then reached the capture with the Gimard still on its
knockdown (the drive now waits for its get-up,
[retail-compare](../../tooling/retail-compare.md#divergence-shapes)). Retail's body is fourteen
keyframes into the get-up, and its pool holds no live child (master 0 spent, all eight records).
The capture harness seats an empty pool too
([retail-compare](../../tooling/retail-compare/battle-effects.md#the-effect-pools-billboards-are-stream-history)).

The other battle captures that score lower with the grid seated far are in the same position. The
geometry that now shows below the floor plane sits somewhere retail's does not:

- `battle_vahn_tri_somersault_super`: the arts after-image ghosts. Pushed past their body about
  the eye, they keep their screen footprint, and that footprint trails lower-left of retail's.
- `delilas_gi_spirit_artifact`: the two VDF-morphed Spirit aura cones, which stand on the floor at
  the body's position with their lower halves under it.

In both, a depth-tested floor hides a placement difference between the port and retail.

### Culls at the captures' framings

The grid culls are not the cause of `battle_vell_lippian_strike`'s `.001` drop when the capture
child's span rule was corrected: that is a ghosted near-lens prim of monster seat 4 (retail order
`1360`, a `POLY_FT4` on tpage `0x76`, ABR `3`), which the emulator draws and the port draws too, a
little brighter.

### Mist band on `nilboa`'s stage

`nivora_duel_pre_megaton_press` reads `1494`, `nivora_duel_pre_plasma_strike` `6867` (the draw
masks it to `0xFFF`). Drawn at the authored angle the arc sits on the far side of the ring, a
third the height and half missing; turned by the captured angle it lands on retail's packets.
`battle_korb2_aluru_cannon_mid_cast` holds `393` after two step-`4` passes where the rung reads
`3`; wound back by the rung its mist band stood at `391` and the still read `.9629`, at `389` it
reads `.9995`. `battle_korb2_warhalf_strike`'s older table links a band quad at bucket `776` and
the wall quad `0x7640` at `775`, so the wall paints over the band where its pixels stand behind
it.

### Ice crystals on `nilboa`'s stage

`nilboa`'s object 0 carries additive ice crystals (tpage `0x2C`, ABR `1`) on both sides of the
arena's seam behind the monster row. The mirrored copy's crystal draws its front and back faces,
two additive layers, and copy A's only the faces turned to the camera, so retail's two crystals
differ in brightness (`koru_strip_forced`: the copy-A crystal reads a mean of about
`58 / 66 / 100` against the mirrored one's `110 / 123 / 153`). Drawn without a cull, the copy-A
crystal comes out as bright as the mirrored one (`image` `.976` with the cull against `.945`
without).

## Frame step

### Voice clip onset

On a gate-replay of the town01 sparring fight every frame from an item use's or a Spirit's cue
reads the ring's clamp (`700`), with the frame spent on the CD interrupt path (the response
dispatcher `FUN_8005DAB0`) and through `CdSync`; the entry comes off at the clip's span, and the
step then runs down over the sixteen-pass ring. A frame's real span is its cost: `1063` hblanks on
the item's clip is a five-vsync pass under step `4`, `1411`..`1660` on the Spirit's six and seven.

A PCSX-Redux recording of Orb's Heal on a full party (`ropeway_orb_pre_heal`, `--sfx-callers`)
dispatches the clip `0x20C` on the last `0x3D` pass (from `0x801F3C20`), which costs `621`, and
the next pass reads the clamp; Amethyst's Heal on a lone Vahn
(`battle_nilboa_amethyst_heal_mid_cast`) costs `392` on the cue's pass, `507` on the next, then
the clamp.

Charged from the cue's pass, the two heal stills reached their gate a step-`4` pass early, at
accumulator `48`, with the camera's yaw `206` and `9` off; with no charge on the pass after it, a
full party's Spirit rounds ran a pass at step `3` where retail's run `4`, and five stills that
replay Spirit rounds reached their gates three ticks early.

### Capture-band lines

On the funnel's ramp the voiced band casts film lower: Call Wave `.545` against `.784`, Lapis Wave
`.869` against `.919`, Terio Punch `.837` against `.860`, Bull Charge `.956` against `.968`. Grade
`capture`. Retail runs Bloody Horns' arms 3 to 5 at seven vsyncs a step-`4` frame, and Bloody
Horns' arm-2 line `0x158` ends before retail's arm 6 and some `100` ticks into the port's ([the
settled
thread](../../reference/re-settled-threads/battle/casts-films-arts.md#xains-frame-at-bloody-horns-band-entry)).

### Summon voice clips

A `--sfx-callers` recording of Viguro on `party_basic_attack_vs_gobu_gobu` dispatches the clip
(`0x130`, from `0x801F6C28`) and then runs step-`1` frames at about `220` hblanks and step-`2`
arms at `370` to `440` while it plays. Palma's arms 4 and 5 read the same, and the arms the [arm
table](arm-step-table.md#what-the-arm-step-table-is) leaves to the ring read the ring's own step:
Palma's settle arm `0xC8` runs `2` and `1` where the clamp held the engine at `4`, which put its
three closing cues `22` to `39` ticks late, and the Done band of every summon whose clip outlived
its arms ran `4` where retail reads `2` or `3`.

### Poll share traces

The Flying Knee trace (`battle_ropeway_party_gala_flying_knee_mid`) spends `1.63` hblanks of each
poll from the exception vector to the dispatcher's exit and `.92` outside it, so its loaded frames
cost `2.75`..`2.87` times what runs outside the traced spans. That remainder (`681`..`931`
hblanks) is more than the same art's frames cost unloaded (`620`..`660` before the cue,
`707`..`821` after it), so part of each poll runs outside the span. Read over the unloaded cost,
the spans give `3.1`..`3.6` on that film, `3.1`..`3.9` on a full party's heals
(`ropeway_orb_pre_heal` runs its loaded frames at `9` vsyncs, `deene_garnet_pre_heal` at `8` and
`9`, `taiku_topaz_pre_hyper_heal` at `8`, over the table's `595`) and `3.0`..`4.5` on Amethyst's
on a lone Vahn (`5` and `6` over `345`); the player arts' loaded frames sit at `8` at the median,
and `3.1`, the low end the three share, reads them. The clip's read window runs past its span: the
heals' loaded frames end `10` to `17` vsyncs after the clip's `261`, Flying Knee's polls `18`
after its `90` (`3` of them the seek).

### Megaton Press under the span law

Retail's frames under a module's line run from no overrun (Death Game's `425`-vsync line, four
vsyncs a step-`4` frame, some `265` hblanks of work) to eight and more (Kiss of Death, Megaton
Press). A `--cd-trace` recording of Megaton Press (`nivora_duel_pre_megaton_press`) polls from the
line's cue to the end of arm 11, `75527` `GetlocL` / `GetStat` pairs at about `2050` every twenty
vsyncs, and runs its table arms 2 to 4 at `6` vsyncs a frame and 9 to 11 at `7` and `8`; the
census's work for those arms reads `6` and `7` to `8`. Run at their step instead, the port's arms
let the line, a span of vsyncs, outlive them, and it loads arms 13 to 17 on step `4` where
retail's run `2`.

Over the enemy films the step agreement reads `.904` against `.892` at the table's step (the
capture band `.926` against `.915`, the finalize `0x71` `.777` against `.630`, the Done band
`.885` against `.869`), the image mean `.9476` against `.9474`, and the cues hold; the arts,
strike and Seru sets read the same. Evil Seru Magic's whole cast runs retail's length (its
recording's `0x70` spans `4578` vsyncs), though its arms 23 and 24 run longer than retail's (`484`
and `530` vsyncs against `281` and `386`): their census counts the gather's effect parts high.

### Span law on the film sets

A `--watch` recording of Medusa's Glare (`battle_korb2_medusa_glare_mid_cast`) reads it set to `2`
at the clip's start (`0x8003D65C`) and cleared by the stop `FUN_8003EE00` (`sw zero` at
`0x8003EE2C`) `559` vsyncs on, `20` past the line's `539`; Kiss of Death's clears at `444`.

On, the films' wall clock comes to retail's and their game clock holds; the sets, one binary run
both ways:

| Set | Films | Off | On | Cues off | Cues on |
|---|---:|---:|---:|---:|---:|
| Player arts | 17 | `.8718` | `.8677` | `.9976` | `.9976` |
| Enemy casts | 103 | `.9152` | `.9122` | `.9832` | `.9650` |

Films that score lower with the law on, by cause:

- Replay lead-in. Medusa's Glare and Lip King's Kiss of Death lose their one cue with the cast's
  own frames all but unchanged (`6` and `10` overrun ticks off and on on Glare): the drive that
  seeds the film reaches the cast `119` and `63` ticks later on the longer frames before it, and
  the cue's roll is dealt again. A harness re-deal, not the law's frames. Kiss of Death's arm 4 is
  the line's own case besides: retail runs it `34` passes, `27` at step `4` and the last `7` at
  `3` once the line's read stops loading the frame, which the arm table carries on both clocks
  (`cast_module_frame_step::CAPTURE_ARM_READ_TAILS`).
- The polls' share over a cheap fight. Spoon's Hyper Heal (`-.024`) runs its loaded frames at `8`
  where retail's run `5` and `6`: its fight costs some `150` under the table ([hit frames of heavy fights](frame-cost-gpu.md#a-heavy-fights-hit-frames)), so the share over the table overshoots.
  Aluru's Cannon and Astral Wave read the same way.
- The item's floor on a line that does not load. Death Game's frames under its `425`-vsync line
  run their step on retail, where the floor runs every one to five vsyncs (`136` overrun ticks
  off, `347` on).
- An expensive first pass. Element Change (`-.148`) adds five overrun ticks at a step change and
  pairs a pass off, and Super Ironhead (`-.098`, cues intact at the share of `3.1`) runs its
  close-up accumulator a step out from the load's end on.

The law still needs the fight's offset in the loaded cost, a per-line load (Death Game none, Glare
five, Kiss of Death eight), and a film seed that does not re-deal on its lead-in.

### Poll ratio on module lines

Pricing a loaded frame off its own work gives each line its own load, which the action-state table
could not: Death Game's arms do `241..349` hblanks of work and their polled frames fit inside step
`4`, Kiss of Death's arm 4 does `665` and its polled frames span eight vsyncs, Glare's sit
between.

A `--cd-trace` recording of Death Game (`battle_jou_puera_v3_death_game_mid_cast`) holds arms
whose scene is the same polled and unpolled: the unpolled arms 4 to 8 cost `241`, the polled arms
2, 3 and 9 leave `264..284` beside `305..334` polls a frame (the exits about `0.08..0.16` hblanks a
poll), and they cost `3.13` to `3.43` times the unpolled `241`. On `3.2` Death Game's first passes
price `803` and run step `4` as retail's do, where `2.78` prices `717` (step `3`), and the film
reads `.965` against `.902` on `2.78`. Megaton Press goes the other way: the film
(`nivora_duel_pre_megaton_press__7A`) reads `.790` on `3.2` against `.943` on `2.78`, its arms'
census work `345` / `445` where retail's work between the interrupt spans is `136` / `650` (arms 5
and 9), so a ratio change moves its steps and the `rand()` picks behind them.

Megaton Press's arms are not mis-counted. A `--gpu-cost` recording of it holds each frame's GPU
table, and the census lands within `3%` of the table's polygons on every arm but two: arm 5's
table holds `694` where the census counts `369` (and arm 6's `335`, the census `332`), and arm
11's `1399` against `1541`. Arm 5's extra primitives are not the party seat its arms 5 and 6 hide
(`+0x21C = 0xFF` on seat 0 from arm 5's first frame on both sides) and cost the frame about `17`
hblanks over arm 6's. The `345` the recorder's `work` reads on arms 5 and 7 is the arm table's
measured base, not the census's. What the census cannot read is arm 15: it is unpolled and costs
`736` where its census work is `385`. It is not a `DrawSync` wait, though a console's GPU would
take some `690` hblanks over its `2331` polygons: RAM images of a PCSX-Redux recording through arm
15 hold `gp+0x3A8` (the CPU's finish) and `gp+0x3AC` (the entry, after `DrawSync(0)`) within `0`
to `2` hblanks of each other at `505` to `797`, so on that machine the stretch is CPU work the
census does not count. The polled arms 9 to 11 stretch past their census by the polls' share. Both
run on the arm table's step, so neither the GPU wait (`WorldToggles::battle_gpu_cost_step`) nor a
poll ratio moves the film's timing, only the line's wall-clock span: on the census ratio over the
leaves' work Megaton Press reads `.933` against `.943` and Plasma Strike, the same duel, `.906`
against `.923`, while Lapis Wave reads `.997` against `.987`, Zeto's Big Wave `.985` against
`.972` and Orb's Heal `.959` against `.948`. Grade `capture`.

The one rate shows in a `--cd-trace` recording of Megaton Press, which holds `102` `GetlocL` /
`GetStat` pairs a vsync on every polled arm, `306` in a three-vsync frame and `922` in a nine.
Paired by key ordinal, the census's work at `2.78` puts `.37` of the loaded arm-table frames on
retail's span and runs them `.82` vsyncs short on the mean; at the arts shouts' census ratio `3.2`
it puts `.54` on it. Priced that way the set still falls (image `.9715` against `.9730`, cues
`.9982` against `.9996`, plain step agreement `.941` against `.942`): Megaton Press's arms 13 to
15 come to retail's lengths and its arms 9 to 11 deal other picks (`.808` against `.954`), Death
Game's arm 1 overruns where retail's frames fit their step (`.896` against `.934`), Call Wave
`-.025`, Spore Gas `-.023`, against Lucifer's Cross Beam, Big Wave, Blazing Slash, Lapis Wave and
Ogre's Power Charge `+.010` to `+.015`. The per-arm medians of the ratio retail's spans need read
`2.9` to `4.0` (Water Crystals `6.4`, Mystic Circle's `0xB7` `6.9`), so what differs is the
census's work per arm, not the polls' share. The line keeps `2.78`. Grade `capture`.
