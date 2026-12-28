# Sounds of a normal attack

Part of [audio](../audio.md): the grunt and the voice cue the melee routine can play, the
condition that selects between them, and the port.

An unblocked swing gets its sound from the playing clip's own [animation cue
track](voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc). The melee
routine `FUN_801EC3E4` (battle overlay 0898, the melee roll pair) adds a sound in two other cases,
selected by the word `_DAT_8007BD84`. In an ordinary battle the word is zero and only a blocked
strike adds a sound.

| `_DAT_8007BD84` | Call | Sound |
|---|---|---|
| zero | `FUN_8003D53C(0x1D, chan, dur)` at `0x801EEB44` | the attacker's grunt, from `XA30.XA`, when the strike is blocked |
| non-zero | `FUN_8004FE5C(0x10C, cat)` at `0x801EEBE8` | cue `0x10C` for the target: a voice line for a party target, a sound bank row for a monster |

One strike never plays both. After the grunt the routine reads `_DAT_8007BD84` again at
`0x801EEB60` and, still zero, skips the cue at `0x801EEB68`. Both calls are
`see ghidra/scripts/funcs/overlay_0898_801ec3e4.txt` (disassembly, not the C).

## Grunt

The grunt is the sound of a strike being blocked. `XA30.XA` is a ten-channel mono 37.8 kHz bank of
~1.5 s clips. Three arms select `(chan, dur)` as `(0, 0x26)` / `(4, 0x2E)` / `(6, 0x1A)` by the
seat's 1-based character id, with the same channel spacing per character as the XA2/XA4/XA6 shout
banks; `dur` cuts Vahn's to `0x26` vsyncs. The seat here is `s6` (`0x801EEA70 andi a0,s6,0xff`),
while the cue below uses `s4`.

