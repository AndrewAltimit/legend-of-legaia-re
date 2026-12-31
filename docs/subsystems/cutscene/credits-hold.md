# Cutscene: the credits hold for each scene load

Part of [cutscenes](../cutscene.md): how long retail holds a black screen while it loads a scene,
in the credits, at a door and after a battle, and how the port reproduces it.

## Field init and its floor

Retail loads a scene behind a black screen, in game mode `0x02`, and the load has a minimum
length. The init `FUN_801D6704` is one synchronous call:

1. It zeroes the vsync counter `_DAT_8007B8AC` (counted up by the vsync callback `FUN_80018DB0`)
   just before the map read (`0x801D6A64`), then runs its reads and decodes.
2. On an ordinary entry (field-entry word `_DAT_8007B8B8` and dev word `_DAT_8007B868` zero) it
   waits `VSync(0)` until that counter reads `0x7E` (`0x801D7110..0x801D713C`). This is the
   `126`-vsync floor.
3. Outside the credits latch it loops the BGM poller `FUN_800243F0` until the requested and loaded
   indices agree (`0x801D72D4..0x801D731C`).
4. It stores mode `3` at `0x801D7484` only after that.

## Credits

Between two credits vignettes the black screen lasts `130` vsyncs: the `126`-vsync floor and four
vsyncs of the init's own waits. A per-vsync PCSX-Redux film of the whole chain reads
that figure at all eight scene changes, for destination blocks from 240 KB to 680 KB.
Ahead of it
come the scene-change packet and the streaming actor's `0x46`-frame hand-off (72 vsyncs; 92 into
`eddoman`).

