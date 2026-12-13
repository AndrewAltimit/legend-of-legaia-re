# Cutscene: the credits hold for each scene load

Part of [cutscenes](../cutscene.md): the hold the credits run take for each scene load.

Between two vignettes retail spends a field MAIN INIT on a black screen. A
per-vsync PCSX-Redux film of the whole chain reads each scene change the same
way: the scene-change packet, the streaming actor's `0x46`-frame hand-off
(72 vsyncs; 92 into `eddoman`), then game mode `0x02` for exactly `130`
vsyncs at all eight changes, whatever the destination block's size (240 KB
to 680 KB). The init `FUN_801D6704` is one synchronous call: it zeroes the
vsync counter `_DAT_8007B8AC` (counted up by the vsync callback
`FUN_80018DB0`) just before the map read (`0x801D6A64`), runs its reads and
decodes, waits `VSync(0)` until that counter reads `0x7E` on an ordinary
entry (field-entry word `_DAT_8007B8B8` and dev word `_DAT_8007B868` zero,
`0x801D7110..0x801D713C`), and outside the credits latch then loops the BGM
poller `FUN_800243F0` until requested and loaded indices agree
(`0x801D72D4..0x801D731C`); it stores mode `3` at `0x801D7484` only after
that. The credits' `130` is the `126`-vsync floor and four vsyncs of the
init's own waits.

