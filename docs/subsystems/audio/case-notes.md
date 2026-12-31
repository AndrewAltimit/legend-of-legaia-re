# Audio: case notes

Part of [audio](../audio.md): measurements of individual scenes, fights and recordings that
support the rules on the topic pages. The site's [case-notes
page](../../../site/_content/subsystems/audio-case-notes.html) describes most of the same cases
for a general reader.

## Track selection

### Start then park in `juui1`

`juui1`'s entry starts `2011` (`+0x0C`) and, when the player arrives through `conc2`'s vortex with
`0x445` up, parks (`+0x21`) before its first `0x21`. Every `juui1_vortex_*` state holds the word
`4096`, the index pair on the park's `3086` and a silent slot. The rule is [a start followed by a
park](bgm-dispatch.md#a-start-followed-by-a-park-in-an-entry-script).

### Scenes whose entry script parks

`bylon` parks, then starts `2019` only inside its monastery box. `retockin` and `station` park on
the free-roam story state. `retock`'s rec-18 door into `retockin` raises sub-op 6, so `retockin`
keeps `retock`'s track.

### Park during the credits

`map01`'s entry parks behind `town0e` `P2[6]`, the credits' walk-away. The index pair settles on
`3086` under the black, and the track the epilogue started (`2001`) plays on through the scene
change, its sequence offset advancing without a break (PCSX-Redux film `town0e_p2_6`). The port
keeps the playing track there too.

### Two starts in `town0e`

`town0e`'s `P1[0]` starts two tracks in one pass, and the second is the scene's:

1. It starts `2016`.
2. It raises a side-band bank request (`36 01 80 ..`, op `0x36` sub `1`).
3. It raises a second request, which halts until the poller acknowledges the first
   ([script-vm.md](../script-vm/opcodes-effects-music.md#the-stream-gates-on-op-0x36)).
4. It starts `2070`, the scene's home track. Its cutscene records `P2[7]` and `P2[8]` each switch
   to their own track and back to `2070`.

The engine requests both starts on the first frame and plays `2070`, on a picker visit and on the
FMV 8 hand-off alike. `2070` is sound-test track 70, `M122` "Blessed Rim Elm" (extraction `1058`),
the ending's arrangement. The town theme `town01` plays is `M14B` (`2016`) ([music
tracks](../../reference/music-tracks.md)).

### Ending theme states

The mednafen ending states confirm the [slot-10
load](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10) (`ending_banner_mask_closed`,
`ending_vignette_fullscreen`, `ending_panel_corner` in `edteien`; `ending_vignette_biron` in
`edbylon`):

- Slot 10's sequence record is open (`+8 = 1`, VAB id `+0xC = 10`) while the BGM record is closed.
- Its sequence buffer holds extraction `1062`'s SEQ chunk byte for byte.
- VAB 10's SPU base is slot 0's (`0x800917B0[10] == 0x1010`), and the sounding voices start inside
  the region that bank was sent to.
- Every program change in the score names a program only `1056` defines.

## Control words and releases

### Replay in an inn stay

An inn stay's closing sub-op `4` replays `retock`'s `2015` on vsync `356`, and its first chord
keys on `372`, the sixteen vsyncs a fresh start takes ([walk
film](../../tooling/walk-film.md#the-musics-columns), `inn_stay`).

### Replay after a timed release

`bubu2` `P2[2]`'s timed release stops its score at vsync `4554`, and the replay at `5109` plays it
again from its top. The replay call `FUN_80026478` costs `25066` cycles inside the op on the
film's state (`retail-exec frame-cost --funcs 80026478`,
`captures/film-retail/_w82-s5b/bubu2_p2_2`).

### Fade and replay in `bylon`

`bylon` `P2[13]`, Master Zopu's dinner talk, fades the score (`5 (200)`) under "I will tell
everyone", replays it with `2 · 4` when the hall cheers, and fades it for good after the meal
(`5 (200)` at `+0x1377`). The replay has to restore the volume for the cheer to be heard with
music (disc-gated `engine-session/tests/bylon_dinner_disc.rs`).

### Timed release counts

[`autorun_audio_timeline.lua`](../../../scripts/pcsx-redux/autorun_audio_timeline.lua) logs the
elapsed count every vsync. The rules are in [timed release](bgm-control.md#timed-release).

- **`opstati` into `opurud`**, off `s1_newgame_field`: `opstati`'s closing record arms `5 (90)` as
  it changes scene. The count climbs `2` a frame to `72` before the init, holds there through
  `opurud`'s load, and expires in `opurud` at `91`, after the fade has left `2063` at volume `16`
  and before `opurud`'s `2064` commit.
- **`nilboa`**, from `nilboa_delilas_family_pose`, inside `P2[7]`'s `9 (2028) · 5 (60) · 0xA`: the
  state holds `2032` at volume `83` with flag `0x20` up, twenty-four calcs into the fade. The
  count reads `24` and climbs one a vsync to `62`, where the release stops `2032` (`39` vsyncs
  on); the commit follows `165` vsyncs later.
- **`kor5` `P2[5]`**, at frames of 4 vsyncs: the closing fade, a deadline of `60`, opens on vsync
  `2307` and its source stops on `2375`.
- **Inn stay**: the `90` stops its score on the frame the step-4 hold reaches it.

## Scene entry and battle music

### Rim Elm's opening and its attack

`town01`'s `P1[0]` starts global id 2016 and then, while system flag `0x225` is clear, issues a
sub-op 2 stop (`+0x5D..+0x91` of the record). This is the opening's silent dawn. The opening
cutscene records end it with their own sub-op 9 restarts (`35 E7 07 09`, `35 E0 07 09` + sub-`0xA`
commits in the same MAN). In the retail s3 free-roam capture flag `0x225` is still clear and pause
bit `_DAT_8007B750` bit 1 is clear as well.

`town0b` (Rim Elm under attack) selects its track by flags. It is reached only through `MV2.STR`'s
hand-off, after `town01`'s attack timeline (`P2[25]`) raised `0x147` and left `0x141` clear. Its
entry script opens on the Rim Elm theme (`35 E0 07 01`, 2016). When `0x147` is set and `0x141` is
clear it then takes the attack arm (`P1[0]` `+0xF3`): the attack theme `35 DA 07 01` (2010) with
the subtractive night grade `34 01 30 30 00 14`. Every retail `town0b` state holds
`0x8007BAC8 = 2010`. A picker entry with neither flag set would take the other arm and play 2016,
so the [free-roam setup](bgm-scene-entry.md#story-flags-on-a-cold-entry) seeds `0x147`.

### Formation rows shared with random encounters

`teien`'s row `0` is the Berserker fight its `P2[1]` stages, and a random roll can land on the
same row. The `teien_berserker_*` states rolled it, so nothing ran the record: the track word
holds the field's `2054` and the fight plays the default bundle's `2027`. The record opens by
raising `0x1C8`, which those states hold lowered, and that is how the comparison seed tells the
two apart.

`nilboa`'s second and third Delilas duels are entered by the records the entry script spawns on
the return from the duel before (`P2[22]` behind marker `0x477`, `P2[23]` behind `0x478`), and the
entry's install slice parks the track on `4096` under the same marker. Their sound sets are `-1`
for the Lu duel and `4` for the Gi duel.

### Battle returns

`rim_elm_gimard_victory` (`town0b`, a scripted fight on the scene-local `1000`), in vsyncs from
the mode-`2` store `E`:

| Vsync | Retail |
|---|---|
| through the results hold | the battle score plays at `107` |
| `E + 151` | its ramp starts |
| `E + 258` | it reaches `1` |
| `E + 297` | the poller forces `-100` |
| `E + 368` | the battle sequence closes and the field track plays from its head |
| `E + 424` | the first field frame |

No cue keys between the results frame and the field.

The recordings of [real retail PCM](pcm.md) hold the same return, and the [`mix`
channel](pcm-cast-core.md#the-mix-channel) scores it. `noa_levelup_fight_pre` plays on with no
input through its last blow, the results and the load. Mednafen's score ramps down from `16.7` s
to silence at `19.3` s, and the field's track opens at `19.35` s. The engine's own mix of the
seeded fight holds the score to the end of the ramp and opens the field's track `0.15` s early.
The recording repeats to the sample, so its start is the right one. The port's fight rolls its
own hits, and after them retail runs `3`-vsync frames (from one of `535` hblanks on) where the port's
passes are priced under the `2`-vsync edge, so the port's fight ends about six vsyncs sooner. The
load behind it is `405..408` vsyncs in the recording and `403` in the port. `rim_elm_gimard_seru_capture_after`'s field
opens within `0.1` s as well, because the load is priced on the drive that recorded it ([a return
on a seeking drive](../cutscene/credits-hold.md#a-return-on-a-seeking-drive)). On PCSX-Redux's
drive the same return is `0.9` s shorter: the ramp opens half a second early and the track `0.85`
s.

### Fight under a parked word

`retockin`'s track word is the park, because the door from `retock` kept `2014` behind sub-op 6. A
capture from `battle_retockin_skull_knight_strike` reads the field source stopped by the intro,
the battle sequence ramped to volume `1` by the init, and no load. Both are silent from the
fight's end until a scene starts a track. The harvester's region write rolled that fight, so the
capture pins the rule; it is not a route a player walks.

### Slow release across a swap

A retail run from `retock_field_card_boot` pokes track `2020` and then `2001` into the track word
([`autorun_bgm_swap_voices.lua`](../../../scripts/pcsx-redux/autorun_bgm_swap_voices.lua), the
latency probe's store with the voice records logged). The close cuts two of `2020`'s notes
(program `0`, keys `60` / `61`) to `(0, 0)`. Their envelopes are near `27000` at the attach `61`
vsyncs later; three vsyncs on they are at `2150` a side, and they stay audible for about `80` more
vsyncs. The same poke from `2015` leaves no envelope above zero by the attach. Grade `capture`.
The rule is in [release tails at the next
attach](bgm-scene-entry.md#release-tails-at-the-next-attach).

## Track swaps and doors

### Commit frames

- **`ropeway` `P2[31]`**, walk film (the `sflags` and `stage` columns, PCSX-Redux): the select
  (bit 0) reads at vsync `31`, the stage word `4` at `93`, bit 3 at `95` and the commit's bit 4 at
  `96`, its `VSync(0)` close holding that frame a vblank.
- **`kor5` `P2[5]`**, at frame step `3`: the commit closes the old track on vsync `41`, the source
  opens on `47` and plays on `50` ([walk film](../../tooling/walk-film.md#the-musics-columns)).
- **`noaru` `P2[30]`**: the record's `35 00 00 09` meets the battle pre-stage's `PLAYER` head read
  on its first pass. Stage `0` reads the drive busy on row `33` and goes on at `35`, and the `0A`
  commit passes on `98` (a watch of `gp+0x744`, `gp+0x988` and the driver state `gp+0x980`).

### Start and pause in `vozz`

`vozz` `P1[7]`, the Genesis Tree's revival, runs `1 (2035)` and `2` in one slice, then the burst,
then `4`. Retail's capture holds bit 1 from the start to the replay, and the theme is first heard
at the replay.

### Side-band requests

- **`nilboa`**: the Delilas intro stores `2093` on a frame of `4` vsyncs, runs its next two passes
  on frames of `3`, and is acknowledged `70` vsyncs after the store. At a steady frame of `2` a
  request takes `66`.
- **`uru` `P2[32]`**: the record's opening `4C 33` (pass of vsync `31`) starts `PLAYER1`'s head
  read on `35`, idle on `55`, and the side-band request the record stores on `46` waits for it
  (breakpoint film of `uru_field_run`). Another pre-stage read, a `16`-sector `PLAYER` head from
  vsync `364` to `382`, delays a request issued on the same frame: the pair is level `84` vsyncs
  after the store.

### Music kept across doors

- **`map01` from `opurud`** (`s2_rimelm_town01`), entered behind `opurud`'s `P2[9]` sub-op 6: the
  word is `2000` (`map01`'s first start), the requested and loaded index are both `990`, and the
  field source plays `2064`, the opening's track.
- **Sol's floors**: `kor4` starts `2045`, its rooms `koin6` / `koin4` start `2041`, and every
  `kor4` door into them carries sub-op 6. The route-walk states hold `2045` under the word `2041`.
- **`son` from `map03`** (`son_field_door_hop`): the entrance record `P2[13]` runs sub-op 6, and
  `son`'s entry starts `2058` and parks on `0x1000` under a story test (`P1[0]` `+0x0C`, `+0x23`).
  The state holds `2000` sounding under the park word.

### Genesis Tree revival

`vozz`'s Genesis Tree scene (`P1[7]`) raises `0x2C3` and sub-op 6 together before its own change
into `map01` (`+0x468`..`+0x478`). `map01`'s entry then spawns `P2[31]`, which returns to `vozz`
through a second kept door, and `P2[17]` in `vozz` clears `0x2C3` (`62 C3` at `+0x12`). The track
that plays throughout is the one the first door brought.

The retail chain, played on from `vozz_genesis_tree_songi` with the pad
(`autorun_story_forward.lua`), logs bit 2 at the `vozz` -> `map01` change and again at `P2[31]`'s.
It holds `2035`, `vozz`'s theme, under `map01`'s word `2000` (`map01_tree_revival_cutscene`) and
under `vozz`'s own `2035` afterwards (`vozz_tree_revival_return`). The state
`vozz_ozma_hatching_hover` plays `2000` instead, because it reached `map01` through `garmel`'s
plain door with `0x2C3` poked: that door started `2000` afresh and `P2[31]` kept it.

The engine runs the same chain. `door_keep_bgm_disc.rs` keeps the music across `P2[31]` taken as a
door, across the entry script's own spawn of it, and across a kept door into the overworld. A door
replay that seeds a captured bank has to raise `0x2C3` again (`arrival.flags` in
`scripts/scenarios.toml`): `P2[17]` cleared it before the capture, and `vozz`'s entry script reads
it to issue its start inside the latch window (`72 C3` at `+0x8C`).

### Timeline of a door

The door from `kor` to the overworld `korout` measured on retail with
[`autorun_audio_timeline.lua`](../../../scripts/pcsx-redux/autorun_audio_timeline.lua)
(`LEGAIA_POKE=15:3:30:50` stands the player on the door from `kor_field_route_walk`; frame step 2,
vsyncs from the poke):

| Vsync | Retail |
|---|---|
| `+2` | the scene word names `korout`; the door's walk-out runs in mode `3`, `kor`'s `2005` at full |
| `+82` | mode `2`, the field init |
| `+85..+191` | the field source's flag `0x20` up, its volume `107 -> 1`, one step a vsync: the `0x78`-tick ramp |
| `+123` | the entry script's head start stores `2000` (requested `2000`, loaded `-100`) |
| `+211..+213` | the source closes, its last voices off; nothing sounds |
| `+268` | the poller attaches the new track; `+269` is `korout`'s first frame |
| `+283` | the score's first key-on |

The engine plays the walk-out the same way (`72` ticks at full volume on the same door) and
shortens the `0x78`-tick ramp to its `30` ms fade at the change. It keys the new score's first
note `17` frames after the first frame: the two frames the cut holds the start, plus the score's
own lead-in.

In the other direction, a film of `korout` into `kor` (mode `2` on vsync `105` behind a step-`2`
frame) gives the timing the [retail-faithful mode](bgm-swap.md#port-in-the-retail-faithful-mode)
reproduces:

| Vsync | Retail |
|---|---|
| `108` | flag `0x20` up |
| `109..214` | the volume steps `106 -> 1`, on the same vsyncs as the engine's |
| `186` | the install slice's word store |
| `235` | the source closes |
| `291` | the new track plays |
| `345` | the side-band acknowledge |
| `346` | mode `3` |

That door holds mode `2` for `241` vsyncs, and for `286` with the pause menu opened and closed on
the way ([first door after a menu](bgm-swap.md#first-door-after-a-menu)). A Door of Light used
from `kor` after a menu starts its ramp `48` vsyncs into mode `2`, where a walked door starts it
on the third.

## Sound effects

### Cutscene banks in slot 6

`vozz`'s Genesis Tree touch `P1[7]` requests `3103` (`36 01 80 1F 0C` at `+0x5B`) and pushes
`0x211`, a category-`3` row of `vozz`'s record 0. The retail states from
`vozz_tree_vahn_touch_box` on play its two voices out of VAB slot 6 (voice records 22 and 23,
`+0x18 = 6`, latch `1`). `map01`'s story-cutscene arms request `3001` ahead of each spawn, and
each tears it down before its scene change. The rule is [side-band bank in slot
6](sfx.md#a-slot-6-side-band-bank-takes-every-cue).

### Knockdown cues under Theeder

The three monsters struck by Theeder each ring the sustained cue `0x27A` from their knockdown. The
recording was frame-stepped from `theeder_summon_mid_cast` with every seat's anim bytes and the
drainer's latch logged (`scripts/mednafen/drive-timeline.py --seats-out`), in vsyncs from the
state:

| Vsync | Event |
|---|---|
| `+881`, `+890`, `+917` | the three monsters commit their knockdown `4`; each rings the cue `36` vsyncs in |
| `+918` | seat 3's cue keys, and `gp+0x40C` reads `0x27A` with one voice held |
| `+926` | seat 5's push is a held repeat and is dropped |
| `+941` | seat 3's hand-off to idle (`+0x1DB` `4`, staged `0`) writes `-1` and releases the voice |
| `+953` | seat 4's push keys again |
| `+977` | seat 4's own hand-off releases that |

On its own steps the engine keys three `0x27A` where retail keys two. The [release
rule](sfx.md#a-hit-reactions-commits-release-the-run-too) is the same and the pacing differs. The
three hits land a constant `6` ticks off retail's and each knockdown rings its cue `36` vsyncs in
on both sides, but the flinches run `99`, `100` and `102` ticks against retail's `98`, `99` and
`98`. Retail's seat 4 commits its knockdown on the vsync before seat 3's cue drains (`+917`
against `+918`), so its teardown finds nothing held. The engine's commits three ticks after and
tears the cue down. Driven on the recording's own steps (`LEGAIA_CAST_STEP_TRACK`), the flinch
ends do not move.

### Slot 2 and slot 6 captures

Two probes of
[`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua) watch the
latch `0x8007BAFC` for writes, exec-break the VAB loader `FUN_8001FC00` (`a0` raw PROT index, `a1`
slot), the closer `FUN_8001FF58`, the mode initialiser `FUN_8001DCF8` and the warp `FUN_80025980`,
and sample both enable bytes every vsync. The rule they support is [residency of slots 2 and
6](sfx.md#residency-of-slots-2-and-6).

**Field to battle to field** (`retona_field_card_boot`, the step counter `0x8007B5FC` poked to
`1`, a Cross cadence through the fight):

| vsync | event |
|---|---|
| 174 | `FUN_8001DCF8(0x0A)` - the encounter transition; latch still `1` |
| 444 | `FUN_8001DCF8(0x0C)` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`), latch `-> 0` at `0x8001DFC0`; slot 6's enable drops |
| 638, 674 | the battle scene loader (`ra 0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`, twice; slot 2 enabled at 675 |
| 3853 | raw `0x37B` (PROT 0889) into slot `11` at results, closed again at 3886 |
| 4252 | the field init closes `2`, `7`, `8`, `11` (`0x801D68A4..0x801D68BC`); slot 2's enable drops |
| 4379 | the field init loads raw `0x36E` (PROT 0876) into slot `6` (`ra 0x801D7034`), latch `-> 1` at `0x801D7028`; slot 6 enabled at 4437 |

**Field to minigame** (`baka_fighter_entry_pretransition`; that state's resident SCUS carries the
new-game starting-bag seed, a patch site outside every audio path):

1. The warp `FUN_80025980` (`ra 0x800161A4`) clears the latch at `0x800259A4` and closes nothing.
2. `FUN_8001DCF8(0x0C)` runs from the minigame overlay (`ra 0x801CF05C`) with the mode word
   `0x18`. Its close-and-clear arm requires the mode word to read `0x14`
   (`0x8001DF74..0x8001DF80`), so it does **not** run.
3. The overlay loads PROT 0869 into slot `2` (`0x801CF250` / `0x801CF288`).

From vsync 381 on, slots 2 **and** 6 are both enabled over the one region: slot 6's header is PROT
0876's and the samples under it are PROT 0869's.

**Muscle Dome hub** (`minigame_muscle_dome`, a retail mednafen state at mode `0x19`): latch `0`,
slot 2 **closed**, slot 6 **open**, and the shared header at `0x8008D708` is PROT 0876's (`pBAV`,
total size `0x2C090`, the same header bytes as the field state `s3_rimelm_freeroam`). The hub's
region holds the field bank intact and no class-2 bank.

**Muscle Dome round.**
[`run_w3a_captures.sh dome`](../../../scripts/pcsx-redux/run_w3a_captures.sh) starts from
`baka_fighter_entry_pretransition`, changes the warp's `u16` sub-id `0x8007BA34` from `4` to `5`
so the mode-24 init streams the arena (PROT 0977) and not the Baka overlay, and drives a Cross
cadence into a round:

| vsync | event |
|---|---|
| 140 | the warp `FUN_80025980` clears the latch at `0x800259A4` |
| 347 | the hub runs (mode `0x19`): slot 2 closed, slot 6 open, header at `0x8008D708` PROT 0876's |
| 933 | `FUN_8001DCF8(0x0C)` from `0x80055D64` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`); slot 6's enable drops |
| 1095, 1131 | the battle scene loader (`ra 0x800523B4`, `0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`; slot 2 enabled at 1132 |

In the round the shared header is PROT 0869's (`pBAV`, total size `0x2FB00`), so the class-2 bank
replaces the field bank.

### Side-band cue after Caruban

`rikuroa`'s entry script, with flag `0x289` up after the Caruban fight, requests side-band `2012`,
starts track `2025` and spawns P2[50]. That record shatters Caruban and rings cue `0x20D`, a
side-band one-shot whose sample ends on an end flag with no repeat. The track loads a few frames
after it and, in the port, overwrites the bank. A voice left on the old span would read the new track's instruments, and a looped one would
sound as a horn over the scene, so the port moves such voices
[with their bank](sfx.md#voices-on-a-moved-bank). Pinned by
`engine-session/tests/rikuroa_caruban_aftermath_audio_disc.rs`.

### Rumble in `rayman`

`rayman`'s collapse scenes (`P2[7]`, `P2[19]`) start parts with [looping
emitters](loading.md#ending-a-scripted-loop): the rumble, cue `0x3E` on voices 16..17, and a
runtime cue on voice 19. They loop while the record's flags are up (`0x5A0` / `0x5A1` for the
rumble) and halt once it clears them.

## Sequencer, reverb and voice

### Voice numbers and the silent history

On `2013` from `theeder_summon_mid_cast` retail keys voices `6, 8, 9`, and a run whose [silent
history](sequencer-voices.md#silent-history) starts from index `0` keys `6, 9, 10`: voice `8` is
silent since index `0` on retail's side, `9` on the port's.

### Dropped note in track `2064`

The retail interpreter shows the [stray store of a dropped
note](sequencer-voices.md#dropped-notes) on `s2_rimelm_town01`'s `2064`. At calc `12651` the
note-on's `0x80065B50` writes `5FC8`, and `0x80066D74` writes `0` over it. With the port's
`Sequencer::note_dropped`, `2064` reads alike in every channel but `level`.

### Reverb tail in the Muscle Dome hub

`minigame_muscle_dome` holds every voice silent and a reverb tank of residues (`3010` halfwords at
`-1`, `1074` at `+1`, none past `7`). Mednafen's recording of it reads exactly `0` from `0.5` s
on. With mednafen's [product decomposition](libspu.md#reverb-arithmetic) the resumed SPU matches
the recording sample for sample through the decay and the silence after it, up to the hub's first
key-on.

### Voice level under a duck

A frame-stepped `orb_summon_mid_cast` has the audio level stepping from `180` to `161` across the
first `21` vsyncs of Orb's voice, and the recording plays the voice `0.74` dB over the cue gain
from its second second on. The rule is in [playback level](voice-shouts.md#playback-level).
