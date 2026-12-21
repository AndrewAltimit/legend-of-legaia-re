# Cast modules: the cast voice (CD-XA)

Part of [cast modules](../cast-module.md): the cue dispatcher every module calls and the per-module cue census.

<a id="the-casts-own-cd-xa-voice"></a>

Every cast module starts one CD-XA voice clip near its head. It calls the cue dispatcher `FUN_8004FCC8` (a few reach the battle sound funnel `FUN_8004FE5C`) with a literal id in `$a0`. The id selects the `XA*.XA` file, the sector-filter channel and the read span that the CD-XA clip starter `FUN_8003D53C` runs with. The caster does not affect the choice, except where a module picks its id by caster ([below](#modules-with-more-than-one-cue)).

## When the cue is raised

The call sits on one arm of the phase byte `ctx[+0x279]`, after the arm that seeks (`FUN_8003EAE4`) and the poll of the drive (`FUN_8003F2B8(1)`): arm `3` in PROT 0903..0905, `4` in 0906..0908, `2` in most of the rest and `0` in the capture band from 0935 (`module_head_cue_arm` walks each tick's dispatch).

The poll holds the arm for as long as the drive takes over the seek and the one the battle's seek-ahead selector issued before it. The port runs both on a drive model ([the seek before a summon's voice](../audio/pcm-drive.md#the-drive-holds-a-summons-voice)). A cast is therefore heard well after it arms: PROT 0904's call comes `119` vsyncs into arm 2, PROT 0927's `3`. PROT 0926's call is outside its tick, and raises at the arming seam.

**Vera's seek.** PROT 0905 seeks on its seek arm's way out, not at its head. Arm 2 (`0x801F6DA4`) drains its countdown and waits on `ctx[+0x276]` before the `jal 0x8003EAE4`, so the seek goes out on the pass that leaves the arm, and arm 3's `FUN_8003F2B8(1)` returns busy on its first pass (`World::module_seek_on_arm_exit`). The `0x83` recording runs the poll arm two frames. Issued at the arm's head, the seek would be done thirty passes before arm 3, the poll arm would run one frame, and the rest of the cast would be one frame-driver `rand()` short.

### Modules with more than one cue

A multi-spell module's bodies make their own calls (`body_head_cue`), and some pick the line by caster or by the branch arm 0 takes (`forked_head_cue`, `latch_forked_head_cue`):

| Module | Choice |
|---|---|
| PROT 0946 | Call Wave's `0x150`, Big Wave's `0x151` |
| PROT 0953 Terio Punch | the charge `0x159`, the punch `0x15A` |
| PROT 0940 Glare | Zora's line or everyone's (`0x801F6ACC`) |
| PROT 0947 | Neo Windhash has its own |
| PROT 0961, 0962 | by the formation's first monster |
| PROT 0955 Terror Scream | by three monster-id bands, with no line outside them (`0x801F7758..0x801F77B8`) |
| PROT 0964, the Rogue strikes | by element |

PROT 0944's choice on the victim's HP (`0x801F6B20..0x801F6B38`) is not carried.

### Glare's landing cue

Glare also sounds its landing, with an SFX and not a voice. Arm 2 of PROT 0940's `0x3C` body counts out at
`0x801F6F30`, tests Stone, and on a landing calls `FUN_8004FE5C(0xF4, ctx[+0x13])` (`0x15B` for Zora,
`0x801F7018`, ring id `0x290`) ahead of the guard tests; then it steps to arm 3. The port folds the status-only
cast on that pass (`World::fold_glare_on_its_arm`) rather than at the band's closing seam, right after the
module tick that counted arm 2 out. The roll is that tick's draw (`jal 0x80056798` at `0x801F6F9C`), the
second of the pass after the frame driver's: `battle_korb2_medusa_glare_mid_cast`'s recording steps the seed
twice across it. Folded at the head of the next pass, the roll would take that pass's word and miss, and the landing cue would never play (cue `0.000`). On `--retail-steps --rand-track` it lands as retail's does, cue `1.000`, film `.903`, arm 3 `.973`. Grade `disassembly` + `capture`.

### The character-voice dispatcher

The cast-audio dispatcher `FUN_801F3990` emits a different, character-split
band (`char_kind * 0x10 + 0xF8..0xFC`, plus `0x20C..0x20E` on the enemy leg).
A cast cannot reach it: its one caller is battle-SM state `0x3D`, entered only
from `0x3C`, and the Magic arm sets `0x3C` only when the spell's class byte is
`< 0x14` and its id is `< 0x65`, which the player Seru block `0x81..0x8B`
fails. The Item arm stores `0x3C` unconditionally. See
[`battle-action-helpers.md`](../battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state).

## Cue id to file, channel and span

From `FUN_8004FCC8` (`0x8004FCC8..0x8004FD7C` in `SCUS_942.54`):

| Step | Rule |
|---|---|
| SFX split | `sltiu v0, s0, 0x100`: ids below `0x100` leave on the SFX-queue path. No upper bound |
| decline gate 1 | `ctx[+0x276] != 0` (pointer `gp+0xA0C` = the battle context `0x8007BD24`) |
| decline gate 2 | `FUN_8003DE7C(1) != 0` |
| slot | `a1 = id - 0x100`; slot = `a1 >> 3`, remapped `1 -> 0x1A`, `3 -> 0x1B`, `5 -> 0x1C`; slot `n` is `XA<n + 1>.XA` |
| channel | `andi a1, a1, 7` |
| span | `(raw * 60 + 99) / 100` vsyncs, `raw` = the `u16` at `0x800788B8 + (id - 0x100) * 2` |

The span is coded as `(raw << 4) - raw << 2` plus `0x63`, then the reciprocal
`0x51EB851F` with `sra 5`. The table pointer is formed
`lui v1, 0x8008; addiu v1, v1, -0x7748; sll v0, a1, 1; addu v0, v0, v1` with
no range check. The table's real extent is `0x110` entries (ASCII text begins
at index `0x110`; cast ids run to `0x20F`, index `0x10F`). A reader that stops
at `0x40` entries covers the menu / jingle band only.

A cue can therefore resolve and still play nothing. The battle
sound funnel `FUN_8004FE5C` runs the same pair on its voice leg
(`0x8004FE84..0x8004FEA4`).

- `ctx[+0x276]` is the [side-band applier stage](#the-side-band-token): the per-turn
  `summon.dat` / `readef.DAT` streaming phase byte that `FUN_801DABA4` seeds
  to `1` every turn and `FUN_801F12D0` steps back to `0`
  ([`summon-readef.md`](../../formats/summon-readef.md)). No CD-XA clip starts
  while an ME archive is streaming. A summon module polls the byte itself
  before installing its actor record and raises its head cue after (PROT
  0903: `lbu v0,0x276(s1)` at `0x801F6CC0`, `jal 0x801F19EC` at `0x801F6D3C`,
  the cue at `0x801F6E50`).
- `FUN_8003DE7C(1)` asks whether a **data** stream read is in flight. On the
  retail path (`0x8007BA70 == 0`, `0x8007B8C2 != 0`) it never reads its
  `gp+0x91C` countdown (`beq v0,zero,0x8003DEE4` at `0x8003DE90`, the second
  test at `0x8003DF04`): it answers busy only while the stream queue holds a
  read (`lw v0,0x988(gp)` / `beq` at `0x8003DF70..0x8003DF78`, then
  `CdSync(1)` and the command state `gp+0x928`). The starter `FUN_8003D53C`
  arms neither: it stops a data read before starting the clip
  (`0x8003D580..0x8003D59C`) and stores the span to `gp+0x918`. So a voice
  requested while the last clip sounds starts over it. Every PCSX-Redux cast
  film reads `0x8007BA70 = 0` and the countdown resting at the stream queue's
  `120` through clips that play, and `retail-exec`'s
  `the_voice_gate_poll_reads_the_stream_queue_not_the_clip` runs the routine
  over any countdown with the queue empty and reads idle. Grade `disassembly`
  + `capture`.

The engine passes the first gate as `0`, its side-band being resident rather
than streamed, and the second as the side-band read's stand-in
(`World::battle_stream_read_in_flight`, `battle_cast_cue::admit_voice_cue`). What a
sounding clip does hold is the drive word `0x8007BC20` (`2` for the clip's
`dur` vsyncs, `AudioState::battle_xa_busy_frames`), which the shout's CD-busy
fallback and the block grunt read.

### The module pager stops a sounding clip

The battle module pager `FUN_8003EC70` queues its read through
`FUN_8003E800`, and that queue stops any clip still armed: it tests the clip
starter's armed word `gp+0x928` and calls the stop `FUN_8003ED04(0)` when it
is set (`0x8003E840..0x8003E850`). The starter `FUN_8003D53C` sets the word
with the clip (`0x8003D6F4`) and the read callback's stop `FUN_8003EE00`
clears it once the read passes the clip's end (`0x8003EE18`), so the word
lives as long as the drive word. The stop pauses the drive
(`FUN_8005C160(9, 0, 0)`, `CdlPause`) and zeroes the drive word and the armed
word (`0x8003ED28`, `0x8003ED98`). In battle the pager always loads: its
game-mode test (`0x8003ECA0..0x8003ECB0`, mode `0x15`) drops the loaded id.

The action SM pages a module on two routes: the capture route at
`0x801E44EC` (`FUN_8003EC70(record[+1] + 0x28)`, as the cast enters `0x6E`)
and the summon route at `0x801E463C` (`FUN_8003EC70(spell - 0x79)`). A line
still sounding there goes silent and its polls stop loading the frames after
it. The engine's `World::battle_pager_stops_clip` runs on both routes; the
play hosts cut the line through `AudioDirector::stop_xa_clip`. Grade
`disassembly`.

Four dispatcher sites in the band pass an id below `0x100` and raise an SFX,
not a voice: `0x22` at `0x801F88FC` and `0x801F894C` and `0x21` at
`0x801F8B54` in PROT 0957, and `0x56` at `0x801F87BC` in PROT 0958. None is a
head cue; every head cue is `>= 0x130`.

`capture`: the resolved spans match the demuxed per-channel clip lengths of
`XA7.XA` channels 0..6 to within 0.05 s on all seven (`extracted/XA_WAV`).
Two live casts confirm the chain: Vera (`0905`) started
`FUN_8003D53C(6, 1, 568)` and Gimard (`0903`) `FUN_8003D53C(6, 4, 686)`.

**Random takes.** `0936` and `0937` pick one of two takes at random. They call the BIOS RNG
(`jal 0x80056798`), reduce it to `v0 % 2`, and add it to a base:
`addiu a0, v0, 0x1b0` in `0936` and `addiu a0, v0, 0x1b2` in `0937`. Hyper
Crush speaks on `XA23.XA` channel 0 or 1 and Hyper Lightning on channel 2 or
3. A backward scan for `addiu a0, zero, imm` reports no literal on both.

## The side-band token

<a id="the-side-band-token"></a>

The side-band token is the applier stage byte `ctx[+0x276]`, which stays non-zero while the battle streams creature data from the disc. Summon modules wait for it to clear before they install their creature. The summon invoke `0x32` seeds the applier stage `ctx[+0x276] = 1` with the
base slot `ctx[+0x277]`, and `FUN_801F12D0` walks it: odd stages request a
slot of `summon.dat` (`FUN_80055B4C`), even stages wait for the transfer SM
`FUN_801F17F8` to land it (`ctx[+0x26B]` back to `0`) and upload it. It
stops after two slots for a `readef` group, three for a summon base below
`0xCB` and four from `0xCB` up (`battle_action::sideband_slot_count`). A
PCSX-Redux capture of each read (the cast-sequence probe's `c276` column)
runs about `30` vsyncs a slot: Mule's four-slot seed drops `119` vsyncs
after `0x32` stores it, a two-slot turn seed `62`.

### When the stage drops

The applier runs behind the action SM, so modules see the stage down from the next pass on. That pass finds it down in a module's seek arm and blocks inside `CdlSetloc`, having made the frame driver's `rand()` once. PCSX-Redux recordings of `0x9D` (step `1`, vsync `458`) and of `0x9A`, `0x9C` and `0xA0` (step `2`, vsync `459`) agree.

On the battle frame cadence the port advances a summon's seed on passes and drops the stage at a pass's end (`World::close_sideband_summon_pass`). Dropped inside a pass, the arm would run one pass too many and the stream would be a word ahead for the rest of the cast. The rule is: a read is issued a pass after the request, takes `26` vsyncs to the poll that finds the slot, and drops a pass later. Run on a recording's own passes, it names the recorded pass on all `29` Seru films.

### Read time per slot

The read time is the drive's. On Mednafen's drive, and the console timing a player runs on, a slot behind another takes `19.0` vsyncs and the first seeks in from the cast's module ([data reads](../../tooling/emulator-timing.md#data-reads)). A slot therefore costs `26` vsyncs at step `2` and `30` at step `3`; `nighto_summon_mid_cast` and `theeder_summon_mid_cast`, frame-stepped, show both.

Retail drops the stage `-1` to `9` vsyncs past the module's arm 1 (Orb, Theeder, Nighto, Swordie). The port drops it `-1` to `5` past on the seeking drive, and would drop it `9` to `15` past on PCSX-Redux's `25.6` a slot.

The remaining difference is the frame step under the flash `0x34` ([open thread](../battle-stage-camera/frame-cost-summon-films.md#a-summons-opening-on-mednafen)). The port prices it off a flat full-party row, where Mednafen's flash frames fall from `371` to `149` (Theeder) and `202` to `86` (Nighto). Priced on the census on a console's timing (the default; `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` restores the row), Nighto's and Swordie's run Mednafen's steps.

**Turn picks.** A turn pick's two slots from a voice file take `70` vsyncs the same way (`party_battle_gobu_gobu`), and the port takes them so with the load pauses kept. With them skipped it keeps PCSX-Redux's `64`.

### States saved during the read

A state saved past the stage keeps the drop in its pacer ring, as the `700` of the pass blocked in `CdlSetloc`. The ring with the band's word names every pass since the band opened: the opening pass drains nothing, each later one its step, and the pass behind the hold runs at `4` ([the hold's frame](../battle-stage-camera.md)). `zenoir_summon_mid_cast` spent its `23` vsyncs as `1 + 2 + 2 + 2`, `4`, `4 x 3`, `nova` its `25` as `3 x 1`, `4`, `6 x 3` and `mushura` its `22` as `1 + 2`, `4`, `5 x 3`.

### Passes that run late

A pass drains by the frame before's measure and lasts as long as its own work, so one whose work runs over `263` hblanks on a step of `1` takes two vsyncs. A port pass spans its step, so the read's clock counts the difference (`BattleState::late_vsyncs`, off the census's price). Over `5378` recorded passes under a read, every pass the rule names ran late. The `20` late ones it misses are frames whose cost word is saturated, and one other. Under a Seru cast's read it fires once, on `0x9C`. A turn's seed keeps the plain count.

### What waits on the stage

Off the battle frame cadence the engine's side-band is resident, so it keeps the byte up for that CD time alone (`SIDEBAND_SLOT_READ_VSYNCS` a slot, `World::tick_sideband_token`) and then drops it. While it is up, a module arm that polls it holds (Horn's arm 2, Mule's arm 1; `cast_module_camera::sideband_wait_arm`), the `0x35` band word is clamped at `1`, and the Done band's `0x51` exit waits. A capture replay on a poll arm holds it there as well (`PhaseGate::sideband_wait`). The per-turn `readef` seed `FUN_801DABA4` makes is not modelled: the engine's turn opens with the byte down.

Mule's arm 1 pushes its anchor ahead of the stage test, and arm 0's one-frame cut lands in the camera walker behind the arm's first pass, over that pass's push (`ModuleCamState::land_mule_cut`). The `0x9B` recording's anchor reads `0` with the band timer at `119` and `-4` at `118`. The pass that leaves pushes for its whole step.

## Per-module cue census

The **head** cue of each image: the first dispatcher call inside the image's
own `content_bytes`, never its inherited tail. Several modules raise further
cues later (`0955` has six sites, `0962` four, `0941` seven counting the
funnel); those are per-phase beds. `0925` and `0926` share a cue because
`0926` is the null-stager sibling of `0925`. Two single-body modules branch
on the caster's latch ahead of the call, and the scan reads the branch laid
out first: PROT 0946's is Big Wave's, while Call Wave calls `0x150` (`XA11.XA`
channel `0`, `0x801F6CF4`), and PROT 0953's is the punch, while the charge calls
`0x159` (`0x801F6E5C`). The port resolves both branches (`forked_head_cue`,
`latch_forked_head_cue`).

| PROT | image | site | cue | file | channel | span (vsyncs) |
|---|---|---|---|---|---|---|
| 903 | `summon_gimard` | `0x801F6E50` | `0x134` | `XA7.XA` | 4 | 686 (11.43s) |
| 904 | `summon_theeder` | `0x801F6CA8` | `0x136` | `XA7.XA` | 6 | 807 (13.45s) |
| 905 | `summon_stager_x83` | `0x801F6E70` | `0x131` | `XA7.XA` | 1 | 568 (9.47s) |
| 906 | `summon_gizam` | `0x801F6D08` | `0x133` | `XA7.XA` | 3 | 1141 (19.02s) |
| 907 | `summon_nighto` | `0x801F71F4` | `0x135` | `XA7.XA` | 5 | 960 (16.00s) |
| 908 | `summon_zenoir` | `0x801F6E30` | `0x132` | `XA7.XA` | 2 | 903 (15.05s) |
| 909 | `summon_viguro` | `0x801F6C20` | `0x130` | `XA7.XA` | 0 | 1278 (21.30s) |
| 910 | `summon_swordie` | `0x801F6CEC` | `0x160` | `XA13.XA` | 0 | 898 (14.97s) |
| 911 | `summon_orb` | `0x801F6BC8` | `0x161` | `XA13.XA` | 1 | 935 (15.58s) |
| 912 | `summon_freed` | `0x801F6C2C` | `0x162` | `XA13.XA` | 2 | 1392 (23.20s) |
| 913 | `summon_nova` | `0x801F6D1C` | `0x163` | `XA13.XA` | 3 | 1630 (27.17s) |
| 914 | `summon_gola_gola` | `0x801F6CA0` | `0x164` | `XA13.XA` | 4 | 1281 (21.35s) |
| 915 | `summon_mushura` | `0x801F6D10` | `0x165` | `XA13.XA` | 5 | 1137 (18.95s) |
| 916 | `summon_aluru` | `0x801F6F34` | `0x166` | `XA13.XA` | 6 | 1400 (23.33s) |
| 917 | `summon_barra` | `0x801F6DE8` | `0x168` | `XA14.XA` | 0 | 1578 (26.30s) |
| 918 | `summon_kemaro` | `0x801F6F80` | `0x169` | `XA14.XA` | 1 | 1953 (32.55s) |
| 919 | `summon_spoon` | `0x801F6DA0` | `0x16a` | `XA14.XA` | 2 | 941 (15.68s) |
| 920 | `summon_slippery` | `0x801F6CF4` | `0x16b` | `XA14.XA` | 3 | 1152 (19.20s) |
| 921 | `summon_iota` | `0x801F6D70` | `0x16c` | `XA14.XA` | 4 | 1233 (20.55s) |
| 922 | `summon_puera` | `0x801F6D5C` | `0x16d` | `XA14.XA` | 5 | 1438 (23.97s) |
| 923 | `summon_gilium` | `0x801F6CC4` | `0x16e` | `XA14.XA` | 6 | 2208 (36.80s) |
| 924 | `stager_ultimate_rave` | `0x801F6D10` | `0x189` | `XA18.XA` | 1 | 1713 (28.55s) |
| 925 | `summon_spikefish` | `0x801F6D5C` | `0x188` | `XA18.XA` | 0 | 1487 (24.78s) |
| 926 | `summon_stager_x98` | `0x801F6D5C` | `0x188` | `XA18.XA` | 0 | 1487 (24.78s) |
| 927 | `summon_juggernaut` | `0x801F6D94` | `0x177` | `XA15.XA` | 7 | 2590 (43.17s) |
| 928 | `summon_palma` | `0x801F6D9C` | `0x171` | `XA15.XA` | 1 | 2771 (46.18s) |
| 929 | `summon_mule` | `0x801F6E34` | `0x170` | `XA15.XA` | 0 | 2706 (45.10s) |
| 930 | `summon_horn` | `0x801F6DA0` | `0x173` | `XA15.XA` | 3 | 1857 (30.95s) |
| 931 | `summon_jedo` | `0x801F6D5C` | `0x175` | `XA15.XA` | 5 | 2890 (48.17s) |
| 932 | `summon_meta` | `0x801F6DF8` | `0x172` | `XA15.XA` | 2 | 2789 (46.48s) |
| 933 | `summon_terra` | `0x801F6D60` | `0x174` | `XA15.XA` | 4 | 2844 (47.40s) |
| 934 | `summon_ozma` | `0x801F6D60` | `0x176` | `XA15.XA` | 6 | 2532 (42.20s) |
| 935 | `cast_earthquake` | `0x801F6C10` | `0x19c` | `XA20.XA` | 4 | 583 (9.72s) |
| 936 | `cast_hyper_crush` | `0x801F6B30` | `0x1b0/0x1b1` | `XA23.XA` | 0/1 | 705/839 (11.75/13.98s) |
| 937 | `cast_hyper_lightning` | `0x801F6AFC` | `0x1b2/0x1b3` | `XA23.XA` | 2/3 | 735/696 (12.25/11.60s) |
| 938 | `cast_chaos_breath` | `0x801F6AA4` | `0x1ac` | `XA22.XA` | 4 | 792 (13.20s) |
| 939 | `cast_spore_gas` | `0x801F6BB8` | `0x152` | `XA11.XA` | 2 | 522 (8.70s) |
| 940 | `cast_glare_divide` | `0x801F6AEC` | `0x1b7` | `XA23.XA` | 7 | 539 (8.98s) |
| 941 | `cast_steal` | `0x801F6AB0` | `0x155` | `XA11.XA` | 5 | 783 (13.05s) |
| 942 | `cast_power_up` | `0x801F6A9C` | `0x1b6` | `XA23.XA` | 6 | 1355 (22.58s) |
| 943 | `cast_curse` | `0x801F6A9C` | `0x1c3` | `XA25.XA` | 3 | 1061 (17.68s) |
| 944 | `cast_guilty_cross` | `0x801F6B3C` | `0x1ad` | `XA22.XA` | 5 | 879 (14.65s) |
| 945 | `cast_water_column` | `0x801F6AA8` | `0x19d` | `XA20.XA` | 5 | 441 (7.35s) |
| 946 | `cast_call_wave` | `0x801F6C28` | `0x151` | `XA11.XA` | 1 | 604 (10.07s) |
| 947 | `cast_v_windhash` | `0x801F6AEC` | `0x19e` | `XA20.XA` | 6 | 375 (6.25s) |
| 948 | `cast_cross_beam` | `0x801F6CB0` | `0x148` | `XA10.XA` | 0 | 411 (6.85s) |
| 949 | `cast_water_crystals` | `0x801F6E20` | `0x145` | `XA9.XA` | 5 | 597 (9.95s) |
| 950 | `cast_rolling_flare` | `0x801F6AC8` | `0x1a8` | `XA22.XA` | 0 | 1388 (23.13s) |
| 951 | `cast_chaos_flare` | `0x801F6C60` | `0x1b5` | `XA23.XA` | 5 | 1288 (21.47s) |
| 952 | `cast_bloody_horns` | `0x801F6E88` | `0x15f` | `XA12.XA` | 7 | 392 (6.53s) |
| 953 | `cast_terio_punch` | `0x801F6CDC` | `0x15a` | `XA12.XA` | 2 | 602 (10.03s) |
| 954 | `cast_fatal_decision` | `0x801F6D74` | `0x149` | `XA10.XA` | 1 | 540 (9.00s) |
| 955 | `cast_white_shield` | `0x801F6B0C` | `0x157` | `XA11.XA` | 7 | 359 (5.98s) |
| 956 | `cast_water_hazard` | `0x801F6AB4` | `0x15b` | `XA12.XA` | 3 | 783 (13.05s) |
| 957 | `summon_effect_table` | `0x801F6AF8` | `0x15c` | `XA12.XA` | 4 | 1012 (16.87s) |
| 958 | `cast_blazing_slash` | `0x801F6E9C` | `0x198` | `XA20.XA` | 0 | 1192 (19.87s) |
| 959 | `cast_megaton_press` | `0x801F6B80` | `0x199` | `XA20.XA` | 1 | 1437 (23.95s) |
| 960 | `cast_plasma_strike` | `0x801F6AC4` | `0x15d` | `XA12.XA` | 5 | 849 (14.15s) |
| 961 | `cast_dead_end_crisis` | `0x801F6AD4` | `0x1c1` | `XA25.XA` | 1 | 1224 (20.40s) |
| 962 | `cast_blade_breath` | `0x801F6A90` | `0x1c0` | `XA25.XA` | 0 | 767 (12.78s) |
| 963 | `cast_genocidal_cannon` | `0x801F6AD4` | `0x1b4` | `XA23.XA` | 4 | 1828 (30.47s) |
| 964 | `cast_element_change` | `0x801F6C1C` | `0x1c4` | `XA25.XA` | 4 | 1202 (20.03s) |
| 965 | `cast_doomsday` | `0x801F6B0C` | `0x1c2` | `XA25.XA` | 2 | 1910 (31.83s) |
| 966 | `cast_evil_seru_magic` | `0x801F6B1C` | `0x1ae` | `XA22.XA` | 6 | 3269 (54.48s) |