The port loads at once by default, and in the credits it adds the hold back. The ending theme
plays across every load (the credits latch `_DAT_8007B9B8`), and without the eight holds the last
vignette runs about 17 seconds ahead of the score. Under the latch (`AudioState::credits_latch`,
raised by the theme's start) a committed scene change arms `World::field_init_hold` for
`CREDITS_FIELD_INIT_HOLD_VSYNCS` (`130`, the committing tick included): `SceneHost::tick` runs
none of the scene and both hosts draw the frame black (`screen_layers`). The tick after it is the
scene's first game frame, as behind a door, and the `rand()` words of `edkorout`'s and `eddoman`'s
first frames then fall on retail's vsyncs.

The first credits scene also loads its music. A scene that asks for track `0x814` for the first
time makes the field init read the ending theme itself (`0x801D7190..0x801D72D0`), in three reads
it waits for one after another. `map01` to `edteien` holds a black screen for `307` vsyncs: the
usual floor and `174` for the reads (`ENDING_THEME_LOAD_VSYNCS`).

## Doors

An ordinary door holds the black screen too, and the length depends on what the outgoing scene
left behind it. The mode-`2` time has five parts, read off a per-vsync PCSX-Redux film of the
init's own words (the vsync counter `_DAT_8007B8AC`, the poller's stages `gp+0x744` / `gp+0x748`,
the request and loaded indices, the driver's sectors left `gp+0x968`) on eight door hops:

| Part | Vsyncs | What |
|---|---|---|
| To the counter zero (`0x801D6A64`) | the departing frame's step (`DAT_1F800393`) + 1 | the frame that stored mode `2` waits out its `VSync(step)`, then the init's set-up |
| The floor | `126` | `VSync(0)` until the counter reads `0x7E` (`0x801D7110..0x801D713C`) |
| The source's close | `2` or `0` | with sound-flag bit 2 clear and the field-BGM source open (`_DAT_80070534`), the init detaches and closes it with a `VSync(0)` either side of `FUN_80064BD0(0)` (`0x801D7154..0x801D718C`) |
| The poll loop | `110`, or `55` behind a door that keeps the music | two `0x34800`-byte reads at the drive's rate, the scene's track (`0x80024678`) and its side-band bank, regardless of the entries' own sizes; behind sub-op `6` the track is latched without a read |
| A pack past the floor | the overrun | below |

The totals for the eight hops are in the [case notes](case-notes.md#door-load-times).

The retail-faithful mode (`WorldToggles::skip_load_holds` off, as `--retail` sets it) arms
`field_init_hold` for those vsyncs less the commit's own tick
(`mode_entry_init::door_field_init_mode2_vsyncs`, `DoorFieldInit`, read off the outgoing scene
before the destination loads), and the tick after the hold opens a game frame at once
(`World::open_game_frame_after_field_init`): the init returns inside a vsync and the main loop
runs the field frame straight after it, so the first mode-`3` vsync already carries a frame's
work. The default loads instantly.

### Loads longer than the floor

A door whose loads outlast the floor holds longer. Ahead of the floor test the init reads, in
order:

- a fixed `40` sectors at the counter zero with the descriptor walk of the scene's main entry
  beside it;
- the block's `+4` entry, when the scene's asset table carries a `Flag(0x14)` / `Flag(0x0A)`
  descriptor (`FUN_8002541C`, `0x801D6C18`);
- loader B's field-menu overlay, through `FUN_80025BA0` at `0x801D70D8`: `6` where the scene's
  world-map byte `_DAT_8007B6A8` is set, `5` where it is clear, read (PROT 0900 / 0901, five
  sectors, `14` vsyncs) only when the resident one is the other. Only a
  door across a kingdom map's edge pays for it.

The flag descriptors decode nothing (the dispatcher's arms at `0x8001F60C` / `0x8001F658` only
return `type << 8`), so the walk's length is the other descriptors' LZS decode.

Cycle-stamped on PCSX-Redux with exec breakpoints through the init
(`LEGAIA_EXECS` on `autorun_field_walk_film.lua`), from the counter zero:

| Door | Fixed read paused | Pack entered | Pack read and walk | Overlay read | Floor test | Mode `2` |
|---|---|---|---|---|---|---|
| `map01` -> `town01` (`s2_rimelm_town01`) | `28.0` | `37.3` | `86.0`, `180` sectors | `14.0` | `140.0` | `256` |
| `uru` -> `urudre1` (`uru_field_run`) | `28.0` | `31.6` | `80.3`, `168` sectors | none | `115.0` | `241` |

The port prices the hold as the zero, the fixed read, the walk's idle behind it
(`battle_return_decode_idle_vsyncs`, the battle return's law), the pack, three vsyncs of set-up
and the overlay read, and runs past the floor by what they outlast it
(`door_loads_overrun_vsyncs`). `town01` overruns by `15` vsyncs and `urudre1` not at all:
`town01`'s walk decodes `27.7` vsyncs of LZS and runs past the fixed read; `urudre1`'s, its
`343480`-byte `Flag(0x0A)` descriptor passed over, ends inside it.

## The departure's CD wait

Before the init, the departure waits for its own read. The streaming actor `FUN_80021934` runs
from the actor-list walk, once a game frame with the frame step. It seeds its `0x46`-frame
countdown in state 0, streams the destination's chunk (raw TOC entry `DAT_8007B768 + 3`, the
fourth of the destination's block) in state 2, and in states 1 and 3 polls the CD queue
(`FUN_8003DE7C(1)`) before state 4 tests the countdown. A state-3 poll that finds the read done
steps to state 4, which hands off on the next frame, so a chunk that reads longer than the
countdown holds the departure to the frame after the first poll past the read's end.

The read takes the drive's time. The chunk stream (`FUN_8001EEF0` -> `FUN_8003EB98` ->
`FUN_8003E800`) queues the sector count and the driver `FUN_8003DAA8` issues `CdlSetloc`,
`CdlSetmode` (`0xA0`, double speed) and `CdlReadN` from its callbacks within a fiftieth of a
vsync. The first sector arrives two sector times (`0.8` vsyncs) after `CdlReadN` and the second
`7_229_850` cycles (`12.8` vsyncs) after it on every read, at any distance from the head:
PCSX-Redux serves one sector, then waits thirty sector times for the changed location. The rest
arrive one every `0.4` vsyncs, so `n` sectors are in `12.8 + 0.4 * (n - 2)` vsyncs after the
command; the last sector's interrupt
issues the `CdlPause`, whose completion sets the driver state `6` the poll reads as idle
(`chunk_stream_vsyncs`). These figures come from PCSX-Redux
([`autorun_field_cd_trace.lua`](../../../scripts/pcsx-redux/autorun_field_cd_trace.lua) over the
`map03` -> `son`, `map03` -> `doman` and `map01` -> `town01` departures, and
[`autorun_departure_read_phase.lua`](../../../scripts/pcsx-redux/autorun_departure_read_phase.lua),
which logs the driver's count at every sector, over `opurud` -> `map01`). A chunk of `82..106`
sectors ends inside the countdown (`72` vsyncs), and longer ones are in the [case
notes](case-notes.md#departure-chunk-reads).

A departure taken soon after a scene entry can wait for another read. The battle-mesh assembly
`FUN_80052770` (through `FUN_800559EC`) streams the party's battle data in steps for about `190`
vsyncs after a scene entry, and a hop inside that window is held in state 1 until the read in
flight ends. The engine streams it on the same clock ([timeline execution (engine
port)](timeline-port.md), the battle pre-stage), and a departure's state 1 waits out its read in
flight in the retail-faithful mode.

The retail-faithful mode ticks the actor on the vsyncs that open a game frame, runs the read on
every vsync (`SceneTransitionHold::tick_vsync`) and sets the hold's `stream_vsyncs` from the
chunk's size. The default, whose loads are instant, reads the chunk at once and ticks the actor
every vsync at a step of one, which hands a door off a frame sooner.

A door's streamed pack in the init reads by the same rule, with one more vsync for its call:
town01's `180` sectors read `85.9` vsyncs from `FUN_8002541C`'s entry to its return, the drive's
`84.8` from the read command.

The walk behind that read is priced too. A chunk that is not a TIM goes through the byte loop
`FUN_8001A8B0` at `14` cycles a byte, so a pack of meshes holds the init past its read: `nilboa`'s
`347476` bytes take `8.6` vsyncs, and the door into it holds mode `2` for `271` vsyncs on both sides.
A mode-`0x0A` pack (`urudre1`) is no chunk list. It is a table of offsets to TIMs
(`0x80025484..0x800254C0`), and only the uploads are charged
(`DoorFieldInit::pack_walk_cycles`). Grade `disassembly` + `capture`.

<a id="a-door-on-a-seeking-drive"></a>
## Doors out of a movie

A load behind a movie is about `110` vsyncs longer than one behind a door, because the init makes
four reads that a door has already made or does not need:

| Read | Vsyncs | Why it is due |
|---|---|---|
| field overlay | `42` | the movie player stood in its place |
| player pack | `45` | the mode pass `FUN_80016230` zeroes its residency word `_DAT_8007B9C4` on every step to a mode outside `2` / `3` (`0x800163B4`) |
| the scene's main entry | `64` for `map01`, `57` for `town0b` | `FUN_80020118` reads it when `_DAT_8007B768` is negative; a door's streaming actor reads it during the fade |
| field-menu overlay | `15` | loader A's read marks loader B's overlay as gone (`FUN_8003EBE4`, `0x8003EC48`) |

The first three come ahead of the counter zero, so the `126`-vsync floor starts behind them.
`garmel` to `map01` holds mode `2` for `391` vsyncs and `town01` to `town0b` for `339`, and the port
gives both on PCSX-Redux's drive.

Most of the stretches follow each other without waiting for a vblank, so only their sum is rounded (`mode_entry_init::movie_door_mode2_milli`). A cycle-stamped
trace of both loads gives, in vsyncs:

| Stretch | `town0b` | `map01` |
|---|---|---|
| field overlay read, from mode `2`'s first frame | `40.7` | `40.7` |
| init, player pack read and its unpacking | `46.8` | `46.8` |
| the scene's main entry | `57.2` | `63.6` |
| a fixed `40`-sector read, beside the walk of that entry | `35.4` | `38.3` |
| the texture pack, its walk and the set-up behind it | `90.0` | in the floor |
| field-menu overlay read | `14.0` | in the floor |
| the rest of the `126`-vsync floor | none | `71` |
| closing the music source | none, music kept | `3.0` |
| the music poller's reads | one, `54.0` | two, `54.0` each |

What is left of each length is the wait for the vblank that zeroes the counter and for the poller's
next pass.
Grade `capture`.

## Doors on a seeking drive

On a drive that takes time to seek, a door takes longer than on PCSX-Redux. Two doors
frame-stepped on Mednafen hold mode `2` for `250` vsyncs (`town01` -> `map01`, step `2`) and `251`
(`map01` -> `keikoku`, step `3`), `9` past PCSX-Redux's: the block's reads still end under the
floor, and of the poll's two one lies past a long seek, `47.8` and `64.9` vsyncs on the first,
`64.5` and `48.2` on the second. The departure's chunk leaves from the party's battle files, where
the field's pre-stage left the head, and takes `77.1` and `63.5` against `64.1` and `50.5`.
Console and Mednafen timing take both (`door_poll_vsyncs`, `SceneHost::departure_chunk_vsyncs`),
with the load pauses kept.

The player's pack (PROT 874) is read ahead of the block and its length depends on the door too. From
`opurud` into `map01` the head comes from the far end of PROT, and the read takes `57` vsyncs where
PCSX-Redux's takes `45` (`mode_entry_init::door_player_pack_vsyncs`). Grade `capture` (Mednafen).

## Return from a battle

A battle's return to the field runs the same init without the floor, so its length is the length
of its reads. The field-entry word is `2`, which skips the floor test (`0x801D70E8..0x801D70F4`).
`--cd-trace` films of eight PCSX-Redux battle ends read the same sequence on each (sectors, and
the vsyncs the read holds the drive):

| Read | Sectors | Vsyncs |
|---|---|---|
| the field overlay, PROT 0897 | `74` | `1..42` of the mode |
| the scene's main entry (its block's `+3`) | `86` (`jou`) to `176` (`rikuroa`) | `47` to `83`, `17` or `18` behind the overlay |
| a fixed read | `40` | `28` |
| the scene's streamed pack, where it has one | `91`, `127`, `181` | `49`, `63`, `84` |
| the sound restore | `110`, then `5` | `56`, `14` |
| the BGM poller's track, then its side-band bank | `105` each | `54` each |

The poller reads the track only when the scene's slot is not the loaded one, and on a return it
latches the slot without a read when the battle sound set `_DAT_8007B880` is negative
(`0x80024524..0x8002456C`): a fight that ran on the field's own score (a scripted boss whose theme
the event started) reads one `105`-sector block where any other reads two.

Between the scene reads and the sound restore the drive idles while the init decodes the scene,
`4` to `17` vsyncs by scene. The init's descriptor walk (`FUN_80020224`, called at `0x801D6B0C`)
decodes every asset of the main entry through the LZS decoder `FUN_8001A55C` while the fixed read
runs, and the next read goes out once the walk is done, so the idle is the decode less that read.
The decoder's instructions follow off its disassembly (a literal `16`, a reference `18` and `14` a
copied byte, a flag byte `4`; `psx_lzs::decode_steps`), `16` to `36` vsyncs of decode at two
cycles an instruction over the traced scenes, and the rest of the walk reads `7.9` to `10.7`
vsyncs on seven of them; a decode that ends inside the fixed read (`jou`) still idles `4`
(`mode_entry_init::battle_return_decode_idle_vsyncs`).

The pack's settle is its walk. `FUN_8002541C` hands each chunk to `FUN_8001F05C` raw, which
uploads a TIM and copies any other body through the byte loop `FUN_8001A8B0` (six instructions a
byte, `14` cycles with its two accesses), and the next read goes out about half a vsync behind it.
Priced so, with a TIM's upload at `2` cycles a byte (fitted on `town0b`'s `97`-TIM list), the
walks read `1`, `5` and `6` vsyncs against the `1.3`, `5.0` and `7.2` the breakpoints read
(`battle_return_pack_walk_cycles`).

