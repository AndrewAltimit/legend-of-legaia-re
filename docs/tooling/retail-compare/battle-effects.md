# Battle states: effect parts and billboards

Part of the [retail comparison corpus](../retail-compare.md): module parts seated every pass, turning effect banks, effect-pool billboards and the double buffer's phase.

## Parts a module seats on every pass

Some module arms seat a record on every pass they run, held or not
(`cast_module_camera::per_pass_spawn_records`: PROT 0962's rays, the
every-pass spawns of 0915, 0931 and 0934). How many of those parts are
live and how old each is follows the frame driver's cadence, and PROT
0962's arm 1 also rolls each ray `rand() % 0x1000` about Z. Neither is a
thing the replay reproduces: `cort_evolved_ultra_charge_mid_cast` holds 33
rays, `128` units of age apart (four vsyncs a pass, an overrun of its
step-`3` history), where the engine's step-`2` cadence holds 47 at `64`, every
one at another angle. The image child therefore takes the state's live parts
of those records (`RetailBattle::cast_parts`: `FUN_80021DF4` nodes, kill bit
`+0x10 & 8` clear, record `+0x48` one of them) as `LEGAIA_SEAT_CAST_PARTS`
and seats each over the replay's part of the same record on the capture
frame (`SummonScene::install_part_snapshot`): position, rotation banks, wait
`+0x54` and the `+0x9C..+0xCC` channel block. A record's surplus parts are
retired and a shortfall clones a live one; no record is invented. The frame reads `.809` seated, `.580` without.

That difference is retail's own history injected into the engine's frame, not
engine parity: the seat hands the engine retail's `rand()` rolls and pass
cadence for these parts, so the score then measures everything **except**
the per-pass spawn pattern - how many rays the engine keeps alive, how far
apart in age, at which angles. The engine's own pattern (47 rays, `64`
apart, its own stream's angles) is what the unseated `.580` scores, and it is a difference this channel does not see once seated; the
[cast-sequence oracle](../cast-sequence-oracle.md) without the seat is the
instrument for it.

PROT 0930's sparkles are the same kind of part: its stager seats a volley
of them on every op-`0x20` call its looping record `0x801F857C` makes, each
at a `rand()` spoke, and how many volleys are live is the side-band wait's
length. They are in the seat too (`per_pass_spawn_records`), which holds
`horn_summon_mid_cast` at `1.000`.

