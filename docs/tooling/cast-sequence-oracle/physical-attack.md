# Cast-sequence oracle: a monster's physical attack

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the `--physical` film and a party strike's damage.

`--physical` records the strike that is already in progress in a save state, instead of injecting a cast.
The `battle_*_strike` states each hold a monster eight vsyncs into its strike loop `0x1E`:

```bash
scripts/ci/cast-sequence.py --physical --state battle_korb2_warhalf_strike --every 8
```

- **Retail.** `LEGAIA_PHYSICAL=1`: the probe loads the state and records from its first vsync
  to past the Done band.
- **Engine.** The child keeps the state's own pad drive, so its strike is the round
  `BattleDrive::reached` accepts, and starts recording on that gate
  (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). `LEGAIA_DIAG_CAPTURE_TICK` pushes the child's frame past
  the recording. The first `0x1E` can belong to an earlier round, because the drive replays rounds until its target
  and clip match. A recording started there shows a strike that does not land. A retail recording whose first row has already left the state (`cam.csv` differs
  from the seated pose) is a pass ahead of the gate tick, so the score drops the engine's leading
  rows on that pose (`--engine-skip`, counted by the driver). A strike's camera sweeps fastest in
  that opening: one step of skew costs its `0x1E` segment about `.08` of `within`.

## Values set at the gate

