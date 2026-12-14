# BGM: the track-swap handshake, doors and scene changes

Part of [audio](../audio.md): the `FUN_800243F0` swap, its settle and read, the side-band slot, doors and the scene-change close.

## The track-swap handshake (`FUN_800243F0` + op-`0x35` sub-op `0xA`)

The [resolver](bgm-dispatch.md#resolver-arithmetic) is one stage of a staged swap. `FUN_800243F0` runs a stage counter at `gp+0x744` through a 7-entry jump table (`0x800108C8`), entered only while `_DAT_8007BAB8 != _DAT_8007BA9C` (a track change is in flight); the stages are tabulated in [the swap takes a settle and a read](#the-swap-takes-a-settle-and-a-read). A script-owned swap (sub-op 9, committed by sub-op `0xA`), using the flag bits tabulated below:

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

The sound flag word `_DAT_8007B750` coordinates it with the script. The writer census (SCUS + every based overlay image; store-offset scan, [`address-reference-scan.md`](../../tooling/address-reference-scan.md)):

| Bit | Meaning | Set by | Cleared by |
|---|---|---|---|
| 0 | script-owned start pending (defer the slot teardown to the script) | sub-op 9 (`0x801E0260`) | poller commit (`0x8002472C` clears 0/3/4), scene entry `FUN_8003AEB0` |
| 1 | BGM slot paused / detached | sub-op 2 (`0x801E0150`), sub-op 3 (`0x801E0174`), dance overlay `0x801CF328` | sub-op 1, sub-op 4, sub-op `0xA`, scene entry, game-over `FUN_8003C7EC` |
| 2 | "music not change": keep the audio across the next field init. The initializer skips its BGM ramp and close (`0x801D6A84`) and its key-off of voices `0x10..0x17` (`0x801D6B88`), and the poller latches any start without loading it ([below](#a-door-keeps-its-music-only-behind-sub-op-6)) | sub-op 6 (`0x801E01D8`) | field overlay `0x801D7348` |
| 3 | **load settled** - payload staged and the settle delay elapsed | the poller, one site only: `0x800246D0` (`\| 8`) | poller commit `0x8002472C` |
| 4 | **release-ack** - script has released the old slot occupant | sub-op `0xA` (`0x801E02B8`) | poller commit `0x8002472C` |

Bits 3 / 4 / 0 are the handshake: after setting bit 3 the poller **stalls** (`0x800246E0..E8`) while bit 0 is set and bit 4 is not, so a swap started by sub-op 9 keeps the old track in its slot until the *script* commits. Sub-op `0xA` (arm `0x801E0264`) is that commit: it waits for bit 3, releases the paused occupant (`FUN_800266E0` detach + `FUN_80026520` close; `FUN_80026520` also clears the source's active flag and `SsSeqClose`s the handle where `FUN_800266E0` only rewinds and detaches), then sets bit 4 and clears bit 1.
So a cutscene picks the beat the outgoing score dies on, and a port that honours the sub-op 2 stop (which raises bit 1) but drops the `0xA` commit leaves the music detached after the cutscene. The arm's early return when `_DAT_8007B868 != 0` mirrors the actor-sound family (`FUN_800266E0` / `FUN_80026520` / `FUN_80026478` all no-op behind the same gate): that word has **no setter in SCUS or any based overlay** - its only store is a bit-1 clear in the boot mode-init `FUN_8001DCF8` - so it is the dev/dual-mode flag, zero in retail play.

Engine side: the host resolves BGM bytes synchronously, so bit 3's wait is satisfied on arrival. `SceneHost::route_bgm_events` holds a sub-op 9 select (`pending_bgm_swap`, the bytes resolved at the select) while `AudioState::start_pending_commit` - the port's bit 0 - is up, and the commit releases the occupant (`BgmDirector::stop`) and starts the held track. A commit with nothing held routes to `BgmDirector::unhalt_pause`: release the source only if the pause latch is still set, then clear the latch.
A select whose window a scene load ends (the MAN loader clears bit 0) is attached at the next drain, unless a start in that drain replaces it, as the poller reads the latest word. See `ghidra/scripts/funcs/800243f0.txt`, `800266e0.txt`, `80026520.txt`.

## The swap takes a settle and a read

The poller walks one stage per call, one call per game frame, through the table at `0x800108C8`:

| Stage | Arm | Does |
|---|---|---|
| 0 | `0x800245F0` | wait for CD idle (`FUN_8003DE7C(1)`), arm the settle `gp+0x768 = 0x1E` (`0x8002460C`) |
| 1 | `0x80024818` | wait for CD idle |
| 2 | `0x8002461C` | unless bit 0: detach and close the field-BGM slot `0x8007052C` (`0x80024648..0x8002465C`); kick the payload read `FUN_8001FC00`; under `cdmode == 2` the settle becomes 60 (`0x800246A4`) |
| 3 | `0x80024818` | wait for the read |
| 4 | `0x800246B4` | wait for the settle to reach zero, set bit 3, stall while bit 0 is up and bit 4 is not, then clear bits 0 / 3 / 4 |
| 5 | `0x80024778` | install the SEQ (`FUN_8001E54C`) |
| 6 | `0x80024790` | unless bit 1: re-attach the slot (`FUN_80026478`); latch loaded = requested |

The settle counts down by the frame step on every call from stage 0 on (`0x80024880..0x80024894`; under `cdmode == 2` by one, with a `VSync`), so a mid-scene start sounds at stage 6, the settle or the read, whichever is longer, plus two frames after the start. The two script arms that wait on the walk re-run their own PC (`0x801DEE4C`): sub-op 9 while a swap is in flight (`0x801E0238`, requested against loaded) and sub-op `0xA` until bit 3 (`0x801E0288`). Sub-op 1 waits on nothing: it stores the word (`0x801E012C`) and the next poller call starts the walk.

Stage 6 latches the requested index of that call (`0x800247B4..0x800247C4`), not the one stage 2 read, so a new word arriving past stage 2 plays the old track with the walk reporting the new one loaded; the port's `route_bgm_events` starts the newer word instead. No script reaches that window: a walk of every scene MAN finds no second sub-op `1` a frame or more behind a first inside the read ([settled](../../reference/re-settled-threads/audio.md#no-script-changes-the-bgm-word-inside-a-swaps-read)).

Stage 4's commit also closes battle source 5 (`0x80024750..0x80024760`) and rests every source's volume at `0` until stage 6: the only thing that stops a battle theme is the next walk.

A script-owned swap holds its commit one frame past the stage word's `4`. The stage-3 pass that finds the read done writes the word; bit 3 rises on the stage-4 pass a game frame on (`0x800246D0`), and a sub-op `0xA` waiting on it commits in that frame, after the poller's call. The pass that reads the commit's bit 4 is the next frame's, so the attach is three passes behind the commit where a plain start's is two behind bit 3.
`ropeway` `P2[31]`'s walk film reads its select at vsync `31` (bit 0), the word at `4` on `93`, bit 3 on `95` and the commit's bit 4 on `96`, its `VSync(0)` close holding that frame a vblank (the `sflags` and `stage` columns, PCSX-Redux). The port's walk runs the read plus a frame step to bit 3 (`BgmSwapPoller`, `World::tick_bgm_swap`).

Stages `0` and `1` poll the drive (`FUN_8003DE7C(1)`, `0x800245F0`, `0x80024818`), and a pass that finds it busy stays on its stage, so the settle stage `0` arms and the read stage `2` kicks both run a frame later.
`noaru` `P2[30]`'s `35 00 00 09` meets the battle pre-stage's `PLAYER` head read on its first pass: stage `0` reads the drive busy on row `33` and goes on at `35`, and its `0A` commit passes on `98` (a watch of `gp+0x744`, `gp+0x988` and the driver state `gp+0x980`).
The port tests the same drive on each game frame's poller pass (`BgmSwapPoller::drive_pass`, `World::bgm_swap_drive_pass`), the battle pre-stage's read in flight as the second slot's walk and the mode switch read it.

A scene's entry start does not take this time on screen. The field init calls the poller in a loop with no `VSync` until requested and loaded agree (`0x801D72D4..0x801D7320`), so the settle runs down in microseconds and the read is part of the load; the first field frame comes after the install.

Measured on retail with [`autorun_bgm_swap_latency.lua`](../../../scripts/pcsx-redux/autorun_bgm_swap_latency.lua), which makes sub-op 1's store into the track word from a field state and logs the poller every vsync (frame step 2 throughout):

| State, word | Entry | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 6 (attach) | Playing |
|---|---|---|---|---|---|---|
| `retock_field_card_boot`, `2001` | 989, 78 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |
| `town01_field_card_boot`, `2045` | 1033, 74 sectors | +2..+6 | +7..+62 | +63 | +67 | +69 |
| `retock_field_card_boot`, `2022` | 1010, 27 sectors | +1..+5 | +6..+61 | +62 | +66 | +68 |
| `retock_field_card_boot`, `2044` | 1032, 101 sectors | +1..+5 | +6..+61 | +62 | +66 | +69 |

The stage columns are the stage word as a vsync reads it, which names the stage the next call runs. The install runs on the frame the word turns `6`: the source opens there with its sequence stopped. The re-attach runs on the frame the word returns to `0`, and the play flag and the loaded index rise with it. So the track plays three passes after the word first reads `4`, and behind a commit three passes after the commit's frame: `kor5` `P2[5]` closes the old track on vsync `41`, opens the source on `47` and plays on `50` at frame step `3` ([walk film](../../tooling/walk-film.md#the-musics-columns)).

The old track's slot closes at stage 2, about six vsyncs in. The read, not the settle, holds the walk: stage 3 waits 56 vsyncs on every entry, from 27 sectors to 101, so the read's length is not the entry's. A new track is first heard a little over a second after the op.

Engine side: `legaia_engine_system::sound_state::BgmSwapPoller` is the walk on the vsync clock, seated at `AudioState::bgm_swap`, with the measured stage-4 time as `World::BGM_SWAP_READ_VSYNCS` (62) and three game frames to the attach (the settled pass, the install, the re-attach). An op-`0x35` sub-op 1 or 9 that changes the word outside the field init's install slice starts it (the park sentinel and the same word do not), `World::tick_bgm_swap` runs it once a tick, and `FieldAudioHost::bgm_ready` holds sub-ops 9 and `0xA` as retail does.
Every port runner that steps a record holds the re-run as a timed park, the cutscene timeline's slice included; stepped past by width, a commit is lost, bit 0 outlives its select and the walk stays at stage 4 for the rest of the scene (`geremi`'s P2[1] closing commit, then its warp tiles' P0[14..16] selects). `SceneHost::route_bgm_events` tears the old track down at the start and holds the new one (`pending_bgm_install`) until `World::take_bgm_install_due` reports stage 6; a committed sub-op 9 select moves there at the commit. A field init ends the walk and attaches what it held, unless the entry starts another track.

Stage 6 skips the re-attach while pause bit 1 is up (`andi v0,v0,0x2` / `bne` at `0x8002479C..0x800247A0`), so a start the script pauses before the install lands stays silent until the script's own sub-op `4` replays it. `vozz` `P1[7]`, the Genesis Tree's revival, is the shape: `1 (2035)` and `2` in one slice, the burst, then `4`; retail's capture holds bit 1 from the start to the replay, and the theme is first heard at the replay. The port attaches the install and pauses it before a sample is mixed (`bgm_paused_install_disc.rs`).

## The side-band slot's walk

The poller's second slot loads the side-band bank a script requests with op `0x36` sub `1` (`_DAT_8007BABC` against the acknowledge `_DAT_8007BAA0`). It runs only on a pass that finds the BGM slot level (`0x8002458C`) and its own pair apart (`0x800248B4`), through its own stage table (`0x800108E8`, stage word `gp+0x748`), one stage a game frame:

| Stage | What the pass does |
|---|---|
| `0`, `1` | wait for CD idle (`FUN_8003DE7C(1)`) |
| `2` | kick the payload read `FUN_8001FC00` into slot `3` or `6` |
| `3` | wait for the read |
| `4` | install the bank (`FUN_8001E54C`); a slot-3 bank leaves for stage `10`, a slot-6 one reads its second half through stages `5` and `6` |
| `10` | copy the request onto the acknowledge, zero the stage, and for slot `6` raise the forced-channel latch (`0x80024AE0..0x80024B04`) |

Ahead of the table, a request under the slot-6 latch and the park word are levelled with no load (`0x800244C0..0x800244F0`). The same probe as the BGM slot's, with `LEGAIA_SIDE_ID` storing the request:

| State, request | Step | Stages 0..2 | Stage 3 (read) | Stage 4 | Stage 10 | Acknowledged |
|---|---|---|---|---|---|---|
| `s3_rimelm_freeroam`, `2018` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2040` | 2 | +1..+5 | +5..+60 | +61 | +63 | +65 |
| `s3_rimelm_freeroam`, `2018` beside BGM `2001` | 2 | +70..+74 (the BGM attaches at +68) | +74..+129 | +130 | +132 | +134 |
| `kor5_post_436_organic`, its own `2078` | 3 | +12..+18 (the BGM attaches at +9) | +18..+74 | +75 | +78 | +81 |

The read is the BGM slot's 56 vsyncs whatever the bank, so a request is acknowledged four game frames and the read after its first pass, a little over a second. The poller runs ahead of the field VM, so a script's request meets its first pass on the next frame: `nilboa`'s Delilas intro stores `2093` on a frame of `4` vsyncs, runs its next two passes on frames of `3`, and is acknowledged `70` vsyncs after the store, where a steady frame of `2` takes `66`.
For that second the pair is apart: the requesting script's own sub `2` barrier holds it, any other record's sub `0` cue holds too, and the cue drainer walks no ring slot, so a cue another producer makes due in the window is dropped ([`sfx-table.md`](../../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)). The field init's poller loop is the exception, as for the BGM slot: it runs until both pairs are level (`0x801D72D4..0x801D7320`), so an entry script's request is part of the load.

Engine side: `legaia_engine_system::sound_state::SideBandLoad` is the walk, counted in game frames around its read (three passes to the kick, 56 vsyncs, the pass that finds the read done and two more; standing while `BgmSwapPoller` is in flight and opening a frame after it), seated at `AudioState::side_band_load`. Stages `0` and `1` wait on `FUN_8003DE7C(1)`, which on the retail path is the stream queue's read in flight (`gp+0x988`): a battle pre-stage read issued on the frame of the store holds the walk short of its kick (`uru` `P2[32]`: a `16`-sector `PLAYER` head from vsync `364` to `382`, the pair levelled `84` vsyncs after the store). The engine passes `World::battle_prestage_reading` to the walk for it.

A party change restarts the loader: op `4C 33`'s arm rebuilds the battle party table and stores `DAT_8007B648 = 0` (`0x801E0F70..0x801E0F80`), so `uru` `P2[32]`'s opening `4C 33` (pass of vsync `31`) starts `PLAYER1`'s head read on `35`, idle on `55`, and the side-band request its record stores on `46` waits it out (breakpoint film of `uru_field_run`; the engine's `rebuild_party_roster` host hook).
`World::request_side_band` stores the request. `World::tick_side_band_load` runs once a game frame ahead of the frame's scripts, as the poller does, so a record waiting on the pair runs on in the frame that levels it; it lands the acknowledge, the bank the hosts stage for it (`World::side_band_bank`) and the slot-6 latch together. A request inside the field init's window is level on the store.

## A door keeps its music only behind sub-op 6

Every field init decides the field BGM on bit 2 (`FUN_801D6704`, PROT 0897; the initializer's debug print names the bit `meswork music_not_change`):

- **Bit 2 clear.** With the field-BGM source open (`_DAT_80070534`), the init ramps it down while the map reads and then closes it ([the close](#a-scene-change-closes-the-old-scene-before-the-new-bank-loads)). It forces the loaded-index barrier `_DAT_8007BA9C` to `-100` and drives the poller to completion (`0x801D72D4..0x801D7320`), so the scene's track loads afresh - the same id included: a door with no sub-op 6 restarts the score.
- **Bit 2 set.** The source is left sounding. The poller tests bit 2 before its park test (`0x80024518`: `andi 0x4` / `bne` to `0x80024560`) and copies the requested index onto the loaded one, so the start never loads. The track word takes the new scene's id while the slot plays the track the door brought; a later start of that id is no change, and any other id tears the slot down and loads it. Two more arms take the same copy (`0x80024530..0x8002455C`): the park word `0x1000`, and a warp entry (`_DAT_8007B8B8 != 0`) under a battle sound set below zero, the set that keeps the field track through its fights.

The entry script's head start falls inside that window: the MAN installer `FUN_8003AEB0` runs the scene script's first frame slice (`FUN_8003AB2C`, `0x8003BAD8`) before the init's poller loop, and bit 2 is cleared only after the loop (`0x801D7348`). The capture `s2_rimelm_town01` shows the result: in `map01`, entered from `opurud` behind its `P2[9]` sub-op 6, the word is `2000` (`map01`'s head start), the requested and loaded index are both `990`, and the field source plays `2064`, the opening's track.
Sol's floors are the other measured case: `kor4` starts `2045`, its rooms `koin6` / `koin4` start `2041`, every `kor4` door into them carries sub-op 6, and the route-walk states hold `2045` under the word `2041`.

The disc uses it as the "same area" mark: the door records of a town's interiors, the kingdom maps' door records and the Sol floors raise sub-op 6 right before their scene change. The ending theme is outside the rule ([sound slot 10](bgm-music-01.md#the-ending-theme-two-entries-on-sound-slot-10)): it sounds from source 10 (`0x800705BC`), which the close never touches, and its one-shot latch `_DAT_8007B9B8` skips the init's whole BGM block once it is installed.

Engine side: `World::release_field_init_voices` consumes the bit at the field entry. Clear, it queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE`, which `SceneHost::route_bgm_events` turns into a director stop unless the occupant is the ending theme. Set, it opens `AudioState::bgm_entry_latch` for the first system-script slice (the install's), and the field host turns every start issued while bit 2 or that latch is up into `BGM_SUB_OP_ENGINE_LATCH`: the host stores the word and remembers the id (`SceneHost::bgm_latched`) without calling the director.
Pinned by `engine-scene-host/tests/door_keep_bgm_disc.rs`. See `ghidra/scripts/funcs/overlay_0897_801d6704.txt`, `800243f0.txt`, `8003aeb0.txt`.

An overworld entrance is one of those door records. `map03`'s `P2[13]` runs `35 00 00 06` and then its `0x3F` into `son`, whose entry starts `2058` and parks on `0x1000` under a story test (`P1[0]` `+0x0C`, `+0x23`): the retail state `son_field_door_hop`, crossed on that record, holds `2000` sounding under the park word. The engine's overworld entity SM keeps only an entrance's `0x3F`, so the crossing walks the record's path (`man_field_scripts::record_path_trace`, the flag-test walk that replays the record's flag writes) and raises bit 2 when a sub-op 6 lies on it ahead of the scene change (`World::raise_keep_audio_across_field_init`). Pinned by `door_keep_bgm_disc.rs`'s `map03s_son_entrance_keeps_the_overworld_theme`.

## A scene change closes the old scene before the new bank loads

Retail never uploads a scene's bank under a sounding note of the scene before it. With bit 2 clear (and no warp entry) the field init `FUN_801D6704` does, in this order:

| Address | Call | Effect |
|---|---|---|
| `0x801D6AC0` | `FUN_80062004(source, level, 0x78)` | a decrescendo: `FUN_80061EDC` clamps the amount to the sequence's current level and raises its flag `0x20`, so the field score ramps to silence over `0x78` ticks while the map reads (`FUN_8001F7C0` at `0x801D6AE8`) |
| `0x801D6BB0..0x801D6BDC` | `FUN_800657D0(v, 0, 0)` then `FUN_800653C8(v)`, `v = 0x10..0x17` | each cue voice's shadow volume is written `0` (flags `\| 3`) before its key-off, so its release is unheard ([cue voices](loading.md#a-field-init-silences-the-cue-voices)) |
| `0x801D7164..0x801D716C` | `FUN_800266E0` + `FUN_80026520` on `0x8007052C` | the source is detached and closed, its notes killed at the level the ramp left |
| later | the poller, op-`0x36` sub `1` | the next track's bank and the side-band bank arrive a CD read on |

See `ghidra/scripts/funcs/overlay_dialog_mc4_801d6704.txt` (the complete dump), `80062004.txt`, `80061edc.txt`, `800657d0.txt`. The block runs only with the field-entry word `_DAT_8007B8B8` at `0` (`0x801D6A5C`, `0x801D6BA0`): a battle return has its own ramp, of the battle source ([the battle music timeline](bgm-scene-entry.md#the-battle-music-timeline)).

The engine's load is instant, so a bare key-off at full level would leave the old scene's release tails reading the next scene's freshly uploaded bank (across `retock -> town01`, eight of `retock`'s voices, the last for 22 frames).

A door in the retail-faithful mode holds the frame for the init's load ([engine](../engine.md#fidelity-and-enhancements)), and there the close keeps retail's clock: the host issues the decrescendo at the door (`FUN_80062004(.., 0x78)`'s slide on the sounding sequence) and closes the source only when the hold has the poll's reads left (`SceneHost::bgm_door_close`), so the old score fades under the black as retail's does. The init reaches the decrescendo at its counter zero, the departing frame's step and a vsync into mode `2`, and the volume first reads lower on the vsync after. A film of `korout` into `kor` (mode `2` on vsync `105` behind a step-`2` frame) reads retail's flag `0x20` up on `108` and its volume stepping `106 -> 1` over vsyncs `109..214`, the engine's on the same vsyncs, and the close on `235`.
Retail's new track plays from the end of its own read, one side-band read (`55` vsyncs) ahead of the picture: the install slice runs ahead of the init's poll loop ([above](#a-door-keeps-its-music-only-behind-sub-op-6)), the loop reads the track and then the side-band bank the slice asked for, and stage 6 plays the track as its own read ends. `korout` into `kor` reads the slice's word store on vsync `186`, the source closed on `235`, the track playing on `291`, the side-band acknowledge on `345` and mode `3` on `346`. The port runs the slice inside the hold once the track has settled (`World::run_install_slice_in_load`), so its attach stands that read ahead too.

### The first door after a menu reads the player pack

The init opens on `FUN_8001E890`, which reads PROT 0874 (raw `0x36C`, `51` sectors) only while the residency word `0x8007B9C4` is `0` (`0x8001E900..0x8001E944`) and leaves it at `1`. A menu-overlay screen (game modes `0x16` / `0x17`: the pause menu, a shop) zeroes it, so the next door pays `45` vsyncs more: `korout` into `kor` holds mode `2` for `241` vsyncs, and for `286` with the pause menu opened and closed on the way. The old score stays at full for the read and fades behind it: a Door of Light used from `kor` starts its ramp `48` vsyncs into mode `2`, where a walked door starts it on the third.
Port: `World::player_pack_dropped`, `DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`. Grade `disassembly` + `capture`. Pinned by `engine-session/tests/door_close_ramp_disc.rs`.

Both kinds of scene change take retail's order. The field init's voice teardown mutes before it keys off (`World::take_sfx_voice_mutes`, `AudioDirector::mute_sfx_voices`), and its close (`BgmDirector::close_field_source`) runs the ramp as a 30 ms fade of the SPU and the CD input (`AudioSink::fade_to_silence`), the score's clock frozen, then cuts what was sounding when it began - score, voices, reverb tail, CD-XA stream, which the map read would have taken the drive from - and brings the master back to full.
Until the cut the director holds the BGM commands the new scene issues, leaves its emitters and directly keyed voices queued on the world, keeps the cue scheduler still and defers the side-band and shared-region refills; the frame after the cut replays them in order, so the new track starts about two frames late. A **direct** entry (the scene picker on both hosts, a card load, a New Game, the prologue skip: `AudioDirector::begin_scene_switch`) takes the same fade and drops the cue queue too.
A voice the new scene keys during the fade sounds on; with nothing sounding, nothing is held; the cap is six audio frames, for a host whose output pulls no samples. A door behind sub-op 6 has no close and is untouched. Pinned by `engine-session/tests/picker_switch_audio_disc.rs` and `web-play`'s `a_picked_scene_cuts_the_last_ones_sound_before_its_bank_loads` (`src/play_bgm.rs`).

What the player hears across a door, measured on retail with [`autorun_audio_timeline.lua`](../../../scripts/pcsx-redux/autorun_audio_timeline.lua) (`LEGAIA_POKE=15:3:30:50` stands the player on `kor`'s door into the overworld `korout` from `kor_field_route_walk`; frame step 2, vsyncs from the poke):

| Vsync | Retail |
|---|---|
| `+2` | the scene word names `korout`; the door's walk-out runs in mode `3`, `kor`'s `2005` at full |
| `+82` | mode `2`, the field init |
| `+85..+191` | the field source's flag `0x20` up, its volume `107 -> 1`, one step a vsync: the `0x78`-tick ramp |
| `+123` | the entry script's head start stores `2000` (requested `2000`, loaded `-100`) |
| `+211..+213` | the source closes, its last voices off; nothing sounds |
| `+268` | the poller attaches the new track; `+269` is `korout`'s first frame |
| `+283` | the score's first key-on |

So the old track plays at full through the walk-out and fades over the load, and the new one attaches a vsync before the first frame and keys its first note `14` vsyncs after it. The engine plays the walk-out the same way (`72` ticks at full on the same door), cuts the `0x78`-tick ramp to its `30` ms fade at the change, and keys the new score's first note `17` frames after the first frame: the two frames the cut holds the start, plus the score's own lead-in.

## The overworld's story cutscenes are door records too

`map01`'s entry script `P1[0]` tests a run of story flags and spawns one partition-2 record per flag: `0x2C1` spawns flat `0x31` (`P2[28]`, into `town0b`), `0x2C2` `P2[29]` (`dolk`), `0x2C4` `P2[30]` (`vell`), `0x2C3` `P2[31]` (`vozz`) and `0x2C5` `P2[32]` (`garmel`) (`72 C3 F3 00` at `+0x107`, `44 34` at `+0x201`). Each runs camera moves and waits, then sub-op 6 and its `0x3F` (`P2[31]`: `35 00 00 06` at `+0x1E8`, the `0x3F` at `+0x1F6`); the debug labels of `P2[29]` and `P2[31]` name a tree's revival.
No walk-on trigger tile names them, so the overworld crossing never reads them; the field VM runs them like any spawned record, and its sub-op 6 arm raises bit 2. `map02`'s `P2[11]` (into `dohaty`) and `map03`'s `P2[16]` (into `station3`) are spawned by their scenes' entry scripts too (flat `0x34` at `map02` `P1[0]` `+0x72`, flat `0x3D` at `map03` `P1[0]` `+0xEA`).

`vozz`'s Genesis Tree beat (`P1[7]`) raises `0x2C3` and sub-op 6 together before its own change into `map01` (`+0x468`..`+0x478`), and `P2[17]` in `vozz` clears `0x2C3` (`62 C3` at `+0x12`). So the story crosses two kept doors in a row, and the track that sounds is the one the first door brought.
Played on from `vozz_genesis_tree_songi` with the pad (`autorun_story_forward.lua`), the retail chain logs bit 2 at the `vozz` -> `map01` change and again at `P2[31]`'s, and holds `2035`, `vozz`'s theme, under `map01`'s word `2000` (`map01_tree_revival_cutscene`) and under `vozz`'s own `2035` afterwards (`vozz_tree_revival_return`). The state `vozz_ozma_hatching_hover` sounds `2000` instead because it reached `map01` through `garmel`'s plain door with `0x2C3` poked: that door started `2000` afresh and `P2[31]` kept it.

The engine runs the same chain: `door_keep_bgm_disc.rs` keeps the music across `P2[31]` taken as a door, across the entry script's own spawn of it, and across a kept door into the overworld. A door replay that seeds a captured bank has to raise `0x2C3` again (`arrival.flags` in `scripts/scenarios.toml`), since `P2[17]` cleared it before the capture and `vozz`'s entry script reads it to issue its start inside the latch window (`72 C3` at `+0x8C`).