Each seeded word is taken back to the displayed frame
(`displayed_part_halfword`): the part tick integrates the render banks, the
position (velocity and heading speed) and, in render modes `2` / `6`, the
channel block at the rate `>> 3` a vsync, and drains the wait by `8`, so the
frame on screen holds each word less [the display lag](battle-casts.md#replayed-casts)'s
worth. Seated from the RAM, the sparkles stood a volley's drift further in
(`.967`), and `cort_evolved_ultra_charge_mid_cast`'s rays read `.822` against
`.886` taken back.

The part seeds are taken back over the two passes' **own** steps
(`pass_steps`), not twice the history's step. Ultra Charge's capture holds
sixteen clamped `0x2BC` entries: the largest entry names step `3`, but every
pass whose entry is the clamp ran step `4`
([a drive's frame is the one the display showed](../retail-compare.md#a-drives-frame-is-the-one-the-display-showed)), and its consecutive
rays stand four vsyncs apart. Taken back six vsyncs the rays read `.894`,
eight `.901`.

A capture saved after the flip with the current table still empty, the
fade linked under the other record (`fade_passes_back` `Some(1)`), takes the
parts back **one** pass, the RAM pass's own step (`cast_part_lag_vsyncs`):
the parts tick with the fade actor, and the newest table drew them at the
RAM's words. `horn_summon_mid_cast`'s newest table draws each sparkle at its
RAM depth-cue level (the middle volley's `0x100` as `0xEFEFEF`, the
youngest's `0xD00` as `0x2F2F2F`, `scripts/mednafen/ot-raster.py`). Taken
back two step-`3` passes each spark stood a pass further out on its
converging path and a pass dimmer in its fade-in, and the frame read `.988`;
one pass back it reads `1.000`.

A part under a depth-cue ramp (rate `+0x90`, `(+0x90 * 8) >> 6` a vsync) is
seeded with its level `+0x78` as well, taken back the same way. Horn's
sparkles open black (op `0x0C`, level `0x1000`) and fade in at `-0x100` a
vsync; a volley born inside the lag reads black on screen, where the seat's
shortfall clone of an older, lit part drew it at full brightness. A level on
the clamp its rate runs toward (`0` fading in, `0x1000` fading out) names no
age and stays the replay's: the post-VM clamp `0x80022BC0..0x80022C1C`
zeroes a level that wrapped below `0` and saturates one past `0x1000`.

The snapshot is otherwise kept to those records. A part seated once runs on
a clock the replay already aligns, and the RAM is one frame-pair ahead of the
displayed frame: seated raw from the RAM, Ultra Charge's camera-locked discs
(`0x801F87F4` / `0x801F884C` / `0x801F88A4`, `992` against the engine's `972`
on their growth channel) drew larger than retail's frame and took the score
down to `.736`. Taken back over the passes' steps they land on the frame on
screen (`.901` to `.918`), so they are in the seat
(`ULTRA_CHARGE_SHOT_DISCS`); the module's rings, seated the same way,
measured no better and stay the replay's.

So are Void Accessories' records (`VOID_RECORDS`), whose star turns `+0x84 = -256`
a step from arm 0: its roll is a clock of the passes since, and the replay's passes
do not fall on the capture's steps.

So are the parts a capture-cell stager seats with `rand()` rolls stored over
the seat (`ROLLED_STAGER_RECORDS`): Call Wave's rays (`0x801F7970`, wait,
lean rate `+0x84`, spread, length and roll each a draw), Final Crisis's
shards (`0x801F7E80`) and the Rogue strikes' rays (`0x801F9008`). Their lean rate rides the seed beside the usual
words. A volley the module has spent reads its length channel `+0xC8` at
`0` with the rate still set; taken back past zero it would draw backwards,
so a growing length channel that rewinds below zero is seated at `0` (it was
restarted inside the lag). `zeto_call_wave_mid_cast` holds two volleys of
eight; seeded, the whole fan lands on retail's rays, the lower half over the
floor that both retail and the port paint first
([battle-stage-camera](../../subsystems/battle-stage-camera.md#where-the-grid-sorts)).

A rotation bank `+0x24/+0x26/+0x28` is taken back pass by pass: the motion block
adds `(rate * delta) >> 6` a pass, `delta` the pass's step times the game-speed
byte `8` (`0x800228B8..0x800228F8`), so each pass floors on its own, and the
lag's passes are the history's newest whole ones (`rewound_passes`). The channel
block `+0xB4..+0xBA` / `+0xC8` steps the same way, `(rate * delta) >> 6` a pass
(`0x80021E90..0x80021F98`), and the position `+0x14` / `+0x18` by
`((trig * speed + (vel << 12)) * delta) >> 18`, so they are taken back on the
same passes; over the battle stills that moves five by under `.0004` (Lizard Tail
`.9615` to `.9618`, `rim_elm_gimard_victory` `.9084` to `.9083`). Taken back
at `rate >> 3` a vsync, Call Wave's rays at lean rates `68`, `-114` and `-21`
stood `4`, `6` and `2` units off the displayed roll two step-`4` passes back,
and a ray under a pixel wide breaks into other dashes on so small a turn:
`exact` read `.9916` (`600` pixels on three rays), `.9998` taken back per pass.
The Rogue strikes' rays (`0x801F9008`) turn the same way: Rogue Flame reads `.9907`
from `.9310`, Rogue Thunder `.8980` from `.8008`, Rogue Wind `.9438` from `.8661`,
and no other battle still moves.
The rolls fit that law: the displayed volley's eight rolls less their seat
rolls are two step-`3` and two step-`4` passes of each rate, exactly. The
rays' draws are the stager's own: in the state's RAM the two volleys are forty
consecutive BIOS `rand()` words each, five a ray in the order
`call_wave_stager_spawns` draws them (`0x801F774C..0x801F7840`), the younger
volley ending one draw behind the state's seed word, the older thirty-five
draws before it; the pool hands out descending addresses, so the first ray
seated sits highest. Grade `disassembly` + `capture`.

<a id="big-waves-waves"></a>
So are Big Wave's waves (`0x801F7BF8`, `CALL_WAVE_WAVE_RECORD`), one seated
every five frames by PROT 0946's arm 1: each closes its radii `+0xB4` /
`+0xB6` on the caster at `-16` a vsync and fades its level in at `-64`, so
radii and level are its age. A `--retail-parts` film of the cast from
`noaru_slippery_v2_pre_big_wave` passes through
`battle_noaru_slippery_v2_big_wave_mid_cast`'s instant (frames identical to
the state's screen), and its screen is two passes behind the RAM: the
youngest wave not yet seated, the oldest still at radii `256 / 384`, out
past the screen's corners. The replay's waves stood on its own passes and
drew rays into the top corners where retail's frame has none; seated off
the RAM a lag back the top `60` rows read mae `.13` (`.53`), `image` `.937`
to `.938`. What was left of that still, a cream body near the camera at
`x >= 256` in rows `112..140`, was the camera's walk back, not the body:
the dolly the cast walks moves the eye alone, and the walk back reads it
as the table it is ([a shot that moves the eye alone](battle-drive-capture.md#a-shot-that-moves-the-eye-alone)),
`.988`.

**A rate the program switched inside the lag.** A channel is taken back on
its current rate only while the lag stays inside the part's current wait
(`part_rate_history`). The program runs to a `WAIT_SET` (op `0x09`) and parks
its PC `+0x70` past it; the tick drains the wait `+0x54` by `8` a vsync, so
`(set - +0x54) / 8` is how many vsyncs the current rates have run. A longer
lag reaches into the previous wait, on the rates the ops before it set
(`0x1C` the length rate `+0xCA`, `0x0D` / `0x2B` / `0x37` the level rate
`+0x90`, `0x14` the radius and height rates). The vsync a wait runs out on
still integrates on the old rates, so a wait of `n` spans `n / 8 + 1`
vsyncs. The Rogue strikes' rays widen at `+96` for one wait of `248`, then
narrow at `-96` (the ray's width is its length channel: the default arm's
shape `1` fans its three pairs `C8 >> 3` apart). Four of the twenty in
`battle_rugi_rogue_rogue_thunder_mid_cast` stand on the switch pass at
`384`; taken back on `-96` they drew at `480`, two and a half times retail's
beam, where the frame on screen drew `288`. Taken back across the switch, the
three Rogue strikes read `0.871` to `0.976` (Thunder), `0.918` to `0.981`
(Flame) and `0.921` to `0.971` (Wind). A program the walk cannot follow (a
loop, a variable-size op, a PC not past a wait) keeps the single-rate
rewind.

A part spinning on its wait keeps its current rates. The extension VM's
spin-wait-until-flag idiom (`2F 13` / `2F 14` with a delta back onto the
`WAIT_SET` before the PC) stands the part on that wait every pass, so its PC
and its expired `+0x54` read the same however long it has spun, and the
segment before the wait may have ended any number of passes ago. `rugi`
`P2[72]`'s fly-in tube grows its radius `2` a vsync for `72` vsyncs, zeroes its
rates and spins on `2F 13 0B FFFA`: rewound into the growth it drew at radius
`128` where the RAM and retail's frame stand at `144`
(`rugi_p2_72_flyin_crossing` `.871` to `.976`).

A rotation bank loses its fraction once a pass. The part tick steps
`+0x24..+0x28` by `(rate * delta) >> 6` a pass (`level_block`,
`delta = 8 * step`), so a bank rate `+0x80..+0x84` that is not a multiple of
eight turns less than `rate / 8` a vsync, and the seat takes the bank back
pass by pass on the frame step (`ram_read::passes_delta`), not
`(rate >> 3) * lag`. The Rogue rays turn at `+0x84` between `-15` and `15`:
a ray at `6` turns `3` a step-`4` pass, where the per-vsync rewind held it
still, a pixel or two round at the screen's edge (Thunder `.889` to `.947`,
Flame `.931` to `.971`, Wind `.915` to `.948`).

The Rogue strikes' two glows are a clock too. Arm 0 seats the white glow
`0x801F9058` and the element's coloured one once (`ELEMENT_STRIKE_FLUSH_SPARES`),
and each opens its radius `+0xB6` at `+0xC2` a vsync on one long wait, so the
radius is `(set - +0x54) / 8` times the rate. The replay steps them on its
own step-`4` passes, which never stand on retail's wait:
`battle_rugi_rogue_rogue_thunder_mid_cast` holds the blue glow at wait `880`,
radius `290`, and the replay drew its frame from wait `952`, one vsync short
of the displayed frame, a step of blue dimmer across the whole disc. While a
PROT 0964 id (`0xAF..=0xB2`) is acting, the seat takes both glows off the RAM
a display lag back with the rays (Thunder `.801` to `.889`, Wind `.866` to
`.915`; Flame and Element Change unchanged).

## A turning effect part's banks are a clock

The exception is a part seated once that **turns**. The effect-script walk's
table arm (`FUN_801DEA50`) seats its prototypes from the resident battle
overlay (records below the slot-B image) with the caster's facing turned
half a circle, and a prototype with a rate in `+0x80..+0x84` turns by that
rate times the frame step every pass from its seat. Retail seats it on a
whole pass and its first part tick already turns it a whole step; the
replay's per-vsync seat turns it one vsync. The summon invoke clip's ray fan
(record `0x801F5A04`, `-56` a vsync about Y) shows it: with the flash
aligned to the capture's age, the replay's fan stood a vsync further round
than the displayed frame's (`freed_summon_mid_cast` `+0x26` `812` against
retail's `644` RAM, `868` displayed), every ray a few degrees off.

The image child takes those parts' rotation trio as the displayed frame held
it (`RetailBattle::action_fx_parts`: `FUN_80021DF4` nodes, kill bit clear,
record in the battle overlay below `0x801F69D8`, a non-zero bank rate) as
`LEGAIA_SEAT_ACTION_FX_PARTS`, and seats each over the replay's part of the
same record (`World::install_action_fx_part_snapshot`; a table-form part is
tagged with its record's address). Only the banks are seated: the part's
program words may have been rewritten inside the display lag (Swordie's fan
reloads its wait for the fade-out on the captured pass), so the wait, the
PC and the level ramp stay the replay's. Seated, `freed_summon_mid_cast` reads `.954` (`.906` without), `swordie_summon_mid_cast` `.992`
(`.939`) and `shiny_refactor_gimard_precast` (the same fan) `.928` (`.902`). The
fan's angles are this clock, not a `rand()` draw.

A halted part's fields stand a pass nearer the screen. The actor-list walk
`FUN_8002519C` ticks a node only while its halt bit `8` is clear
(`0x800251E8`); the first walk to find it set raises the mark `0x0200_0000`
instead of ticking it (`0x80025298..0x800252A8`), and the next tears the node
down. A marked node was halted inside its own tick a pass before the RAM's,
so its walk back is one pass shorter (`ram_read::node_lag`).
`meta_summon_mid_cast` and `mule_summon_mid_cast` hold the same fan in RAM,
halted at level `0x132C` nine vsyncs into the flash-in's ramp; Meta's is
unmarked and drew its rays at `0xCC8` on the screen, Mule's is marked and drew
`0xFFA`, black. Seated on the RAM's own pass, Mule's rays stood in the frame
(`image` `.986`; `1.000` on the marked node's lag).

At the end of the invoke clip the fan fades out under a depth-cue ramp
(`+0x90 = 0xCC8`, `0x199` a vsync toward its black far colour), and the level
`+0x78` is then a clock too: a fan off zero under the ramp is seated with it,
taken back the display lag (`fan_level_ramping`). A fan its program killed on
the RAM's pass (`+0x10 & 8`) is still seated while the displayed frame drew
it short of black (`fan_fading_through_lag`): the kill test at
`0x80022BB4..0x80022BB8` jumps past the post-VM clamp, so the level reads
past `0x1000`. `meta_summon_mid_cast`'s fan holds `0x132C`; its newest table
drew the rays black at `0xFFA` and the displayed frame at `0xCC8`, where the
replay's own fan stood at `0xFFA` and drew none (`image` `.998` to `1.000`;
`freed_summon_mid_cast`'s fan, mid-fade at `0x996`, `.988` to `.989`).

A growing default-arm node is the same clock on another block. A draw-kind-4
node on the default emitter (`+0x56 == 4`, `+0x9E & 0x6000 == 0`) in render
mode `2` or `6` grows its radii `+0xB4 / +0xB6`, heights `+0xB8 / +0xBA` and
length `+0xC8` off their rates every pass, so those words are seated with the
banks, taken back the display lag, whether or not the node turns
(`is_growing_default_arm`). Tail Fire's floor ring (record `0x801F5EB0`,
seated by `FUN_80050ED4` on the struck body's pair through
`World::spawn_battle_record_posed`, which tags its parts like the table arm)
holds radii `224 / 320` at rates `224 / 320` on `battle_gimard_tail_fire_a`;
the displayed frame drew it at half that, almost wholly behind Vahn's boots,
where the replay's ring, on its own clock, stood a white band around them.

The ring also stands where a stomp seated it, on a walk the replay runs on its
own clock, and its depth cue ramps with its age, so `0x801F5EB0` seats its
position `+0x14..+0x18` and its level `+0x78` taken back the lag
(`is_floor_ring`). `battle_jou_cort_181_strike`'s Cort walks three rings down
his approach. A third ring on its way out (`+0x10` bit 3) is not seated.

A walk's phase at its arrival decides its last stomp. Cort's walk is one
cycle of his 12-keyframe clip in retail, five stomps with the last (gate `13`,
read on the crossing's frame `12`) on the pass he arrives: the arrival's idle,
staged under `+0x1DC` bit 0, is cut in ahead of the natural-end test, so the
walk is not re-committed and the new cycle's gate `1` does not fire
([settled](../../reference/re-settled-threads/battle.md#a-walk-that-arrives-on-its-crossing-stomps-once)).
The replay starts its walk where the yaw counter places it, on its own step,
so seated on distance alone its cycle crossed a pass short of the arrival and
stomped gates `13` and `1` together. A capture past its arrival therefore
carries the walk's cursor on the arrival pass, read off the history rings
(`ram_read::arrival_walk_cursor`: Cort's `.., 176, 188`, then the idle at `0`,
so `200`), and the replay's walk is stood on the phase that crosses on its own
arrival pass (`CaptureApproach::arrival_walk`,
`World::seat_capture_arrival_phase`). Cort's replay then holds the capture's
two live rings.

A ring the replay stomped past the capture's count is still retired, as a
guard for walks no seat reaches: the snapshot seats the capture's rings over
the replay's first and marks the rest finished
(`World::install_action_fx_part_snapshot`), only for a capture that holds a
ring at all.

A ring the replay never stomped is seated outright. The seed carries the ring's
scale `+0x72` beside its ground point, and the snapshot seats each ring past the
replay's own count through `World::spawn_battle_record_posed`, runs the seater's
program on it and then pokes the seed's words over it. That is the walk-in a
replay skips: PROT 0962's charge bodies walk Koru in on his run clip, whose
effect script stomps code `0x83` at frames `1`, `5`, `9` and `13`, and a `0x70`
capture stands him on the walked ground, so the replay's walk takes no steps.
The three `koru_*_mid_cast` states hold three of those rings under him, the
flat gold ellipse of nested bands (radii `224`, `448`, `672`, scale `3072`); the
replay drew none of them, and seated they read `image` `.974` to `.997` each.
The engine's own walk stomps the same rings (a cast-sequence film of
`koru_pre_gigaton_press` shows them from arm 2 on), so the gap was the seat's,
not the game's.

The HP-restore cue's pillars are seated outright the same way. `FUN_801E22C8`
seats prototypes `12` / `13` of `0x801F6324` (records `0x801F598C` /
`0x801F59C8`) on each healed seat: a counter-turning pair on library mesh `3`,
whose program (`asset move-disasm file`) turns it `+-1872` about Y, sets the
colour word and two morph lanes, ramps the level to `0` (`+0x90 = -2048`) and
waits `472` before fading out. The pair spawns on the cue actor's rotation blob
`+0x44..+0x4A` with `+0x46 += 0x800` (`0x801E2338..0x801E236C`, `FUN_80050ED4`'s
`a1 = sp+0x18` at `0x801E245C`): a `--retail-parts` film of Garnet's Heal
(`deene_garnet_pre_heal`) reads `+0x26` `4292` / `2420` on `0x40`'s first pass, the
target's facing `1308` turned half a circle and one turn step either way, with `+0x24` /
`+0x28` at `0`. The port spawned the pair at yaw `0`, and every ray stood off retail's
while the round ring hid it; on the cue actor's turned facing (`BattleHostImpl::spawn_cue`)
the heal films read `.999` (Garnet's Heal), `.997` (Topaz's Hyper Heal) and `.998` (Orb's
Heal) on `--retail-steps`, from `.978`, `.972` and `.986`. A capture at the prompt after a heal holds them
on that wait while the replay, which opens on the prompt, spawns none, so the
seed carries them whole: position, banks, wait and channel block, with the
program counter `+0x70`, scale, colour word `+0x74`, level, turn and ramp rates
and counters (`HEAL_CUE_RECORDS`, `HEAL_CUE_PROGRAM_OFFSETS`). The snapshot seats
each past the replay's count through `World::spawn_battle_record_posed` and pokes
the words over it. `battle_menu_rugi_barra_retail` holds four (`pc 25`, wait
`192`) on Vahn and Gala; seated, the engine frame shows them where the HUD's
`1595` is still rolling to `1614`. The ring's width is the first morph lane
`+0xA0`, which grows its up rate `+0xB8` (`91`) a vsync through the whole wait:
a `--retail-parts` film of the cue (`battle_rugi_barra_strike` played on to the
round-end regen) steps it `0x111` a step-`3` pass, so the RAM's `0xC71` stands
two passes ahead of the rings on screen. Seated at the RAM's lane the rings drew
wide (`image` `.954`); the lane now goes in taken back the display lag
(`HEAL_CUE_LANE` through `displayed_morph_halfword`), the rings stand at retail's
width and the still reads `.978`
([settled](../../reference/re-settled-threads/rendering-camera.md)).

A battle-burst child is the other case, and its words **are** draws. The
move VM's op `0x17` (`FUN_801F30C4`) seats twelve children on one of two
records (`0x801F5DA4` wide, `0x801F5D0C` narrow), each with a heading, a
spread `+0x3E` and a tail `+0x98` rolled off `rand()`
([battle-action-helpers](../../subsystems/battle-action-helpers.md#fun_801f30c4---the-move-vms-battle-escape-op-0x17)).
Every such child is seeded whole, turning or not: position, banks, wait, the
channel block, and the spread, scale `+0x72`, heading `+0x96` and tail,
taken back the display lag like the rest (`is_burst_child`). The engine's
children carry their record as their tag for it. `battle_melee_hit_spark`'s
Somersault holds twelve narrow-arm rays; seeded, they move only a few pixels,
since the displayed frame catches them a vsync after their seat.

## The effect pool's billboards are stream history

The 2D effect pool (`_DAT_8007BD30`, [effect-vm](../../subsystems/effect-vm.md))
draws its children where `rand()` put them: a master with the randomized-legs
flag scatters its records, every child rolls its UV mirror bits, and the
burning-body emitter at the tail of `FUN_8004998C` picks a random pose object
and jitters it before it spawns a fire master
([battle-action-helpers](../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)).
No replay re-deals that, so the image child stands the state's own children
in its pool on the capture frame (`RetailBattle::effect_children`,
`LEGAIA_SEAT_EFFECT_CHILDREN`, `World::install_effect_child_snapshot`). Each
child's batch is its anim cursor `+0x1C` less `2 + 6 * frame_cursor`, looked
up in the pack0 pointer table at the pool head's `+0x08`.

The children are the displayed frame's, taken back one walker sweep at a time
(`rewind_effect_child`; the walker sweeps once a vsync): a child whose wait
still holds its frame's whole delay entered that frame on the sweep and steps
back onto the previous one at wait `0`, any other gains `8`, each takes back
one motion step, and a child on its first frame within `8` of its first delay
was seeded inside the window and is dropped. The masters stay the replay's; a
frame draws only children (`effect_children.rs`).

**How far back is the double buffer's phase.** Retail keeps two records at
`0x8007BF30` (`0x74` bytes each, `FUN_8001DAF8`): a display environment, a
draw environment and the ordering table at `+0x70`. The frame-end flip
(`0x800171E4..0x80017288` in `FUN_80016E4C`) puts the current record
(`gp+0x434`), flips the index and hands the GPU the table just built; the
screen shows the buffer the GPU drew the pass before. A state saved while the
CPU still builds its pass has that pass's table under the current record, and
the screen is two passes back. A state saved after the flip has the newest
table under the other record, and the screen is the pass just before it. The
newest table is the one that draws the live children on their current frames
rather than on the frames they drew a pass before. The lag is the displayed
passes' own steps (`pass_steps`), not `display_lag_vsyncs`, whose
`frame_step` reads the clamped history entry `0x2BC` as step `3` on a battle
state where the frame driver stepped `4`.

`gimard_burning_attack` is an after-flip state with a clamped history. A
PCSX-Redux film of the same cast from `gimard_summon_visible`
(`autorun_effect_pool_film.lua`, `effect_pool_film_match.py`) reproduces the
capture's pool exactly at vsync `325` and its displayed frame to an MAE of
`0.2` at `329`. The walker runs four sweeps a pass, and the frame on screen
drew the previous pass's ten children, not those of the pass two back that
six sweeps of rewind had approximated. Seated at the film's own pools, the
previous pass scores `.873`, the RAM's `.805`, two passes back `.806`; the reader lands the previous pass (`.872`, against `.838` on the rewound pass). Two of that pass's
children (slots 8 and 9) retire before the RAM's pass. An after-flip state's
older table is already cleared for the next pass, so no table says when a dead
slot retired; the batch's spawn clock does (`cadence_retired_children`). The
walker's child tick run forward from the seed sweep (frame 0, one decrement
into its first hold) dates every live puff: `19, 15, 11, 7, 3` sweeps, a pair
each, one four-sweep pass apart. The dead pair is the next pass older, `23`,
retired by the RAM's pass and on frame 6 four sweeps back, the far end of the
cloud: seated, `image` `.958` to `.989`. The rule wants evenly stepped live
ages (three at least), no more dead slots on the batch than the oldest live
group, a dead age that has retired, and children that do not move. What
remains on the frame is the creature and camera, which the image gate still
places two passes back - correctly, since its logic words are a pass
further on ([below](#the-double-buffers-phase-is-a-draw-tick-phase)).

A child the walker retired inside the window is the other edge, and it is
still on screen. Retirement zeroes only the slot's frame count: the mirror,
the position and the batch survive, the anim cursor run past the batch end by
the retirement overrun (the frame loop keeps striding while the delay byte it
lands on is zero). The slot does not say when it retired; the older ordering
table does, while it still holds its pass. A dead slot whose frame `k` quad
(atlas rect, CLUT, page, brightness, mirror order) that table holds beyond
what the live children account for there is taken as on frame `k` that pass,
at the longest wait that still retires it within the newest pass, then taken
back to the displayed pass (`retired_children`). `battle_gimard_tail_fire_a`'s
slot 6, a flame puff the older table draws at `x 148..238` with brightness
`18` and the newer one not at all, is the faint haze left of the flame on the
displayed frame (image `.941` to `.962`).

Every billboard the image child draws lands where retail's packet does:
`LEGAIA_DIAG_FX_ALL` prints each quad's screen bounds, and on
`battle_gimard_tail_fire_a` the near puff spans `x 138..241, y 101..203`
against the older table's `138..240, 101..203`.

A readable pool with no live child is seated too, as an empty set
(`RetailBattle::effect_children` is `None` only when the state holds no
pool). A replay that reaches the capture behind retail's clock still carries
children retail's walker has retired. In `rim_elm_gimard_seru_capture_before`
the replayed Gimard is still on its approach clip. That clip's eight dust
puffs drew a glow at its feet, while retail's pool held only the spent master.

The fire clouds are the largest single term on the enemy-attack states: with them
`battle_gimard_tail_fire_a` reads `.925` (`.822` without), `_b` `.897` (`.807`),
`gimard_burning_attack` `.817` (`.786`) and `rim_elm_gimard_victory` `.891` (`.888`).

## The double buffer's phase is a draw-tick phase

The phase reader lives in one place, `retail_compare_battle::display_lag`
(`display_phase`): the newest ordering table, from the effect pool's live
children or from the battle floor under the live camera, set against the
record the frame-end flip has moved to. Only the effect children read it,
because only state the draw tick writes is one pass behind the screen on an
after-flip capture. The render dispatcher runs the tick pass (the actors'
anim ticks, the camera walker, the module ticks, the HUD glides) before the
draw tick, and an after-flip state is saved inside the next pass's draw:
`gimard_burning_attack`'s current table holds 242 packets of the next pass
while its pool still holds the pass the screen follows. So the logic words of
such a capture already belong to the next pass, and they stand two passes
past the displayed frame, as on a capture saved mid-pass.

Routing every consumer through the phase measured that way: over 86 retail
battle states and six field states it moved six images, one up
(`cort_evolved_ultra_charge_mid_cast` `.988` to `.990`) and five down -
`gimard_burning_attack` `.872` to `.712` (its module walk yaw taken back one
pass instead of two), `battle_vahn_tri_somersault_super` `.948` to `.912`,
`cort_evolved_final_crisis_mid_cast` `.997` to `.970`,
`cort_mystic_circle_mid_cast` `.991` to `.970`, `s5_tetsu_battle` `.996` to
`.995`. The last but one moved on the step alone: reading a clamped history
entry as a step-`4` pass for every consumer (the frame driver's own rule for
that pass) lengthened a lag the consumers were measured on at the
history-max step `3`. The routing is reverted; the two-pass law and
`frame_step` stand for every logic consumer.

**The screen fades read their own table.** The fade actor links its
`POLY_F4` (`0x2B`, OT bucket `1`) into the table of the pass it steps for, so
the table holding that quad places the fade whatever the logic words did
(`fade_passes_back`). `palma_summon_mid_cast` and `horn_summon_mid_cast` are
saved with the current table still empty and the other one carrying the
flash-out at the RAM actor's own value (`199`, `197`); their screens are one
5-bit step brighter than that table's raster (`scripts/mednafen/ot-raster.py`),
one pass of a fade draining `2.125` a vsync, where the two-pass law stood the
replay's flash a pass too young. Gating those frames a pass later on the
fade moved their sparks off retail's (`horn` `image` `.985` to `.979`), so
the gate keeps the law and the image child steps only the fades on, by
`display_lag - display_fade_lag` vsyncs, after the gate's own flash
alignment (`LEGAIA_SEAT_FADE_LEAD`, `World::lead_screen_fades`).
