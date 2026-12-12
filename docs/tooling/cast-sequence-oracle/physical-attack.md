# Cast-sequence oracle: a monster's physical attack

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the `--physical` film and a party strike's damage.

`--physical` records the strike a harvested state already holds instead of
injecting a cast (`battle_*_strike`: a monster eight vsyncs into its strike loop
`0x1E`). Neither side is steered onto an action:

```bash
scripts/ci/cast-sequence.py --physical --state battle_korb2_warhalf_strike --every 8
```

- **Retail.** `LEGAIA_PHYSICAL=1`: the probe loads the state and records from
  its first vsync to past the Done band.
- **Engine.** The child keeps the state's own pad drive, so its strike is the
  round `BattleDrive::reached` accepts, and starts recording on that gate
  (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). `LEGAIA_DIAG_CAPTURE_TICK` pushes the
  child's frame past the recording. A first `0x1E` is not that round: the drive
  may replay rounds until its target and clip match, and a recording started on
  an earlier one reads as a strike that "lands nothing". A retail recording whose
  first row has already left the state (`cam.csv` differs from the seated pose) is a
  pass ahead of the gate tick, so the score drops the engine's leading rows on that
  pose (`--engine-skip`, counted by the driver). A strike's camera sweeps fastest in
  that opening: one step of skew costs its `0x1E` segment about `.08` of `within`.
