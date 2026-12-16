# Module notes: Theeder, Vera and Gizam (PROT 0904..0906)

Part of [cast modules](../cast-module.md): the strike-turns-the-seat rule the Seru casts share, and PROT 0904 to 0906.

## A strike turns the seat it hits

Most hit loops end a struck seat's branch with a facing store, `+0x46 =
FUN_80019B28(..)`: the seat turns toward a point, and the reaction's knockback,
which runs along the facing, carries the body straight away from it. A strike
without its store throws the body along the facing battle setup gave it.

| Module | Arm | Store | The seat faces | Port |
|---|---|---|---|---|
| 0904 Theeder | 12 | `0x801F7E58..0x801F7E7C` | the creature | `World::face_theeder_victims` |
| 0906 Gizam | 13 | `0x801F7460..0x801F7488` | the creature | `World::face_struck_seats` |
| 0908 Zenoir | 6 | `0x801F7328..0x801F7370` | the creature, which faces the victim back | `World::face_zenoir_pair` |
| 0908 Zenoir | 11 (splash) | `0x801F7FB4..0x801F7FDC` | the creature | `World::face_struck_seats` |
| 0910 Swordie | each slash | `0x801F8984..0x801F89A0` | the creature | the Swordie slash hits |
| 0912 Freed | `0x11` | `0x801F810C..0x801F8128` | the stage origin | `World::face_struck_seats_to` |
| 0916 Aluru | `0x12` (damage path) | `0x801F8644..0x801F867C` | the creature | `World::apply_aluru_seat_writes` |
| 0920 Slippery | 9 | `0x801F7938..0x801F7968` | the camera's focus point | `World::slippery_hit_exit` |
| 0921 Iota | `0xA` | `0x801F7CEC..0x801F7D10` | `(0, 0x400)` | `World::apply_iota_writes` |
| 0923 Gilium | `0x15` | `0x801F896C..0x801F8990` | the stage origin | `World::turn_row_away_from` |
| 0929 Mule | `0x12` | `0x801F87D4..0x801F87FC` | the stage origin | the Mule seat writes |
| 0932 Meta | `0x15` | `0x801F7FF0..0x801F8014` | `(0, 0x200)` | `World::turn_row_away_from` |

The loops that test Stone (`+0x16E & 4`) skip a Stoned seat's store with its
hit; PROT 0921's skip also leaves the seat where arm 9 lifted it, off the floor
and shrunk, until arm `0xB` puts the row back. Arm 9's shrink takes the node
radius `+0x58` with the scale, `32 * delta` a pass while more than that is left
(`0x801F7834..0x801F789C`), and no store lifts it before arm `0xB`
(`0x801F7F84`): the row comes back to full size in arm `0xA` over the shrunk
ground shadow. PROT 0929's turn reads its point
off the stack, `sp+0x30` / `sp+0x34`, which on the hit arm's pass hold the
prologue's zeros (`0x801F6A58..0x801F6A60`): the arm that stores the negated
camera focus there (`0x801F8548..0x801F856C`) leaves through the epilogue
(`j 0x801F8B0C` at `0x801F85D8`), so the hit arm, entered at `0x801F85E0`,
never sees it. The point form is `seru_magic_ticks::struck_seat_facing`. Grade
`disassembly`; [the summon shadow's fold](../../tooling/retail-kernel-differential/cast-walks.md#the-fold-on-the-hit-arm)
and [the tick-body walk](../../tooling/retail-kernel-differential/frame-steps.md#the-tick-body-walk)
compare them.

## PROT 0904 (Theeder)

The creature is seated once, in arm 4 (`0x801F6EEC..0x801F6F8C`, right after
`FUN_801F19EC`): facing `atan2(victim -> caster) + 0x800`, standing half a
unit (`sin / 2`, `cos / 2`) short of the victim on the caster-victim line. No
later arm stores to the seat's `+0x34` / `+0x38`. Port:
`seru_magic_ticks::theeder_seat_placement`, re-seated on every pass of arm 4.

The creature still moves once, through arm 11, and the module moves it by its
clip rather than its seat. Arm 10 stores the root speed `-2` into the creature
record's second part entry (`lw v0,-0x6CA8(v0)` the record pointer `0x801C9358`,
`lw v1,0x50(v0)`, `sh v0,0xc(v1)` at `0x801F7774..0x801F7780`), clip `1`, the
attack clip it holds on its last frame from arm 8 on; arm 11's pass stores `0`
back (`0x801F794C`). A negative speed steps every pass without a range test
(`bltz` at `0x80047D3C`), so the creature backs off along its facing through
arm 11: a `--watch` of its live pair holds the root-motion stores
(`0x80047DC0`, `0x80047E18`) at `-4` in `z` a step-`4` pass, from `(30, -2307)` to
`(9, -2374)`, and no other writer after arm 4. Arm 12's sweep and its camera both
read the moved stand (`lhu v0,0x34(s4)` with `s4` the table's slot 7). Held on
the arm-4 seat for the whole cast, the creature stands `21` units forward
through arms 11 to 14 and the fan, framed on the held seat, swings off retail's; the port moves it
(`THEEDER_BACKOFF_SPEED`, `World::write_clip_root_speed`). `s82` reads `.9804` against
`.9734` on the held seat on `--retail-steps --rand-track` and `.9774` against `.9708` on its own steps.
A retail-compare state taken past arm 11 seats a creature that already stands where the
back-off left it (`BattleState::summon_seat_seed`, off arm 4's placement); that seat
holds for the rest of the replay with no second back-off (`TheederFx::seat_past_backoff`,
a harness seat). Grade `disassembly` + `capture`.

Arm 3 spawns record `0x801F8EE4` on that point at `y = 0`, turned to the
facing (`0x801F6D64`): the glow on the ground and the light column the
creature comes down through. On its pass it also raises a held
`(0xC0, 0xC0, 0xFF)` additive fade over ten frames, parked at `ctx[+0x102C]`
(`0x801F6DB4`), which arm 4's exit kills before it spawns the
`(0x80, 0x80, 0xFF)` fall to black over `0x5A` frames (`0x801F6E80..0x801F6EBC`).
Every holding pass of arms 4 and 5 draws four streak ribbons (`FUN_801E1D98`,
trail `0`, `0x801F70BC..0x801F7104`) on the camera focus `0x80089118` /
`0x80089120` negated back to a world point, at height `-0x80` (arm 4) or
`-0x15E` (arm 5): arms 0 and 3 aim the focus at the seat-to-be, so the bolts
stand where the creature appears. Arm 7's pass seats records `0x801F8F70` and
`0x801F9014` at the creature's mouth (`0x5C` ahead, `y = -0x11D`) on its angle
trio, and the module's stager `0x801F8EAC` seats `0x801F90B0` on its caller
(arm 0 only). Ports: the director's `THEEDER_RISE_SPAWNS` and
`theeder_bolt_hold`, the host's arm-7 pass (`THEEDER_ATTACK_SPAWNS`),
`theeder_stager_spawns`; the two fades fire as
[presentation calls](port-presentation.md).

The creature comes down white. Arm 4 stores the tint arm `+0x21C = 4` behind the
installer (`sb v0,0x21c(s4)` at `0x801F6ED0`) and no colour word, so the blue arm
eases the installer's `+0x04 = -1`: a store watch of seat 7 reads `0x3FCF3FCF` on
the seat pass and `0x40` a lane off red and green each step-`4` pass after it,
with the blend at `0x1000`. The body draws its own texture over-bright and
reaches blue as arm 5 ends, whose exit stores the arm `0` back (`0x801F70A4`).
The host carries a seat-pass store of the colour word or the flag only where the
tick made it (`ModuleCamState::creature_tint`); with the pair carried whole, a
flag-only store wrote the seat's stale neutral word over the installer's and the
creature stood flat blue from its first frame. Grade `disassembly` + `capture`.

The module prints its own line: the spell name on arm 5's exit (measured at
`0x801F7024`, printed at `0x801F707C` on centre `0xA6`), cleared on arm 6's
(`FUN_800319A8(0)` at `0x801F7140`), the attack name on arm 7's once the
creature's `+0x21B` has left `0xFF` (`0x801F71E4..0x801F7218`, centre `0xA0`), and
cleared again on arm 13's once the retract reports done (`0x801F7FC4`). The
director carries the four (`theeder_direct`); arms 7 and 13 are the body's to
pace, so their two land on the next arm's first pass, a tick after retail's.

Each seat arm 12 strikes turns to face the creature: after staging the
reaction (`+0x1DA`, `+0x1DC |= 1`) it stores
`+0x46 = FUN_80019B28(victim +0x38, +0x34, slot 7 +0x38, +0x34)`
(`0x801F7E58..0x801F7E7C`; slot 7 is the actor table's `+0x1C`, read at
`0x801F6A2C`). The reaction's knockback runs along that facing, so every
victim is thrown straight away from the creature (the rising frame's Gilium
face `1420 / 1268 / 1632`). Port: `World::face_theeder_victims`.

Arm 11's exit lights the monster row again: every live seat `3..7` takes the
neutral word `+0x04 = 0x20080200` behind its HP test
(`0x801F7934..0x801F7978`), its render flag left at the band's `0xFF`. The
draw tick's tint pass refreshes each node's colour word `+0x74` off it, so the
node tick's zero-colour skip lets the row's anims run through the sweep: a
retail recording walks the victim's idle from arm 12's first pass and commits
its reaction clip on the hit pass, and the port, which left the row dark, held
the victim frozen and rang its reaction cue a pass late. Arm 12's pass ramps
the word first (`0x801F7ADC..0x801F7AF0`) and builds and tests its ray from
the ramped word, so the `0x800` crossing strikes on the pass that reaches it;
the port's per-tick ramp tests the word its tick's ramp reaches
(`theeder_pass_tested`).

Arms 10 to 12 are ramps on `ctx[+0x6D8]`. Arm 10 zeroes it (`0x801F7768`).
Arm 11 adds `(step * scalar) >> 1` a pass and holds below `0x100`
(`0x801F778C..0x801F77BC`) before it retargets and zeroes the word. Arm 12
adds `(step * scalar) << 3` until `0x1000` (`0x801F7AE4` / `0x801F7EF0`); at the
captured step 4 and scalar 8 that is 256 a pass, 16 passes over 64 vsyncs. The
word is a sweep **phase**: the ray runs from a root `0x5C` ahead of the summon
(height `-0x11D`) to a tip `2/3` of a unit away at the summon's facing plus
`sin[phase & 0xFFF] / 16` (`0x801F7B90..0x801F7C4C`), so it swings `+-0x100`
(22.5 degrees) about the facing, and the cone (`+-0x30`, both bearings from
the root) reaches only the monsters in that arc. The port runs both ramps at
64 ticks (`theeder_ramp_per_tick`), builds the ray with `theeder_ray_tip`,
tests the cone against it on the ticks that carry a retail pass
(`theeder_pass_tested`), and gives the module a profile whose outcome arm is
the sweep, so the band holds `0x36` until the phase has run its turn. Retail's passes
follow its frame step: a Mednafen frame-stepped recording of `theeder_summon_mid_cast`
runs arm 11 at steps 2 then 1, arm 12 at step 2 (the word `0x80` a pass, tested from
`0x80`) and arm 13 at step 3, and strikes seat 3 (dead ahead) on arm 12's first test,
seat 5 at `0x280` and seat 4 at `0x980` (vsyncs `+0 / +8 / +36`). A pass ramps the
word by `step * 0x40` (`scalar * delta << 3` at `0x801F7AC8..0x801F7AF0`) and tests the
ramped word, so the port tests on the ticks that close a pass at the step its clock runs the
arm at (`World::module_frame_step`): `0x100 * k` on the arm table's step 4, the console's
clock that the PCSX-Redux film `s82` scores (its five cues on retail's ticks), and `0x80 * k`
under a Mednafen step track. A phase fitted to the Mednafen vsync gaps on the step-4 clock
(`0x40 + 0x100 * k`) moved `s82`'s arm-12 and arm-13 cues 28 ticks early. Arm 13 retracts one a pass,
so on retail's step 3 the trail empties in 45 vsyncs where the engine's step 4 takes 60.
A hit in
the sweep arm stages the victim's knockdown id `+0x1F1` when its get-up id
`+0x1F2` is non-zero (`0x801F7DF0..0x801F7E08`) and the flinch id `+0x1EF` /
`+0x1F0` only otherwise (`0x801F7E0C..0x801F7E24`); the playing-clip test at
`0x801F7CF0` then keeps the second centre crossing from hitting a victim that
is still reacting.

Every seat the cone reaches takes the arm's own hit (`FUN_801DD0AC(0x11, 7, seat)`,
`0x801F7D38`), so Theeder strikes every monster in the arc although its spell record names
one enemy: `theeder_summon_mid_cast`, frame-stepped under mednafen, takes seat 3 to `2949`,
seat 5 to `2955` and seat 4 to `2950` at vsyncs `783`, `791` and `819`. A party cast rolls
each hit in the host's cone callback (`World::summon_module_roll`) and skips the generic
fold, which struck the latched victim alone; a monster's cast of the id has no roll and keeps
the fold.

The packet arms are drawn:

| Arm | Routine | What it draws |
|---|---|---|
| 8, 9 | `FUN_801F815C` | arm 8 seeds `ctx[+0x6D8] = scalar * 0x78`, arm 9 drains it, drawing two lightning prongs a pass: a textured `POLY_FT4` on texture page `0x27` / CLUT `0x7700`, one of four 32-texel cells by `rand() & 3`, from the beam root to points `0xA0` ahead and `0x5C` to either side |
| 10 | - | empties the trail ring at `0x801F90FC` (count `0x801F91FC`) |
| 11 | `FUN_801F83A4` | the charge beam: two `POLY_G4` glowing four pixels out from the line in `(L >> 5, L >> 5, L)`, `L` its ramp; on exit one call of the fan routine `FUN_801F8634` on the rest tip (`0x801F792C`) |
| 12 | `FUN_801F8634` | shifts the ray tip into the ring, fans a blue quad from each consecutive pair of past tips back to the root (`(16 - i) * 15`), edges it with a one-pixel line, caps the count at `0xF`, draws the core root-to-tip in `(0x40, 0x40, 0xC0)` |
| 13 | `FUN_801F8B84` | the same fan without the core, dropping the count by one a pass until empty |

The ring holds the rest tip before the sweep starts. Arm 11's exit pass calls the
fan routine with the tip straight down the facing, which finds the count at `0`,
draws the core alone and leaves the count at `1`; arm 12's first pass then draws
one pair, its new tip against the rest tip, and every later pass one more. The
port's ramp is a tick's and reaches `0x100` on the last tick of its pass, so the
exit's sample is a pass of its own wherever it falls (`TheederTrail::sample_pass`);
taken as a live tip it never entered the ring, and the fan ran one sector short
of retail's through the arm. The retract fans the count its pass opens on and
drops it after the loop (`0x801F8BD4..0x801F8EA0`), so each tick of a pass draws
that count (`TheederTrail::retract_pass`). Grade `disassembly` + `capture`.

**The packets project through the last pass's view.** All four routines call the
billboard projector `FUN_800195A8` from inside the module tick, which the action
SM runs ahead of the frame's camera update, so the GTE still holds the matrix
the previous pass drew through. Arm 12 turns its camera with the sweep, and the
fan stands a pass of that turn behind the scene it is drawn over: projected
through the drawn camera it sat a sector's width ahead of retail's on every
frame. `World::theeder_draw_pose` keeps the pose the pass's module tick ran
under, and the hosts project through the projector's port
(`battle_trail::project_trail_point`), which hands back the point's
ordering-table entry as retail's does. The prong routine reads that depth:
each end is `1 + w` pixels thick either way, `w = (0x100 - z) >> 5` for an entry
at most `0x100` (`0x801F823C..0x801F8280`), and the packet links at the two
ends' average (`0x801F8340..0x801F8384`). Arm 9's shot stands at the creature's
mouth, where both ends are inside that band, so the prongs are thick bolts
crossing in front of the body; at the fixed one-pixel width, composited without
a link, they were hairlines. On `--retail-steps` the `0x82` film reads `.998`: arm 9 `1.000`, arm 12 `.988`, arm 13 `.991`. Arm 12's first frame stays at `.85`: its one pair projects through
arm 11's close shot, which the rest tip stands behind, and retail's frame holds
a screen-wide wedge the port's projection does not reproduce. Grade
`disassembly` + `capture`.

Port: `seru_magic_ticks::theeder_tick` with `TheederFx`, sampled once per
retail pass; both hosts build the primitives with `engine-ui::cast_theeder`
(`crates/engine-ui/src/cast_theeder.rs`) from `World::theeder_draw`. The
prong cells are the game's stream's: `FUN_801F815C` draws `rand() & 3` for
the cell and a second word it discards (`jal 0x80056798` at `0x801F8304` and
`0x801F8310`), once a prong, behind arm 9's drain and test
(`0x801F73E0..0x801F73F4`), so every prong pass takes four words and the pass
that spends the word takes none (`TheederFx::deal_prong_cells`). The `0x82`
recording draws five words a frame through arm 9, the frame driver's and
those four; dealt off a private counter, the port left the stream `120` words
short by arm 10 and the sweep rolled and shed on other words.

The creature sheds from its seat pass. Arm 4 stores the spark selector
`+0x21F = 2` behind the installer (`0x801F6EDC`), and the draw decode's
burning-body emitter reaches the new body on that frame: the recording draws
two sparks' words (`12`) on the frame that leaves arm 4. The engine's hosts
seat a creature after the pass's draw has shed, so the seat pass runs the new
body's share of the emit on the pass's own count
(`World::emit_seat_pass_burn_sprites`). With both the plain `0x82` film holds
retail's words through arm 10, where it parted in arm 5. Grade `disassembly`
+ `capture`.

The arms ahead of the packets hold on `ctx[+0x6D8]` too. Arm 1 requests the
creature stream and steps to arm 2 while the band timer is still running,
which then holds until the sustain `0x35` has drained it (`0x801F6C80`).
Arm 3 arms `scalar * 10`; arms 4, 5 and 6 each drain the word and hold while
it reads non-negative, re-arming `scalar * 60` and `scalar * 180` on the way
out. Arm 7 holds while the creature's `+0x21B` reads `0xFF`
(`0x801F71C4`): the clip arm 6 staged has to commit and take its loop count
off the sentinel. Arm 13 arms a settle word `0x801F9204 = scalar * 96` once
the trail is empty, and arm 14 drains it and then polls the monster row
(alive and on idle, or dead with the node's `+0x74` colour gone) before it
stores `0xFF`. Port: `cast_module_camera::theeder_direct` (the countdown
gates, the settle word and the camera arms 0, 3, 6, 8, 9, 11, 12 and `0xFF`'s
case 8) beside the tick body (arm 7's wait and arm 14's poll). Arm 4 writes
its seat into slot 7 (`0x801F6EEC..0x801F6F8C`) and every later shot frames
slot 7, so the port keeps one seat: the body's pin is the director's creature
(`ModuleCamState::creature`), and the director's own placement stands only
where nothing has seated slot 7. Clip 1 parks
on frame 17, so arm 7 holds about 140 vsyncs
([the loop counter](port.md#the-creatures-loop-counter-0x21b)).

Theeder's stager `0x801F8EAC` seats its one record `0x801F90B0` (a cyan pulse that fades
in over fourteen vsyncs and out over fourteen more) on its caller. Record `0x801F9014`
calls it eleven times in a loop, nine vsyncs apart. The port runs PROT 0904's
op-`0x20` calls on the caller's frame as the other Seru stagers' do; dispatched without them, the arm seats no pulse.
The `0x82` film's arm 9 reads `.960` against `.950` without the calls.
Grade `disassembly` + `capture`.

## PROT 0905 (Vera)

Arms 4, 5 and 8 kill the effect parts earlier arms spawned, through the
handle block `0x801F8828`: arm 4 the four arm-0 glows
(`0x801F6ECC..0x801F6F2C`), arm 5 the three arm-4 parts
(`0x801F71A0..0x801F71E8`), arm 8 all ten handles (`0x801F78FC..0x801F7924`).
The last set holds arm 5's two glows, whose programs never halt
(`0x18 0x4000` / `WAIT 4095` / `0x19`), and the eight sparks the stager's arm 0
(`FUN_801F8078`, record `0x801F8568`) seats into handles 2..9. Without the
kills the two glows stayed on screen past the cast. Port:
`cast_module_camera::vera_arm_kills`; the host tags each part a module arm
seats with its record and marks the named ones done on the arm's pass. Arm 5
steps the phase by three (`0x801F7434`), which the tick body does.

Arm 4 also hides the target behind the cut's flash: render flag `0xFF` and
`+0x04 = 0` (`0x801F6FC8..0x801F6FD8`). Arms 5 and 8 frame the point over
the target's head and the hovering creature with nobody under it; arm 8's
exit shows the target again (`+0x04 = 0x20080200`, `+0x21C = 0` at
`0x801F7A20..0x801F7A24`). Ahead of its gate, every arm-8 pass restages the
creature's hover clip `2` and zeroes `+0x21B` / `+0x176`
(`0x801F78D0..0x801F78F4`), so the creature hovers until the countdown runs
out; the exit stages clip `3`. Ports: the tick body's `VERA_HIDE_ARM` and
`VERA_CAST_ARM`, and the director's held-pass clip
(`ModuleCamState::creature_stage`).

Arm 2's white rise and arm 4's warm and blue pair spawn on the pass the gate
lets go, and the fade actor's tick `FUN_80025000` runs later in that same pass, so
each ramp has taken the frame's step by the time the frame is drawn. The port
spawned them after its own fade step and ran every ramp a pass behind: the
`0x83` film's arm 5 (the warm flash fading out over the cut) read `.853`, the
background `16` luma over retail's on every pair. Stepped on the spawn pass, as
the decoded exit fades already are, arm 5 reads `1.000`. Port: the director-fade
loop of `World::summon_stager_tick`.

Arms 8..10 write the camera globals ahead of their gate, so the pass that hands
over drifts by the whole `p` too. The port's pass runs its one-vsync ticks and
stops on the one that hands over, and repeated the rest of the pass's capture
drift but not a director's nudge: arm 9's last pass moved pitch `108` to `109`
where retail's moved it to `112` (TR y `-48`, TR z `+96`), and arm 10 ran its
whole length that far off. Arm 10 also lifts the creature by `p / 2` a pass
(`lhu v0,0x36(s4)` / `sh v0,0x36(s4)` at `0x801F7FF0..0x801F8000`, `s4` the
creature seat `*(0x801C938C)`), so Vera rises out of the shot as the camera pulls
back; retail's `creature.csv` walks `y` by `-16` a step-`4` pass. With both the
`0x83` film's arm 10 reads `.955` for `.877`. Port: `ModuleNudge::creature_y`,
`World::nudge_rest_of_pass`.

Arm 5's pass stages clip `1` beside the seat with the `+0x1DC` bump and rate `8`
(`0x801F730C..0x801F733C`), so the creature opens on clip `1`; arm 8's bare `2`
then waits for that clip's natural end, which PROT 0905's place on the band's
clip-gated list gives it. The host seats the creature after the pass, so the
director holds its bare `2` until the bumped clip has committed.

## PROT 0906 (Gizam)

Gizam's tick parks in a phase hole: no arm answers phase 5, and only stager
arm 2 (`ctx[+0x279] += 1`) moves it on. The stager is reached through move-VM
op `0x20`, from record `0x801F7B80`, one of the three parts arm 4 spawns. Its
program runs `WAIT 95, WAIT 63, WAIT 30, op20(0), WAIT 0, op20(1), WAIT 63,
op20(2)`: the white and blue flash pair, the creature shown (`+0x21C = 0`,
`+0x0C = 0x1000`), then the release. The engine runs all of the stager's
arms off the part's own calls ([spawn reports](port-spawns.md#a-module-that-reports-its-spawns)):
the record is seated by arm 4 and its three state calls reach the module's next
tick (`World::run_gizam_record_calls`), where arm 2 steps the phase. Retail makes
the release inside the caller's move-VM step, so the frame that makes it already
runs arm 6: the `0x84` recording's frame behind it opens on phase 6 at step `3`
where arm 5's frames ran `4`. The port prices the pass again on the phase it
leaves on (`World::reprice_pass_on_rendezvous`, as for PROT 0909); priced under
arm 5, the first arm-6 pass ran step `4`, the yaw counter drifted `5`
(`4 * step / 3`) where retail's drifts `4`, and the Done band's case-6 tween
(`ceil(|delta| / 12)`) stepped `136` a frame for retail's `135`. The hole's
length is therefore the record's own: each wait is `v << 3`, drained
`scalar * step` a pass until it runs out, so a wait that does not divide by the
pass's step runs a pass over, and the hole lasts as many passes as the step
history gives it. `cast_module_camera::gizam_direct` keeps the same program as
one 256-vsync clock (a wait `v` lasting `v + 1` frames, arms 0 and 1 on ticks
191 and 192) for a host that seats no record. Counted on that clock where the
record runs, arm 5 ran `65` passes on a recording's own steps for retail's
`66`, one frame-driver `rand()` short for the rest of the cast: the `0x84` film
reads `.965` plain and on `--retail-steps` (`.899` on both) off the
record. Retail's hole lasts 309 vsyncs on that recording, its frames running
past their step. Arm 4 hides the creature behind both its flag and its colour word
(`+0x21C = 0xFF`, `sw zero,4(s4)` at `0x801F6D34`), so through the hole it
neither draws nor ticks its node: retail's clip waits on its first frames
until stager arm 1 lights it. With the flag alone the port drew the creature
at the caster through arm 5, which on the Gobu Gobu film (`0x84`) read `.887`
against `.985` with both. Both stores sit right behind the installer
`FUN_801F19EC` on the same pass (`jal` at `0x801F6D10`), which the host runs after
the tick, so they wait for the seat as Theeder's impact selector does
(`ModuleCamState::creature_tint`); landed on the unseated slot, the installer's
reset lit the creature again and it stood at the caster through the hole.

The other arms are countdowns on `ctx[+0x6D8]`: arm 3 waits on the band
timer, arms 6, 8, 11 and 12 arm `scalar * 180`, `170`, `40` and `<< 8`, arm 9
re-arms `scalar * 20`, and arms 7, 9, 10, 12 and 13 drain and hold while the
word is non-negative. Arm 13 arms the settle word `0x801F7FD4 = scalar << 7`,
and arm 14 drains it and polls the row before `0xFF`: every monster seat
`3 .. 3 + ctx[+0x01]` alive with `+0x1D9 == 0`, or dead with `+0x04 == 0`
(`0x801F7644..0x801F76DC`). The clip bump sits in arm 7 (`0x801F6F4C`), which
also clears the render flag of each living monster seat and lights it
(`+0x04 = 0x20080200`). Both stores sit past the `beq` on the seat's HP at
`0x801F6F74`, whose delay slot is a `nop`, so a foe that died before the cast
keeps its defeat-fade state and its spent colour word. Clearing the dead
seat's flag as well hands it to the tint pass's decay arm, which never brings
`+0x04` back to zero, and the poll then holds for good. Arm 12's pass ends
on a loop over seats `3..7` storing render flag `4`, the tint pass's blue
arm, on every seat whose `+0x14C` is non-zero (`0x801F72C4..0x801F72FC`):
the row goes blue under the bubbles. Arm 13's hits take it off again: each
stamps `+0x04 = 0x3FF00000`, `+0x0C = 0x1000` and `+0x21C = 0`
(`0x801F7440..0x801F745C`) inside the live / targetable branch but outside
the damage, so `gizam_tick` makes those stores even when the host folds the
damage elsewhere; without them a killed foe enters its defeat fade from the
full blue lane and arm 14's poll holds sixty ticks longer than retail's. The
same branch turns the seat to face the creature (`0x801F7460..0x801F7488`,
[struck seats' facing](#a-strike-turns-the-seat-it-hits)) and closes on
`+0x16E |= 1` (`0x801F749C`): every seat the sweep reaches is left in Venom,
whatever its roll did.
Arm 13's pass also clears the caption after its exit shot (`FUN_800319A8(0)`
at `0x801F75D4`). The director frames arms 0
and 1 on the caster and arms 7..12 on the creature; arm 9 frames the
creature's display pair `+0x3C` / `+0x40` (`0x801F7058`), the others its seat. Arm
13's exit snaps onto the sweep's outcome at yaw `-facing` of the creature
(`0x801F7514..0x801F75CC`): on a group target (`caster[+0x1DD] >= 8`) the
negated centroid `FUN_801DCEAC` returns, pitch `0x80`, TR y `0x500` and TR z
three times the group's extent; on a single target the victim, pitch `0x40`,
TR y `0x600` and TR z two thirds of `ctx[+0x6D0]`
(`cast_module_camera::gizam_sweep_exit_shot`). No arm moves the creature: it
stays where `FUN_801F19EC` leaves it, on the caster
([the creature seat](port.md#the-creature-seat)).

The record's first call (stager arm 0, `0x801F7788..0x801F7804`) spawns the white
and blue flash pair from inside the part walk, which runs after the pass has ticked
its fade actors, so the pair first steps and first draws on the next pass. The port
runs the call on the module's next tick, whose fade step it has already taken, and
spawned there unstepped the flash's tail at the end of arm 5 stands one step
brighter than retail's on every pass (`.03` to `.86` within, the `0x84` film's lowest
pairs). Stepped once as it spawns (`World::run_gizam_record_calls`), the film reads
`.977` against `.966` unstepped.

Arm 13's bubbles agree part for part with a `--retail-parts` recording of `0x84`:
the six points and their `rand()` offsets in the same order, one bubble a pass, the
sixteen-pass flipbook of `0x801F7C8C` (UVs, tpage and CLUT, read off the RAM at the
frame), its closing `+0x78` / `+0x7A` ramps (`1024` and `32` a pass) and the nineteen
live at once, over a VRAM page that matches retail's word for word. They also reach the
screen at retail's size: a bubble that reads larger in a film pair is the next
flipbook frame, the pair standing a pass apart where retail's frames run slow, and
the engine frame a pass earlier holds retail's bubbles to the pixel.

What held arm 13 low (`.927`) was its ray fan. The spray record `0x801F7EBC` and the
part its stager arm 6 seats on it (`0x801F7F44`) are `+0x52 = 0x380` billboards, and
arm 7 seats the record on the creature's display trio and angle trio (`addiu
a0,s4,0x3c` / `addiu a1,s4,0x44` at `0x801F6F28`), which stands on the arm-13 shot's
view axis: retail's twenty rays converge on the screen's centre. The port seated it
on the seat (`+0x34`), `133` units lower, so every ray converged twenty to thirty rows
below retail's. On the body point (`SpawnAnchor::CreatureBodyFacing`) arm 13 reads
`.999` and the `0x84` film `.998` for `.979`. PROT 0927's stager fades take the same
path and the same step (`World::run_juggernaut_stager_calls`). Grade `disassembly` +
`capture`.

Arm 1's show (`+0x21C = 0`, `+0x04 = 0x3FF00000`, `+0x0C = 0x1000` at
`0x801F780C..0x801F7838`) stores no node word. Retail's record makes the call inside
the pass's part walk, ahead of that pass's draw, whose tint pass writes the node's
`+0x74` from the new word, so the creature's node ticks from the next pass: the `0x84`
recording's cursor leaves `2` on the pass behind the call. The port's call reaches the
module's next tick, a pass on, so it latches the node word as it lands
(`Actor::battle_node_colour_zero`); latched from that pass's own draw, the clip ran a
pass (eight sixteenths) behind through arms 5 to 7, and the film read `.9915` where it
reads `.9989`. Grade `disassembly` + `capture`.
