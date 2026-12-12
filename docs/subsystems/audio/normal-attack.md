# What a normal attack sounds like

Part of [audio](../audio.md): every sound a plain party attack makes, in order.

The plain melee swing is the most common sound in a fight, and it is **one of
two** emissions from one routine, selected by the `_DAT_8007BD84` word.
`FUN_801EC3E4` (battle overlay 0898, the melee roll pair) calls:

- `FUN_8003D53C(0x1D, chan, dur)` at `0x801EEB44`, the **XA30 grunt** - three
  arms select `(0, 0x26)` / `(4, 0x2E)` / `(6, 0x1A)` off the seat's 1-based
  character id, the same character-indexed channel spacing the XA2/XA4/XA6
  shout banks use. `XA30.XA` is a ten-channel mono 37.8 kHz bank of ~1.5 s
  clips; `dur` cuts Vahn's to `0x26` vsyncs. The seat here is `s6`
  (`0x801EEA70 andi a0,s6,0xff`), not the `s4` seat the sting uses. Taken
  while `_DAT_8007BD84` is **zero** - every ordinary battle, see the writer
  census below - and further gated on the voice pass's in-flight level
  (`0x801EEAB8 slti v0,v0,0x2` over `_DAT_8007BC20`, so a level of `2` mutes
  the grunt while `1` does not) and on a per-strike equality: `s7` must be
  non-zero and equal the `s4` actor's `+0x1F3` (`0x801EEA88` / `0x801EEAA0`).
  `s7` is the staged pose byte the routine later commits to `+0x1DA`
  (`0x801EEC6C`); fourteen definitions reach the compare and only one of them
  (`0x801EC884`) loads `+0x1F3`, so this is a real per-strike condition and
  not a latch that always passes. `+0x1F3` is the defender's **block** entry
  (tag `0x0B`, [monster-animation.md](../../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)),
  so the grunt is the sound of a strike being blocked: a swing that commits
  the flinch or the knockdown is silent here, which is what a capture of
  ordinary swings measured
  ([battle-action.md](../battle-action.md#the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has)).
  Tabulated under the [one-shot cue census](voice-clips.md#one-shot-cue-census-fun_8003d53c).
- `FUN_8004FE5C(0x10C, cat)` at `0x801EEBE8`, the cue router, with the
  **target's** index as `cat` (`s4`, the attacker's `+0x1DD`). `0x10C` is
  above `0x100`, so for a party target it takes the router's **XA voice**
  leg - clip `(0x0C >> 3) = 1` remapped to `26`, channel `0x0C & 7 = 4`, i.e.
  `XA27.XA` channel 4 (an eight-channel *stereo* bank of 2.4-4.5 s clips; the
  duration table entry `373` covers the whole clip) - and for a monster target
  the high ring leg (`id + 0x19C = 0x2A8`). Taken while `_DAT_8007BD84` is
  **non-zero** (`bne v0,zero,0x801EEB70` at `0x801EEAC8` jumps over the
  grunt), and further gated on the attacker's clip being a plain action-table
  entry and - inside the router - no data stream read in flight
  (`FUN_8003DE7C(1) == 0`, `0x8004FE9C`). The grunt arm has its own CD gate:
  the drive word `_DAT_8007BC20 < 2` (`0x801EEAA8..0x801EEAB8`), so a block
  inside a sounding one-shot grunts nothing.

Both are `see ghidra/scripts/funcs/overlay_0898_801ec3e4.txt` (disassembly,
not the C). The word decides, never the order: after the grunt the routine
re-reads `_DAT_8007BD84` at `0x801EEB60` and, still zero, skips the cue at
`0x801EEB68`, so one strike never attempts both. Neither is the ordinary
impact sound: an unblocked swing reaches neither site. What a swing sounds
like is the playing clip's own cue track - see
[the animation cue track](voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc).

## `_DAT_8007BD84` is a pointer, and its writers are enumerable

A sweep in
every reference form (`lui`-absolute, `lui`+`addiu`/`ori` materialise, literal
word, and the `gp`-relative `0xA6C(gp)` that an absolute-only scan cannot see -
zero hits in that form) over `SCUS_942.54`, all 1233 `PROT` entries and the
extracted overlay images finds exactly **three** stores: `0x8004D658` and
`0x80056080`, both `sw zero` (the per-frame actor pass `FUN_8004CE2C` and the
battle setup `FUN_80055B6C`), and one non-zero store at PROT 0940 file `+0xCA0`
= `0x801F7678` under that slot-B module's base `0x801F69D8` - the Cort "Mystic
Shield" stager, storing the `FUN_80021B04` effect handle it just spawned.
`FUN_8004CE2C` then *dereferences* the cell (`0x8004D548`, writing `+0x56` and
`+0x72`, reading `+0x10`) and consumes it - `0x8004D658` clears it in the same
block that fires cue `0x10D`. So the cell holds an effect-instance handle, and
an ordinary party swing - which pages in no capture-class module - reads it as
null. Callers that treat it as a mode flag (the melee selector here, and the
damage finisher's enemy-defender halve) are testing that handle for null.

## Port

`World::fire_melee_impact_cue` is the producer: the selector on
`MonsterAiState::flag_bd84`, the grunt request or the routed `0x10C`, a
modelled busy window of `dur` vsyncs for the router's drive gate, and the
`0x800788B8` table off the user's SCUS. Both hosts play it. The native window
demuxes `XA27` / `XA30` into a `legaia_engine_audio::XaClipBank` at boot
(`read_battle_xa_clip_bank`) and `AudioDirector::play_xa_clip` mixes the
requested `(slot, channel)` PCM, cut at the retail read span, through the same
XA path as the arts shouts. The browser page's `web-play` `play_xa` demuxes
the raw sectors the page slices out of the visitor's own disc bytes into the
same banks and plays them through `WebAudioOut::play_xa_shout`. The monster
leg's `0x2A8` resolves to a `bse.dat` row keyed through the struck monster's
`monster.snd` slot (7 / 8), which both hosts stage per battle. A Seru cast's
own voice also sounds on both hosts ([the cast voice in the engine](voice-clips.md#the-cast-voice-in-the-engine));
what both decline is the cast-audio dispatcher's separate cue band, which no
measured retail cast raises
([`host-drift.md`](../../tooling/host-drift.md#the-cast-voice-leg)).

`FUN_8004DA00`, the resident per-frame selector `battle_voice` ports, hands
its clip to `FUN_8003EAE4`, which seeks the drive to the clip file (`CdlSeekL`,
`li a0,0x15` at `0x8003EB68`) and raises `gp+0x908` / `gp+0x910` / `gp+0x890`.
Those three cells do not drive playback. The CD-callback sequencer is
`FUN_8003D764`
([`functions/script-vms.md`](../../reference/functions/script-vms.md)); it
dispatches solely on the state ring `gp+0x928`, and the only writer of `gp+0x928`
is `FUN_8003D53C` (`0x8003D6F4`, `0x8003D724`), which also registers the
callback. `FUN_8003EAE4` never writes `gp+0x928` - it only *reads* it, as an
entry gate that makes the whole routine a no-op while a clip is already armed
(`0x8003EAE4 lw v0,0x928(gp)` / `0x8003EAF8 bne v0,zero,<epilogue>`). Of its own
three cells, `gp+0x908` is read widely as a "streamed clip busy" level (the
grunt gate above is one reader), while `gp+0x910` and `gp+0x890` have **no
reader anywhere** in SCUS or the 1233 PROT entries - every access to them on the
disc is a store. So `FUN_8003EAE4` alone is a seek plus bookkeeping; without a
`FUN_8003D53C` arm nothing streams. The engine models the busy level and has no
drive to seek.