- **Frame phase.** A recording whose first row still holds the pose sits somewhere
  inside the state's frame: its next pass shows that many vsyncs on, where the
  engine's gate tick has just opened a frame and shows its next pass a whole step
  later. The driver counts the vsyncs to the recording's first change of pose
  (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`), and the child opens its next frame that many
  ticks after the gate (`World::seat_battle_frame_phase`), keeping the frame's id
  and step. Before the seat Thunder Punch's next pass showed on retail's third vsync
  and the engine's fourth tick, and every pass after it stood a vsync behind; over
  the arts films the camera's error in the first twenty game-clock units (yaw plus
  TR z over eight) falls from `23.0` to `2.5`, over the strike films from `14.4` to
  `1.5`, with the image means flat. A harness seat: it moves no rule.
- **Effect pool.** The child stands the pool on the RAM's children
  (`LEGAIA_SEAT_EFFECT_CHILDREN_RAM`, which the still's command carries where the two
  part), not on the displayed frame's the still seats
  ([retail-compare](../retail-compare/battle-effects.md#the-effect-pools-billboards-are-stream-history)),
  and on the RAM's live masters (`LEGAIA_SEAT_EFFECT_MASTERS_RAM`). The driver hands
  both on as `LEGAIA_SEAT_EFFECT_CHILDREN` / `LEGAIA_SEAT_EFFECT_MASTERS` (an empty
  masters' list when none is live), and the child seats them where it lets go of the
  drive at the gate, beside the ground and the cost ring: a gate film never meets the
  still's capture phase, so a seat taken there would never land. The displayed frame's
  list takes each child back the display lag's sweeps and drops every child born inside
  the lag, so it is short of the pool the film's next passes walk:
  `battle_jou_cort_181_strike` holds `128` live children and the displayed frame's list `104`.
  A master the state caught mid-release spawned before it, and the walker `FUN_801E0080`
  seeds the children it still owes with no call of the spawn API `FUN_801DFDF0`, so no
  replay from the state brings them. Its slot (`+0x1010 + 0x1C` a slot) names its effect
  by the record pointer `+0x18` (`pack1[id] + 4 + 14 * cursor`, `0x801DFF3C..0x801DFF48`,
  `0x801E041C..0x801E0438`), and a `flags & 1` id carries the planar legs the spawn
  scribbled into its records. `battle_noaru_songi_strike`'s replay held no master at its
  gate and drew `22` children falling; seated, its passes draw `31`, `35`, `39`, `38`, `37`,
  `36`, `32`, retail's own count frame for frame. The seated master's children draw their
  mirror bits from `rand()` as retail's walker does, so such a film runs on another stream
  after its gate.
- **Hit effects and numerals.** A state saved inside a hit holds its ray burst, its
  sparks and its numeral on their own ages, and the replay landed the hit on another
  pass from another point. The child takes the RAM's effect-script parts with their
  program words (`LEGAIA_FILM_ACTION_FX_PARTS`, `World::seat_film_action_fx_parts`) and
  the numeral ring's timers (`LEGAIA_FILM_POPUPS`, `BattleHud::seat_popup_ring`) at the
  gate. A state with none retires the replay's, and the gate's own pass steps neither
  again: the RAM's have had that pass. `jou_vahn_chain_late` reads `.991` to `.998` on
  `--retail-steps`, `garmel_vahn_hyper_elbow_mid` `.996` to `.999`. A harness seat.
- **The stage cue and the near-camera ghosts.** The still's seats for both wait for the
  captured tick, which a film never takes. The gate stands the backdrop pair on the RAM's
  own weight (`LEGAIA_FILM_BACKDROP_CUE`; `uru2_nurga_heal`'s sky opened half again as
  bright and dimmed over four passes, `.971` to `.998`), and the ghost bits of `+0x08` on
  the RAM's (`LEGAIA_FILM_GHOSTS`): the gate pass's test reads the replay's camera, so a
  body beside the seated pose drew solid for a pass (`ropeway_noa_sonic_javelin_open`'s
  first grab `.812` to `1.000`). Harness seats.
- **Ground.** The child stands each seat on the RAM's pairs
  (`LEGAIA_BATTLE_GROUND_SNAP_RAM`, which the still's command carries where the
  two part), not on the displayed frame's ground the still stands a walker on.
  The film runs on from the gate on the RAM's clip cursors, so a walker seated on
  its ring slot two passes back starts that far back along its walk. A walker in
  the strike loop stands at the edge of its reach: each in-range pass the
  back-off steps it `12` units back (`0x80047C3C..0x80047D1C`), and the pass that
  carries it out of reach lets the walk's root motion (`+0x0C`) step it forward
  again, `60` units on Mad Ogre's and Warman's walks (speed `20` at step `3`, less
  that pass's back-off). Seated another pass along, a walk takes that forward step on another pass than retail's,
  commits its strike clip from
  another pair, and its hits push the target along another heading, which every
  later re-face and the case-7 yaw inherit. `battle_nilboa_gi_delilas_strike`
  seated `384` against the RAM's `204` and ended its film `42` yaw units off
  retail's; on the RAM's pair it tracks retail's walk pass for pass. A harness
  seat. Over the strike set (with the four lowest strike stills added) the mean `within` reads `.969` against `.966`: Gi Delilas `.962` against `.874`, Mad Mantis `.981` against `.919`, Warhalf
`.969` against `.937`, Twin Tomb `.965` against `.943`.
  The acting body's clip and cursor come off the state's own RAM too (its anim
  node's `+0x68`); a recording whose state the driver cannot read falls back to
  the recording's first row, a pass later. `battle_tunnelb_warman_strike` seated
  so stood on `192` against the RAM's `168`, reached its walk's natural end a
  pass early and struck from `(130, 335)` where retail's strikes from
  `(136, 325)` (`.955`); on `168` it walks retail's passes and reads `.994`.
- **Burning puffs.** A burning body sheds one effect-pool puff per `0x10` of the
  frame driver's accumulator `ctx[+0x328]`, which gains `step << 3` a frame and keeps
  its low nibble (`FUN_8004998C`, `0x8004A5FC..0x8004A8D8`), so a step-`3` pass sheds
  one or two by the nibble's phase. That phase is time the replay's fight does not
  keep: Zenoir's Fire Claw victim shed two where retail shed one on the landing pass,
  and every later child and `rand()` draw of the burst parted. The child seats the
  state's word once, where the film begins (`LEGAIA_BATTLE_BURN_ACCUM`, which the
  driver reads off the state for every `--physical` film); held through the replay
  before the gate, the puffs the replayed rounds shed moved the stream the replay
  meets its gate on, and `balden_orb_v2_strike` read `.927` for `.986`. On `--retail-steps` Fire Claw's
  `0x2C` / `0x2D` read `.795` / `.834` to `.945` / `.960` (the film `.970` to `.990`);
  plain, the film `.9169` to `.9210`. Over the enemy set's other physical films only
  Hyper Lightning moves (`-.0007`). A spell film opens on the cast's begin, not on the
  state, so the driver winds the state's word on by `step << 3` for every pass the
  recording runs up to the begin, a pass being a move of the `rand` column (the frame
  driver's discarded draw at its head), and seats that (`retail_cast_burn_accum`).
  Left on the replay's passes, `retona_viguro_v2_pre_thunder_break` entered the cast on
  the other half of the step-`3` pair, its burning body shed one puff a pass where
  retail's shed two, and the walker's spawns and the next frame driver's draw took the
  neighbouring words: `.957` to `.994` on `--retail-steps`, `.950` to `.967` plain,
  Orb's Jewel Beam `.969` to `.993` on the recording's steps. A harness seat.
- **Walk cursors.** The acting body's effect-script record cursor `+0x1F5` and its
  cue-track cursor `+0x1F6` ride with its clip cursor
  (`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR=clip,cursor,effect,cue`,
  `World::seat_battle_walk_cursors`). A replay that reached the gate past the state's
  clip cursor has walked records the state's walk has not, and seated back on the clip
  cursor alone they never fire again: Gimard's Tail Fire state stands on record `3` at
  cursor `40`, the replay's on `4`, so the tail flame's puff at keyframe `4` (effect
  `0xB`, `FUN_801DEA50` to `FUN_801DFDF0`) spawned two passes after retail's and its
  walker's mirror draw was missing from the first pass. A harness seat.
- **Framing counters.** The pitch ramp `ctx[+0x26E]`, its latch `+0x26F`, the death
  ramp `+0x270` and the close-up accumulator `+0x87C` as the state holds them
  (`LEGAIA_SEAT_ATTACK_CAM`, `BattleCamera::seat_attack_counters`). Tail Fire's dolly
  frames off the accumulator, which the replay carried at `72` where the state holds
  `64`: its first pass moved TR z `38` where retail's moved `25`. Seated with the walk
  cursors, Tail Fire reads `.960` to `.989` on `--retail-steps` and `.948` to `.974`
  plain. A harness seat.
- **Target bytes.** The release at the gate also aims every seat but the acting
  one at the target its RAM holds (`+0x1DD`, `LEGAIA_BATTLE_SEAT_TARGETS`, a
  physical film only: an injected cast acts from another seat). The replay
  reaches the gate on the acting seat's round alone, and a bystander's target
  is the far end of its root-motion range poll (`jal 0x8004E2F0` at
  `0x80047D50`): a positive clip speed steps the live pair only while the poll
  reads out of reach. A struck monster keeps the target its own last action
  aimed at, which the commit that strikes it never rewrites.
  `battle_garmel_party_vahn_tornado_flame_open`'s Zenoir is aimed at Gala, across
  the stage, so its speed-`1` reaction carries it after Vahn through the whole
  art; aimed at the replay's Vahn, in reach, it stood still and landed
  `(35, 68)` off retail's ground. A harness seat: that film `.846` to `.863`
  (its Done band `.854` to `.939`), no other arts or strike film moves.
- **Walk phase.** A monster saved in the strike loop still on its walk
  (`battle_map02_mad_ogre_strike`, `+0x1DC = 3` with its swing staged) holds the
  swing until the walk's natural end: the arrival stages idle under bit 0
  (`0x801E35BC..0x801E35C8`), the loop its swing under bit 1 (`0x801E3758`),
  and a walk entry carrying the `+0x76` lock refuses both cuts
  (`0x80047940..0x80047948`), so whatever is staged at the natural end
  commits there (`0x80047B54`). Which byte that is follows where the walk's
  cycle stood at the arrival. The replay walks from its own commit, and placed
  on distance alone its Ogre arrived on its walk's last pass: idle committed
  with the arrival, the swing a pass later, before the gate, where retail's
  walked ten more passes with the swing staged and the cursor seat found no
  walk to land on (`.817`). The approach seat stands the walk's cursor too, at the first walk step, where it reaches the RAM's cursor on the pass
  the counter reaches the capture's (`CaptureApproach::walk_phase`,
  `World::seat_capture_walk_phase`; a cycle is whole passes, since the
  re-commit zeroes the cursor at `0x8004B068`). The Ogre arrives with
  `+0x1DC = 3`, walks retail's ten passes and reads `.992`. A harness seat.

A heal's state stands in the Spirit / Item flow (`0x3C..=0x40`, the harvester saves it at
`0x3E`), which the probe also takes as the recording's start: before it did, a
`*_heal_mid_cast` recording waited for the next actor's strike and filmed that.

On the retail side the same switch starts on a state held on `0x2B` or `0x70`, with
`--retail-only`: `LEGAIA_RAM_AT` then films a monster cast from the state on the
fast core, where the `--monster-pick` run is an interpreter's.

Once the capture's own instant is passed, nothing holds the two rounds together:
the block roll, the monster's next queue byte and any later pick draw on each
side's own stream. So the channel's number mixes rule differences with deals.
`scripts/asset-investigation/cue_by_clip.py <dir>` takes the deal out: it files each
cue under the seat and clip it landed in, with its offset from the clip's commit,
on both sides, so a clip both sides played can be read cue for cue.

`--strike-deal` takes the deal out of the score as well. When the capture's gate opens, the engine child stands on the hand retail held, a monster's strike or a party member's:

- a monster striker's queue `+0x1DF..` off the state (a party striker's is its own command input, which the drive already replays). A monster's swings were rolled at its pick, so the
  drive's gate holds only the bytes up to the cursor. A byte the replay's loop has staged and not
  yet committed is re-staged from the queue too (`restage_dealt_byte`): a walking monster opens the
  loop with its first byte over the idle, and `battle_rugi_caruban_3_strike`'s replay had staged its
  own `07` where retail held `08`, so it played Bite alone and skipped Flap (`.690` to `.772`);
- the approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]` off the state. They feed the first hit's block roll,
  and the replay walked in from elsewhere to a target facing elsewhere: `battle_rugi_barra_strike`
  holds `393` / `64`, the replay `86` / `116`;
- the striker's working ATK `+0x158` off the state: `battle_map02_mad_ogre_strike` stands on a Power
  Charge's `257` where the replay, which never cast it, holds `206`;
- the party seats in the Spirit stance at the strike's start (`+0x1DE == 4`, the probe's `guard=`,
  passed as `LEGAIA_BATTLE_GUARD`). The block roll scales the defender's side by `3 / 2` for the
  stance (`0x801EC6C0..0x801EC6D4`), and the drive commits Spirit only on a round the whole party
  sat out on it, so a round that mixed the two replayed an unguarded member.
  `battle_korb2_warhalf_strike` holds Vahn and Gala on Spirit and Noa on Attack: Warhalf's second
  swing rolls `683` against Vahn's `978` in retail (his `435` times `3 / 2` for the stance and again
  for his ability bit `0x100000`, `0x801EC80C..0x801EC828`) and blocks, where the replay's unguarded
  Vahn stood on `652` and took the hit;
