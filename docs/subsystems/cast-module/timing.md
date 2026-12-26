# Cast modules: speed controls and measured arm timing

Part of [cast modules](../cast-module.md): the port's cast speed controls and the arm timing measured against retail.

## Cast speed controls

During a module cast, `Cross` doubles its speed and `Triangle` skips it, first to just ahead of its hit and then, once the result has been shown, on to the next turn. This is a port enhancement with no retail counterpart
(`OptionsState::cast_speed_controls`, default on, off under `pin_retail`).

### Effect on the simulation

The controls change only what is drawn, and the battle's outcome is the same as for a cast watched in full. A doubled display step runs two sim ticks. A skip runs ticks undrawn, under a dip to black, as many a frame as the host's clock allows. No tick is left out, so the `rand()` order, damage, MP, spell experience, statuses and falls do not change. The controller (`engine-battle-loop::cast_pace::CastPace`) is session
state that reads the world (`World::cast_pace_view`) and never writes to it.
The hint line at the foot of the picture gives way to the battle's message bar, which stands on the same rows.
A pad recording is keyed on sim ticks, so it replays to the same state at any
pace. Waits the drive model paces (`battle_cd_drive`) count ticks too, so a
skip cannot hang on a clip.

### Where a skip lands

The landing is an arm of the module phase `ctx+0x279` and the vsyncs run in it (`engine-cast::cast_skip_point`), about 72 vsyncs ahead of
the hit arm's damage store. The arms that lead into a hit count their own word
down, so the point does not depend on the caster or on the length of the walk-in.

| Case | Landing |
|---|---|
| One hit, a heal, a status | ahead of it |
| Several hits | ahead of the last, or of the first of a closing flurry |
| Jedo (PROT 0931) | ahead of the body's shatter, which leads the HP store |
| A seat falls during the skip | at once, on the blow; a capture-class module, which goes on striking, then lands as usual |
| The point never comes | after `SKIP_MAX_TICKS` undrawn ticks |

### After the landing

The hit, its numerals and a fall play at their own speed, until the last of them has been shown for a fixed time. Then the rest of the cast
goes undrawn behind a second dip, and the picture comes back on the turn after
it, or earlier for anything new to see.

| Last thing to come up | Ticks shown after it |
|---|---|
| A hit, a heal, a verdict with no number | 80 |
| A fall | 95 |
| A line of text (a magic level, "No effect.", a status) | 95, then its timer runs at six ticks a step |
| A hit whose total the module keeps back (Blazing Slash) | 40, then 80 from where the total comes up |
| Aluru's victim (PROT 0916), which its beam covers | 40 after the blow, then 80 from where the body drops into view |

A summon stores its HP at the cast's fold, behind the numerals, so the wait
starts there; a capture-class module stores each hit as it lands. Jedo's
bodies burst 256 vsyncs ahead of the HP store with only shards and white
between, so the burst counts as the result. A second `Triangle` once the
result is up ends the reading at once; pressed ahead of the hit it does
nothing, so a double tap cannot pass the hit over. A party wipe takes the cast
off the controls as the fight's end sequence starts, so its defeat line is
shown in full.

### Casts covered

The controls cover the player ids `0x81..=0xA0` and the capture-class
specials. A special whose hit follows its opening within about two seconds
takes the doubling only. Fatal Decision (`0x5F`) and Death Game (`0x76`) read
the pad and take neither. A monster's magic-band cast, which pages no module,
is short and is left alone. Retail reads no button in the covered states, but
the closing states `0x50` / `0x51` cut the message that is up on any press or
on a button held for 32 vsyncs. A press the controls take is therefore hidden
from the world until the button is let go (`CastPace::swallowed`), and any other press there reaches the fight.

### Sound

Undrawn ticks start no effect and no voice line
(`AudioDirector::begin_undrawn`); releases, bank residency and the duck ramp
run on, and the score's sequencer is clocked by the mix and keeps its tempo. A
doubled cast's line plays at its own speed and fades once the cast is over.

