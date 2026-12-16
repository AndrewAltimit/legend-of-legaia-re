# Cast modules: the port's presentation calls

Part of [cast modules](../cast-module.md): the presentation calls the port makes for each module.

<a id="presentation-calls"></a>

Besides its spawn records, a module draws mostly through the shared helpers below: screen fades, backdrop washes, texture copies and HUD elements. Every arm passes them literals computed a few instructions before the call, so the port reads the calls off the image as data and fires them on the arm's timing. A module runs as a chain of numbered **arms**, and a **pass** is one call of the module, covering a frame step of one to four vsyncs.

## Helpers

| Helper | Arm's argument | Modules |
|---|---|---|
| `FUN_80024E80` screen fade | a 13-halfword template written into `0x801C9070`, id in `a1` | 52 |
| `FUN_8004695C` armed wash | a 24-bit colour, armed for one frame (`gp+0x9D0`) | 9 |
| `FUN_80058490` `MoveImage` | the effect-CLUT copy `(0xD0, 0x1DC)` -> `(0xE0, 0x1DC)`, 16x1, rect at `*(0x1F8003A0)` | 7 |
| PROT 0898 `FUN_801F2410` colour wash | stores into `ctx[+0x27A..+0x286]`, `ctx[+0x32A]`, `ctx[+0x32C]` | 14 |
| `FUN_801E1D98` streak ribbon | a stack trio anchor and a trail id | 6 |
| stage byte `ctx[+0x278]` (no call: a `sb` the battle frame's ambient pass `FUN_80050120` reads) | a literal | 45 |
| PROT 0898 `FUN_801D8DE8` HUD element spawn | the element and mode; for the message bar `0x5B`, the line pointer stored into `0x800774AC` | 16 |

## Decoder

`legaia_overlay_images::cast_presentation::decode` recovers the calls as data. Each tick body opens on a switch over `ctx[+0x279]` - a jump table bounded by
`sltiu` or a `beq` / `slti` chain - and the decoder walks the switch with the
phase's value set to each arm's entry, walks each arm's control flow (not into
the other arms) to the helper sites it reaches, and folds each call's
arguments with a straight-line constant tracker seeded from the prologue's
stack stores (the fade kind is often the busy word `sp+0x38 = 1`). A site in a
routine an arm calls inherits the call's arm. Where a site sits in its arm is
read off the same control flow: on the path that writes the phase (`Pass`),
on the paths that return without writing it (`Hold`), or both (`Every`).

The decode reproduces the three hand ports: Vera's arm 2 and arm 4
fades, Evil Seru Magic's arm 2 / 4 / 10 / 26 / 27 fades (all three of arm
26's), and Gimard's arm 8 CLUT copy
(`crates/overlay-images/tests/cast_presentation_real.rs`). Of the band's 258
`FUN_80024E80` sites, 241 sit on a phase arm and 239 of those resolve whole.