- the seed word `0x80009010` going into each hit. A `--hit-trace` recording logs it at the head of the
  strike kernel's hit body (`0x801EC5A8`, past the head guards and ahead of the block roll's two draws),
  for every hit the kernel resolves, blocked, missed or landed, as `retail/hits.csv`; the deal hands those
  words out in order, the n-th to the engine's n-th hit, with no vsync ([a party strike's damage](#a-party-strikes-damage)). Without the trace the words are read off the recording's `rand` column. A hit's spark burst
  makes its frame draw tens of times where any other frame draws once, so the frames read straight
  off the generator's distance between two rows. The frame driver's discard at `0x80046D2C` runs ahead of the
  hit, so the word steps on once. A blocked or missed swing draws no burst and leaves no word,
  so each word goes out as `word@vsync` and the engine hands it to the hit within twelve display
  frames of that vsync (`World::dealt_hit_word`); a hit with none in reach draws on its own stream.
  Handed out in order, `battle_rugi_caruban_3_strike`'s two words (Bite's hit and the last swing's)
  fell on Flap's two events, whose first retail blocks and whose second draws no spark.

- the attack camera's track coin `ctx[+0x26D]`, which `FUN_8004E13C` draws `rand() % 2` at
  every commit of a clip whose `+0x87` byte is set and which picks the per-art camera's
  column. The probe logs it per vsync (`meta.csv`'s `coin`), the driver hands its change
  points over as `LEGAIA_STRIKE_DEAL_COIN` (`coin@vsync`), and each engine draw at such a
  commit takes the value retail stood on eight display frames on (`World::dealt_track_coin`).
  `battle_jou_party_vahn_tri_somersault_super_open` holds `1` throughout; the replay's own
  stream drew `0` at the Super Art's `0x1A` commit and filmed the other shot: `.728`
  without the deal, `.798` with it, camera `67` px to `27`. A recording made before the
  column deals no coin. A change point is timed on the recording's game clock (each frame
  counts its step, not the vsyncs it ran over), since the engine's display clock runs no slow
  vsyncs: on its vsync, `battle_jou_party_gala_super_ironhead_super_open`'s draw of `1`
  (vsync `320`, game clock `267`) stood behind the engine's `+0x87` commit, which read the
  `0` before it and filmed the finale on the other column (`0x1F` reads `.496`; on the game
  clock `.79`, the film `.793` to `.862`). A harness seat.

- the swing camera's side. The same routine's value-`2` arm (`0x8004E254..0x8004E2B4`) re-seeds the
  yaw counter `ctx[+0x6DA] = (rand() % 2) * 0x800 + 0x280` at a party attacker's commit of a clip
  whose `+0x87` byte is `2`, a Super Art finisher's first, and the finisher is framed from that
  side until the return shot. The replay follows retail's stream between dealt hits, but one frame
  step apart by the commit it draws the coin on another word: all three Super Art films drew the
  other side (`2688` for retail's `640` on Super Ironhead and Dragon Fangs, `640` for `2688` on
  Tri-Somersault) and filmed the finisher mirrored. The driver reads the re-seeds off the
  recording's `c6da` column (a row within a pass of `0x280` or `0xA80` that the row before did
  not lead up to) and hands the coins over in order as `LEGAIA_STRIKE_DEAL_YAW`
  (`World::battle.capture_yaw_coin`): Tri-Somersault `.778` to `.810`, Super Ironhead `.880` to
  `.908`, Dragon Fangs `.844` to `.869`, the arts set `.9199` to `.9242`. A harness seat.