The *gate* is the moment in the engine's replay that corresponds to the save state. The engine
reaches it by playing the fight, so the values below can differ from the state's and are copied
from it. They are harness seats and don't change a rule of the engine. See also [the gate of a
physical film](camera.md#what-a-physical-films-gate-stands-on).

- **Frame phase.** A recording can start in the middle of the state's frame, while the engine's
  gate tick has just opened one and shows its next pass a whole step later. The driver counts the vsyncs to the
  recording's first change of pose (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`), and the child opens its
  next frame that many ticks after the gate (`World::seat_gate_frame`), keeping the
  frame's id. A replay that reached the gate on another step than the recording's takes the
  recording's for that frame, and the next takes the step of the seated cost ring.
- **Effect pool.** The child stands the pool on the RAM's children
  (`LEGAIA_SEAT_EFFECT_CHILDREN_RAM`) and live masters (`LEGAIA_SEAT_EFFECT_MASTERS_RAM`), not
  on the displayed frame's list the still seats
  ([retail-compare](../retail-compare/battle-effects.md#the-effect-pools-billboards-are-stream-history)).
  The driver hands both on as `LEGAIA_SEAT_EFFECT_CHILDREN` / `LEGAIA_SEAT_EFFECT_MASTERS` (an
  empty masters' list when none is live), and the child seats them where it lets go of the drive
  at the gate, beside the ground and the cost ring: a gate film never meets the still's capture
  phase. The displayed frame's list takes each child back the display lag's sweeps and drops
  every child born inside the lag, so it is short of the pool the next passes walk
  (`battle_jou_cort_181_strike` holds `128` live children, its displayed list `104`). A master
  the state caught mid-release spawned before it, and the walker `FUN_801E0080` seeds the
  children it still owes with no call of the spawn API `FUN_801DFDF0`, so no replay brings them.
  Its slot (`+0x1010 + 0x1C` a slot) names its effect by the record pointer `+0x18`
  (`pack1[id] + 4 + 14 * cursor`, `0x801DFF3C..0x801DFF48`, `0x801E041C..0x801E0438`), and a
  `flags & 1` id carries the planar legs the spawn scribbled into its records. Seated, the
  `battle_noaru_songi_strike` passes draw retail's own child count frame for frame. The seated
  master's children draw their mirror bits from `rand()` as retail's walker does, so such a film
  runs on another stream after its gate.

  A film that begins on a cast takes the pool from the same RAM when the cast opens within
  `POOL_SEAT_VSYNCS` of the state. The state is a few passes older than that film's first
  frame, so the seated pool is walked the sweeps retail ran in between
  (`LEGAIA_FILM_POOL_SWEEPS`) without spending the stream's words. Dust from an earlier turn,
  still settling as the cast opens, stands where retail's does: `deene_garnet_pre_heal__2E`.
- **Hit effects and numerals.** A state saved inside a hit holds its ray burst, its sparks and
  its numeral on their own ages, where the replay lands the hit on another pass from another
  point. The child takes the RAM's effect-script parts with their program words
  (`LEGAIA_FILM_ACTION_FX_PARTS`, `World::seat_film_action_fx_parts`) and the numeral ring's
  timers (`LEGAIA_FILM_POPUPS`, `BattleHud::seat_popup_ring`) at the gate. A state with none
  retires the replay's, and the gate's own pass steps neither again: the RAM's have had that
  pass. Two leftovers go with them. A numeral whose timer ran out on the state's newest pass
  is out of the live ring but was still drawn on that pass, so the opening frame seats it for
  one draw (`state_popup_ring`). The readout `FUN_801DF6B8` also runs ahead of the pose decode
  that stores the struck body's display trio, so where the recording shows that store still
  to come, the numeral carries the trio the state holds. A burst the replay has queued but not yet dealt is dropped,
  since the seated parts already hold it.
- **The after-image ring.** A film that opens inside a swing draws its first ghosts off the
  passes behind the gate, which the replay's ring holds from its lead-in. The gate seats the
  history the state's RAM holds, a slot a pass (`LEGAIA_DIAG_FILM_GHOST_RING`,
  `state_ghost_ring` in `cast-sequence.py`): the cursor `+0x17A`, the live pair `+0x4C` and
  the ring id `+0x1FB`, for the slots of the clip the body still plays. The still's own seat
  (`LEGAIA_SEAT_GHOST_RING`) holds the displayed frame's two depths only
  (`nilboa_gi_delilas_strike` reads `.9996`).
- **Stage cue and near-camera ghosts.** The still's seats for both wait for
  the captured tick, which a film never takes. The gate sets the backdrop pair
  to the RAM's own weight (`LEGAIA_FILM_BACKDROP_CUE`; otherwise
  `uru2_nurga_heal`'s sky opens half again as bright), and the ghost bits of
  `+0x08` on the RAM's (`LEGAIA_FILM_GHOSTS`): the gate pass's test reads the
  replay's camera, so a body beside the seated pose draws solid for a pass. The
  ground grid's ambient base takes the RAM's too (`LEGAIA_FILM_AMBIENT_BASE`,
  the base word `ctx[+0x890]` that `FUN_80050120`'s ramp steps, with the colour
  it stores), and the still's displayed-frame seat
  (`LEGAIA_BATTLE_AMBIENT_BASE`) is dropped: it is stood on every tick the gate
  holds, which pinned a monster magic's dimming ground on its displayed value.
  Seated on the stored colour alone, the first pass stepped the replay's own
  word: `nilboa_aluru_v2_aluru_cannon`'s ground stood a step bright for three
  passes.
- **Plates.** A state saved inside the action's opening glides holds the actor plaque and the
  target plaque part-way along (`ctx[+0x11B4]`'s records). The replay raised them on its own
  timing, so at the gate the child stands each on the elapsed the RAM's record holds
  (`LEGAIA_SEAT_HUD_GLIDES_RAM`, seated in place of the still's displayed-frame
  `LEGAIA_SEAT_HUD_GLIDES`). `jou_noa_super_tempest_open` opens nine frames into both glides;
  unseated, its first four pairs showed the plates landed against retail's still rising.
- **Trail scratch.** The weapon trail's capture scratch (`0x801C8DA0`) keeps the last sweep's
  steps, and a strike's first trailing pass draws its second band onto one of them
  ([weapon trail](../../subsystems/battle-actor-rendering.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)).
  The sweep that left it ran before the state, so the gate stands the engine's scratch on the
  RAM's (`LEGAIA_SEAT_TRAIL_SCRATCH`).
- **Turn keys.** Each seat's initiative key `+0x16C` goes back on the state's, the acting seat's on
  zero (`bar_seeds::reseat_bar_keys`). The Done band's re-pick at state `0x50` takes the highest key
  left, and a monster's pick draws some `25` `rand()` words there where a party member's draws none,
  so a film on the replay's own keys parted from retail's stream on that pass.
- **Ground.** The child places each seat on the RAM's pairs (`LEGAIA_BATTLE_GROUND_SNAP_RAM`)
  and not, as a still does, on the displayed frame's ground. The film continues from the
  gate on the RAM's clip cursors, so a walker placed two passes back would start that
  far back along its walk. On a state in `0x14` the bodies hold the state's own pairs too: the seed
  pass has moved the formation and no draw has run, so the range poll and the separation read the
  pairs of the draw before. A walker in the strike loop stands at the edge of its reach: each
  in-range pass the back-off steps it `12` units back (`0x80047C3C..0x80047D1C`), and the pass
  that carries it out of reach lets the walk's root motion (`+0x0C`) step it forward again (`60`
  units on Mad Ogre's and Warman's walks, speed `20` at step `3`, less that pass's back-off).
  Seated another pass along, a walk takes that forward step on another pass, commits its strike
  clip from another pair, and its hits push the target along another heading, which every later
  re-face and the case-7 yaw inherit (`battle_nilboa_gi_delilas_strike` ends `42` yaw units off
  retail's from the displayed ground; on the RAM's pair it tracks retail's walk pass for pass).
  The acting body's clip and cursor come off the state's RAM too (its anim node's `+0x68`); a
  recording whose state the driver cannot read falls back to the recording's first row, a pass
  later.
- **Burning puffs.** A burning body sheds one effect-pool puff per `0x10` of the frame driver's
  accumulator `ctx[+0x328]`, which gains `step << 3` a frame and keeps its low nibble
  (`FUN_8004998C`, `0x8004A5FC..0x8004A8D8`), so a step-`3` pass sheds one or two by the nibble's
  phase. The replay does not keep that phase, so the child sets the state's word
  once, where the film begins (`LEGAIA_BATTLE_BURN_ACCUM`, read off the state for every
  `--physical` film); held through the replay before the gate, the replayed rounds' puffs would
  move the stream the replay meets its gate on. A spell film opens on the cast's begin, not on
  the state, so the driver winds the state's word on by `step << 3` for every pass the recording
  runs up to the begin (a pass being a move of the `rand` column, the frame driver's discarded
  draw at its head) and seats that (`retail_cast_burn_accum`). The count drifts over a played
  round, so a recording that kept its RAM at the cast begin gives the word itself.
- **Walk cursors.** The acting body's effect-script record cursor `+0x1F5` and its cue-track
  cursor `+0x1F6` ride with its clip cursor (`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR=clip,cursor,effect,cue`,
  `World::seat_battle_walk_cursors`). A replay that reached the gate past the state's clip cursor
  has walked records the state's walk has not, and seated back on the clip cursor alone they never
  fire again (Gimard's Tail Fire state stands on record `3` at cursor `40`, the replay's on `4`,
  so the tail flame's puff at keyframe `4`, effect `0xB` through `FUN_801DEA50` to
  `FUN_801DFDF0`, would spawn two passes late).
- **Framing counters.** The pitch ramp `ctx[+0x26E]`, its latch `+0x26F`, the death ramp `+0x270`
  and the close-up accumulator `+0x87C` as the state holds them (`LEGAIA_SEAT_ATTACK_CAM`,
  `BattleCamera::seat_attack_counters`). Tail Fire's dolly frames off the accumulator, which the
  replay carries at `72` where the state holds `64`.
- **Target bytes.** The release at the gate also aims every seat but the acting one at the target
  its RAM holds (`+0x1DD`, `LEGAIA_BATTLE_SEAT_TARGETS`). A spell film takes them from the RAM
  image at its cast begin, where the recording has one, and lands them on that pass. The replay reaches the gate on the acting seat's round alone, and a
  bystander's target is the far end of its root-motion range poll (`jal 0x8004E2F0` at
  `0x80047D50`): a positive clip speed steps the live pair only while the poll reads out of reach.
  A struck monster keeps the target its own last action aimed at, which the commit that strikes
  it never rewrites (`battle_garmel_party_vahn_tornado_flame_open`'s Zenoir is aimed at Gala,
  across the stage, so its speed-`1` reaction carries it after Vahn through the whole art).
- **Walk phase.** A monster saved in the strike loop still on its walk
  (`battle_map02_mad_ogre_strike`, `+0x1DC = 3` with its swing staged) holds the swing until the
  walk's natural end: the arrival stages idle under bit 0 (`0x801E35BC..0x801E35C8`), the loop its
  swing under bit 1 (`0x801E3758`), and a walk entry carrying the `+0x76` lock refuses both cuts
  (`0x80047940..0x80047948`), so whatever is staged at the natural end commits there
  (`0x80047B54`). Which byte that is follows where the walk's cycle stood at the arrival. The
  approach seat stands the walk's cursor too, at the first walk step, where it reaches the RAM's
  cursor on the pass the counter reaches the capture's (`CaptureApproach::walk_phase`,
  `World::seat_capture_walk_phase`; a cycle is whole passes, since the re-commit zeroes the
  cursor at `0x8004B068`), so the Ogre arrives with `+0x1DC = 3` and walks retail's ten passes.

A heal's state stands in the Spirit / Item flow (`0x3C..=0x40`, the harvester saves it at
`0x3E`), which the probe also takes as the recording's start. On the retail side the same switch
starts on a state held on `0x2B` or `0x70`, with `--retail-only`: `LEGAIA_RAM_AT` then films a
monster cast from the state on the fast core, where the `--monster-pick` run is an interpreter's.

## Comparing the two sides

After the gate, the block roll, the next queue byte and later choices use each side's own random
stream. The score therefore mixes real differences with different random values.
`scripts/asset-investigation/cue_by_clip.py <dir>` separates them for sound: it lists each
cue under the seat and clip it belongs to, with its offset from the clip's commit, on both sides,
so a clip that both sides played can be compared cue by cue.

## The strike deal

`--strike-deal` removes the random differences from the score. When the gate opens, the engine
child takes the values that retail's strike used (its *deal*), for a monster's strike or a party
member's:

- a monster striker's queue `+0x1DF..` off the state (a party striker's is its own command input,
  which the drive already replays). A monster's swings were rolled at its pick, so the drive's
  gate holds only the bytes up to the cursor. A byte the replay's loop has staged and not yet
  committed is re-staged from the queue too (`restage_dealt_byte`): a walking monster opens the
  loop with its first byte over the idle, and a replay that staged its own byte plays the wrong
  swing (`battle_rugi_caruban_3_strike`: `07` where retail held `08`, Bite alone without Flap);
- the approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]` off the state. They feed the first hit's block
  roll, and the replay walked in from elsewhere to a target facing elsewhere
  (`battle_rugi_barra_strike` holds `393` / `64`, the replay `86` / `116`);
- the striker's working ATK `+0x158` off the state (`battle_map02_mad_ogre_strike` stands on a
  Power Charge's `257`; the replay, which never cast it, holds `206`);
- the party seats in the Spirit stance at the strike's start (`+0x1DE == 4`, the probe's `guard=`,
  passed as `LEGAIA_BATTLE_GUARD`). The block roll scales the defender's side by `3 / 2` for the
  stance (`0x801EC6C0..0x801EC6D4`), and the drive commits Spirit only on a round the whole party
  sat out on it. `battle_korb2_warhalf_strike` holds Vahn and Gala on Spirit and Noa on Attack:
  Warhalf's second swing rolls `683` against Vahn's `978` (his `435` times `3 / 2` for the stance
  and again for his ability bit `0x100000`, `0x801EC80C..0x801EC828`) and blocks;
- the seed word `0x80009010` going into each hit. A `--hit-trace` recording logs it at the head of
  the strike kernel's hit body (`0x801EC5A8`, past the head guards and ahead of the block roll's two
  draws) for every hit the kernel resolves, blocked, missed or landed, as `retail/hits.csv`; the
  deal hands those words out in order, the n-th to the engine's n-th hit, with no vsync
  ([a party strike's damage](#a-party-strikes-damage)). Without the trace the words are read off
  the recording's `rand` column: a hit's spark burst makes its frame draw tens of times where any
  other frame draws once, so the frames read straight off the generator's distance between two
  rows, and the frame driver's discard at `0x80046D2C` runs ahead of the hit, so the word steps on
  once. A blocked or missed swing draws no burst and leaves no word, so each word goes out as
  `word@vsync` and the engine hands it to the hit within twelve display frames of that vsync
  (`World::dealt_hit_word`); a hit with none in reach draws on its own stream;
- the attack camera's track coin `ctx[+0x26D]`, which `FUN_8004E13C` draws `rand() % 2` at every
  commit of a clip whose `+0x87` byte is set and which picks the per-art camera's column. The probe
  logs it per vsync (`meta.csv`'s `coin`), the driver hands its change points over as
  `LEGAIA_STRIKE_DEAL_COIN` (`coin@vsync`), and each engine draw at such a commit takes the value
  retail stood on eight display frames on (`World::dealt_track_coin`). A change point is timed on
  the recording's game clock (each frame counts its step, not the vsyncs it ran over), since the
  engine's display clock runs no slow vsyncs. A recording made before the column deals no coin;
- the swing camera's side. The same routine's value-`2` arm (`0x8004E254..0x8004E2B4`) re-seeds
  the yaw counter `ctx[+0x6DA] = (rand() % 2) * 0x800 + 0x280` at a party attacker's commit of a
  clip whose `+0x87` byte is `2`, a Super Art finisher's first, and the finisher is framed from
  that side until the return shot. One frame step apart at the commit, the replay draws the coin
  on another word and films the finisher mirrored. The driver reads the re-seeds off the
  recording's `c6da` column (a row within a pass of `0x280` or `0xA80` that the row before did not
  lead up to) and hands them over in order as `LEGAIA_STRIKE_DEAL_YAW`
  (`World::battle.capture_yaw_coin`).

```bash
scripts/ci/cast-sequence.py --physical --state battle_rugi_barra_strike --engine-only --strike-deal
scripts/ci/cast-sequence.py --physical --state battle_jou_nova_v3_strike --strike-deal --hit-trace
```

Without the deal, the score also depends on every round that the engine played up
to the gate. A change to battle timing changes how many passes those rounds take, each pass draws,
and the strike gets other random values (moving the cast tick behind the node ticks,
[the order inside the pass](../../subsystems/battle-stage-camera/frame-step.md), changes six
caster fights' strike films on the engine's own stream and none dealt). Compare an engine change
across strike films with `--strike-deal` on both sides.

Most strike recordings dealt this way match retail cue for cue: block verdict, damage rolls, the
flinch's impact pick and the times. The values read from the spark bursts are not complete: a blocked swing leaves no
word, and an emitter's draw can fall between the frame's first word and the hit
(`battle_jou_nova_v3_strike`'s burst words name the frame before the hit for its third to fifth
swings, `0xEC2A0320` where the roll draws from `0x68CC220A`). On the traced words the engine's
block verdicts are retail's on all five swings (land, block, block, land, land: the third and
fourth with the defender still in its block clip, `+0x1D9 == +0x1F3`, and `+0x1F7` down, so the
roll's verdict stands). A party strike is dealt the same way: Vahn's `0x0E` swing in
`battle_ropeway_party_vahn_slash_kick_mid` blocks (`s0 213`, `s1 283`, cue `0x0C`). A walk-clip
capture's gate can also open past the first swing (`battle_retona_king_frog_strike`), and a
defender's own stats stay the replay's.

<a id="a-recording-that-opens-past-0x1e-is-the-states-own-action"></a>

## Recordings that start after `0x1E`

The probe starts a `--physical` film on `0x1E`, `0x1F` or `0x20`, from the state's first vsync.
A recording that waits through the state's action instead films the next seat's strike
(`battle_doman_killer_wolf_strike` would pair a Freed striking Vahn with the engine's Killer Wolf
striking Gala). A strike film whose retail side shows another attacker than the engine's has to be
recorded again (`--recapture`).

<a id="a-walks-phase-at-arrival-is-the-frame-steps-it-ran-on"></a>

## Walk phase at arrival

A monster whose walk entry is locked plays the walk on into the strike loop, and the first byte
commits on the walk's natural end. `battle_map02_mad_ogre_strike` stands there: clip `1` at
cursor `96` with `7` staged, the walk ending thirty vsyncs on with two `0x12` step cues. The rule
is the same on both sides. The cursor at arrival is the walk's passes times `8 * step`, and
retail's yaw counter at the capture reads `638`, off the `512 + 4k` lattice a walk at step `3`
keeps, so retail ran some of that walk at step `2` (the table's `0x19` row). The difference
in such a film comes from the frame cost, and no walk is missing.

`--engine-env LEGAIA_DIAG_CAST_SEQ_PRE=1` prints the acting seat's attack band up to the gate into
`engine.log`, a line a tick (state, clip, staged byte, `+0x1DC`, cursor, live pair, heading, the
target's pair, the yaw counter, the step, the strike cursor): the engine half of the probe's
`pre.csv`.

Over the strike states every clip both sides play carries the same ids within two vsyncs: Vahn's
flinch `0x54` and block `0x51` + `0x0C`, Noa's block `0x249`, Gala's block `0x58` + `0x0C`, and
each monster's swing (`0x2D0` Frog, `0x2E4` / `0x311` Warhalf, `0x2E3` Mad Ogre, `0x19` Gilium,
`0x308` Freed). Every other difference comes from a block roll or queue byte that the two streams gave different values. A cue on a walk clip (`warhalf`'s `0x311`) sits on that seat's walk cycle, which
the capture's instant does not fix.

## A party strike's damage

A party strike's numerals come from the melee kernel (`FUN_801EC3E4`). With retail's random words the
engine gets retail's numbers. The `--hit-trace` recording's `damage.csv` holds each landed hit's
inputs and its two rolled sides; `LEGAIA_DIAG_DAMAGE=1` prints the engine's. On
`battle_ropeway_party_gala_flying_knee_mid` and `battle_jou_party_vahn_chain_open` every input
pairs (folded ATK, the defence half, the scalar, the juggle, the approach terms, attacker HP, the
clip) and so does every roll: Flying Knee `239 - 179 = 60` and `334 - 162 = 172`, Vahn's chain
`346`, `464`, Charging Scorch `1237 - 279 = 958` and `459`.

The numbers differ in two cases:

- **The spark-burst reading.** A recording without `hits.csv` reads each hit's word off the
  frame's first word stepped once, and an emitter's draws can fall ahead of the hit inside that
  frame (Flying Knee's first swing then rolls `52` for retail's `60`). Record with `--hit-trace`
  before reading a damage residual.
- **A timed word.** The recording's vsyncs count retail's slow frames, and the engine's display
  clock does not run them on its default frame law (`battle_jou_party_vahn_chain_open` runs state
  `0x1E` over ten slow frames, `+40` vsyncs, which puts Charging Scorch past the twelve-frame
  slack). So a traced deal carries no vsyncs: `hits.csv` holds every hit the kernel resolved, and
  the words go out in order.

### Juggle counter

A traced deal also needs the frame step, through the juggle counter. The counter reads the
defender's `+0x1F7` window, which the anim tick derives from the flinch's cursor, and the cursor
gains `(step * speed * rate) >> 1` a pass
([the juggle window](../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)).
`battle_jou_party_vahn_tri_somersault_super_open` leaves the Super Art's slow motion on a step-`4`
pass, whose cost the slow motion's two ghosts carry over `0x2D0`
([a party member's ghosts](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-party-members-ghosts));
with the ghosts costed by the drawn objects every one of the ten hits reads retail's juggle and
rolls retail's numeral on the engine's own steps.

### Weapon fold

The weapon fold reads the input cursor the hit was admitted on. The kernel's head refuses a
cursor `+0x1F4` of `4` or more (`sltiu v0,v1,0x4` at `0x801EC480`) and bumps the cursor only in
its epilogue (`0x801EECDC..0x801EECE8`), after the body, so a clip's fourth hit still folds
(`battle_jou_party_noa_dragon_fangs_super_open`'s nine hits read retail's folded ATK).

The damage.csv `in` row is read at the attacker draw's delay slot, not at the `jal`: the LDF arm
loads `s1` in the `jal`'s load-delay slot (`lhu s1,0x160(v0)` at `0x801ECE74`), and a breakpoint
on `0x801ECE78` reads the register before the load lands.