A HUD element site also carries the phase the straight-line code after the
call stores (`PhaseExit`), since an arm with two ways out raises its bar on one of them only: Call Wave's arm 0 raises the message bar and bumps the phase to `1`,
Big Wave leaves the same arm for `4` without it. The engine raises the bar
(`World::raise_module_message_bar`) on the pass whose phase change matches,
for a line the image holds, and leaves PROT 0940, 0941 and 0954 to their hand
ports ([battle-hud.md](../battle-hud/banners.md#the-bottom-message-bar-record-0x5b)).

## Firing order

`World::fire_cast_presentation` fires the calls after `World::run_cast_module_code`
has run the tick, keyed by `(module, tick body, phase)`. A call that leaves
something behind (a fade actor, a VRAM copy, a parameter store) fires once:
on the passing tick for a `Pass` site, on the arm's first tick otherwise. A
per-frame call (the armed wash, an alpha ramp) fires on every tick its timing
covers. A ramp's bound is the literal the arm stores behind its bound test
(`if (alpha > 0x80) alpha = 0x80`). The alpha ramps add the frame step
`*(0x1F800393)` (Kemaro's `scalar * step >> 3`), which the decoder folds at one
vsync, an engine tick's share; a ramp on an arm's way out runs on the one tick
that passes and stands for retail's whole pass, so it adds the battle frame step. Big Wave enters arm 6 on `alpha += step` (`0x801F70EC..0x801F7100`): folded at one, its wash would run three short of retail's at step `4` for the rest of the ramp (`battle_noaru_slippery_v2_big_wave_mid_cast` holds `28`, a multiple of the step; the displayed frame would read `17` for retail's `20`).
The dispatchers' tail draws the wash on that same pass and steps its scroll by
`step * rate` (`0x801F2444..0x801F24DC`), so a wash armed by such a pass takes
the whole step's scroll on its arming tick too
(`CastFxState::finish_cast_wash_tick`): folded at one, Big Wave's bands would run `(4 - 1) * 2` lines under retail's for the rest of the cast (the state holds
scroll `8`, seven passes of `8` wrapped into the `0x18`-line band). PROT 0905, 0954 and 0966 keep their
hand-ported fades and PROT 0903 its director's CLUT copy, so nothing is
spawned twice.

<a id="a-word-an-arm-does-not-store-is-the-last-writers"></a>

### Shared fade template

A template word that an arm does not store keeps the value of the last writer, because every battle fade writes its template into the one block at `0x801C9070` and nothing clears it. PROT
0914 (Gola Gola)'s arm 13 kills arm 11's held fade and spawns a red and a white
flash (`0x801F7670..0x801F76D4`) that store end red and green `1` and no end
blue, so both end on the `64` arm 11 left there: the white flash fades through
red to a dark purple. The engine keeps the block
(`CastFxState::fade_block`, written by the action SM's flash templates and every
presentation fade) and fills a word the decoder found no store for from it. Arm 14 then opens on the flash (`.884` on the `party_basic_attack_vs_gobu_gobu` film, against `.588` with the two fades unresolved).

<a id="held-fades-and-their-kills"></a>

## Held fades and kills

A fade whose hold word is `-1` stays on its
end colour until something kills it, and a module kills its own: it parks the
actor pointer `FUN_80024E80` returned (`sw v0, 0x102C(ctx)`, or a word of its
image) and a later arm sets the done bit on it (`lw; lw +0x10; ori 0x8; sw`).
The decoder tracks both through the same constant pass (`FadeStore`,
`ActorKill`), so PROT 0906's arm 12 parks its held `(0xA0, 0xA0, 0xE0)` fade
and arm 13 kills it before spawning the fade back out. A held fade the module
never kills is dropped once no cast module is resident, so a band that ends on
one does not leave its tint over the rest of the battle.

The same slots hold parts. A `sw v0` after a `FUN_80021B04` /
`FUN_80050ED4` call parks the part it seated (`PartStore`, the spawn record
read off `a2`), and a kill of that slot halts the engine's parts of that
record. A kill inside a counted loop over a handle array (`sltiu` on a
counter, `bne` back to the loop head, the slot pointer stepped in the delay
slot) reaches every slot the loop walks: PROT 0923's arm 11 halts twelve
slots from `0x801FA478` and eight from `0x801FA4B4`, among them the blue and
yellow held fades its arm 10 parked at `0x801FA4C8` / `0x801FA4CC`. Read as one slot, those two fades would stay up as a white screen from arm 12 to the end of the turn.

### Arms reached through a chain of tests

The decoder
first marks an arm where its walk of the switch narrows to one value, which
on a `beq` chain can be the chain's last test rather than the arm's code
(PROT 0929 narrows to `0x11` on `beq v1,v0,0x801F8488` at `0x801F6B88`).
Each site's straight-line run starts from that mark, so it crosses the
other arms' code first; a site the run leaves unresolved is decoded again
from the arm's own first instruction (`PhaseDispatch::exact_arms`). Mule's
arm 17 kill of `ctx[+0x102C]` - the held white its arm 15 parks - reads
the context register arm 16's loop zeroes, so only the second run finds it.

### Pool flushes

A pool flush ends held fades as well as parts. `FUN_80050E74` walks all `0x80` words of
the part pool at `0x801C90F0`, sets the done bit on every actor it finds and
zeroes the word (`0x80050E80..0x80050EC8`). The pool wrapper `FUN_80050ED4`
only fills the first `0x60`, but modules park actors of their own in the top
words, and a module that parks a held fade at `0x801C92EC` ends it with its
next flush, not with a kill of the slot. PROT 0930 (Horn) does it three
times: arm 3 parks a held white (delay `0x100`, ramp `0x80`) that lands as arm
4's countdown runs out, and arm 4's pass flushes (`0x801F6EE8`) before it
spawns its own `0x20`-frame fade back out; arm 9 parks another and arm 10's
pass flushes it; arm 10 parks two more (`0x801C92E8`, `0x801C92EC`) and the
last arm's pass flushes them (`0x801F7CBC`) under its `0x40`-frame fade-out.
The decoder places each flush (`PoolFlush`) and each pool-wrapper spawn
(`PoolSpawn`, the record off `a2`). On a flush the hook drops the fades
parked in the pool's words and halts the engine's parts of every record the
image seats through the wrapper, with whatever burst an effect script has running; a
part seated straight through `FUN_80021B04` is in no pool word and lives on. The decoder
sorts the records by walking from each `a2` load to the first seat call behind it
(`CastPresentation::pooled` / `direct`). Without the flushes Horn's cast would be a white screen from arm 4 to the end of the Done band.

A module the engine stages whole (`World::spawn_cast_module_fx`, and the
stager-only records of `World::spawn_cast_module_stager_records`) stands in for seats
its stager makes through `FUN_80050ED4`, so those parts carry their record's address
too (`SummonScene::spawn_parts_tagged`), and the flush reaches them. PROT 0956's
Paralyzing Wave flushes at the end of arm 1 (`jal 0x80050E74` at `0x801F6D0C`): a
retail recording holds every live part halted (`+0x10 |= 0x8`) on that pass, its
rings' radius word `+0xB6` stopped at `255`, `510` and `765`. Untagged parts would keep growing one unit a tick and white out the screen through the Done band.

A whole-set placement still seats every record at once, ahead of the arm that spawns it, so a flush could also halt a record its own arm has yet to seat. Paralyzing Wave's arm-1 pass both flushes and seats, so its director seats its records per arm (`paralyzing_wave_camera`).

The last arm has no phase write, so its
sites read as `Every`, and the decoder marks the flush behind its countdown
gate (`0x801F7CAC`) conditional, which keeps it on the pass that ends the
module ([sites on an arm's way out](#sites-on-an-arms-way-out)).

<a id="only-where-the-port-paces-the-arm"></a>

## Arms the port does not pace

A call is timed by its arm, so the hook fires only on arms whose length the port reproduces. Some tick ports walk their arms one per tick where retail holds each on a countdown or a poll. PROT 0913's body, for example, runs its 21 arms in 21 ticks, while `nova_summon_mid_cast` holds retail's arm 2 through the band's whole flash-out. Firing every call there would stack seconds of ramps into a few frames.

The decoder marks the arms that **can hold**: a phase write on one path and a return without one on another, walked from the arm's own code. (From a chain's last `beq` the walk would also take the switch's default exit, which no pass of that phase value reaches, and Glare's arm 0 would read as able to hold and lose its two fades.) On such an arm the hook fires only once the engine has held it a tick: its `Every` / `Hold` calls on the first
holding tick, its `Pass` calls on the pass after a hold. An arm the engine
passes on its first tick is counted (`ModulePresentation::unpaced_arms`) and
fires nothing. An arm that cannot hold fires as it runs. PROT 0910..0913 are
exempt: their bodies hold every arm retail holds, so an arm they pass at once
is a stream or CD poll the resident stream answers, and its calls fire. So is
every module's CD poll arm (`module_drive_arms`): the engine paces that wait on
its drive model, and a poll the model answers at once is one retail's drive
answered inside the arm's own pass. PROT 0904's arm 3 raises its blue rise there, behind the stream poll.

### Register aliases and delay slots

An arm's walk opens with the register the switch loaded the phase byte into
holding that arm's phase, which is what Barra's arm 3 stores as the stage
byte (`sb s1,0x278(a1)` at `0x801F6E90`: `3`). Two decode details matter for these modules. PROT 0911 spills
`ctx + 0x279` to `0x3C(sp)` and its advance tail bumps the phase through the
reloaded pointer (`lw t6,0x3C(sp)` / `sb v0,0(t6)`), so a register reloaded
from a spilled alias's slot is an alias too. And a site in a `j`'s delay slot
(PROT 0912 parks its arm-13 fade as `j <advance>; sw v0,0x102C(v1)`) is timed
from the jump's target, not from the next arm's code below it.

### The band's flash-out

The band's own flash-out uses the same slot. State `0x34` parks its
flash-out at `ctx[+0x102C]` (`0x801E4BC0`), so a module arm that kills the
slot before parking a fade of its own ends the band's flash; the hook clears the world's fade seat then.

### Diagnostics

Which sites an unpaced arm skips depends on which held arms the cast's port passes on their first tick, so it varies by run. `LEGAIA_DIAG_CAST_PRES=1` prints, per module tick
with sites, the arm, whether the decoder marks it holdable and how long the engine has held it. A one-pass arm (Glare's arm 0, Nova's `0x12`) is not holdable and fires as it
runs; the sites still lost are those on arms that retail holds and the port
walks in one tick, and they wait on their bodies' arm pacing. The six modules whose countdowns are
ported ([Summon countdown holds](notes-summon-holds.md#summon-countdown-holds)) are paced like
retail, so the hook fires every arm of theirs, including the ones that pass
on their first tick (PROT 0918's ungated arm 17, whose kill of arm 15's held
white fade is what clears the screen).

<a id="a-fades-park-follows-its-fade"></a>

### Timing of a fade's park

A `FadeStore` is the `sw v0` after the
spawn, so the hook parks a fade whenever the call it names spawned on the
tick, whatever timing the decoder gave the store. A store in the delay slot
of an arm's exit jump reads as running on every pass (PROT 0922 arm 11's
`0x801F746C`, PROT 0918 arm 15's `0x801F8120`); on a held arm that would put it on the first hold, before the pass that spawns the fade, and nothing could then kill the held fade.

A site past a countdown gate fires on the pass alone, as in retail (PROT 0919 arm 7's three fades, which would otherwise flash white a countdown early). Cort's Mystic Circle (PROT 0938) has the same shape in its terminal arm 4: the flush `0x801F7220` sits past the countdown's `bgtz` at `0x801F7210`, and retail draws the floor circle and light columns that arm 3's pass seated through the arm's `192` vsyncs. Mystic Shield's arm 7 (PROT 0940, flush
`0x801F7870` past `0x801F7868`) is the same.

<a id="sites-on-an-arms-way-out"></a>

### Sites on the way out of an arm

This is the general form of that gate. The decoder
marks a site `conditional` when its arm can return, or run out of its own code,
without running it (`PresentationSite::conditional`, a walk of the arm that
takes every branch both ways but the phase reloads, and counts a wash ramp's
add and its clamp as one site). A conditional `Every` site that leaves state
behind - a fade, a pool flush, a parked part, a CLUT copy, a wash field set, the
stage byte - fires on the pass that leaves the arm, not on its first tick,
unless it sits behind a word the engine carries. In the band these are the
countdown and settle blocks ahead of an arm's way out: PROT 0932's arm `0x16`
flushes its pool, fades to white and clears the stage byte only once its word
is spent and the party has settled (`0x801F8208..0x801F8374`); PROT 0924's arm
`0xB` clears the stage byte behind its countdown (`0x801F77C8..0x801F77E0`);
PROT 0930's arm `0xB` and PROT 0964's arm 1 flush and fade out behind theirs
(`0x801F7CAC`, `0x801F6E2C`); PROT 0934's arm `0x19` and PROT 0942's arm 6
flush behind theirs (`0x801F91D0`, `0x801F7C20`); Cort's two terminal flushes
above are two more. A ramp's add stays a per-pass step, an actor kill a walk
over handles the arm tests one by one, and an armed wash a per-pass re-arm.
The two arms whose kill loops sit past a countdown carry the gate's `bgtz` VA
instead (`summon_holds::gate_va`): PROT 0932's arm `0x16` (`0x801F8218`) and
PROT 0942's arm 6 (`0x801F7C20`), where a site past it fires on the pass
alone. Grade `disassembly`.
Arms that share their code branch on a reload of the phase byte: PROT 0918's
arms 18 and 19 both enter at `0x801F8698`, and only arm 19 gets past
`lbu v1,0x0(s6)` / `li v0,0x12` / `bne` (`0x801F878C..0x801F8794`) to the
fade kills and the wash clear `sb zero,0x27a` (`0x801F8994`). The walk takes such a branch the way the arm's own phase decides it. Walked both ways, arm 18's pass would take arm 16's pink wash down a whole arm early and leave Kemaro's arm 19 on black.

## Colour wash

Both cast dispatchers end by calling `FUN_801F2410` when
`ctx[+0x27A]` (the alpha) is non-zero, so the wash draws on every frame the
resident module ticks with it armed. **Band mode** (`ctx[+0x27D] == 0`) is
ported whole as `legaia_render_kernels::cast_colour_wash`: from `y = -scroll`
down to line `0xE0`, bands of `ctx[+0x27C]` lines, each two opaque `POLY_G4`
across the screen shading colour A to colour B and back, every colour scaled
`c * alpha / 255`, linked at `ot + 0x3FFC` - the farthest bucket, so the wash
is a backdrop the whole scene covers - the blended parts included. Both
hosts composite screen primitives after their 3D pass, so they draw a
far-plane primitive (`ScreenPrim::is_backdrop`) ahead of the scene instead
([renderer-port.md](../renderer-port.md#screen-space-overlay-pass)). Drawn after it, the wash would cover every additive part over the sky, such as PROT 0909's vortex (the textured cones `0x801F7E18` / `0x801F7EA0`, the spiral at tpage `0x88`). Seven modules set the band mode (0909, 0918, 0922, 0930, 0931, 0946, 0950).

**Scanline mode.** Six set mode `1` (0917, 0923, 0928,
0929, 0963, 0965): a textured backdrop instead of the bands
(`0x801F2958..0x801F2D20`, `legaia_render_kernels::cast_colour_wash::scanline_prims`).
Each screen line `y` in `0..0xE0` is one-line `POLY_FT4` strips, opaque,
coloured `(alpha, alpha, alpha)`, that resample 8bpp page `0xA8` (VRAM
`(512, 0)`) through CLUT `0x7A00` (`(0, 488)`): row `v_base + y` from a start
`u` of `u_base` plus a sine wobble over the band height (`ctx[+0x27C]`,
amplitude `ctx[+0x27B]`, scrolled by `ctx[+0x32A]`), the 256-texel row
wrapped across the 320-pixel line in two or three strips. Mode `2` mirrors
the second strip. The two per-line offset arrays the emitter also adds
(`ctx[+0x32E]` / `ctx[+0x4EE]`, signed high bytes) have no writer on the
disc, so the port reads them as zero.

Mule's underwater backdrop uses this mode. The backdrop's colours cycle from Mule's arm 15 on because its CLUT is a part's:
arm 14 seats `0x801F95A8`, a `0x4000` (render mode `3`) node whose program
captures row 488 (`2C [0, 488, 256, 1]`), waits `287`, then swings its hue
rate `+0x96` between `+64` and `-64` every `31` waits; the part tick's
`FUN_80019D50` recolours the captured row each frame. Its sibling
`0x801F9468` cycles the 16-entry row 491 the same way. The battle part
lists run that render tail as the field's ambient parts do
(`World::queue_battle_part_scrolls` queues the recolour, `apply_battle_vram_moves`
lands it on the battle VRAM).

<a id="doomsdays-starfield-slides"></a>

### Doomsday's starfield

The starfield moves by a whole pass's step, including on the pass that leaves an arm. PROT 0965's arms 4 to 6 take the frame step
off the wash's `v` base `ctx[+0x286]` on every pass, ahead of their gates
(`0x801F6ED8..0x801F6EE8`, `0x801F6F54..0x801F6F64`, `0x801F6FE8..0x801F6FF8`), and arm 7
takes twice the step (`0x801F70B4..0x801F70C4`), while the page under it scrolls up a row a
vsync. The engine's tick that leaves the arm adds the vsyncs of its pass it does not tick. Arm 7 reads the
step through a register the dispatch tree loads; the decoder starts each arm with the
registers its phase value leaves the switch with, so the store decodes with the rest. The `0xB6` film reads `exact` `.9995`. Without the rule, a RAM image of arm 5 drawn by `ot-soft` has its backdrop strips on rows three off the port's and every other packet equal. Port: `World::fire_cast_presentation`,
both hosts. Grade `disassembly` + `capture`.

<a id="jedos-wash-pulses"></a>

### Jedo's wash pulse

The sky behind Jedo pulses. PROT 0931's tick epilogue (`0x801F89F4..0x801F8AA8`) moves the band wash's alpha by the frame step on every pass whose phase is in `6..=0x16`, down from
`0x80` to `0x60` and back, the direction in the module word `0x801F9604` that arm 5's pass
clears. It then keeps the value the last of those passes left: a retail RAM image of each of arms 23 to 25 holds `0x68`. Without the turn at each end the sky would be up to two 5-bit steps too bright. The `0x9D` film reads `exact` `.992` against `.772`, with `within` at `.9999` on both. Port: `jedo_wash_pulse`, `World::pulse_jedo_wash`.
Grade `disassembly` + `capture`.

### Modules that remove the backdrop

Some modules remove the sky in one frame. Raising the stage byte `ctx[+0x278]` to `2` or `3` only lifts the ceiling the ambient pass ramps the backdrop's cue weight to
([the ambient pass](../battle-stage-camera.md)). PROT 0909, 0911,
0912, 0927, 0931, 0933, 0934, 0951, 0960, 0965 and 0966 store the full weight `0x1000` into
both records' `+0x78` beside it, so the sky is gone on that frame (0911's at
`0x801F7774..0x801F7778`). Port: `STAGE_DROPPING_MODULES` and the modules' own writes.
Grade `disassembly` + `capture`.

<a id="sites-behind-a-module-word"></a>

## Sites guarded by a module word

A site can sit on the fall-through of a
branch on one of the module's own words: PROT 0918's arm 8 ramps the wash
down only once its countdown `0x801F92E4` (pre-drain) is at or under
`scalar << 7` (`lw` / `slt v0, v0, v1` / `bne v0, zero, 0x801F76AC` at
`0x801F75C4..0x801F75D0`), the last eighth of the arm's `scalar * 0x1C0`,
so Kemaro's dive plays over the full blue wash. The decoder folds such a
compare (`cast_presentation::WordGuard`, the nearest word-compare branch
before the site whose target lies past it) and the hook runs the site only
on the passes the word admits, for a module whose countdown the engine
carries (`summon_holds::countdown_word`, read as the pass opened on it).
The `0x90` cast-sequence oracle's arm-8 segment scores `0.922` with the guard. Fired on every held pass, the ramp would take the wash off a few frames into the arm (`0.507`), and the sky would be dark and warm where retail's is lavender.

The fold runs back over straight-line code and on past a forward branch that
lands inside the run (an `if` with no `else`), forgetting the registers and
memory the skipped code writes. PROT 0928's arm 3 needs it: it arms its
starfield wash (alpha ramp, mode `1`, band `0xE0`, rate `1`) only once its word
`0x801FA0D0`, after the pass's own add, reaches `scalar * 160` (`slt` / `bne` at
`0x801F6F34..0x801F6F38`), off bases it loaded ahead of two such branches. The
hook reads that word as the whole pass reaches it, and a guarded `Set` store
runs on every pass the word admits. Armed on the arm's first tick, the wash would show about 80 vsyncs early with its scroll 65 lines off retail's for the rest of the cast. These and the two Kemaro sites are the only guarded ones
the decoder finds in `0903..=0966`.

<a id="the-stage-byte"></a>

## Stage byte

`ctx[+0x278]` darkens the stage under a cast:
the ambient pass drives the backdrop pair's depth cue to black once the byte
is `2` or more with the close-up latch `ctx[+0x243]` up, and with bit 0 set it
freezes the ambient on its floor and takes the ground grid off the screen
([battle-stage-camera.md](../battle-stage-camera/background.md#near-colour-and-depth-cue)).
The decoder reads each arm's `sb <literal>,0x278(ctx)` (`StageByte`) and the
hook stores it on the arm's own timing, paced or not: it is state, not a
draw. Mystic Circle's arm 0 stores `3` (`0x801F6BA0`) and Horn's arm 0 `2`
(`0x801F6B54`), the values `cort_mystic_circle_mid_cast` and `horn_summon_mid_cast` hold, where retail's stage is black. Two exceptions:

- the modules whose tick ports store the byte themselves (`STAGE_BYTES_PORTED_BY_HAND`): the hook fires after the tick, behind a stager write the port orders after the arm's own (PROT 0923's stager stores `3` once its arm 0 has stored `0`);
- a store on a choreography branch the action does not take: PROT 0946's `2` at `0x801F6BF8` sits on arm 0's Big Wave branch (the per-seat word set), so Call Wave skips it (`cast_module_camera::stage_store_runs`).

Many bodies never clear the byte. The capture band's `0x71` exit does
(`sb zero,0x278(v0)` at `0x801E5238`, beside `ctx[+0x243]`), as the summon
band's `0x37` exit does (`0x801E4E98`); the engine clears its module copy at
both (`BattleActionHost::capture_band_exit` / `summon_band_exit`).

<a id="the-armed-wash"></a>

## Armed wash

The armed wash darkens what earlier frames left on the screen, so a cast's additive layers build up from frame to frame. `FUN_8004695C` only arms a flag the frame's drain clears, so an arm that
wants it held re-arms it every pass. The drain draws it subtractive (ABR `2`)
in the farthest bucket, under the whole scene: it darkens what the buffer
still holds from an earlier frame, and everything the frame draws lands on top of it at full strength. It also replaces the frame's clear: the same
bucket otherwise holds an opaque black rect, as Ozma's arm 25 does in a retail
ordering table where its arm 18 holds the `(64, 64, 64)` quad. The arms that arm it draw additive layers with no opaque stage under them, and those layers accumulate. A retail ordering table of Ozma's arm 16 rasterised on black matches a cleared
engine frame, dark teal with thin red rays, where the displayed frame is white:
the white is the same packets over the earlier frames. The first frame no arm arms
it clears, and arm 25's rays fade on black.

### Port of the armed wash

The engine reproduces this where its target outlives a frame, PSX rasterisation on
both hosts ([renderer-port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)):
`World::cast_armed_wash_prim` is the drain, drawn as a backdrop. It is the
bucket's first packet, ahead of the colour wash that shares it: the frame
driver calls the drain after the battle pass (`jal 0x80046978` at `0x80016748`
in `FUN_80016444`), so its `POLY_F4` links at `otlen - 1` after the dispatchers'
tail linked the wash there (`FUN_80024EE4`, `0x80024FA4`), and a bucket draws
its last link first. A scanline wash's strips therefore land whole on the
drained page, their texel `0` leaving it showing. A retail ordering table of
Genocidal Cannon's arm 3 holds the quad as packet `0` of bucket `4095` and the
`560` strips behind it. Drawn after the strips, the drain would take the frame step's `0x80` off every wash texel and remove the cannon's starfield, whose stars are no brighter than `(16, 15, 13)`: the mid-cast film reads `exact` `.9975` against `.9839`. Grade `disassembly` + `capture`.

A cleared target gets no quad, since it could only darken the frame's own pixels. Horn's arm-9 wash (`0x202020` a pass) would take that much off every additive layer of the arm.

<a id="an-arms-first-register-can-be-the-switchs"></a>

## Registers set by the phase switch

A conditional branch's delay
slot runs on the way into the arm it selects, so a value the arm only finishes
can start there. Thunder Storm enters arm 4 through `bne v0,zero,0x801F7048`
with `lui a0,0x20` in its slot (`0x801F6AD4`), and the arm ORs `0x2020` into
`a0` (`0x801F7050`) before arming the wash at `0x801F70A0`: `0x202020`. The
decoder runs the switch for each phase value and starts the arm's walk with the
registers that path leaves, so the constants a test compared against count too:
PROT 0928's arm 3 stores one as its wash amplitude, PROT 0923's arm 3 and PROT
0960's arm 4 as the stage byte. Read from the arm alone, the colour would be unknown and nothing would be armed, and arm 4 would draw each frame on a cleared target where retail's ribbons and scatter build to white ([Thunder Storm](camera-capture-band.md#prot-0957-thunder-storm)).

A switch can also narrow to one phase a test short of its arm, and name that
test as the entry. The walk then starts at the arm the test branches to, and
the test's slot is the one chain branch there. PROT 0923's arms `0xD` and
`0x10` load `lui a2,0x1f80` in the slots of `0x801F6B2C` / `0x801F6B48`. Each
arm ORs in `0x314` and reads the frame step `0x1F800393`, which it takes off
the wash's `u` / `v` bases `ctx[+0x285]` / `+0x286` each pass (arm `0xD` takes
twice the step off `v`). That is Space Cannon's starfield scroll. Walked from the test, the code of the other arms in between would run first and the scroll would decode off the wrong registers. Walked from the arm, Gilium's film (`s95`) reads `exact` `.9820`, `step`
`.9994`.

<a id="not-fired"></a>

## Sites not fired

The 17 fade sites the decoder does not place sit in spawn
stagers, routines the move VM's op `0x20` calls with an arm of its own rather
than off `ctx[+0x279]` (PROT 0906, 0909, 0912, 0916, 0923, 0927, 0929, 0948,
0959, 0963, 0966). PROT 0906's flash pair fires from its record's own call, and PROT 0912's blue fade and PROT 0929's arm-3 pair from their stager ports ([spawn reports](port-spawns.md#a-module-that-reports-its-spawns)). The streak ribbon's anchor is a trio the arm builds from a
seat or the camera plus a random spread, which the constant tracker does not
fold. The party CLUT reload on a status cure (`LoadImage` of a 240x1 row at
`y = 0x1E1 + seat` out of a RAM copy) has no source the data names. The
summon-creature directors pace every arm of PROT 0914..0934 the way retail
holds it, so the hook fires their sites as it fires the countdown modules'
(`ModuleProfile::director_body` counts as engine-paced).