```bash
scripts/ci/cast-sequence.py --physical --state battle_rugi_barra_strike --engine-only --strike-deal
scripts/ci/cast-sequence.py --physical --state battle_jou_nova_v3_strike --strike-deal --hit-trace
```

A strike film scored without the deal is also a statement about every round the engine played up to
the gate: a change to battle timing moves how many passes those rounds take, each pass draws, and the
strike is dealt another hand. Moving the cast tick behind the node ticks
([the order inside the pass](../../subsystems/battle-stage-camera/frame-step.md)) took six caster fights'
strike films down on the engine's own stream (`battle_jou_orb_v3_strike` `.896` to `.830`, cues `1.000`
to `.333`: its swings blocked where retail's landed). Dealt, the same six read alike on either order,
within `.008`, and every cue pairs on both. Compare an engine change across strike films with
`--strike-deal` on both sides.

Most strike recordings dealt this way match retail cue for cue: block verdict, damage rolls, the flinch's
impact pick and the times. The burst reading is not complete: a blocked swing leaves no word, and an
emitter's draw can fall between the frame's first word and the hit. `battle_jou_nova_v3_strike`'s burst words
named the frame before the hit for its third, fourth and fifth swings (`0xEC2A0320` where the roll drew from
`0x68CC220A`), so its fourth swing blocked on the engine and landed on retail. On the traced words the engine's
block verdicts are retail's on all five swings (land, block, block, land, land: the third and fourth with the
defender still in its block clip, `+0x1D9 == +0x1F3`, and `+0x1F7` down, so the roll's verdict stands), and the
film's cues match `15` of `15` (`.867` before). `battle_ropeway_party_vahn_slash_kick_mid` is a party strike, which
the deal did not seat before: Vahn's `0x0E` swing on the Ropeway monster is blocked on retail (`s0 213`,
`s1 283`, cue `0x0C`) and landed on the engine's own stream (cue `0x07`); dealt, it blocks, and its Slash Kick hit
lands on both sides (`10` of `10` cues, film `.611` to `.804`). A walk-clip capture's gate
can also open past the first swing (`battle_retona_king_frog_strike`), and a defender's own stats stay the
replay's. Read a residual by hand, as `battle_map02_mad_ogre_strike`'s Power Charge was read.

