# Battle states: replayed casts and the track word

Part of the [retail comparison corpus](../retail-compare.md): summon-band captures replayed rather than parked, and the BGM track word in battle.

## Replayed casts

A capture taken inside the summon band is replayed rather than parked. That
means a party seat (`ctx[+0x13]`) on action-SM state `0x32..=0x36` with a spell
id queued at `+0x1DF`, or on the Done band it hands on to (`0x37` / `0x38`,
`0x50..=0x52`) with its category `2` still committed.

**The seed.** The engine is handed that cast (`World::battle.inflight_seed`,
target byte `+0x1DD`), dispatched the moment the first command prompt opens:

- the target byte is the one the seed read, not always the capture's. The magic
  band rewrites a group code in place once one combatant is left on that side:
  `8` becomes the lone member's slot `ctx[+0x24A] - 1` (`0x801E431C`), `9` the
  lone monster `ctx[+0x24B]` (`0x801E42D0`). The seed tests the byte once, and a
  party-wide cast seeded on the slot opens the readout bar, which retail's seed
  on `8` never does. So an all-allies spell whose byte reads the lone member's
  slot is replayed on `8` (`seed_target_code`; `evolved_0x91_midcast`, Holy
  Eyes from a lone Vahn). The `9` arm is replayed as read. A target that resolves
  to the caster itself (its own slot, or a side's code with the caster that side's
  lone survivor) skips the cast begin's facing store (`0x801E4350`), so the replay
  seats the caster's heading from the capture as it does a spent seat's: Holy Eyes'
  Vahn keeps the `34` his last turn left, which the module's yaw subtracts
  (`camera` `.991` to `1.000`);
- the capture's MP charge is credited back, so the band's own debit lands on the
  captured figure;