### Tests

`crates/web-play/tests/cast_pace_page.rs` runs every covered cast watched,
doubled, skipped and skipped with every further press it would take, off one seed, on victims that survive and victims that fall, and compares the fight, the camera, the
battle VRAM and the audio levels on one tick past its end;
`crates/engine-shell/tests/cast_pace_native.rs` is the native window's half.
`LEGAIA_DIAG_CAST_PACE=1` gives a `--screenshot` run the controls, for filming
them off a `--pad-script`.

## Measured arm timing

<a id="frame-gating-measured"></a>
<a id="measured-arm-timing"></a>

How long each arm holds is measured on live casts. The unit is **module ticks**
(one per entry into the body), not VSyncs: the battle SM does not advance once
per VSync, so a VSync dwell carries host timing. All figures here are
`capture`, N = 1 driven cast per row unless stated.

### Method

`scripts/pcsx-redux/autorun_w3a_cast_oracle.lua` resumes a pre-cast battle
state and rewrites the acting party seat's queued action:
`actor[+0x1DE] = 2` (Magic), `+0x1DF = <action id>`, `+0x1DD = <target seat>`.
Retail then pages the module through the loader-B tracker `0x8007BC4C` and
runs its own tick. Constraints on the rewrite:

- **At `ctx[7] == 0x0A`**, past the command-flow SM's (`ctx[+0x06]`) confirm
  arm `0x6E`, which parks forever on a Magic action the caster has not
  learned, and before state `0x0C` reads the category
  ([`battle-action.md`](../battle-action.md)).
- **Only into the acting seat** `ctx[+0x13]`; a monster commonly acts first.
- **Live and displayed HP together.** `+0x172` is the displayed HP the HUD
  ramps towards, and the `0x51` exit gate `FUN_801E7250` holds the action band
  while a party target's `+0x14C` differs from it.

The body's entry is found by arming five consecutive prologue VAs
(`0x801F69D8`, `E8`, `EC`, `F0`, `F4`): a tick trips every armed VA at or
after the real entry, so the lowest VA that fires is the entry.

