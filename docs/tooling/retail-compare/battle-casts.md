# Battle states: replayed casts and the track word

Part of the [retail comparison corpus](../retail-compare.md): how a capture inside a summon is
reached by replaying the cast, and what the BGM track word holds in battle.

## Replayed casts

A capture taken inside the summon band is reached by replaying the cast. It is a party seat
(`ctx[+0x13]`) on action-SM state `0x32..=0x36` with a spell id queued at `+0x1DF`, or on the Done
band that follows (`0x37` / `0x38`, `0x50..=0x52`) with its category `2` still committed.

A replayed cast is one frame of a cast that runs for hundreds of vsyncs, and on most summons that
frame is the white flash. The [cast-sequence oracle](../cast-sequence-oracle.md) scores the whole
cast frame by frame.

### Seed

The engine is given that cast (`World::battle.inflight_seed`, target byte `+0x1DD`), dispatched
when the first command prompt opens:

- **Target byte.** The byte that the seed read is used, which is not always the capture's. The
  magic band rewrites a group code in place once one combatant is left on that side: `8` becomes
  the lone member's slot `ctx[+0x24A] - 1` (`0x801E431C`), `9` the lone monster
  `ctx[+0x24B]` (`0x801E42D0`). The seed tests the byte once. A party-wide cast seeded with
  the slot would open the readout bar, which does not happen in retail, where the seed
  reads `8`. An all-allies spell whose byte reads the
  lone member's slot is therefore replayed on `8` (`seed_target_code`; `evolved_0x91_midcast`,
  Holy Eyes from a lone Vahn). The `9` arm is replayed as read.
- **Caster's heading.** A target that resolves to the caster itself (its own slot, or a side's
  code with the caster that side's lone survivor) skips the cast begin's facing store
  (`0x801E4350`), so the replay takes the caster's heading from the capture, as it does for
  a seat whose turn is over. In the Holy Eyes capture Vahn keeps the `34` that his last
  turn left, and the module's yaw subtracts it.
- **MP.** The capture's MP charge is credited back, so the band's own debit gives the captured
  figure.
- **Ground.** The seed includes every combatant's live `+0x34` / `+0x38` pair
  (`InflightCastSeed::ground`, the `;x:z,...` tail of `LEGAIA_BATTLE_INFLIGHT`), applied at the
  dispatch, because the cast close-up frames the caster where earlier actions left it
  ([battle-action.md](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)).
  Nothing in the summon band moves the caster.