The port's default loads at once. In the credits that is not invisible: the ending
theme plays across every load (the credits latch `_DAT_8007B9B8`), and the
eight skipped holds put the last vignette about 17 seconds ahead of the
score. So under the latch (`AudioState::credits_latch`, raised by the
theme's start) a committed scene change arms `World::field_init_hold` for
`CREDITS_FIELD_INIT_HOLD_VSYNCS` (`130`, the committing tick included): `SceneHost::tick` runs none of the
scene and both hosts draw the frame black (`screen_layers`). The tick after it is the scene's first
game frame, as behind a door, and the `rand()` words of `edkorout`'s and `eddoman`'s first frames
then fall on retail's vsyncs.

An ordinary door holds too, and its length is what the outgoing scene left
behind it. A per-vsync PCSX-Redux film of the init's own words (the vsync
counter `_DAT_8007B8AC`, the poller's stages `gp+0x744` / `gp+0x748`, the
request and loaded indices, the driver's sectors left `gp+0x968`) on eight
door hops reads the mode-`2` vsyncs as five parts:

| Part | Vsyncs | What |
|---|---|---|
| To the counter zero (`0x801D6A64`) | the departing frame's step (`DAT_1F800393`) + 1 | the frame that stored mode `2` waits out its `VSync(step)`, then the init's set-up |
| The floor | `126` | `VSync(0)` until the counter reads `0x7E` (`0x801D7110..0x801D713C`) |
| The source's close | `2` or `0` | with sound-flag bit 2 clear and the field-BGM source open (`_DAT_80070534`), the init detaches and closes it with a `VSync(0)` either side of `FUN_80064BD0(0)` (`0x801D7154..0x801D718C`) |
| The poll loop | `110`, or `55` behind a door that keeps the music | two `0x34800`-byte reads at the drive's rate, the scene's track (`0x80024678`) and its side-band bank, whatever the entries' own sizes; behind sub-op `6` the track is latched without a read |
| A pack past the floor | the overrun | below |

So `juui1` -> `rugi` reads `240` (step `3`, the track word on the park
sentinel, no source to close), `korb2` -> `doman` `242` (step `3`),
`retockin` -> `jagaroom` and `tunnela` -> `rayman2` `241` (step `2`),
`map03` -> `son` `185` and `kor` -> `koin2`, `balden` -> `balden2` `184`
(kept, steps `3` and `2`). The retail-faithful mode
(`WorldToggles::skip_load_holds` off, as `--retail` sets it) arms
`field_init_hold` for those vsyncs less the commit's own tick
(`mode_entry_init::door_field_init_mode2_vsyncs`, `DoorFieldInit`, read off
the outgoing scene before the destination loads), and the tick after the hold
opens a game frame at once (`World::open_game_frame_after_field_init`): the
init returns inside a vsync and the main loop runs the field frame straight
after it, so the first mode-`3` vsync already carries a frame's work. The
default keeps the load instant.

A door whose loads outlast the floor holds longer. Ahead of the floor test
the init reads a fixed `40` sectors at the counter zero with the descriptor
walk of the scene's main entry beside it, then the block's `+4` entry when
the scene's asset table carries a `Flag(0x14)` / `Flag(0x0A)` descriptor
(`FUN_8002541C`, `0x801D6C18`), and, through `FUN_80025BA0` at `0x801D70D8`,
loader B's field-menu overlay: `6` where the scene's world-map byte
`_DAT_8007B6A8` is set, `5` where it is clear, read (PROT 0900 / 0901, five
sectors, `14` vsyncs of first-sector latency) only when the resident one is
the other, so only a door across a kingdom map's edge pays it. The flag
descriptors decode nothing (the dispatcher's arms at `0x8001F60C` /
`0x8001F658` only return `type << 8`), so the walk's length is the other
descriptors' LZS decode.

Cycle-stamped on PCSX-Redux with exec breakpoints through the init
(`LEGAIA_EXECS` on `autorun_field_walk_film.lua`), from the counter zero:

| Door | Fixed read paused | Pack entered | Pack read and walk | Overlay read | Floor test | Mode `2` |
|---|---|---|---|---|---|---|
| `map01` -> `town01` (`s2_rimelm_town01`) | `28.0` | `37.3` | `86.0`, `180` sectors | `14.0` | `140.0` | `256` |
| `uru` -> `urudre1` (`uru_field_run`) | `28.0` | `31.6` | `80.3`, `168` sectors | none | `115.0` | `241` |

`town01`'s walk decodes `27.7` vsyncs of LZS and runs past the fixed read;
`urudre1`'s, its `343480`-byte `Flag(0x0A)` descriptor passed over, ends
inside it. The hold prices the zero, the fixed read, the walk's idle behind
it (`battle_return_decode_idle_vsyncs`, the battle return's law), the pack,
three vsyncs of set-up and the overlay read, and runs past the floor by what
they outlast it (`door_loads_overrun_vsyncs`): `town01` by `15`, `urudre1`
not at all.

The departure before the init has a CD wait of its own. The streaming
actor `FUN_80021934` runs from the actor-list walk, once a game frame with
the frame step. It seeds its `0x46`-frame countdown in state 0, streams the
destination's chunk (raw TOC entry `DAT_8007B768 + 3`, the fourth of the
destination's block) in state 2, and in states 1 and 3 polls the CD queue
(`FUN_8003DE7C(1)`) before state 4 tests the countdown. A state-3 poll that
finds the read done steps to state 4, which hands off on the next frame, so
a chunk that reads longer than the countdown holds the departure to the
frame after the first poll past the read's end.

The read is the drive's. The chunk stream (`FUN_8001EEF0` -> `FUN_8003EB98`
-> `FUN_8003E800`) queues the sector count and the driver `FUN_8003DAA8`
issues `CdlSetloc`, `CdlSetmode` (`0xA0`, double speed) and `CdlReadN` from
its callbacks within a fiftieth of a vsync. On PCSX-Redux
([`autorun_field_cd_trace.lua`](../../../scripts/pcsx-redux/autorun_field_cd_trace.lua)
over the `map03` -> `son`, `map03` -> `doman` and `map01` -> `town01`
departures) the first sector arrives `7_229_850` cycles (`12.8` vsyncs)
after `CdlReadN` on every read, whatever its distance from the head, then
one every `0.4` vsyncs; the last sector's interrupt issues the `CdlPause`,
whose completion sets the driver state `6` the poll reads as idle
(`chunk_stream_vsyncs`). Door hops with
[`autorun_door_hop.lua`](../../../scripts/pcsx-redux/autorun_door_hop.lua)'s
`depart.csv` (`LEGAIA_DEPART_CSV=1`, the countdown `gp+0x710` a vsync) read
mode `0x02` `76` vsyncs after the seed behind `jagaroom`'s `143` sectors,
`84` behind `koin2`'s and `balden2`'s `163` and `92` behind `rayman2`'s
`181`, all at step `2`, each where the rule puts it; a chunk of `82..106`
sectors ends inside the countdown (`72`). `map02` -> `stone` (`127`
sectors, `78` at step `3`) reads one frame past the rule, and the frame is
not the door's: breakpoints on the actor's states hold it in state 1 for
`6` vsyncs there (none on `ropeway` -> `map02`), behind a `4`-sector read
of the battle-mesh assembly `FUN_80052770` (through `FUN_800559EC`), which
streams the party's battle data in steps for about `190` vsyncs after a
scene entry. The hop left `map02` inside that window; a departure taken
later finds the CD idle. The engine streams it on the same clock
([timeline execution (engine port)](timeline-port.md), the battle pre-stage), and a
departure's state 1 waits out its read in flight in the retail-faithful
mode. On `korout_field_door_hop` retail's state 1 waits from vsync `9` to
the chunk read at `17`; the engine's spends seven vsyncs there.

The retail-faithful mode ticks the actor on the vsyncs that open a game
frame, runs the read on every vsync (`SceneTransitionHold::tick_vsync`) and
sets the hold's `stream_vsyncs` from the chunk's size. The default, whose
loads are instant, reads the chunk at once and ticks the actor every vsync
at a step of one, which hands a door off a frame sooner. A door's streamed pack in the init
reads by the same rule and a vsync of its call's own: town01's `180`
sectors read `85.9` vsyncs from `FUN_8002541C`'s entry to its return, the
drive's `84.8` from the read command.

## A door on a seeking drive

Two doors frame-stepped on Mednafen hold mode `2` for `250` vsyncs (`town01` ->
`map01`, step `2`) and `251` (`map01` -> `keikoku`, step `3`), `9` past PCSX-Redux's: the block's reads still end
under the floor, and of the poll's two one lies past a long seek, `47.8` and `64.9` vsyncs on the first,
`64.5` and `48.2` on the second. The departure's chunk leaves from the party's battle files, where the field's
pre-stage left the head, and takes `77.1` and `63.5` against `64.1` and `50.5`. Console and
Mednafen timing take both (`door_poll_vsyncs`, `SceneHost::departure_chunk_vsyncs`), with the load pauses kept.

A battle's return to the field runs the same init with the field-entry word
at `2`, which skips the floor (`0x801D70E8..0x801D70F4`), so its length is
its reads. `--cd-trace` films of eight PCSX-Redux battle ends read the same
sequence on each (sectors, and the vsyncs the read holds the drive):

| Read | Sectors | Vsyncs |
|---|---|---|
| the field overlay, PROT 0897 | `74` | `1..42` of the mode |
| the scene's main entry (its block's `+3`) | `86` (`jou`) to `176` (`rikuroa`) | `47` to `83`, `17` or `18` behind the overlay |
| a fixed read | `40` | `28` |
| the scene's streamed pack, where it has one | `91`, `127`, `181` | `49`, `63`, `84` |
| the sound restore | `110`, then `5` | `56`, `14` |
| the BGM poller's track, then its side-band bank | `105` each | `54` each |

