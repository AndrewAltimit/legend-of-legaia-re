# Battle states: driving to the phase

Part of the [retail comparison corpus](../retail-compare.md): how the engine is played, through
its own controls, to the moment at which a battle capture was saved.

## The pad drive

A menu or action capture is reached through the engine's own command surfaces (`BattleDrive`),
with one press every other tick so that each press counts as a new one. The image child
runs the same drive (`LEGAIA_BATTLE_DRIVE`) and captures the first frame in the captured
phase. If the headless side never completed the drive, no frame is made.

The drive crosses the command surfaces in a few ticks, much faster than a player. It therefore
finishes at once what those ticks would have completed: the command surfaces' glides
(`release_command_pad_hold`) and the side-band read that the round-start pick raises
(`World::land_command_band_sideband_read`). Otherwise the first turn would wait in `0x0B`
for the read, and no capture shows that wait: every library state in action states `0x0A`
to `0x0C`, or on flows
`0x28` and `0x6E`, reads the stage `ctx[+0x276]` back at `0`.

### Commands of each seat

| Seat | Commit |
|---|---|
| Members ahead of the capture's seat | a plain Attack: the ring's Left arm, `Auto`, the first target |
| Members ahead of a menu capture's seat that committed Spirit | Spirit (the ring's Down arm), read off each seat's `+0x1DE = 4`: the commit log draws each member's committed command (`delilas_che_hammer_gaps_v3`'s Vahn and Noa) |
| The capture's seat, menu capture | the arm that leads to the captured surface: Left then `Command` for the arts entry `0x50`, Up for the item window `0x3C`, Right for the magic window `0x46` |
| The capture's seat, window target capture | the window's arm, then Down onto the row that holds the seat's `+0x1DF` (the bag item or spell under the cursor) and Cross, which raises the sub-cursor that row's target flags name (`0x5B..0x5E`, `0x64..0x67`, [battle-command-flow](../../subsystems/battle-command-flow.md#the-window-target-sub-cursors)) |
| The capture's seat, Attack cursor capture (`0x5A`) | Left then `Auto`, each press after the camera's glide has ended, then Right until the cursor is on the monster given by the seat's `+0x1DD` ([below](#the-attack-cursor-is-paced)) |
| The capture's seat, action capture | the same Attack every round; Spirit when its committed category `+0x1DE` is `4` |
| A monster seat that was casting (`+0x1DE = 2`) | casts the capture's spell id `+0x1DF` on its next turn (`BattleState::forced_monster_cast`, with the capture's already-debited MP credited back), at the seat given by `+0x1DD`, regardless of the target shape in the record (the scripted arm of Slime Divide stores the caster under an all-allies shape) |
| The party, on such a monster-cast drive | Spirit instead of Attack, so the caster is still standing when its turn comes (Zeto's two mid-cast captures sit in a party that kills him in two swings) |
| Any seat, message box on screen | Cross |

Monster seats are translated from retail's fixed pool slots `3..` onto the
engine's seating straight after the party.

<a id="the-attack-cursor-is-paced"></a>

### Attack cursor

The cursor's case-1 shot turns the yaw to `0x800 - bearing(target -> focus)` from the camera's
live focus (`0x801D5A6C..0x801D5AD0`,
[battle-stage-camera](../../subsystems/battle-stage-camera.md)), so the final yaw depends on how
far the ring's close-up had moved when the cursor opened. In a recorded capture the player waits
between presses and the close-up has finished. A drive that pressed every other tick opened the
cursor with the focus still a few hundred units short, and the shot was some `0x700` round.

The drive therefore waits for each glide to end before it presses toward the cursor, and walks the
cursor onto the captured monster (`BattleDrive::Menu`'s `pick`). On a three-monster rugi fight
recorded for the cursor (Barra, Barra, Slippery) the camera and the frame then read `1.000`; the
Gaza cursor states are unchanged.

### Arts strings

A party seat whose committed queue `+0x1DF..+0x1EE` holds an art starter (`0x19` / `0x1A`) entered
its turn through `Command`, so its drive uses `Command` too and confirms the string that
the arts entry fills in from the character record (`FUN_801DA34C`). `Auto` builds a
different queue under
the same state byte. The drive also handles these:

- **Gauge.** When the seat's live gauge `+0x154` is above its base `+0x156` (a Spirit turn the
  replay does not play extended it), the drive restores it before the round. The extension selects
  the saved string's band and pays for its arrows: `player_steal_skeleton_banner`'s five-arrow
  `0F 0E 19 27 0E 19 27` needs the `153` gauge over the `104` base.
- **Entered arrows.** The saved string is not always the turn the player entered.
  `battle_melee_hit_spark`'s Vahn holds `0F 0E 0F 0E` in band A while his committed queue
  `0D 0F 0E 19 27` is Right Up Down Up; confirming the saved string would strike Up, Down,
  Somersault, Down and reach `0x20` on the last Down swing, where retail plays the
  Somersault. The drive therefore takes the committed queue, converts it back to entered
  arrows (swings unchanged, each starter + art pair as its art's last arrow) and writes
  them into both bands before the round if neither
  holds them. A collapsed Hyper Art pair reads as the art's whole string (`koru_pre_*`: Gala's
  `1A 1D` is Lightning Storm's `R R U L`; read as its last arrow alone, the replay struck one Arms
  swing and the Done-band frame scored `image` `.352`). A queue that cannot be read back this way
  (a Super or Miracle tail) keeps the saved string.
- **Strike cursor.** On a strike-loop age capture whose clip is a dynamic art
  slot (`0x10` / `0x11`) , which the swing-clip gate does not check, the strike cursor
  `ctx[+0x15]` is gated too, because the age matches the turn's first clip that runs as
  long (`battle_vahn_tri_somersault_super`'s
  Somersault sits at cursor `5`; the age alone takes the first Down swing at
  `3`).
- **Latched id.** The same captures also compare the acting seat's latched raw staged id `+0x1DB`,
  the byte the anim commit copies before it rewrites an id `>= 0x10` to its dynamic slot
  (`0x8004AEB0..0x8004AEB8`). A starter and the art behind it both install into slot `0x11`, 
  and once the strike loop has staged the art and reached the terminator, the cursor has
  the same value for both:
  `minigame_muscle_dome_retail_skeleton_hyper_arts` holds Vahn on the Hyper Art `0x1E` at
  accumulator `0`, the pass it committed, and on clip and cursor alone the drive took the first
  `0x1F` pass, with the SpecialStarter `0x1A` still playing.

### Captures on an art's commit pass

A state saved on the pass that commits an art holds several values that the displayed frame, two
passes older, does not show:

- **Depth.** The commit zeroes the accumulator after its pass's framing ran, so the RAM's depth is
  the art arm's one-frame shot (`FUN_801D71B8`, `a3 = 2`), which finishes on that pass and leaves
  `ceil(gap / 2)` in the table. The displayed frame is behind by that gap
  (`RetailBattle::displayed_commit_live`): `1945` with step `103` is `2151`, and a scan of
  the
  frame's depth peaks at `2150`, where the speed lines match too. If the walker tasks form
  a chain across the lag, they give the depth directly: the capture's three tasks end on
  `2150`, `2048` and `1945`
  ([shots without rotation](displayed-frame.md#a-shot-that-turns-nothing)), and the seat uses
  `2150`.
- **Label.** The art-constant arm of the anim commit opens the art's name label on the same pass
  (`FUN_8004C650`, then `FUN_801D8DE8(0x4C, 0)`, `0x8004BB5C..0x8004BC40`), and the displayed
  frame has none. When the latched id is the queue's first art constant and the close-up
  accumulator (zeroed by the same commit, `8` a vsync) is younger than the display lag
  (`RetailBattle::move_label_unseen`), the image child closes the engine's label on the captured
  frame (`LEGAIA_SEAT_MOVE_LABEL_UNSEEN`).
- **Camera.** The pass's framing ran before the commit, so the RAM's step table still walks the
  previous clip's arm (TR z `1945`, where the art's own arm reads `1817`), and none of the
  engine's glides matches its endpoints. The harness uses the live pose directly
  (`RetailBattle::camera_behind_commit`, `LEGAIA_SEAT_CAM_BEHIND_COMMIT`,
  `BattleCamera::align_commit_pass`): `camera` `1.000`.
- **Speed lines.** The rays behind the banner are a static part, the effect-script table arm's
  code `45` (record `0x801F5628`, library mesh `13`; codes `10`, `46` and `47` spawn the same
  fan). Its program never moves it, so the RAM's position and rotation are valid for every
  frame since the spawn, and they are copied (`SPEED_LINE_RECORDS`). The replay's fan was
  about eight units and
  `19` angle units off, and every ray a few pixels wide of retail's.
- **Vahn's pose** is the remaining difference, and it does not depend on the display lag.
  The
  SpecialStarter's event-path cut freezes every slot until the art commits
  ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md)), so the child's frames
  from tick `460` to `536` of the drive draw one pose, and any retake inside that span
  (`LEGAIA_CAPTURE_DISPLAY_LAG` `3` or `18`) gives it. The gate's own tick `538` is the art's
  first pass.

### Harvest pacing

A party-strike capture played by `autorun_battle_harvest.lua` (scenario topic `harvest`) had its
arts target cursor confirmed 24 vsyncs after the entry's own confirm, about the `0xC`-frame tween
of the case-1 shot that the confirm arms (`0x50 -> 0x5A`, `FUN_801D388C(0xC, 0)` at `0x801D20B0`).
On these captures the drive holds the cursor until the camera has finished
(`ActionSteer::harvest_pacing`, `CorpusEntry::harvest`), so the round's first framing starts where
retail's did. On all other captures it confirms on the next tick: with the same pacing,
`battle_vahn_tri_somersault_super` fell by `.134`.

`battle_ropeway_party_gala_flying_knee_mid` reads `image` `.996`, `camera` `1.000`,
`battle_garmel_party_noa_lizard_tail_mid` `.999`. `battle_garmel_party_vahn_hyper_elbow_mid`
gained camera while its frame fell `.085`, with the focus `30` units off on the image child; the
next section gives the cause.

### Body framed in the strike loop

Case 7 arms again every pass on the midpoint of the attacker's and the target's body pairs, read
before the pass's draw. The RAM's framing therefore used the pair that the previous pass
left, while a state saved after the draw has the new one. Across a clip commit the two are
far apart. The Hyper Elbow state has Vahn's body `(214, -87)` on the art's first keyframe,
and the
arm read `(156, -48)` on the clip before, at cursor `120` (the endpoint `(44, -13)` is that pair's
midpoint with the target's `(-68, 24)`).

The clip-record ring `+0x234` keeps each pass's committed entry, so cursor-ring slot `1` decodes
on its own clip's stream, and its live pair comes from the position ring
(`framing_body::body_pair_on_ring_slot`). The capture puts the acting seat on the framed pair when
the endpoint gives that pair and not the RAM's (`camera_align::strike_framed_body`). On the RAM's
pair the image child armed its framing `40` units off retail's endpoint, and the alignment carried
that gap into the focus (`(159, -70)` on screen where the walk back read `(115, -41)`).

The walk back is correct. Decoded from the ring, the endpoints that the two earlier passes
followed are `(43, -14)` and `(53, -16)`, so the focus target did not follow Vahn's moving body
there, and a forward probe from the state (arm again, then a step of `inc * step`) moves
the camera as the walk back assumes. `battle_jou_party_vahn_chain_late` scores `1.000`.

### Target

A party attack capture's target byte `+0x1DD` is the monster that the player picked. The drive
moves the target cursor (the command picker's, or the arts entry's) onto that row before
confirming, because the strike shots point at the target, and the picker starts on the
first monster that earlier turns left in the ring.

## When the phase is held

- **A menu phase** is held when the engine's flow state equals the capture's and, for a per-member
  surface, the member is the same. It also waits for the battle camera's glide to end
  (`BattleCamera::is_gliding`).
- **An action phase** is held when the round is executing and the same seat holds the same
  `ctx[+0x07]`.
- **A menu surface** is then held with no input for `MENU_HOLD_TICKS` before it is sampled, on
  both the headless seed and the image child. The player had waited on a retail menu capture, so
  its camera has finished the transition that opened it (the case-`0` glide onto the member, or
  the submenu-exit swing back to the far framing on the commit confirm). Sampled on the tick the
  surface opens, `camera` would read the transition's first step.
- **Never reached.** The drive gives up after its budget or when the fight ends, and the `phase`
  detail then reads `driven by pad, never reached`.

A drive plays rounds that the retail history did not. A driven capture's combatant, bag, flag and
track channels are therefore read at the first prompt, where the seed placed them, and only
`phase` and `camera` at the phase itself.

If a drive cannot reach a phase, the fault is in the engine and not in the seeding. The
drive depends on two engine behaviours: a Spirit commit plays the spirit band `0x46..=0x48`
(retail's seed sends category `4` there unconditionally, `li v0,0x46` at `0x801E2F5C`), and the
battle flow byte follows the player into the item / magic / arts windows
([battle](../../subsystems/battle.md#how-the-engine-raises-the-flow-state)).