The overlay's read goes out when the exit pass's frame end returns from its `VSync`
(`FUN_80016B6C`, `0x800171C0`), a frame step behind the store of mode `2`, and a second frame of
that step ends behind the read, ahead of `FUN_80020118`. Cycle-stamped on eight returns the two read
`2.03` and `2.09` vsyncs where the fight left on frames of two, `3.06` each where it left on frames of
three. The length is summed in thousandths of a vsync from the reads and the measured gaps between
them (`mode_entry_init::PcsxReturnReads`), the leads by the fight's last frame step. The modelled and filmed lengths are compared in
the [case notes](case-notes.md#battle-return-times).

<a id="a-return-on-a-seeking-drive"></a>

<a id="on-a-seeking-drive"></a>
## Battle return on a seeking drive

The eight reads come from five places in PROT tens of thousands of sectors apart, so a drive that
takes time to seek ([the law](../../tooling/emulator-timing.md#data-reads)) holds mode `2` longer:
frame-stepped on Mednafen, `477` vsyncs on `town0b` and `405` on `map01`, against PCSX-Redux's
`424` and `346`. The head opens on the scene's own block, where the battle's teardown read its
staging chunk under the results hold. The init's work between the reads runs at about `.69` of
PCSX-Redux's. Two frames of the departing step stand ahead of the scene's reads, as they do on
PCSX-Redux (`battle_return_lead_past_vsyncs`): a fight that ends on frames of three vsyncs returns
two vsyncs later than one that ends on frames of two. `SceneHost::battle_return_reads` prices the same reads that way whenever
`WorldToggles::field_cd_timing` is not PCSX-Redux's, which is every player's session; with the
load pauses skipped there is no hold on either.

The retail-faithful mode arms `field_init_hold` from these reads
(`SceneHost::battle_return_reads`, `battle_return_hold_vsyncs`) on the tick the battle hands back
to the field or the overworld. The fade before the hold takes its step from the pacer's ring,
whose edge is `0x1FF`; the frames near that edge are in the [case
notes](case-notes.md#battle-fade-step).

## The last vignette and the return to the title

The last vignette, `edlast` `P2[1]`, ends on a button press and not on a timer: `4A 08 00` then
`42 01 08` / `42 01 09` (Circle / Cross held, [op `0x42` mode 1](../script-vm.md)) and a `26` back
to the wait. The record needs roughly 14100 vsyncs to reach that poll.

The timeline's natural-termination rule reads a backward jump onto an executed PC as a wrapped
choreography; a loop that waits on the player (a held-pad poll or a picker) is exempt
(`loop_waits_on_player` in `narration.rs`), so the record keeps the pad until the press.

After the press the record dims the scene and issues `49 0C`, whose handler slot `0x33` is
`FUN_801EDF00`, the return-to-title soft reset:

1. the play records (`FUN_801ED710` at `(0x20, y)`) slide up from `y = 0xE6` to `0xE`, one step
   per game tick, and every records draw is preceded by `_DAT_8007B792 += 1`, so the camera turns
   one yaw unit a pass and the sky drifts behind the page;
2. a face button (`_DAT_8007B850 & 0x9F0`) starts a `0x78`-frame white fade
   (`FUN_801D58F0(2, 0, 0xFFFFFF, 0, 0x78, -1)`);
3. when its counter reaches `0x78` the executable is reloaded (`FUN_80017714`).

The op stays parked until the reboot, because the screen never hands the frame back. Port: slot
`0x33` in `World::tick_submode_screen` (`SoftResetScreen`); both hosts draw the records at
`World::soft_reset_records_pen` with its icons (the `TIME` tag and the framed portraits,
`FUN_8002C488` ids `0x63`, `0x86..0x88` and `0x8A`) out of the menu atlas, and the reload raises the same title hand-off field-VM op `4C EA`
does (`World::game_over`). Retail's reboot also replays the boot logos on the way; the port goes
straight to the title.