The poller reads the track only when the scene's slot is not the loaded one,
and on a return it latches the slot without a read when the battle sound set
`_DAT_8007B880` is negative (`0x80024524..0x8002456C`): a fight that ran on
the field's own score (a scripted boss whose theme the event started) reads
one `105`-sector block where any other reads two. `garmel`'s boss and
`gaza2` return in `307` and `281` vsyncs, `jou` in `324`, `map01` in `346`,
`rugi` in `354`, and the three with a pack (`town0b`, `rikuroa`, `ropeway`) in `424` to `429`.

Between the scene reads and the sound restore the drive idles while the init
decodes the scene, `4` to `17` vsyncs by scene. The init's descriptor walk
(`FUN_80020224`, called at `0x801D6B0C`) decodes every asset of the main entry
through the LZS decoder `FUN_8001A55C` while the fixed read runs, and the next
read goes out once the walk is done, so the idle is the decode less that read.
The decoder's instructions follow off its disassembly (a literal `16`, a
reference `18` and `14` a copied byte, a flag byte `4`; `psx_lzs::decode_steps`),
`16` to `36` vsyncs of decode at two cycles an instruction over the traced
scenes, and the rest of the walk reads `7.9` to `10.7` vsyncs on seven of them;
a decode that ends inside the fixed read (`jou`) still idles `4`
(`mode_entry_init::battle_return_decode_idle_vsyncs`). Against the films
(retail / model): `garmel` `307` / `307`, `gaza2` (`korb3`) `281` / `283`,
`jou` `324` / `323`, `map01` `346` / `346`, `rugi` `354` / `351`, `town0b`
`424` / `425`, `rikuroa` `424` / `423`, `ropeway` `429` / `429`. The pack's
settle is its walk: `FUN_8002541C` hands each chunk to `FUN_8001F05C` raw,
which uploads a TIM and copies any other body through the byte loop
`FUN_8001A8B0` (six instructions a byte, `14` cycles with its two accesses),
and the next read goes out about half a vsync behind it. Priced so, with a
TIM's upload at `2` cycles a byte (fitted on `town0b`'s `97`-TIM list), the
walks read `1`, `5` and `6` vsyncs against the `1.3`, `5.0` and `7.2` the
breakpoints read (`battle_return_pack_walk_cycles`); a flat `5` read
`town0b` `429`. `rugi`'s `3` short is the overlay's read going out a vsync
later behind a flee's exit, a vsync more of the init's set-up and a vsync
more of decode idle. The first is the pacer's: the read goes out when the
exit pass's frame end returns from its `VSync` (`FUN_80016B6C`,
`0x800171C0`), `step - 1` vsyncs after the first mode-`2` vsync. Seven
cd-traced returns exit on a step-`2` pass and read the overlay a vsync in;
the flee exits on a step-`3` pass (its teardown frames) and reads it two in.
The model holds the step-`2` lead: priced off the engine's own exit pass, the
lead read `rugi` `352` and moved `ropeway` to `430`, whose exit fade the
engine runs at step `3` where retail's ring has aged to `2`.