Capture-class bodies need an enemy caster.
`scripts/pcsx-redux/autorun_capture_arm_gating.lua` converts the monster
seat's already-rolled action on a pre-turn state the same way. An exec
breakpoint on `FUN_801F2160` is one hit per module tick, and the phase byte
read there is the arm about to run. In every run that ticked, exactly one of
the twelve armed body VAs was entered once per dispatcher hit, and it agrees
with the [trampoline map](../cast-module.md#capture-class-trampolines) in all twelve cases. The
reducer `scripts/pcsx-redux/analyze_capture_arm_gating.py` sums per-tick
steps.

### Player-Seru walks

From `party_basic_attack_vs_gobu_gobu` (one party seat, one monster seat,
scripted-fight flag `ctx[+0x287] = 0`). An arm absent from a row was never
entered. Dwell counts passes, and a pass lasts one to four vsyncs: retail opens
each cast at frame step `1` or `2` and runs most later arms at `3` or `4`.

| PROT | Arm dwell, phase `0` upward |
|---|---|
| 0903 Gimard | 1, 1, 64, 1, 9, 8, 99, 1, 15, 8, 24, 16, 87, then `0xFF` |
| 0904 Theeder | 1, 1, 119, 1, 6, 14, 54, 47, 1, 31, 1, 20, 16, 15, 24, then `0xFF` |
| 0905 Vera | 1, 1, 32, 2, 10, 15, **jump to 8**, 45, 28, 38, then `0xFF` |
| 0907 Nighto | 1, 1, 1, 118, 1, 34, 29, 15, 53, 1, 51, 33, 1, 41, **jump to 15**, 18, then `0xFF` |
| 0908 Zenoir | 1, 1, 1, 118, 1, 32, 41, 56, 3, 1, 14, 14, 60, then `0xFF` |
| 0910 Swordie | 1, 1, 4, 8, 17, 46, 1, 65, 1, 25, 53, then `0xFF` |
| 0911 Orb | 1, 1, 4, 32, 25, 54, **jump to 9**, 76, 66, then `0xFF` |

These are retail **passes**. The engine runs a body once a vsync, so a ported
countdown advances by the speed scalar alone a tick and lasts four times as
many ticks (PROT 0910's arm 7 is `256` engine ticks, `65` passes). PROT 0911's
jump is the `sb s7,0x279` at `0x801F7780`.

PROT 0907 run again against a scripted boss (three party seats,
`ctx[+0x287] = 4`) holds arms `0`, `1`, `4`, `7`, `9`, `11`, `12` and `13` for
the same `1, 1, 1, 15, 1, 33, 1, 41` ticks and moves every other arm: `2` from
1 to 5, `3` from 118 to 65, `5` from 34 to 30, `6` from 29 to 22, `8` from 53
to 41, `10` from 51 to 39, `15` from 18 to 28. Arms that reproduce are the
module's own countdowns; arms that move wait on the scene (a travel distance
or a clip length).

### Capture-class walks

<a id="the-fourteen-measured"></a>
<a id="capture-class-walks"></a>

| PROT | Action | Body entered | Arms walked | Dwell, ticks per arm |
|---|---|---|---|---|
| 940 | `0xAC` | `0x801F7240` | `0..7` | 1, 30, 64, 16, 16, 48, 18, 27 |
| 940 | `0x50` | `0x801F78B8` | `0..3`, `0xFF` | 1, 3, 64, 19, 1 |
| 940 | `0xAE` | `0x801F78B8` | `0..3`, `0xFF` | 1, 4, 64, 16, 1 |
| 941 | `0x51` | `0x801F730C` | `0..3`, `0xFF` | 1, 21, 16, 32, 1 |
| 941 | `0xB9` | `0x801F6A04` | `0..4` | 1, 65, 32, 64, 25 |
| 943 | `0x40` | `0x801F6EF4` | `0..4` | 1, 9, 40, 8, 32 (Che Delilas' turn) |
| 943 | `0xB5` | `0x801F6A04` | `0..4` | 1, 65, 32, 64, 32 |
| 944 | `0x37` | `0x801F6A04` | `0..5` | 1, 33, 32, 32, 64, 82 |
| 944 | `0x53` | `0x801F7470` | `0..4` | 1, 9, 40, 8, 32 (Che Delilas' turn) |
| 950 | `0x5A` | `0x801F79F8` | `0..4` | 1, 13, 1, 32, 13 |
| 950 | `0xAB` | `0x801F6A24` | `0..6` of 14 | 1, 65, 21, 64, 8, 40, 15+ |
| 956 | `0x71` | `0x801F7298` | `0..3`, `0xFF` | 1, 33, 32, 32, 1 |
| 962 | `0xA2` | `0x801F7AE4` | `0..3` | 1, 21, 1, 1862+ |
| 962 | `0xA3` | `0x801F74A0` | `0..4` | 1, 21, 1, 42, 684+ |
| 962 | `0xA4` | `0x801F6D54` | `0..4`, `0xFF` | 1, 21, 1, 18, 42, 1 |

A `+` marks a floor: the arm was still running when the capture window closed.
Twelve rows come from `party_basic_attack_vs_gobu_gobu`; the two Curse rows
from `nivora_duel_pre_megaton_press` (Gala against Che Delilas, one seat
each).

- PROT 0941's `0x51` shows the countdown rule plainly: arm `2` seeds `0x100`
  and arm `3` seeds `0x200`, both drain `16` per tick, and the arms run `16`
  and `32` ticks.
- PROT 0943's `0xB5` draws `4` per tick (the bare step byte read `4`); PROT
  0940's `0x50` draws `8` on arm `2` (the byte doubled).
- `0xAB`, driven twice with capture windows of 300 and 600 seconds, returned
  the same `1, 65, 21, 64, 8, 40` for arms `0..5` and parked in arm `6` both
  times.
- PROT 0962's `0x801F89AC` holds a constant `1024` across all three of its
  bodies' walks, and PROT 0950's `0x801F86B0` goes negative (`0xFFFFFF80`)
  inside `0x5A`'s last arm, so neither word is the gate for those arms. PROT
  0962's `0xA2` and `0xA3` sit in their last listed arm for hundreds of ticks:
  an exit gate the fight does not satisfy.

**PROT 0959 (Megaton Press, `0x7A`)**, a real retail cast from the Nivora duel
re-queued in place: arms from phase `0` run 1, 3, 16, 32, 16, 22, 30, 22, 2,
56, 32, 24, 24, 8, 16, 29, the last still running when the window closed, so
`15` is a floor. `ctx[+0x6D8]` holds `20` at every one of the 333 tick
entries.

**PROT 0950 `0xAB` at arm 6.** The arm's tail is the ordinary countdown
expiry: `lw` the countdown `0x801F86B0`, subtract the step product, `bgtz`
back to the return, and on fall-through reseed it (`stepA << 5`) and bump
`ctx[+0x279]` through the shared tail at `0x801F7928`. The capture's last tick
leaves the countdown at `48` against a step of `32`, two ticks from advancing;
the run ends on an emulator-reported unmapped 8-bit read whose site the log does
not name. Arm **10**'s sweep over the actor pointer table (`0x801F76CC`) is not
the cause: it walks the party seats alone, up to the party count `ctx[+0]`
(`0x801F76B0..0x801F76C0`), and skips a fallen or petrified one, so a forced cast
on a one-monster fight leaves it nothing unmapped to read. Each arm's fall-through reseeds
a per-arm multiple of the step byte (`<< 8` at arm 0, `<< 6` at arms 1, 5 and
8..12, `<< 5` at arms 3 and 6, `* 24` at arm 7, `* 160` at arm 4), and
several arms subtract a multiple of the product, so one law predicts arm 6's
16 ticks and misses arm 1's 65 by a factor of two.

<a id="clip-index-overrun"></a>
<a id="the-two-curse-arms-fault-on-a-caster-with-too-few-spell-entries"></a>

**Clip-index overrun on a forced Curse.** Driving PROT 0943's `0x40` or 0944's
`0x53` from the Gobu Gobu fight pages the module (loader-B tracker `48` and
`49`) and enters the body once (`0x801F6EF4` ticks, arm `0` runs), then
produces 57 unmapped reads, all in SCUS: the anim commit `FUN_8004AD80`
(`pc 0x8004AF24`), the actor tick and the keyframe decoders (`FUN_80047430`,
`FUN_80048A08`, `FUN_800495C8`), dereferencing `0x626F4720` (first reported
read `0x626F4797`). Arm `0` stages clip `0x0B`, and the anim commit resolves a
staged clip by indexing the monster record's spell-entry offset array:
`lw v0, 0x4C(block + clip*4)` at `0x8004AF08..0x8004AF18`, then
`lbu 0x77(v0)`. Gobu Gobu's record has ten entries (`+0x4C..+0x74`), so index
`0x0B` reads word `+0x78`, the name text `" Gob"` = `0x626F4720`. The modules'
other ids (`0xB5`, `0x37`) stage clips inside the ten. The emulator's
`UnknownMemoryRead` hook (`LEGAIA_TRAP_UNMAPPED=1`) names the instruction;
under `-debugger` the read pauses with no PC.

Twenty-seven records carry twelve or more entries. Forced on Che Delilas'
turn (twelve entries), `0x40` enters `0x801F6EF4` and `0x53` enters
`0x801F7470`; each walks arms `0..4` in `1, 9, 40, 8, 32` ticks with zero
unmapped accesses, and the battle phase runs `0x51 -> 0x5A -> 0xFF`. Both
bodies seed the same countdown (`0x100`, `0x500`, `0x100`, `0x400` against a
step of 32).