Besides `_DAT_8007BD84` being zero ([its
writers](#_dat_8007bd84-is-a-pointer-and-its-writers-are-enumerable)), two conditions apply:

- The drive word `_DAT_8007BC20` must be below `2` (`0x801EEAA8..0x801EEAB8`, `slti v0,v0,0x2`). A
  level of `2`, a block inside a sounding one-shot, mutes the grunt; `1` does not.
- `s7` must be non-zero and equal the `s4` actor's `+0x1F3` (`0x801EEA88` / `0x801EEAA0`). `s7` is
  the staged pose byte the routine later commits to `+0x1DA` (`0x801EEC6C`), and `+0x1F3` is the
  defender's **block** entry (tag `0x0B`,
  [monster-animation.md](../../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)).
  Of the fourteen definitions of `s7` that reach the compare only `0x801EC884` loads `+0x1F3`, so
  the condition is met only by a blocked strike.

A swing that commits the flinch or the knockdown is therefore silent here, as a capture of
ordinary swings measured
([battle-action.md](../battle-action/melee-sound.md#the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has)).
The clip is listed in the [one-shot cue census](voice-clips.md#one-shot-cue-census-fun_8003d53c).

The grunt keeps the drive word up for longer than it sounds. On two Mednafen recordings the word
stays set for `79` vsyncs: the seek to the clip, Vahn's `0x26` vsyncs of sound, and the pause behind
it. The side-band applier restarts its read while the word is up (`0x801F12D0..0x801F1300`), so the
next seat's side band arrives late. State `0x51` behind a grunt lasts `134` and `138` vsyncs, against
`82` with no clip. The port counts the same span on a console's timing
(`World::hold_seeking_drive_word`). Grade `disassembly` for the restart, `capture` for the lengths.

## Cue `0x10C`

The second call is the cue router, with the **target's** index as `cat` (`s4`, the attacker's
`+0x1DD`). It is taken while `_DAT_8007BD84` is non-zero (`bne v0,zero,0x801EEB70` at `0x801EEAC8`
jumps over the grunt). Two more conditions apply: the attacker's clip must be a plain action-table
entry and, inside the router, no data stream read may be in flight (`FUN_8003DE7C(1) == 0`,
`0x8004FE9C`). `0x10C` is above `0x100`, so the router splits by target:

- **Party target:** the XA voice leg. Clip `(0x0C >> 3) = 1` is remapped to `26` and channel
  `0x0C & 7 = 4`, which is `XA27.XA` channel 4, an eight-channel *stereo* bank of 2.4-4.5 s clips.
  The duration table entry `373` covers the whole clip.
- **Monster target:** the high ring leg (`id + 0x19C = 0x2A8`).

<a id="_dat_8007bd84-is-a-pointer-and-its-writers-are-enumerable"></a>

## The selector word `_DAT_8007BD84`

`_DAT_8007BD84` holds an effect-instance handle, and an ordinary party swing reads it as null.
Callers that treat it as a mode flag (the melee selector here, and the damage finisher's
enemy-defender halve) are testing that handle for null.

The only non-zero store is at PROT 0940 file `+0xCA0` = `0x801F7678` under that slot-B module's
base `0x801F69D8`. It is Cort's "Mystic Shield" stager, which stores the `FUN_80021B04` effect
handle it has just spawned. Two more stores are both `sw zero`: `0x8004D658` in the per-frame
actor pass `FUN_8004CE2C`, and `0x80056080` in the battle setup `FUN_80055B6C`. `FUN_8004CE2C`
*dereferences* the cell (`0x8004D548`, writing `+0x56` and `+0x72`, reading `+0x10`), and
`0x8004D658` clears it in the same block that fires cue `0x10D`.

These three are all the stores there are: the sweep covered every reference form (`lui`-absolute,
`lui`+`addiu`/`ori` materialise, literal word, and the `gp`-relative `0xA6C(gp)` that an
absolute-only scan cannot see, with zero hits in that form) over `SCUS_942.54`, all 1233 `PROT`
entries and the extracted overlay images.

## Port

`World::fire_melee_impact_cue` produces the sound on both hosts. It uses
`MonsterAiState::flag_bd84` as the selector, requests the grunt or routes `0x10C`, models the
router's drive gate as a busy window of `dur` vsyncs, and reads the `0x800788B8` table from the
user's SCUS.

- **Native window:** demuxes `XA27` / `XA30` into a `legaia_engine_audio::XaClipBank` at boot
  (`read_battle_xa_clip_bank`). `AudioDirector::play_xa_clip` mixes the requested
  `(slot, channel)` PCM, cut at the retail read span, through the same XA path as the arts shouts.
- **Browser page:** `web-play`'s `play_xa` demuxes the raw sectors the page slices out of the
  visitor's own disc bytes into the same banks and plays them through
  `WebAudioOut::play_xa_shout`.
- **Monster target:** `0x2A8` resolves to a `bse.dat` row played through the struck monster's
  `monster.snd` slot (7 / 8), which both hosts load per battle.

A Seru cast's own voice also sounds on both hosts ([the cast voices in the port](voice-clips.md#the-cast-voice-in-the-engine)). Both decline the cast-audio dispatcher's
separate cue band, which no measured retail cast raises
([`host-drift.md`](../../tooling/host-drift/decisions-battle-audio.md#the-cast-voice-leg)).

## Drive seek before a voice clip

`FUN_8003EAE4` seeks the drive to a clip file ahead of the clip but starts no playback.
`FUN_8004DA00`, the resident per-frame selector that `battle_voice` ports, hands its clip to it.
The routine issues `CdlSeekL` (`li a0,0x15` at `0x8003EB68`) and raises `gp+0x908` / `gp+0x910` /
`gp+0x890`.

- Playback runs from the CD-callback sequencer `FUN_8003D764`
  ([`functions/script-vms.md`](../../reference/functions/script-vms.md)), which dispatches solely
  on the state ring `gp+0x928`. The ring's only writer is `FUN_8003D53C` (`0x8003D6F4`,
  `0x8003D724`), which also registers the callback.
- `FUN_8003EAE4` only *reads* `gp+0x928`, as an entry gate that makes it a no-op while a clip is
  armed (`0x8003EAE4 lw v0,0x928(gp)` / `0x8003EAF8 bne v0,zero,<epilogue>`).
- `gp+0x908` is read widely as a "streamed clip busy" level, and the grunt's drive gate is one
  reader. `gp+0x910` and `gp+0x890` have **no reader anywhere** in SCUS or the 1233 PROT entries.

Without a `FUN_8003D53C` call nothing streams. The engine models the busy level, and the seek only
as timing on a modelled drive ([the streamed-cue
census](voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794)).