- the seed carries every combatant's live `+0x34` / `+0x38` pair
  (`InflightCastSeed::ground`, the `;x:z,...` tail of `LEGAIA_BATTLE_INFLIGHT`),
  applied at the dispatch. Retail walks nobody home after an action
  ([battle-action.md](../../subsystems/battle-action.md#where-an-action-leaves-its-combatants)),
  so the cast close-up frames wherever earlier actions left the caster. Nothing
  in the summon band itself moves the caster;
- the headless seed seats the creature unrendered
  (`World::seat_summon_creature_unrendered`, from the session's frame tail).
  With no creature seated PROT 0903's walk arm passes on its first tick and folds
  the hit there, so a capture mid-walk (`gimard_burning_attack`, victim still at
  full HP) would read the victim dead.

**The gate.** The session runs to the capture's **phase**, not a fixed settle.
`phase` compares the action-SM state as well, and `play-window` captures on the
same predicate (`LEGAIA_BATTLE_INFLIGHT`, `LEGAIA_CAPTURE_GATE`), stopping its
tick loop the frame it holds. The state byte alone names only a span's first
vsync, so each kind of capture adds the clock that places it inside:

| Capture | Extra clock | `LEGAIA_CAPTURE_GATE` suffix |
|---|---|---|
| Full-screen flash up | the flash's age in vsyncs (`FadeState::age_vsyncs`); for a `0x35` flash-out whose spawn step the sustain word gives, the age past its spawn pass ([below](#the-flash-outs-spawn-pass)) | `:<step>` on the age |
| `0x33`, no flash yet | caster committed clip `9` and close-up accumulator `ctx[+0x87C]` (`BattleCamera::close_up_accum`) reached retail's | `a<acc>` |
| PROT 0903 walk arm (`11`) | yaw base `ctx[+0x6DA]`, which the arm swings `6 * scalar` a vsync from `0x200` and the action SM's prologue drifts beside it ([below](#the-walk-arms-yaw-is-two-clocks)) | `y<yaw>` |
| PROT 0903 countdown arms (`1..=10`) | module countdown word `0x801F7960`, draining `scalar` a vsync (`ModuleCamState::countdown`) | `c<count>` |
| Done band `0x51` / `0x52` | hold countdown `ctx[+0x6D8]` (the pad-driven plan's `DoneHold`): `0x3C` frames, or `0x96` behind a magic level-up banner | `d<timer>` |
| `0x35` / `0x36` under a ported pacing director | module phase byte `ctx[+0x279]` (`PhaseGate::module_phase`) | `m<phase>` |
| On a module's stream-poll arm (`cast_module_camera::stream_poll_arm`: PROT 0910 / 0913 arm 2) | the band's word where the pacer ring still holds its opening, the engine waiting out its own drive's read on the arm (`nova_summon_mid_cast` `exact` `.999`, `.562` on the arm's first tick); else the engine's tick on the arm (`PhaseGate::stream_wait`) | `m<phase>,s` |
| On a module's side-band wait arm (`cast_module_camera::sideband_wait_arm`: PROT 0930 arm 2) | the flash's age, with the engine's arm held busy until it gets there (`PhaseGate::sideband_wait`, `steer`) | `m<phase>,h` |
| `0x35` with the band's opening still in the pacer ring | the passes' own steps since the opening (`PhaseGate::band_steps`), and for the displayed frame the band's word two passes back (`PhaseGate::band_word`) | `b<steps>,w<word>` |
| `0x35` no older than the display lag | neither arm nor wait: the screen still shows the white the band opens on | - |
| `0x33` / `0x34` on the invoke clip | the close-up's yaw less twice its accumulator, aligned within a unit (`PhaseGate::yaw_trail`) | `t<trail>` |

Notes on the rows:

- **Flash.** Retail's flash is a SCUS fade actor (tick word `FUN_80025000` at
  `+0x0C`, not done, kind `1`, id `1`), told apart from a creature's own fades
  by its per-frame delta. Its `+0x7C` block's countdowns give its age:
  `delay0 - delay` in the start delay, `delay0 + duration0 - duration - 1` once
  landed (the landing frame steps both).
- <a id="the-flash-outs-spawn-pass"></a>**The flash-out's spawn pass.** The
  fade actor ticks on the pass that spawns it: the action SM runs inside the
  battle frame driver `FUN_80046A20`, the head node of actor list
  `0x8007C34C`, and `FUN_80024E80` links the fade at that list's tail, which
  the same walk reaches. So the age carries the spawn pass's step, and that
  step is the frame cost's, which the replay's cadence does not reproduce;
  every other clock of the band (the sustain word, the module's camera
  walker, the cast's cues) starts on the pass after. The `0x34` pass arms the
  sustain word `ctx[+0x6D8]` to `0x78` beside the spawn and each `0x35` pass
  drains it by its step, so `age - (0x78 - word)` is the spawn step where it
  reads `1..=4` (a module that reseeds the word leaves something else, and
  the gate keeps the whole age). The gate then compares both sides' ages past
  their own spawn passes. `zenoir_summon_mid_cast` spawned on a step-`1`
  pass, the replay on a step-`2` one: on the whole age the frame stood a pass
  early (`camera` `.98`, the cast channel's voice past its fit window).
- **Accumulator alignment.** Either `0x33` / `0x34` gate also carries
  retail's accumulator as a value to align to, not to wait on (`k<acc>`,
  [an ease-out camera carries its history](battle-camera-ease.md)).
- **Invoke clip.** `0x33` runs until the clip's first effect record fires. The
  clip's commit zeroes the accumulator, which then gains `8` a vsync. The
  framing prologue adds its `8` on the commit frame itself, so the accumulator
  reads `8 * (frames since the commit + 1)`; counting frames instead is one
  vsync late, which on a capture taken on the band's last `0x33` frame is a gate
  never met.
- <a id="the-walk-arms-yaw-is-two-clocks"></a>**The walk arm's yaw is two clocks.** Arm 11 adds
  `6 * step * scalar` to `ctx[+0x6DA]` a pass (`lbu 0x7F` / `lbu 0x69` off
  `0x1F800314`, `0x801F73C8..0x801F7400`), and the action SM's prologue adds
  `max(1, 4 * step / 3)` to the same word on the same pass
  (`0x801E29E4..0x801E2A24`): `197` a step-`4` pass. The gate takes the RAM's
  yaw back over the display lag's passes on both, so it names the engine pass
  the screen shows. `gimard_burning_attack`'s RAM reads `1497`, five passes
  past the `0x200` seat; taken back on the swing alone it named `1113`, eight
  units past the engine's pass at `1103`, and the gate waited a whole pass
  more (`image` `.742` to `.912`).
- **Stream poll.** The arm holds on `FUN_8003F2B8(1)` for as long as the drive
  takes the creature stream's read - four vsyncs in one PCSX-Redux cast, more
  than twenty in `nova_summon_mid_cast`'s Mednafen state - while the engine's
  stream is resident and the arm passes on its first tick. The flash ages on
  through the wait, so its age would place the frame past the arm: on the
  following arm's spawns and camera instead of the wait's frame.
- **Walk arm.** The phase byte only names the arm's entry. An engine walk that
  arrives sooner leaves the arm first, and its exit is then the frame taken.
  The displayed frame's yaw is the RAM's taken back by the display lag; on the
  battle-frame cadence the swing moves a pass at a time, so the lag is the two
  passes' own steps (`display_pass_steps`), not twice the history's:
  `gimard_burning_attack`'s clamped history ran step `4`, and taken back eight
  vsyncs the creature stands on its cloud (`.783` to `.846`).
- **Side-band wait.** PROT 0930's arm 2 waits on the side-band applier
  stage `ctx[+0x276]`, not on the CD poll. The flash and the sparkle volleys
  its looping record keeps seating run on through that wait
  (`horn_summon_mid_cast`: three volleys, the flash 28 vsyncs into the
  sustain), so the flash still places the frame; the replay instead holds the
  engine's arm (`ModuleCamState::sideband_busy`) while it stands on the
  capture's arm. Taken on the arm's first tick the frame read `.121`, and
  left to run on to the flash's age it reached arm 4, whose wisps retail has
  not seated yet.
- **Countdown arms.** `shiny_refactor_gimard_plus35` is arm 9 at countdown
  `928`, some 16 vsyncs into the arm, after the breath has grown. The display
  lag is added back as for the other gates.

**The frame and the RAM are not the same instant.** Retail double-buffers its
packet pools, so while the CPU builds frame `N` the display scans out `N - 2`.
Of the flash's two full-screen `POLY_F4` packets, one carries the block's value
and the other the value one step earlier, and the displayed frame is one step
older than that. A step is the adaptive frame step `*(0x1F800393)` - `2` or `3`
vsyncs through the band, rebuilt from the frame-duration history at `0x80084098`
since the scratchpad is not in a main-RAM image. The flash on screen is
therefore `2 * step` vsyncs younger than the block says (a block at `178` shows
`123`). The RAM channels are sampled on the block's age; the image gate takes
the lag off (`RetailBattle::display_phase_gate`). Scored the other way, a
flash-in ramping by `12.75` a vsync reads as a white-out the retail frame never
shows.

**Who owns the camera.**

| States | Owner | Engine |
|---|---|---|
| `0x33` / `0x34` | the band: a low camera pitched up at the caster (`FUN_801DC0A0` case `0x12`), so the upper, darker half of the backdrop fills the frame. There is no separate darkening pass | `battle_cam_script::summon_cast_framing` |
| `0x35` / `0x36` | the slot-B module, which frames the **creature** (actor slot 7) and paces its arms on its own countdown ([`cast-module.md`](../../subsystems/cast-module.md#the-module-owns-the-camera-and-the-bands-length)) | per module, below |

- **Pacing director ported (PROT 0903, 0905, 0908).** The band's length is the
  module's, so the capture is gated on `ctx[+0x279]` too. A walk arm is gated on
  its entry, not on how far the creature has walked, so a mid-walk capture reads
  its `camera` against the framing the walk starts from.
- **Whole-chain director (the summon creatures).** It paces the band like
  the pacing directors above, so the capture is gated on `ctx[+0x279]` too.
- **No director.** The module keeps case 6 on the caster through `0x35` /
  `0x36`, and its capture's `camera` reads that gap. PROT 0913 (Nova), whose
  opening arms wait on the creature's CD read, is the one `0x35` capture of that
  kind left.

Where the creature stands is the formation's: a fight whose engine seats differ
from retail's reads the difference in the creature focus too, since the module
places the creature relative to caster and victim.

Known image differences on a mid-cast frame: the caster's name plate draws over
retail's flash where the engine's flash covers it, and the engine captions the
spell name over the caster.

**The idle orbit.** The orbit's yaw is a clock (`-2 * step` a pass from
whatever azimuth the field left), so an unaligned prompt sample reads the
capture instant, not the scene. When retail's command-flow byte is one the
battle tick's orbit runs on (`0x1E` / `0x32` / `0x6E` / `0xFE`, `FUN_801D0748`
at `0x801D0784..0x801D07A4`) both sides align it, each only while the orbit owns
the yaw (`BattleCamera::align_orbit_yaw`): the headless seed sets its orbit to
retail's yaw before it samples `camera`, and the image child gets the yaw as
`LEGAIA_BATTLE_ORBIT_YAW` and holds its orbit there. It is the camera twin of
the field HUD countdown hold.

**The turning spell shots.** A monster's cast on one of the cast-effect
driver's turning cases (`3`, `5`, `0xE`, `0x10`) aims the yaw a fixed step past
the live one every pass, so its endpoint is the same clock: where the yaw
stands is how far the shot has turned from wherever case 6 left it, which the
replay's own earlier rounds decide. With the shot's pitch on retail's, the
alignment takes retail's live yaw (`BattleCamera::align_glide_origin_to`).

**Guests.** A party whose present list names a seat the save window's roster
does not seat (a guest combatant) reads as a short engine party in
`battle_party`.

**The image** comes from `play-window --resume-save <lifted save> --battle <row>
--party <ids>` with the retail stage variant; a fight no MAN row carries passes
its formation cell instead (`--battle cell:s:b4`). That is the card-load resume the
headless side takes, so the frame's party is retail's (levels, equipment and the
battle meshes assembled from it, the HP / MP the HUD prints) rather than the New
Game template a bare door entry seeds. It is captured a fixed number of ticks
past the fight's first prompt. The evolved-Cort arrival (PROT 0968) holds the
prompt back some two thousand vsync ticks longer than an ordinary opening (its
countdowns drain by the frame step a pass, so one a tick), and the headless
side's opening window runs long enough to wait it out. A battle capture whose
retail frame is a fade is not imaged, and its reason is in the report.

A capture made on a patched disc is imaged like any other, and its `image`
detail names the resident patch. A party-swap build draws its own battle
models, so on the retail disc the Delilas captures' fighter is the patch's
mesh where the engine draws the unpatched member; with the capture's
`resident_disc` found, the engine assembles the same swapped mesh from the
patched player files and that part of the distance is gone.

**A seat the cast already placed.** PROT 0904 (Theeder) seats its creature
once, on arm 4, half a unit short of the victim along the caster's line, and
its sweep then knocks the victims back. A capture past the sweep
(`theeder_summon_value_rows_rising` / `_parked`) holds the victim where the
beam left it, and the position ring (24 passes) does not reach back to the
hit, so a replay seeded on the captured ground seated the creature `380`
units off retail's and framed that. The creature's seat is the history the
capture keeps: slot 7's `+0x34` / `+0x38` and facing `+0x46`. The seed hands
it over whole (`BattleState::summon_seat_seed`, `LEGAIA_SEAT_SUMMON_SEAT`;
the arm-4 seat also reads the caster's ground at that pass, which has moved
on too), and puts the victim back where the seat names it, half a unit along
the seat's facing (`RetailBattle::inflight_ground`), so the replayed knockback
starts where retail's did. Both apply only in `0x35` / `0x36`, where the
module phase byte is the module's.

The seat names one victim, and the sweep knocks back the whole row: each
Gilium on the pass the ray reaches it. Seeded where the capture holds them,
the other two victims were knocked back a second time and lay about `400`
units past retail's (`_parked`: `(-1544, 63)` against `(-1169, -62)`), their
reaction clips on other cursors. Both captures were stepped from
`theeder_summon_mid_cast`, the same cast in `0x33`, ahead of every hit, and
name it as their `cast_ground_source`: the corpus reads that state's grounds
(`RetailObs::seat_cast_ground`, the report's `cast_ground_source` detail) and
the replay stands every combatant on them (`RetailBattle::inflight_ground`).
`theeder_summon_value_rows_rising` reads `.914` to `.999`, `_parked` `.908` to
`.999`. A harness seat.

**The value rows ride their plates' glide.** A row-aimed cast's value window opens each row's
name plate (records `0x60..`) and its value record (`0x5C..`) on one frame (`0x801E8128..`). The
seed lists the plates' glides still in flight; the host takes their elapsed for the rows' glide too (`MultiReadout::age`); on the replay's own clock the rows run two frames younger on `theeder_summon_value_rows_rising` (each value `20` px further from its rest, the first
row left of retail's and the others right). A harness seat: the rising frame reads `.916` for
`.842`. Whether the replay opens the window late against the gate is not measured.

The gate places the frame inside the arm by the module's own clocks: arm 13
(the retract) by the trail count `0x801F91FC` (`PhaseGate::trail_count`, the
`r<n>` suffix) and arm 14 by the settle word `0x801F9204`
(`PhaseGate::module_countdown`, as PROT 0903's arms). With both, `theeder_summon_value_rows_rising` reads `.648` (`.403` without) and `_parked` `.876` (`.614`), the camera retail's exactly. What was left after
that was the victims' ground (above); the retract fan retail's ordering table
holds on the rising frame shows in neither framebuffer.

Both are Mednafen states, and the engine's arm steps for the cast are
PCSX-Redux's (`cast_module_frame_step`: `4` on arms 5 to 14, where the voice
clip's stop watch takes two thirds of PCSX-Redux's CPU) against the `2` and `3`
mednafen ran. The frame step is not what holds the two frames: replayed on a
console's CD response time (`LEGAIA_BATTLE_CD_TIMING=console`, whose arm table
reads `2` there), `rising` reads `.804` and `parked` `.913` against `.842` and `.916`.
The child of a Mednafen state runs Mednafen's own timing
([emulator timing](../emulator-timing.md#cd-response-psxcdccpp)), whose recording of this
cast runs arms 5 to 14 at `3`, `1`, `1`, `1`, `2`, `2`, `2`, `2`, `3`, `3`; the two
frames read `.842` and `.916` there too.

The displayed frame's trail count is two above the RAM's. The retract drops the
count by one a pass, so the frame on screen, two passes older, drew two more
fan entries; `display_phase_gate` adds `DISPLAY_LAG_PASSES`
to `trail_count` as it adds the lag to the other clocks. Gated on the RAM's
count, the rising frame's engine stood two passes on, its value rows landed and
the `DAMAGE` word up where retail's first row (`x = 92`, gliding in from the
left) was still `40` short of its rest (`.787` to `.838`). The rows' sides are
the records' own: `0x5C` / `0x5D` spawn right of their rest and `0x5E` / `0x5F`
left of it, which the port's one-sided glide missed (`.838` to `.842`).

A replayed cast is one frame of a cast that runs for hundreds of vsyncs, and
on most summons that frame is the white flash. The
[cast-sequence oracle](../cast-sequence-oracle.md) scores the whole cast frame by
frame instead.

## The track word in battle

Retail's track-select word `0x8007BAC8` keeps the **field** track through a
fight: every catalogued battle state holds a field or overworld id there, never
the battle theme, which is started without the op-`0x35` store. The engine
routes its battle swap through the same start event its field scripts use, so
its copy of the word reads the battle theme. The comparand is therefore the
track the engine stashed to resume (`World::audio.field_bgm_resume`), or its
word itself when the fight took no swap (a battle sound set of `-1`).

**The word is script progress.** A scripted boss's event starts its theme with
op `0x35` sub-op `9` just before the fight and selects the battle sound set with
sub-op `7`, and the retail word holds that theme:

| Record | Starts | Selects |
|---|---|---|
| `korb3`'s Gaza record | `2028` | `-1` |
| `jouine`'s Cort record `P2[5]` | `2071` | `8` |

The seed enters the scene fresh and forces the formation without running the
event, so it replays the record's words instead: the last start before the
record's `3E FF <row>`, the control words after it, and the last sound-set
selection (`World::replay_scripted_battle_score`, read off the MAN by
`man_field_scripts::walk_battle_entry_scores`; `play-window --battle` replays
the same words). Each goes through the field VM's own op-`0x35` handler.
The replay stands only where the state says the record ran: every system flag it
raises before the entry op is up (`World::scripted_battle_record_ran`), so a random
roll that lands on a boss's row keeps the field's word.

**A record that starts no track fights under its spawner's.** `nilboa`'s
entry script `P1[0]` keys two arms on each duel-return marker. Its install
slice picks the track (`74 <marker>` to a `35 <id> 01` at `+0x2C..+0x61`), and
its per-frame body consumes the marker and spawns the record that carries the
story on (`74 <marker>` / `64 <marker>` / `44 <flat>` at `+0x4A4..+0x4D1`):

| Marker up at entry | Track | Spawns |
|---|---|---|
| `0x477` | `4096` | `P2[22]`, which enters the Lu duel (row `30`) |
| `0x478` | `4096` | `P2[23]`, which enters the Gi duel (row `31`) |
| `0x479` | `2028` | `P2[24]` |
| `0x47A` | pause | `P2[25]` |
| none | `2054` | nothing |

Each duel record raises the *next* marker immediately before its `3E FF` and
starts no track itself - it only selects a sound set, `-1` for Lu and `4` for
Gi. So the word a duel holds is the `4096` its spawning arm parked on the
return from the duel before it, while the marker the capture holds is the
fight's own. That marker is one of the fight's
[entry latches](../retail-compare.md#a-pre-fight-flag-runs-the-entrys-post-battle-branch), so the
seed's entry does not see it and takes the no-marker arm (`2054`); landing
with it up would return from the wrong fight (`0x478` picks `4096` by
coincidence, `0x479` picks `2028`).

The replay reads the chain off the disc instead. A record whose run to its
`3E FF` holds no start opens its words with the start its spawner runs under
the flag that guards the spawn (`man_field_scripts::spawn_flag_arm_words`: the
test whose taken target sits within two instructions of the `44`, then the
op-`0x35` run at the taken target of that flag's other test in the same
record). The Lu and Gi duels replay `4096` and then their own sound set, and
`nivora_duel_pre_plasma_strike` and `nivora_duel_mid_blazing_slash` hold
retail's word. See
[audio](../../subsystems/audio.md#the-battle-sound-set-picks-the-fights-track).

**What the replay cannot reach** is a word chosen by a beat no flag test ties
to the fight's record: a track an earlier record started that a later one,
reached by a walk or a talk rather than a spawn, fights under.
