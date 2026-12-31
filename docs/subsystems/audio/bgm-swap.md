# BGM: track swaps, doors and scene changes

Part of [audio](../audio.md): how the poller `FUN_800243F0` swaps one track for another, the
matching loader for the side-band sound bank, and what happens to the music at a door.

<a id="the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa"></a>

## Track swap

A track change runs in stages, one per game frame, because the new bank has to be read from the
disc. The poller `FUN_800243F0` keeps a stage counter at `gp+0x744` and runs it through a 7-entry
jump table (`0x800108C8`) while `_DAT_8007BAB8 != _DAT_8007BA9C`, that is, while the [resolved
index](bgm-dispatch.md#resolver-arithmetic) differs from the loaded one. A script can start the
change in two ways:

- **Sub-op 1** stores the new id and the poller does the rest. The old track stops about six
  vsyncs in.
- **Sub-op 9** stores the id and raises bit 0 of the sound flag word. The old track then keeps
  playing until the script commits the change with **sub-op `0xA`**, so a
  cutscene can choose when the old music stops.

The stages are listed in [stages and timing](#stages-and-timing). The sequence of a
script-committed swap is:

```mermaid
sequenceDiagram
    participant S as Script, op 0x35
    participant F as Flag word 0x8007B750
    participant P as Poller FUN_800243F0
    S->>F: sub-op 9 stores the new id, sets bit 0
    P->>P: wait for CD idle, arm 30-frame settle
    Note over P: bit 0 set, so the old track keeps the slot
    P->>P: kick payload load, count the settle down
    P->>F: set bit 3, load settled
    Note over P: stalls while bit 0 is set and bit 4 is clear
    S->>F: sub-op 0xA sees bit 3
    S->>S: detach and close the old track
    S->>F: set bit 4, clear bit 1
    P->>F: clear bits 0, 3, 4
    P->>P: install SEQ, re-attach slot, latch the loaded index
```

### Sound flag word

The flag word `_DAT_8007B750` coordinates the poller with the script. The table lists every writer
in SCUS and every based overlay image (store-offset scan,
[`address-reference-scan.md`](../../tooling/address-reference-scan.md)):

| Bit | Meaning | Set by | Cleared by |
|---|---|---|---|
| 0 | script-owned start pending (defer the slot teardown to the script) | sub-op 9 (`0x801E0260`) | poller commit (`0x8002472C` clears 0/3/4), scene entry `FUN_8003AEB0` |
| 1 | BGM slot paused / detached | sub-op 2 (`0x801E0150`), sub-op 3 (`0x801E0174`), dance overlay `0x801CF328` | sub-op 1, sub-op 4, sub-op `0xA`, scene entry, game-over `FUN_8003C7EC` |
| 2 | "music not change": keep the audio across the next field init. The initializer skips its BGM ramp and close (`0x801D6A84`) and its key-off of voices `0x10..0x17` (`0x801D6B88`), and the poller latches any start without loading it ([below](#a-door-keeps-its-music-only-behind-sub-op-6)) | sub-op 6 (`0x801E01D8`) | field overlay `0x801D7348` |
| 3 | **load settled** - payload staged and the settle delay elapsed | the poller, one site only: `0x800246D0` (`\| 8`) | poller commit `0x8002472C` |
| 4 | **release-ack** - script has released the old slot occupant | sub-op `0xA` (`0x801E02B8`) | poller commit `0x8002472C` |

### Script commit

After setting bit 3 the poller **stalls** (`0x800246E0..E8`) while bit 0 is set and bit 4 is not,
so a swap started by sub-op 9 waits for the script. Sub-op `0xA` (arm `0x801E0264`) waits for bit
3, releases the paused occupant with `FUN_800266E0` and `FUN_80026520`, then sets bit 4 and clears
bit 1. `FUN_80026520` clears the source's active flag and `SsSeqClose`s the handle; `FUN_800266E0`
only rewinds and detaches. A port that implements the sub-op 2 stop (which raises bit 1) but not
the `0xA` commit leaves the music detached after the cutscene.

The arm returns early when `_DAT_8007B868 != 0`, as do `FUN_800266E0`, `FUN_80026520` and
`FUN_80026478`. That word has **no setter in SCUS or any based overlay**; its only store is a
bit-1 clear in the boot mode-init `FUN_8001DCF8`. It is the dev/dual-mode flag and is zero in
retail play.

### Port of the commit

The host resolves BGM bytes synchronously, so bit 3's wait is satisfied on arrival.

- `SceneHost::route_bgm_events` holds a sub-op 9 select (`pending_bgm_swap`, the bytes resolved at
  the select) while `AudioState::start_pending_commit`, the port's bit 0, is up. The commit
  releases the occupant (`BgmDirector::stop`) and starts the held track.
- A commit with nothing held routes to `BgmDirector::unhalt_pause`, which releases the source only
  if the pause latch is still set and then clears the latch.
- A select whose window a scene load ends (the MAN loader clears bit 0) is attached at the next
  drain, unless a start in that drain replaces it, because the poller reads the latest word.

See `ghidra/scripts/funcs/800243f0.txt`, `800266e0.txt`, `80026520.txt`.

<a id="the-swap-takes-a-settle-and-a-read"></a>

## Stages and timing

A track started mid-scene is first heard a little over a second after the op, because stage 3
waits 56 vsyncs on the CD read whatever the bank's length (on PCSX-Redux, whose drive does not
model the head's travel; a drive that seeks takes [longer](#a-seeking-drive)). The poller runs one stage per call and
one call per game frame, through the table at `0x800108C8`:

| Stage | Arm | Does |
|---|---|---|
| 0 | `0x800245F0` | wait for CD idle (`FUN_8003DE7C(1)`), arm the settle `gp+0x768 = 0x1E` (`0x8002460C`) |
| 1 | `0x80024818` | wait for CD idle |
| 2 | `0x8002461C` | unless bit 0: detach and close the field-BGM slot `0x8007052C` (`0x80024648..0x8002465C`); kick the payload read `FUN_8001FC00`; under `cdmode == 2` the settle becomes 60 (`0x800246A4`) |
| 3 | `0x80024818` | wait for the read |
| 4 | `0x800246B4` | wait for the settle to reach zero, set bit 3, stall while bit 0 is up and bit 4 is not, then clear bits 0 / 3 / 4 |
| 5 | `0x80024778` | install the SEQ (`FUN_8001E54C`) |
| 6 | `0x80024790` | unless bit 1: re-attach the slot (`FUN_80026478`); latch loaded = requested |

The settle counts down by the frame step on every call from stage 0 on (`0x80024880..0x80024894`;
under `cdmode == 2` by one, with a `VSync`). A mid-scene start therefore sounds at stage 6: the
settle or the read, whichever is longer, plus two frames.

Stages 0 to 2 cost a game frame each, however long that frame runs, and stages 0 and 1 do not pass
while the drive is busy. A track asked for on a scene's first frames can therefore start late:
`opurud`'s record asks for one on the frame the battle effect file starts to load, and the walk
waits two frames for the drive. The port runs the same passes (`BgmSwapPoller::drive_pass`), held
against retail's poller call by call in `crates/retail-exec/tests/bgm_resolver.rs`.

The battle file starts a frame earlier than usual there. The poller counts two calls
(`_DAT_8007B858`) before it reads anything for a battle, and the field init calls it at least once
(`0x801D72D4..0x801D7320`). An init that reads a bank enters the field with the count at `0`; one
with nothing to read enters with it at `1`. The credits read nothing at all: the poller returns at
its entry while their one-shot latch `_DAT_8007B9B8` is up (`0x800243F4..0x8002440C`).

The poller's second slot, the side-band bank, reads its banks in one of two ways. A bank for sound
slot `3` (requests `2000..=2999`) comes in one read of `0x34800` bytes, `56` vsyncs. A bank for slot
`6` (`1000..=1999`, or `3000` up) comes in two: `0x25800` bytes (`0x800249F8`), then the rest from
stage `4` (`0x80024A50..0x80024A68`), `43` and `36` vsyncs. `bubu2`'s request of `3103` is
acknowledged `104` vsyncs after its frame, and a load that asks for one (`vozz` to `map01`, `3001`)
runs `23` vsyncs longer than one that asks for a slot-`3` bank.

Three rules concern the words a script can issue during the walk:

- Two script arms wait on it by running their own instruction again (`0x801DEE4C`): sub-op 9 while
  a swap is in flight (`0x801E0238`, requested against loaded) and sub-op `0xA` until bit 3
  (`0x801E0288`). Sub-op 1 waits on nothing: it stores the word (`0x801E012C`) and the next poller
  call starts the walk.
- Stage 6 latches the requested index of that call (`0x800247B4..0x800247C4`), not the one stage 2
  read, so a new word arriving past stage 2 plays the old track and reports the new one loaded.
  The port's `route_bgm_events` starts the newer word instead. No script reaches that window: a
  walk of every scene MAN finds no second sub-op `1` a frame or more behind a first inside the
  read
  ([settled](../../reference/re-settled-threads/audio.md#no-script-changes-the-bgm-word-inside-a-swaps-read)).
- Stage 4's commit also closes battle source 5 (`0x80024750..0x80024760`) and holds every source's
  volume at `0` until stage 6. A battle theme is stopped only by the next walk.

### Commit and attach frames

A script-owned swap attaches three passes after the commit; a plain start attaches two passes
after bit 3. The stage-3 pass that finds the read done writes the stage word `4`. Bit 3 rises on
the stage-4 pass a game frame later (`0x800246D0`), and a sub-op `0xA` waiting on it commits in
that frame, after the poller's call, so the pass that reads the commit's bit 4 is the next
frame's. The port's walk runs the read plus a frame step to bit 3 (`BgmSwapPoller`,
`World::tick_bgm_swap`). [`ropeway`'s film](case-notes.md#commit-frames) shows the order.

### Waiting on the drive

Stages `0` and `1` poll the drive (`FUN_8003DE7C(1)`, `0x800245F0`, `0x80024818`), and a pass that
finds it busy stays on its stage, so the settle that stage `0` arms and the read that stage `2`
starts both run a frame later ([`noaru`](case-notes.md#commit-frames)). The port tests the same
drive on each game frame's poller pass (`BgmSwapPoller::drive_pass`,
`World::bgm_swap_drive_pass`), and counts the battle pre-stage's read in flight as the second
slot's walk and the mode switch do.

### Swaps inside a scene load

A scene's entry start takes no time on screen. The field init calls the poller in a loop with no
`VSync` until requested and loaded agree (`0x801D72D4..0x801D7320`), so the settle runs down in
microseconds and the read is part of the load. The first field frame comes after the install.

### Measured timing

[`autorun_bgm_swap_latency.lua`](../../../scripts/pcsx-redux/autorun_bgm_swap_latency.lua) makes
sub-op 1's store into the track word from a retail field state and logs the poller every vsync
(frame step 2 throughout):

| State, word | Entry | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 6 (attach) | Playing |
|---|---|---|---|---|---|---|
| `retock_field_card_boot`, `2001` | 989, 78 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |
| `town01_field_card_boot`, `2045` | 1033, 74 sectors | +2..+6 | +7..+62 | +63 | +67 | +69 |
| `retock_field_card_boot`, `2022` | 1010, 27 sectors | +1..+5 | +6..+61 | +62 | +66 | +68 |
| `retock_field_card_boot`, `2044` | 1032, 101 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |

Each stage column gives the stage word as a vsync reads it, which names the stage the next call
runs. The install runs on the frame the word turns `6`: the source opens there with its sequence
stopped. The re-attach runs on the frame the word returns to `0`, and the play flag and the loaded
index rise with it. The track therefore plays three passes after the word first reads `4`, and
behind a commit three passes after the commit's frame ([`kor5`](case-notes.md#commit-frames)).

The read sets the length of the walk and the settle does not: stage 3 waits 56 vsyncs on every
entry, from 27 sectors to 101, so the time does not follow the entry's size. The poller looks once a
game frame, so the 56 is the even pass a frame step of 2 falls on. Over the swaps of the recorded field
cutscenes no pass 54 vsyncs in finds the read done and every pass 55 or more in does: `op_newgame`'s
word `2054` is still reading at 53 and done at 55 (grade: capture). The old track's slot
closes at stage 2, about six vsyncs in.

<a id="a-seeking-drive"></a>
### Read time on a seeking drive

Where the head stands decides the rest. Mednafen's drive, stepped a vsync at a time through the
opening's `opurud`, goes from the scene's block (sector `25 967`) to the battle effect file
(`48 016`) and then to the track (`52 131`), and stage 3 holds `66` vsyncs. The port computes the
seek and the read from the head's last place (`World::field_read_vsyncs`,
`battle_cd_drive::seeking_read_cycles`) under a console's or Mednafen's timing
(`WorldToggles::field_cd_timing`), for the swap and for the battle pre-stage's reads. With PCSX-Redux's
timing, or with the load pauses skipped, it keeps the 55.

A door's init waits on the same reads. Its poll takes the track (`105` sectors) and then the
side-band bank, and the head's way from the scene's pack to each decides how long they take: from
`town01` into `map01` the track is in `52` vsyncs after the poller starts, against `60` on average
over the measured doors. The port prices both reads for the door at hand
(`mode_entry_init::SeekingDoorPoll`), so the new track starts on retail's vsync as well as the load
ending on it. The ending theme's three reads (PROT 1062, then 1056 in two parts) replace the
poll, and are priced the same way (`seeking_ending_theme_vsyncs`): `181` vsyncs from the close to
mode `3` on Mednafen, against `174` on PCSX-Redux.

The poller's side-band bank and a script's track are read from their own places in PROT
(`World::sound_entry_lba`). Bank `2018` in `garmel` takes about `70` vsyncs with its seek.

The install waits for the SPU transfer of the bank's sample body. On Mednafen that transfer runs at
`48` cycles a word, read off the install frames of a `4864`-word voice bank, bank `2018` and track
`2052` (`chunk_install::mednafen_transfer_cycles`), so the frame that installs track `2052` costs
about `670` hblanks more than its decode. The port charges a field install under Mednafen's timing only.
No console has been timed. The two banks of a battle's end are charged the same rate on a console's
timing too ([their passes](../battle-stage-camera/frame-cost-console.md#passes-of-a-battles-end)).
PCSX-Redux's transfer is part of its own install price. Grade `capture`.

### Port of the swap

- **Clock.** `legaia_engine_system::sound_state::BgmSwapPoller` runs the walk on the vsync clock,
  stored at `AudioState::bgm_swap`. It uses the measured stage-4 time as
  `World::BGM_SWAP_READ_VSYNCS` (55, from the stage-2 pass) and three poller passes to the attach
  (the settled pass, the install, the re-attach). The passes are counted, not timed, so on frames
  of three vsyncs or more the track still attaches on the frame retail attaches it.
- **First calc.** The score's clock runs from the vblank that opens the frame after the attach
  (`legaia_engine_session::score_shadow`), as `FUN_80062F98` finds the slot playing there.
- **Start.** An op-`0x35` sub-op 1 or 9 that changes the word outside the field init's install
  slice starts it; the park id and the same word do not. `World::tick_bgm_swap` runs it once a
  tick, and `FieldAudioHost::bgm_ready` holds sub-ops 9 and `0xA` as retail does.
- **Waiting scripts.** Every port runner that steps a record holds the repeated instruction as a
  timed park, including the cutscene timeline's slice. A runner that steps past it by width loses
  the commit: bit 0 stays up and the walk remains at stage 4 for the rest of the scene. `geremi`'s
  P2[1] closing commit, and then its warp tiles' P0[14..16] selects, are an example.
- **Attach.** `SceneHost::route_bgm_events` tears the old track down at the start and holds the
  new one (`pending_bgm_install`) until `World::take_bgm_install_due` reports stage 6. A committed
  sub-op 9 select moves there at the commit. A field init ends the walk and attaches what it held,
  unless the entry starts another track.

### Pause during a swap

Stage 6 skips the re-attach while pause bit 1 is up (`andi v0,v0,0x2` / `bne` at
`0x8002479C..0x800247A0`), so a start that the script pauses before the install stays silent until
the script's own sub-op `4` replays it. The Genesis Tree's revival uses this
([`vozz`](case-notes.md#start-and-pause-in-vozz)). The port attaches the install and pauses it
before a sample is mixed (`bgm_paused_install_disc.rs`).

<a id="the-side-band-slots-walk"></a>

## Side-band bank loading

The side-band bank is a second sound bank that a script requests with op `0x36` sub `1`, for
example for a cutscene's effects. The poller loads it through a second slot of the same form: the
request `_DAT_8007BABC` against the acknowledge `_DAT_8007BAA0`, its own stage table
(`0x800108E8`) and its own stage word (`gp+0x748`), one stage a game frame. It runs only on a pass
that finds the BGM slot's indexes equal (`0x8002458C`) and its own pair different (`0x800248B4`):

| Stage | What the pass does |
|---|---|
| `0`, `1` | wait for CD idle (`FUN_8003DE7C(1)`) |
| `2` | kick the payload read `FUN_8001FC00` into slot `3` or `6` |
| `3` | wait for the read |
| `4` | install the bank (`FUN_8001E54C`); a slot-3 bank leaves for stage `10`, a slot-6 one reads its second half through stages `5` and `6` |
| `10` | copy the request onto the acknowledge, zero the stage, and for slot `6` raise the forced-channel latch (`0x80024AE0..0x80024B04`) |

Two requests are acknowledged with no load, ahead of the table: one made while the slot-6 latch is
up, and the park word (`0x800244C0..0x800244F0`).

### Request timing

A request is acknowledged four game frames and the read after its first pass, a little over a
second. The read takes the same 56 vsyncs as the BGM slot's whatever the bank. Measured with the
same probe, with `LEGAIA_SIDE_ID` storing the request:

| State, request | Step | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 10 | Acknowledged |
|---|---|---|---|---|---|---|
| `s3_rimelm_freeroam`, `2018` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2040` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2018` beside BGM `2001` | 2 | +70..+74 (the BGM attaches at +68) | +74..+129 | +130 | +132 | +134 |
| `kor5_post_436_organic`, its own `2078` | 3 | +12..+18 (the BGM attaches at +9) | +18..+74 | +75 | +78 | +81 |

The poller runs ahead of the field VM, so a script's request meets its first pass on the next
frame, and the total depends on the length of the frames around it
([`nilboa`](case-notes.md#side-band-requests)).

While the pair differs:

- the requesting script's own sub `2` barrier holds it;
- any other record's sub `0` cue holds too;
- the cue drainer walks no ring slot, so a cue that another producer makes due in the window is
  dropped
  ([`sfx-table.md`](../../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).

The field init's poller loop runs until both pairs are equal (`0x801D72D4..0x801D7320`), so an
entry script's request is part of the load, as for the BGM slot.

### Port of the side-band load

- `legaia_engine_system::sound_state::SideBandLoad`, stored at `AudioState::side_band_load`,
  counts the walk in game frames around its read: three passes to the start of the read, 56
  vsyncs, the pass that finds the read done and two more. It waits while `BgmSwapPoller` is in
  flight and opens a frame after it.
- Stages `0` and `1` wait on `FUN_8003DE7C(1)`, which on the retail path is the stream queue's
  read in flight (`gp+0x988`). A battle pre-stage read issued on the frame of the store therefore
  delays the walk, and the engine passes `World::battle_prestage_reading` to it for that
  ([`uru`](case-notes.md#side-band-requests)).
- `World::request_side_band` stores the request. `World::tick_side_band_load` runs once a game
  frame ahead of the frame's scripts, as the poller does, so a record waiting on the pair
  continues in the frame that completes it. It sets the acknowledge, the bank the hosts stage for
  it (`World::side_band_bank`) and the slot-6 latch together. A request inside the field init's
  window is acknowledged on the store.

A party change starts such a read: op `4C 33`'s arm rebuilds the battle party table and stores
`DAT_8007B648 = 0` (`0x801E0F70..0x801E0F80`), which restarts the battle loader. The engine's host
hook is `rebuild_party_roster`.

<a id="a-door-keeps-its-music-only-behind-sub-op-6"></a>

## Music across a door

A door restarts the music unless its script raised sub-op 6 first. Every field init decides this
on bit 2 of the flag word (`FUN_801D6704`, PROT 0897; the initializer's debug print names the bit
`meswork music_not_change`):

- **Bit 2 clear.** With the field-BGM source open (`_DAT_80070534`), the init ramps it down while
  the map reads and then closes it ([the
  close](#a-scene-change-closes-the-old-scene-before-the-new-bank-loads)). It forces the loaded
  index `_DAT_8007BA9C` to `-100` and runs the poller to completion (`0x801D72D4..0x801D7320`), so
  the scene's track loads afresh, even when the id is the same.
  The test is on the slot, not the track word (`lh` of `0x80070534` at `0x801D6A9C`). The park word
  `0x1000` loads nothing and closes nothing, so a track sounding under it fades and closes at the
  next door like any other. `retockin` -> `jagaroom` sounds `2015` under the park, starts its ramp
  `3` vsyncs into the load and closes `130` in. The port keeps the slot's state beside the word
  (`AudioState::bgm_parked_over_track`), pinned by `door_close_ramp_disc.rs`.
- **Bit 2 set.** The source keeps playing. The poller tests bit 2 before its park test
  (`0x80024518`: `andi 0x4` / `bne` to `0x80024560`) and copies the requested index onto the
  loaded one, so the start never loads. The track word takes the new scene's id while the slot
  plays the track the door brought. A later start of that id is no change, and any other id tears
  the slot down and loads it.

Two more conditions take the same copy (`0x80024530..0x8002455C`): the park word `0x1000`, and a
warp entry (`_DAT_8007B8B8 != 0`) under a battle sound set below zero, the set that keeps the
field track through its fights.

The entry script's first start falls inside that window. The MAN installer `FUN_8003AEB0` runs the
scene script's first frame slice (`FUN_8003AB2C`, `0x8003BAD8`) before the init's poller loop, and
bit 2 is cleared only after the loop (`0x801D7348`). [Two retail
captures](case-notes.md#music-kept-across-doors) show a track word that names one track while the
slot plays another.

The disc uses sub-op 6 as a "same area" mark: the door records of a town's interiors, the kingdom
maps' door records and the Sol floors raise it right before their scene change, and so do some
overworld entrances and story cutscenes ([below](#doors-in-overworld-records)). The ending theme
is outside the rule ([sound slot
10](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10)): it plays from source 10
(`0x800705BC`), which the close never touches, and its one-shot latch `_DAT_8007B9B8` skips the
init's whole BGM block once it is installed.

### Port of the door rule

`World::release_field_init_voices` consumes the bit at the field entry:

- Clear, it queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE`, which `SceneHost::route_bgm_events` turns into
  a director stop unless the occupant is the ending theme.
- Set, it opens `AudioState::bgm_entry_latch` for the first system-script slice (the install's).
  The field host turns every start issued while bit 2 or that latch is up into
  `BGM_SUB_OP_ENGINE_LATCH`: the host stores the word and remembers the id
  (`SceneHost::bgm_latched`) without calling the director.

Pinned by `engine-scene-host/tests/door_keep_bgm_disc.rs`. See
`ghidra/scripts/funcs/overlay_0897_801d6704.txt`, `800243f0.txt`, `8003aeb0.txt`.

<a id="a-scene-change-closes-the-old-scene-before-the-new-bank-loads"></a>

## Closing the old scene

A scene change silences the old scene before the new scene's bank is uploaded, so retail never
replaces a bank under a sounding note. With bit 2 clear (and no warp entry) the field init
`FUN_801D6704` does, in this order:

| Address | Call | Effect |
|---|---|---|
| `0x801D6AC0` | `FUN_80062004(source, level, 0x78)` | a decrescendo: `FUN_80061EDC` clamps the amount to the sequence's current level and raises its flag `0x20`, so the field score ramps to silence over `0x78` ticks while the map reads (`FUN_8001F7C0` at `0x801D6AE8`) |
| `0x801D6BB0..0x801D6BDC` | `FUN_800657D0(v, 0, 0)` then `FUN_800653C8(v)`, `v = 0x10..0x17` | each cue voice's shadow volume is written `0` (flags `\| 3`) before its key-off, so its release is unheard ([cue voices](loading.md#a-field-init-silences-the-cue-voices)) |
| `0x801D7164..0x801D716C` | `FUN_800266E0` + `FUN_80026520` on `0x8007052C` | the source is detached and closed, its notes killed at the level the ramp left |
| `0x801D717C` | `FUN_80064BD0`, a `VSync(0)` either side | every voice is reset: volume zero, release rate zero, key-off, and its record's owner set to `0xFF`, so the next score adopts no tail |
| later | the poller, op-`0x36` sub `1` | the next track's bank and the side-band bank arrive a CD read on |

None of these calls touches the reverb work area. The wet tail of the faded score rings on for
about a second under the rest of the load (recorded on mednafen at two doors; grade `capture`).

See `ghidra/scripts/funcs/overlay_dialog_mc4_801d6704.txt` (the complete dump), `80062004.txt`,
`80061edc.txt`, `800657d0.txt`. The block runs only with the field-entry word `_DAT_8007B8B8` at
`0` (`0x801D6A5C`, `0x801D6BA0`). A battle return has its own ramp, of the battle source ([the music at the start of a fight](bgm-scene-entry.md#the-battle-music-timeline)).

On screen, the old track plays at full volume through the walk-out and fades over the load. The
new one attaches a vsync before the first frame and keys its first note `14` vsyncs after it. The
[case notes](case-notes.md#timeline-of-a-door) give the timeline of one door.

### Port with instant loads

The engine's load is instant, so a key-off at full level would leave the old scene's release tails
reading the next scene's newly uploaded bank (across `retock -> town01`, eight of `retock`'s
voices, the last for 22 frames). Both kinds of scene change therefore take retail's order.

For a door:

1. The field init's voice teardown mutes before it keys off (`World::take_sfx_voice_mutes`,
   `AudioDirector::mute_sfx_voices`).
2. The close (`BgmDirector::close_field_source`) runs the ramp as a 30 ms fade of the SPU and the
   CD input (`AudioSink::fade_to_silence`) with the score's clock frozen. It then cuts everything
   that was sounding when the fade began: score, voices, reverb tail, and the CD-XA stream, from
   which the map read would have taken the drive. The master returns to full.
   Under a held load the sequence's own ramp has already reached volume `1` by the close. There is
   nothing left to fade, so the source closes at once, every voice is reset, and the reverb is left
   to ring (`AudioSink::close_ramped_down`). The next step's hold does not apply.
3. Until the cut the director holds the BGM commands the new scene issues, leaves its emitters and
   directly keyed voices queued on the world, stops the cue scheduler and defers the side-band and
   shared-region refills. The frame after the cut replays them in order, so the new track starts
   about two frames late.

A **direct** entry (the scene picker on both hosts, a card load, a New Game, the prologue skip:
`AudioDirector::begin_scene_switch`) takes the same fade and drops the cue queue too.

A voice the new scene keys during the fade plays on. With nothing sounding, nothing is held. The
wait is capped at six audio frames, for a host whose output pulls no samples. A door behind sub-op
6 has no close and is unaffected. Pinned by `engine-session/tests/picker_switch_audio_disc.rs` and
`web-play`'s `a_picked_scene_cuts_the_last_ones_sound_before_its_bank_loads` (`src/play_bgm.rs`).

### Port in the retail-faithful mode

In the retail-faithful mode a door holds the frame for the init's load
([engine](../engine.md#fidelity-and-enhancements)), and the close keeps retail's clock. The host
issues the decrescendo at the door (`FUN_80062004(.., 0x78)`'s slide on the sounding sequence) and
closes the source only when the hold has the poll's reads left (`SceneHost::bgm_door_close`), so
the old score fades under the black. The init reaches the decrescendo at its counter zero, the
departing frame's step and a vsync into mode `2`, and the volume first reads lower on the vsync
after.

Retail's new track plays from the end of its own read, one side-band read (`55` vsyncs) ahead of
the picture. The install slice runs ahead of the init's poll loop
([above](#a-door-keeps-its-music-only-behind-sub-op-6)), the loop reads the track and then the
side-band bank the slice asked for, and stage 6 plays the track as its own read ends. The port
runs the slice inside the hold once the track has settled (`World::run_install_slice_in_load`), so
its attach comes the same length of time before the picture. The [case
notes](case-notes.md#timeline-of-a-door) compare the two on `korout` into `kor`.

<a id="the-first-door-after-a-menu-reads-the-player-pack"></a>

### First door after a menu

The first door after a pause menu or a shop takes `45` vsyncs longer, because the init reads the
player pack again. `FUN_8001E890`, which the init calls first, reads PROT 0874 (raw `0x36C`, `51`
sectors) only while the residency word `0x8007B9C4` is `0` (`0x8001E900..0x8001E944`) and leaves
it at `1`; a menu-overlay screen (game modes `0x16` / `0x17`: the pause menu, a shop) zeroes it.
The old score stays at full volume for the read and fades after it
([measured](case-notes.md#timeline-of-a-door)).

Port: `World::player_pack_dropped`, `DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`. Grade `disassembly` +
`capture`. Pinned by `engine-session/tests/door_close_ramp_disc.rs`.

<a id="the-overworlds-story-cutscenes-are-door-records-too"></a>

## Doors in overworld records

Overworld entrances and the overworld's story cutscenes can also keep the music, because each is a
partition-2 record that may run sub-op 6 before its `0x3F` scene change.

**Entrances.** `map03`'s `P2[13]`, the entrance to `son`, runs `35 00 00 06` and then its `0x3F`
([case notes](case-notes.md#music-kept-across-doors)). The engine's overworld entity SM keeps only
an entrance's `0x3F`, so the crossing walks the record's path
(`man_field_scripts::record_path_trace`, the flag-test walk that replays the record's flag writes)
and raises bit 2 when a sub-op 6 lies on it ahead of the scene change
(`World::raise_keep_audio_across_field_init`). Pinned by `door_keep_bgm_disc.rs`'s
`map03s_son_entrance_keeps_the_overworld_theme`.

**Story cutscenes.** `map01`'s entry script `P1[0]` tests a run of story flags and spawns one
partition-2 record per flag (`72 C3 F3 00` at `+0x107`, `44 34` at `+0x201`):

| Flag | Record | Destination |
|---|---|---|
| `0x2C1` | flat `0x31`, `P2[28]` | `town0b` |
| `0x2C2` | `P2[29]` | `dolk` |
| `0x2C4` | `P2[30]` | `vell` |
| `0x2C3` | `P2[31]` | `vozz` |
| `0x2C5` | `P2[32]` | `garmel` |

Each runs camera moves and waits, then sub-op 6 and its `0x3F` (`P2[31]`: `35 00 00 06` at
`+0x1E8`, the `0x3F` at `+0x1F6`). The debug labels of `P2[29]` and `P2[31]` name a tree's
revival. `map02`'s `P2[11]` (into `dohaty`) and `map03`'s `P2[16]` (into `station3`) are spawned
by their scenes' entry scripts too (flat `0x34` at `map02` `P1[0]` `+0x72`, flat `0x3D` at `map03`
`P1[0]` `+0xEA`).

No walk-on trigger tile names these records, so the overworld crossing never reads them. The field
VM runs them like any spawned record, and its sub-op 6 arm raises bit 2. The [Genesis Tree's
revival](case-notes.md#genesis-tree-revival) crosses two such doors in a row.