## A recording that opens past `0x1E` is the state's own action

The probe starts a
`--physical` film on `0x1E`, `0x1F` or `0x20`. A recording made before it took the last two
waited through the state's action for the next seat's strike and filmed that one:
`battle_doman_killer_wolf_strike` then paired a Freed striking Vahn with the engine's Killer
Wolf striking Gala (`.367`), and a state whose fight held no later strike kept no frame at
all. Recorded from the state's first vsync, the same film reads `.947`. A strike film whose
retail side shows another attacker than the engine's is re-recorded (`--recapture`) before
it is read.

## A walk's phase at arrival is the frame steps it ran on

A monster whose walk entry is
locked plays the walk on into the strike loop, and the first byte commits on the walk's
natural end. `battle_map02_mad_ogre_strike` stands there: clip `1` at cursor `96` with `7`
staged, the walk ending thirty vsyncs on with two `0x12` step cues. The engine's replay
arrives on the pass its own walk ends (cursor `312` to `336`), so the arrival's idle commits
and no step sounds: cue score `.571`. The law is the same on both sides. The cursor at
arrival is the walk's passes times `8 * step`, and retail's yaw counter at the capture reads
`638`, off the `512 + 4k` lattice a walk at step `3` keeps, so retail ran some of that walk at
step `2` where the replay ran it at `3` throughout (the table's `0x19` row). Read such a film
as the frame cost's, not as a missing walk.
`--engine-env LEGAIA_DIAG_CAST_SEQ_PRE=1` prints the acting seat's attack band up to the
gate into `engine.log`, a line a tick (state, clip, staged byte, `+0x1DC`, cursor, live
pair, heading, the target's pair, the yaw counter, the step, the strike cursor): the engine
half of the probe's `pre.csv`, and how the arrival above was read.

What thirteen strike states show (`warhalf`, `warman`, `frog`, `spoon`,
`gilium_lv2`, `hells_rat`, `gizam`, `wolf`, `guardian`, `freed`, `barra`,
`chitei2_gilium`, `mad_ogre`): every clip both sides played carries the same ids
within two vsyncs. Vahn's flinch `0x54` and block `0x51` + `0x0C`, Noa's block
`0x249`, Gala's block `0x58` + `0x0C`, and each monster's swing (`0x2D0` Frog,
`0x2E4` / `0x311` Warhalf, `0x2E3` Mad Ogre, `0x19` Gilium, `0x308` Freed) agree.
`gizam` and `warhalf` play the same ids throughout, and every other difference is
a block roll or queue byte the two streams dealt apart, not a wrong cue. A cue on
a walk clip (`warhalf`'s `0x311`) sits on that seat's walk cycle, which the
capture's instant does not fix. A hit
that lands keeps its hit count: `frog`'s retail swings land, block, land and fold
one HP drop; the engine's land, land, knock down and fold one.

## A party strike's damage

A party strike's numerals are the melee kernel's (`FUN_801EC3E4`), and on retail's words the engine rolls
retail's numbers. The `--hit-trace` recording's `damage.csv` holds each landed hit's inputs and its two
rolled sides; `LEGAIA_DIAG_DAMAGE=1` prints the engine's. On `battle_ropeway_party_gala_flying_knee_mid`
and `battle_jou_party_vahn_chain_open` every input pairs (folded ATK, the defence half, the scalar, the
juggle, the approach terms, attacker HP, the clip) and so does every roll: Flying Knee `239 - 179 = 60`
and `334 - 162 = 172`, Vahn's chain `346`, `464`, Charging Scorch `1237 - 279 = 958` and `459`.

Two deals put other numbers on the screen:

- **The spark-burst reading.** A recording without `hits.csv` reads each hit's word off the frame's
  first word stepped once, and an emitter's draws can fall ahead of the hit inside that frame. Flying
  Knee's first swing then rolls `52` where retail's traced word rolls `60`, and Charging Scorch `971`.
  Record with `--hit-trace` before reading a damage residual.
- **A timed word.** The recording's vsyncs count retail's slow frames, and the engine's display clock
  does not run them on its default frame law. `battle_jou_party_vahn_chain_open` runs state `0x1E`
  over ten slow frames (`+40` vsyncs); the engine reached Charging Scorch `34` frames ahead of its
  word's vsync, past the twelve-frame slack, and rolled `906` on its own stream. So a traced deal
  carries no vsyncs: `hits.csv` holds every hit the kernel resolved, and the words go out in order.

A traced deal also needs the frame step, through the juggle counter. The counter reads the
defender's `+0x1F7` window, which the anim tick derives from the flinch's cursor, and the cursor gains
`(step * speed * rate) >> 1` a pass ([the juggle window](../../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)).
`battle_jou_party_vahn_tri_somersault_super_open` leaves the Super Art's slow motion on a step-`4` pass,
whose cost the slow motion's two ghosts carry over `0x2D0`
([a party member's ghosts](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-party-members-ghosts)). Costed at a
flat `36` a ghost the engine ran that pass at `3`, so Theeder's flinch read cursor `252` (frame `15`,
window still up) on the seventh hit where retail's reads `256`: juggle `3` for `1`, and the last four
hits rolled `425` / `401` / `444` / `435` for retail's `409` / `376` / `419` / `409`. With the ghosts
costed by the drawn objects every one of the ten hits reads retail's juggle and rolls retail's
numeral on the engine's own steps (`LEGAIA_DIAG_DAMAGE=1`), as it did on `--retail-steps` only.

The weapon fold reads the input cursor the hit was admitted on. The kernel's head refuses a cursor
`+0x1F4` of `4` or more (`sltiu v0,v1,0x4` at `0x801EC480`) and bumps the cursor only in its epilogue
(`0x801EECDC..0x801EECE8`), after the body. The port bumped it ahead of the body, so a clip's fourth hit
read cursor `4` and took no fold: `battle_jou_party_noa_dragon_fangs_super_open`'s ninth hit rolled ATK
`477` for retail's `618`, `266` for `420`. Bumped after the body, every one of the nine hits reads
retail's folded ATK and rolls retail's numeral on `--retail-steps`.

The damage.csv `in` row is read at the attacker draw's delay slot, not at the `jal`: the LDF arm loads
`s1` in the `jal`'s load-delay slot (`lhu s1,0x160(v0)` at `0x801ECE74`), and a breakpoint on
`0x801ECE78` reads the register before the load lands.