- **Creature.** The headless seed places the creature without rendering it
  (`World::seat_summon_creature_unrendered`, from the session's frame tail). With no creature,
  PROT 0903's walk arm ends on its first tick and applies the hit there, so in a capture
  during the walk (`gimard_burning_attack`, victim still at full HP) the victim would
  already be dead.

### Gate

The session runs to the capture's phase. `phase` compares the action-SM state as well, and
`play-window` captures on the same condition (`LEGAIA_BATTLE_INFLIGHT`, `LEGAIA_CAPTURE_GATE`),
stopping its tick loop on that frame. The state byte alone gives only the first vsync of a
state, so each kind of capture adds a counter that places it inside the state:

| Capture | Extra clock | `LEGAIA_CAPTURE_GATE` suffix |
|---|---|---|
| Full-screen flash up | the flash's age in vsyncs (`FadeState::age_vsyncs`); for a `0x35` flash-out whose spawn step the sustain word gives, the age past its spawn pass ([below](#the-flash-outs-spawn-pass)) | `:<step>` on the age |
| `0x33`, no flash yet | caster committed clip `9` and close-up accumulator `ctx[+0x87C]` (`BattleCamera::close_up_accum`) reached retail's | `a<acc>` |
| PROT 0903 walk arm (`11`) | yaw base `ctx[+0x6DA]`, which the arm swings `6 * scalar` a vsync from `0x200` and the action SM's prologue drifts beside it ([below](#the-walk-arms-yaw-is-two-clocks)) | `y<yaw>` |
| PROT 0903 countdown arms (`1..=10`) | module countdown word `0x801F7960`, draining `scalar` a vsync (`ModuleCamState::countdown`) | `c<count>` |
| Done band `0x51` / `0x52` | hold countdown `ctx[+0x6D8]` (the pad-driven plan's `DoneHold`): `0x3C` frames, or `0x96` behind a magic level-up banner | `d<timer>` |
| `0x35` / `0x36` under a ported pacing director | module phase byte `ctx[+0x279]` (`PhaseGate::module_phase`) | `m<phase>` |
| On a module's stream-poll arm (`cast_module_camera::stream_poll_arm`: PROT 0910 / 0913 arm 2) | the band's word if the pacer ring still has the start of the band, with the engine waiting for its own disc read on the arm (`nova_summon_mid_cast` `exact` `.999`, `.562` on the arm's first tick); else the engine's tick on the arm (`PhaseGate::stream_wait`) | `m<phase>,s` |
| On a module's side-band wait arm (`cast_module_camera::sideband_wait_arm`: PROT 0930 arm 2) | the flash's age, with the engine's arm kept waiting until it gets there (`PhaseGate::sideband_wait`, `steer`) | `m<phase>,h` |
| `0x35` with the band's opening still in the pacer ring | the passes' own steps since the opening (`PhaseGate::band_steps`), and for the displayed frame the band's word two passes back (`PhaseGate::band_word`) | `b<steps>,w<word>` |
| `0x35` no older than the display lag | neither: the screen still shows the white with which the band starts | - |
| `0x33` / `0x34` on the invoke clip | the close-up's yaw less twice its accumulator, aligned within a unit (`PhaseGate::yaw_trail`) | `t<trail>` |

Notes on the rows:

- **Flash.** Retail's flash is a SCUS fade actor (tick word `FUN_80025000` at
  `+0x0C`, not done, kind `1`, id `1`), told apart from a creature's own fades
  by its per-frame delta. Its `+0x7C` block's countdowns give its age:
  `delay0 - delay` in the start delay, `delay0 + duration0 - duration - 1` once
  landed (the landing frame steps both).
- <a id="the-flash-outs-spawn-pass"></a>The flash-out's spawn pass. The fade actor ticks on the
  pass that spawns it: the action SM runs inside the battle frame driver `FUN_80046A20`, the head
  node of actor list `0x8007C34C`, and `FUN_80024E80` links the fade at that list's tail, which
  the same walk reaches. The age therefore includes the spawn pass's step, which depends on
  the frame cost and differs in the replay. Every other counter of the band (the sustain
  word, the module's camera walker, the cast's cues) starts on the pass after. The `0x34`
  pass arms the
  sustain word `ctx[+0x6D8]` to `0x78` beside the spawn and each `0x35` pass drains it by its
  step, so `age - (0x78 - word)` is the spawn step if its value is `1..=4`. If a module
  sets the word again, the result is outside that range and the gate keeps the whole age.
  The gate then compares both
  sides' ages past their own spawn passes. `zenoir_summon_mid_cast` spawned on a step-`1` pass,
  the replay on a step-`2` one: on the whole age the frame was a pass early (`camera` `.98`, the
  cast channel's voice past its fit window).
- **Accumulator alignment.** Both `0x33` / `0x34` gates also include retail's accumulator,
  which the engine is aligned to and does not wait for (`k<acc>`, [ease-out
  cameras](battle-camera-ease.md)).
- **Invoke clip.** `0x33` runs until the clip's first effect record fires. The
  clip's commit zeroes the accumulator, which then gains `8` a vsync. The
  framing prologue adds its `8` on the commit frame itself, so the accumulator
  reads `8 * (frames since the commit + 1)`; counting frames instead is one vsync late, and
  for a capture on the band's last `0x33` frame that gate would never be met.
- <a id="the-walk-arms-yaw-is-two-clocks"></a>Two things advance the yaw in the walk arm.
  Arm 11 adds
  `6 * step * scalar` to `ctx[+0x6DA]` a pass (`lbu 0x7F` / `lbu 0x69` off `0x1F800314`,
  `0x801F73C8..0x801F7400`), and the action SM's prologue adds `max(1, 4 * step / 3)` to the same
  word on the same pass (`0x801E29E4..0x801E2A24`): `197` a step-`4` pass. The gate takes the
  RAM's yaw back over the display lag's passes on both, which gives the engine pass that the
  screen shows. `gimard_burning_attack`'s RAM reads `1497`, five passes past the `0x200` seat;
  taken back on the swing alone it gave `1113`, eight units past the engine's pass at
  `1103`, and the
  gate waited one more pass.
- **Stream poll.** The arm waits on `FUN_8003F2B8(1)` while the CD drive reads the creature
  stream. That took four vsyncs in one PCSX-Redux cast and more than twenty in the Mednafen
  state `nova_summon_mid_cast`. The engine's stream is already loaded, so its arm ends on
  the first tick. The flash ages through the wait, so gating on its age would place the
  frame past the arm, with the spawns and camera of the following arm.
- **Walk arm.** The phase byte only shows that the arm has started. If the engine's walk
  arrives sooner, it leaves the arm first, and the frame is then taken at that exit. The
  displayed frame's yaw is the RAM's, taken back by the display lag. The swing moves once
  per battle pass, so the lag is the two passes' own steps (`display_pass_steps`), not
  twice the history's:
  `gimard_burning_attack`'s clamped history ran step `4`, and taken back eight vsyncs the creature
  is on its cloud.
- **Side-band wait.** PROT 0930's arm 2 waits on the side-band applier
  stage `ctx[+0x276]`, not on the CD poll. The flash, and the sparkle volleys that its
  looping record keeps spawning, continue through that wait (`horn_summon_mid_cast`: three
  volleys, the flash 28 vsyncs into the
  sustain), so the flash still places the frame; the replay instead keeps the engine in the
  capture's arm (`ModuleCamState::sideband_busy`). Taken on the arm's first tick the frame
  scores `.121`. If the replay runs on to the flash's age, it reaches arm 4, whose wisps
  retail has not spawned yet.
- **Countdown arms.** `shiny_refactor_gimard_plus35` is arm 9 at countdown
  `928`, some 16 vsyncs into the arm, after the breath has grown. The display
  lag is added back as for the other gates.

### Displayed flash

Retail double-buffers its packet pools, so while the CPU builds frame `N` the display shows
`N - 2`. Of the flash's two full-screen `POLY_F4` packets, one has the block's value and the
other the value one step earlier, and the displayed frame is one step older than that. A step is
the frame step `*(0x1F800393)`, `2` or `3` vsyncs through the band, rebuilt from the
frame-duration history at `0x80084098` because the scratchpad is not in a main-RAM image. The
flash on screen is therefore `2 * step` vsyncs younger than the block says (a block at `178` shows
`123`). The RAM channels are sampled on the block's age, and the image gate subtracts the
lag (`RetailBattle::display_phase_gate`). Without that, a flash-in that ramps by `12.75` a
vsync shows a white screen that the retail frame does not have.

### Camera during the cast

| States | Camera set by | Engine |
|---|---|---|
| `0x33` / `0x34` | the band: a low camera pitched up at the caster (`FUN_801DC0A0` case `0x12`), so the upper, darker half of the backdrop fills the frame. There is no separate darkening pass | `battle_cam_script::summon_cast_framing` |
| `0x35` / `0x36` | the slot-B module, which frames the creature (actor slot 7) and paces its arms on its own countdown ([`cast-module.md`](../../subsystems/cast-module/camera.md#the-module-owns-the-camera-and-the-bands-length)) | per module, below |

- **Pacing director ported (PROT 0903, 0905, 0908).** The module sets the band's length, so the
  capture is also gated on `ctx[+0x279]`. A walk arm is gated on its entry and not on how far the
  creature has walked, so a mid-walk capture reads its `camera` against the framing from which the
  walk starts.
- **Whole-chain director** (the summon creatures). It paces the band in the same way, with the
  same gate.
- **No director.** The camera stays in case 6 on the caster through `0x35` / `0x36`, and
  the
  `camera` score of the capture shows the difference. The one `0x35` capture of that kind
  left is PROT 0913 (Nova), whose opening arms wait on the creature's CD read.

The module places the creature relative to caster and victim, so a fight whose engine seats differ
from retail's also differs in the creature focus.

Known image differences on a mid-cast frame: in retail the caster's name plate is drawn over the
flash, where the engine's flash covers it, and the engine captions the spell name over the caster.

### The backdrop weight in the close-up

The close-up darkens the stage in step with its camera. Case `0x12` of the camera driver
runs on every pass of `0x33` / `0x34`: the driver's prologue adds `step * 8` to the accumulator
`ctx[+0x87C]` (`0x801DC120..0x801DC138`) and the case raises the latch `ctx[+0x243]`
(`0x801DCCFC`). The depth-cue pass `FUN_80050120` runs later in the same frame-driver pass (`jal`
at `0x8004712C`, the action SM's at `0x80047048`) and adds `step << 6` to the backdrop pair's
weight `+0x78`. The weight is therefore eight times the accumulator until it reaches its ceiling,
and every close-up state below the ceiling holds the pair that way:

| State | Accumulator | Weight |
|---|---|---|
| `theeder_summon_mid_cast` | `72` | `576` |
| `gimard_summon_start` | `160` | `1280` |
| `juggernaut_summon_mid_cast` | `240` | `1920` |

The gate aligns the engine's accumulator to the displayed frame's, and the image child's
weight is set to eight times that value, up to the RAM's ceiling
(`RetailBattle::displayed_backdrop_cue`, `LEGAIA_BATTLE_BACKDROP_CUE`). A replay whose passes ran
on other steps stops a vsync or two aside of the capture, and a weight that reached its ceiling
inside the display lag does not say where the displayed pass stood. `gizam_summon_mid_cast` 
has accumulator `280` on the `0x800` ceiling. On screen the accumulator was `232` and the
weight `1856`. The replay drew `1920`, which made a sixth of the backdrop one 5-bit step
darker (`.9494` to `.9999`). Grade
`disassembly` + `capture`.

### Yaw that runs on a clock

**Idle orbit.** The orbit's yaw moves by `-2 * step` a pass from whatever azimuth the field left,
so it depends on when the state was saved. When retail's command-flow byte is one on which the
battle tick's orbit runs (`0x1E` / `0x32` / `0x6E` / `0xFE`, `FUN_801D0748` at
`0x801D0784..0x801D07A4`) both sides align it, each only while the orbit sets the yaw
(`BattleCamera::align_orbit_yaw`). The headless seed sets its orbit to retail's yaw before it
samples `camera`, and the image child gets the yaw as `LEGAIA_BATTLE_ORBIT_YAW` and keeps
its orbit there.

**Turning spell shots.** A monster's cast on one of the cast-effect driver's turning cases (`3`,
`5`, `0xE`, `0x10`) aims the yaw a fixed step past the live one every pass, so the yaw depends on
how far the shot has turned since case 6, which the replay's earlier rounds decide. If the shot's
pitch matches retail's, the alignment takes retail's live yaw
(`BattleCamera::align_glide_origin_to`).

### Image child

**The image** comes from `play-window --resume-save <lifted save> --battle <row>
--party <ids>` with the retail stage variant. A fight that is in no MAN row passes its
formation cell instead (`--battle cell:s:b4`). That is the same card-load resume as on the
headless side, so the frame shows retail's party (levels, equipment and the battle meshes
assembled from it, the HP / MP the HUD prints) and not the New Game party that a plain
scene entry gives. It is captured a fixed number of ticks
past the fight's first prompt. The evolved-Cort arrival (PROT 0968) delays the prompt by
some two thousand vsync ticks compared with an ordinary opening (its countdowns drain by
the frame step a pass, so one a tick), and the headless side waits long enough for that. A
battle capture whose
retail frame is a fade is not imaged, and its reason is in the report.

- **Patched discs.** Such a capture is imaged like any other, and its `image` detail names the
  resident patch. A party-swap build draws its own battle models, so the Delilas captures' fighter
  is the patch's mesh where the engine draws the unpatched member. With the capture's
  `resident_disc` found, the engine assembles the swapped mesh from the patched player files, and
  that difference is gone.
- **Guests.** A party whose present list names a seat that the save window's roster does not have
  (a guest combatant) reads as a short engine party in `battle_party`.

### Theeder's creature and rows

**Creature.** PROT 0904 (Theeder) places its creature once, on arm 4, half a unit short of the
victim along the caster's line, and its sweep then knocks the victims back. In a capture
past the sweep (`theeder_summon_value_rows_rising` / `_parked`) the victim is where the
beam left it, and the position ring (24 passes) does not reach back to the hit. A replay
seeded on the
captured ground placed the creature `380` units off retail's. The capture still has the
creature's position: slot 7's `+0x34` / `+0x38` and facing `+0x46`. The seed passes all of
it (`BattleState::summon_seat_seed`, `LEGAIA_SEAT_SUMMON_SEAT`), and puts the victim back
half a unit
along the seat's facing (`RetailBattle::inflight_ground`), so the replayed knockback starts where
retail's did. Both apply only in `0x35` / `0x36`, where the module phase byte is the module's.

**The other victims.** The sweep knocks back the whole row, each Gilium on the pass on which the
ray reaches it. Seeded where the capture has them, the other two were knocked back a second time
and were about `400` units past retail's (`_parked`: `(-1544, 63)` against `(-1169, -62)`), their
reaction clips on other cursors. Both captures were stepped from `theeder_summon_mid_cast`, the
same cast in `0x33`, before every hit, and give it as their `cast_ground_source`. The
corpus reads
that state's grounds (`RetailObs::seat_cast_ground`, the report's `cast_ground_source` detail),
and the replay puts every combatant on them.

**The displayed ground.** Seeded on the right grounds, the replay still knocks the victims back
on its own passes, and stands them a few units to tens of units off the frame on screen
(`theeder_summon_value_rows_rising`'s Gilium `$2` at `(-1033, -108)` where retail's RAM has
`(-1025, -110)`; Palma's victims up to `100` units off). Each seat's position ring `+0x4C` holds
one live pair a pass, so in the module band (`0x35` / `0x36`) the harness reads every live
monster's pair two slots back (`RetailBattle::module_band_ground`) and the image child stands the
victims there on the captured frame (`LEGAIA_BATTLE_MODULE_GROUND`). `palma_summon_mid_cast`
`.9733` to `.9922`, the Theeder rows `.9801` / `.9806` to `.9890` / `.9879`; no other summon still
moves. `LEGAIA_DIAG_NO_MODULE_GROUND` turns it off.

**The struck heading.** Arm 12 turns each seat it strikes to face the creature, once, on the hit
(`0x801F7E58..0x801F7E7C`), and the knockback runs along that heading. The bearing is taken from
where the seat stands on the hit pass. The other two Gilium are struck where the seed stands them
and the replay stores retail's headings (`1420`, `1268`). The latched victim in seat 5 is already
sliding by then: the replay strikes it at `(61, 69)`, sixteen units from its seed, and stores
`1624`, where the capture has `1632`, the bearing from about ten units further along the same
slide. The ground seat therefore has a struck monster's heading `+0x46`
beside its pair (`RetailBattle::module_band_struck_facing`): nothing turns the seat again inside
the display lag, so the RAM's word is the frame's. `theeder_summon_value_rows_parked` `.9879` to
`1.0000`, `_rising` `.9890` to `.9974`; no other module-band still moves.

What carries the victim before its hit is the separation pass. The caster and the latched victim
stand inside each other's reach (`FUN_80050BB8`, `(r_a + r_b) / 6` between body pairs), and each
pass parts them equally and oppositely: between the cast's `0x33` state and the rows the caster
has moved `(-22, -23)` in the capture, which puts the victim at `(73, 76)` on its hit, and the
bearing from there is `1632`. The replay parted the pair `(10, 16)`. A body pair is the live pair
plus the pose's centroid, so how far a pair is pushed follows where the idle sway stands, and a
capture past the hits holds no idle cursor to wind back. The idle seeds are therefore taken from
the cast ground source where a capture names one (`RetailBattle::cast_idle`): that state's
cursors, less the advance the replay makes as far as that state's phase. With the heading left to
the replay the two stills read `.9956` and `.9960` on those seeds (`.9890` and `.9879` on the
capture's own), so the sway is most of the difference and not all of it, and the heading seat
stays. What is left of `_rising`, three patches of about sixty pixels each on that body, is not
its cursor: the ring's `552` is the peak of a sweep.

**Value rows.** A row-aimed cast's value window opens each row's name plate (records `0x60..`) and
its value record (`0x5C..`) on one frame (`0x801E8128..`). The seed lists the plates' glides still
in flight, and the host uses their elapsed for the rows' glide too (`MultiReadout::age`). 
Without this, the rows on `theeder_summon_value_rows_rising` were two frames younger (each
value `20` px further from its rest, the first row left of retail's and the others right).
With it the frame scores `.916` instead of `.842`. Whether the replay opens the window late
against the
gate is not measured. The rows' sides are the records' own: `0x5C` / `0x5D` spawn right of their
rest and `0x5E` / `0x5F` left of it, which the port's one-sided glide missed.

**Gate.** Arm 13 (the retract) is placed by the trail count `0x801F91FC`
(`PhaseGate::trail_count`, the `r<n>` suffix) and arm 14 by the settle word `0x801F9204`
(`PhaseGate::module_countdown`, as PROT 0903's arms). With both,
`theeder_summon_value_rows_rising` scores `.648` (`.403` without) and `_parked` `.876` (`.614`),
with the same camera as retail; the remaining difference was the victims' ground. The
retract drops the count by one
a pass, so the displayed frame drew two more fan entries, and `display_phase_gate` adds
`DISPLAY_LAG_PASSES` to `trail_count`. On the RAM's count, the rising frame's rows had finished
and the `DAMAGE` word was up, where retail's first row (`x = 92`, gliding in from the left) was
still `40` short of its rest. The retract fan in retail's ordering table on the rising
frame is visible in neither framebuffer.

**Emulator.** Both are Mednafen states, and the engine's arm steps for the cast are PCSX-Redux's
(`cast_module_frame_step`: `4` on arms 5 to 14, where the voice clip's stop watch takes two thirds
of PCSX-Redux's CPU) against the `2` and `3` that mednafen ran. The step is not the cause of the
remaining difference: on a console's CD response time (`LEGAIA_BATTLE_CD_TIMING=console`, whose
arm table reads `2` there), `rising` scores `.804` and `parked` `.913` against `.842` and `.916`.
The child of a Mednafen state runs Mednafen's own timing ([emulator
timing](../emulator-timing.md#cd-response-psxcdccpp)), whose recording of this cast runs arms 5 to
14 at `3`, `1`, `1`, `1`, `2`, `2`, `2`, `2`, `3`, `3`; the two frames read `.842` and `.916`
there too.

## The track word in battle

Retail's track-select word `0x8007BAC8` keeps the field track through a fight: every catalogued
battle state has a field or overworld id there, never the battle theme, which is started without
the op-`0x35` store. The engine routes its battle swap through the start event that its field
scripts use, so its copy of the word reads the battle theme. The `bgm` channel therefore compares
the track that the engine stashed to resume (`World::audio.field_bgm_resume`), or its word itself
when the fight took no swap (a battle sound set of `-1`).

### Scripted fights

A scripted boss's event starts its theme with op `0x35` sub-op `9` just before the fight and
selects the battle sound set with sub-op `7`, and the retail word holds that theme:

| Record | Starts | Selects |
|---|---|---|
| `korb3`'s Gaza record | `2028` | `-1` |
| `jouine`'s Cort record `P2[5]` | `2071` | `8` |

The seed enters the scene fresh and forces the formation without running the event, so it replays
the record's words instead: the last start before the record's `3E FF <row>`, the control words
after it, and the last sound-set selection (`World::replay_scripted_battle_score`, read off the
MAN by `man_field_scripts::walk_battle_entry_scores`; `play-window --battle` replays the same
words). Each goes through the field VM's own op-`0x35` handler. The replay applies only where the
state shows that the record ran: every system flag that it raises before the entry op is
set (`World::scripted_battle_record_ran`), so a random roll that lands on a boss's row
keeps the
field's word.

### Records without their own track

If a record starts no track, the fight uses the track of the record that spawned it.
`nilboa`'s entry script `P1[0]` has two
arms on each duel-return marker. Its install slice picks the track (`74 <marker>` to a
`35 <id> 01` at `+0x2C..+0x61`), and its per-frame body consumes the marker and spawns the record
that continues the story (`74 <marker>` / `64 <marker>` / `44 <flat>` at `+0x4A4..+0x4D1`):

| Marker up at entry | Track | Spawns |
|---|---|---|
| `0x477` | `4096` | `P2[22]`, which enters the Lu duel (row `30`) |
| `0x478` | `4096` | `P2[23]`, which enters the Gi duel (row `31`) |
| `0x479` | `2028` | `P2[24]` |
| `0x47A` | pause | `P2[25]` |
| none | `2054` | nothing |

Each duel record raises the *next* marker immediately before its `3E FF` and starts no track
itself; it only selects a sound set, `-1` for Lu and `4` for Gi. The word during a duel is
therefore the `4096` that the spawning arm set on the return from the duel before it, while
the marker in the capture is the fight's own. That marker is one of the fight's [entry
latches](divergence-field.md#a-pre-fight-flag-runs-the-entrys-post-battle-branch), so the
seed's entry does not see it and takes the no-marker arm (`2054`). An entry with the marker
set would be a return from the wrong fight (`0x478` picks `4096` by coincidence, `0x479`
picks `2028`).

The replay reads this link from the disc instead. If a record starts no track before its
`3E FF`, its words begin with the start that its spawner runs under the flag that guards
the spawn (`man_field_scripts::spawn_flag_arm_words`: the
test whose taken target sits within two instructions of the `44`, then the
op-`0x35` run at the taken target of that flag's other test in the same
record). The Lu and Gi duels replay `4096` and then their own sound set, and
`nivora_duel_pre_plasma_strike` and `nivora_duel_mid_blazing_slash` have retail's word. See
[audio](../../subsystems/audio/bgm-scene-entry.md#the-battle-sound-set-picks-the-fights-track).

The replay cannot find the word if no flag test connects it to the fight's record. That
happens when an earlier record started the track and the fight's record was reached by a
walk or a talk and not by a spawn.