<a id="a-return-on-a-seeking-drive"></a>

## On a seeking drive

The eight reads come from five places in PROT tens of thousands of sectors apart,
so a drive that takes time to seek ([the law](../../tooling/emulator-timing.md#data-reads)) holds mode `2` longer:
frame-stepped on Mednafen, `477` vsyncs on `town0b` and `405` on `map01`, against PCSX-Redux's `424` and `346`.
The head opens on the scene's own block, where the battle's teardown read its staging chunk under the
results hold. The init's work between the reads runs at about `.69` of PCSX-Redux's.
`SceneHost::battle_return_reads` prices the same reads that way whenever `WorldToggles::field_cd_timing` is not
PCSX-Redux's, which is every player's session; with the load pauses skipped there is no hold on either.

The fade's step is the ring's edge `0x1FF`. `ropeway`'s calm fade frames
cost `496..509` hblanks on retail and the last results-hold pass `540`; that
entry leaves the ring sixteen passes into the fade (vsync `739`), where the
step drops to `2`. The census prices the same frames `517..521`: the calm
victory frames of the full-party films read `15..25` hblanks over retail
(`garmel`, `jou`, `ropeway`, `gaza2`) and the lone members' `0..20` under.
The HUD term (`hud_template_work`) holds half of the full parties' excess:
the victory's template tick links `18` packets against the intercept's `92`.
Priced for the sequencer's frames alone it moved `ropeway`'s results hold
`255` to `350`, its step change re-timing the `575` cue. On the flee the
escape exit's passes run step `3` from `119` vsyncs past the signal, where
retail's cost crosses the edge (`460` rising to `534`), and the port holds
step `2` through the escape arm, so its exit pass lands a vsync early
(`194` against `195`). The retail-faithful mode arms
`field_init_hold` from it (`SceneHost::battle_return_reads`,
`battle_return_hold_vsyncs`) on the tick the battle hands back to the field or
the overworld.

The last vignette, `edlast` `P2[1]`, ends on a press, not a timer: `4A 08 00` then `42 01 08` /
`42 01 09` (Circle / Cross held, [op `0x42` mode 1](../script-vm.md)) and a `26` back to the wait.
The timeline's natural-termination rule reads a backward jump onto an executed PC as a wrapped
choreography; a loop that waits on the player (a held-pad poll or a picker) is exempt (`loop_waits_on_player` in
`narration.rs`), so the record keeps the pad until the press. The record needs roughly 14100
vsyncs to reach that poll.

After the press the record dims the scene and issues `49 0C`, whose handler slot `0x33` is
`FUN_801EDF00`, the return-to-title soft reset:

1. the play records (`FUN_801ED710` at `(0x20, y)`) slide up from `y = 0xE6` to `0xE`, one step
   per game tick;
2. a face button (`_DAT_8007B850 & 0x9F0`) starts a `0x78`-frame white fade
   (`FUN_801D58F0(2, 0, 0xFFFFFF, 0, 0x78, -1)`);
3. when its counter reaches `0x78` the executable is reloaded (`FUN_80017714`).

The screen never hands the frame back, so the op stays parked until the reboot. Port: slot
`0x33` in `World::tick_submode_screen` (`SoftResetScreen`); both hosts draw the records at
`World::soft_reset_records_pen`, and the reload raises the same title hand-off field-VM op
`4C EA` does (`World::game_over`). Retail's reboot also replays the boot logos on the way; the
port goes straight to the title.
