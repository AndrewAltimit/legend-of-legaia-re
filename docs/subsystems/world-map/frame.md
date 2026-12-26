# World map: frame order and overlay

Part of [the world map subsystem](../world-map.md): the order of calls in an overworld frame, how
the map display is entered, and which overlay holds the code.

<a id="how-a-world-map-frame-runs"></a>

## Frame order

The overworld runs the field's per-frame chain. The mode-3 frame handler calls the SCUS render
tick `FUN_80016444`, which walks the actor lists (tick, then render) and calls the terrain sweep.
The player's node runs `FUN_801D1344`, the same master handler a town runs.

```mermaid
flowchart TD
    M["Mode 3 frame handler<br/>FUN_80025EEC"] --> RT["Render tick<br/>FUN_80016444"]
    RT --> TK["Tick passes<br/>FUN_8002519C over 5 actor lists"]
    TK --> PL["Player node<br/>FUN_801D1344"]
    PL --> G["FUN_801D8258<br/>arm horizon gate"]
    PL --> HUD["FUN_801D0D38<br/>party HUD"]
    PL --> WT["FUN_801D0B90<br/>walk tick: regen, Incense"]
    PL --> LOC["FUN_801D01B0<br/>locomotion + FUN_801CFE4C"]
    TK --> EN["Entity nodes<br/>FUN_801DA51C encounter SM"]
    TK --> SC["Scripted actors<br/>FUN_8003BC08, FUN_80021DF4"]
    TK --> TV["FUN_801E76D4<br/>returns unless top view"]
    RT --> RN["Render passes<br/>FUN_8001D140 to FUN_8001ADA4"]
    RT --> SW["FUN_8001D058 to FUN_80026CE4<br/>to FUN_801F69D8"]
    SW --> SKY["FUN_801F73E4<br/>sky band"]
    SW --> DEC["Decoration cells<br/>via FUN_80043390"]
    SW --> GND["FUN_801F89B8<br/>ground quads"]
    RT --> HZ["FUN_801D7EA0 horizon<br/>when submode is 2"]
```

`FUN_801D1344`'s calls, in address order: `jal 0x801D8258` at `0x801D1470`,
`jal 0x801D0D38` at `0x801D1660`, `jal 0x801D0B90` at `0x801D16EC`,
`jal 0x801D01B0` at `0x801D16F4`.

### Entering the map display

The top-down map with place labels is a separate game mode. Pressing L1 on the walk frame fades
the screen and then switches to it:

```mermaid
stateDiagram-v2
    Walk: Walk frame, mode 3
    Fade: Fade-up ramp
    Init: Mode 12 MAPDSIP INIT
    Map: Mode 13 map display
    Walk --> Fade: L1 edge, SFX 0x20, ramp = 1
    Fade --> Fade: ramp advances, grey quad drawn
    Fade --> Init: ramp reaches 0x100
    Init --> Map: PROT 0981 swapped into slot A
    Map --> Walk: exit restores the 0897 head
```

- **Start.** In the locomotion controller `FUN_801D01B0` (`0x801D01F8..0x801D0238`):
  when the per-scene byte `_DAT_8007B6A8` is set (the three kingdom maps) and the
  newly-pressed word has `_DAT_8007B874 & 0x4` (packed L1), it cues SFX `0x20`
  (`FUN_80035B50`) and stores `1` to the ramp `_DAT_8007BAF4`. Only L1 starts it; no
  other shoulder button does anything on the walk frame.
- **Cases where L1 does nothing.** The controller's first test
  (`0x801D01E4..0x801D01F0`) jumps past this code while the player's engaged bit
  `player+0x10 & 0x80000` is set (a running script record, a committed fight, a door
  crossing). `FUN_801D1344` does not call the controller at all under the scene load's
  post-warp hold `_DAT_8007B6B4` (`0x801D16C8..0x801D16E4`). An L1 edge then plays no
  cue and starts no ramp. The code reads no debug flag.
- **Ramp.** While the ramp is non-zero `FUN_801D1344` suppresses locomotion
  (`player+0x10 |= 0x80000`) and ticks `FUN_800196A4` instead. That routine adds
  `DAT_1F800393 << 5` per frame and draws a full-screen grey quad
  (`FUN_80024EE4(1, 2, grey * 0x010101)`, grey clamped to `0xFF`). On reaching `0x100` it leaves
  the ramp at `0xFF` and stores game mode `_DAT_8007B83C = 0xC`.
- **Swap.** Mode 12 loads PROT 0981 over the field overlay's head and its
  init sets mode `0x0D`; see
  [per-frame dispatch](render-dispatch.md#per-frame-dispatch-scus-resident).

### Port of the entry

`WorldMapController` models the start and the ramp (`WorldMapEntryFade`, port of
`FUN_800196A4`) and raises `map_display_requested` when the ramp completes;
`World::tick_world_map` then opens
[the map display](map-display.md#the-map-display---prot-0981). The ramp's quad reaches
both hosts as a `FUN_80024EE4` push (`World::map_display_fade_push_args`). As in retail,
the ramp adds a whole game frame's step on the frame's first vsync and then waits for
the next frame. The smooth map display (`WorldToggles::smooth_map_display`) adds one
vsync's share on each vsync instead.

- The engaged-bit test is `World::world_map_player_engaged`.
- While the ramp is live `World::step_world_map_locomotion` stops the player, as the head of
  `FUN_801D1344` does (`0x801D1368..0x801D1388`), so a held d-pad cannot walk the party into a
  door or an encounter tile in the eight frames before the display opens.
- L1 starts the ramp in walk view even when the top-view camera's `debug_enabled` is
  set. The port's
  [developer panel chords](panel-actors.md#the-chords-that-install-an-actor) also bind
  L1, to the FadeFlash actor, and take the press from the map display while they are on.
  The chords are an explicit opt-in.

The overworld is a field-run scene, so the pause menu opens there through the field path too. The
Save row is legal only on the three kingdom scenes
([`save-screen.md`](../save-screen.md#where-the-save-rows-pad-route-is)).

<a id="overlay-structure"></a>

## Overlays

Two overlay images run the overworld, one for the walk view and one for the map display. Both are
paged into `0x801C0000..0x801EFFFF`:

| Variant | First prologue | What it is |
|---|---|---|
| Normal walk (`overlay_world_map`) | `0x801CFC40` | The field overlay in a kingdom scene (mode `0x03`) |
| Top view (`overlay_world_map_top`) | `0x801CE850` | The map display (mode `0x0D`), PROT 0981 in slot A |

The walk view has no overlay of its own. The world map is a *mode* of the field overlay PROT 0897,
and the `overlay_world_map_*` capture dumps are byte-identical to `overlay_field_0897.bin` (base
`0x801CE818`) at the same VAs. Both variants share the field VM (`FUN_801DE840`), the move-VM
extension (`FUN_801D362C`) and all rendering helpers. Resolve addresses against the extracted
image and not a capture dump; see
[`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md) for the two mis-based dump
clusters.

The image extends past `0x801F0000`: PROT 0897 runs to `0x801F3817`, and the PROT 0901 prim-mode
dispatch table at `0x801F8968` with its eight emit leaves is at `0x801F7644..0x801F8690`. Capture
with the wide window `0x801C0000..0x801F9000` (228 KB), the default of
`scripts/ghidra-analysis/extract-mednafen-overlay.py`; a 192 KB window clips both.

<a id="the-top-view-image-on-the-disc-is-prot-0981"></a>

### Map display module (PROT 0981)

The top-view variant is the **map display** module, a PROT entry of its own: **extraction 0981**,
a `0x1000`-byte slot-A image at `0x801CE818` (`crates/asset/data/static-overlays.toml`). Its
`monster_test` label is inherited from CDNAME, where the block opens at extraction 0978 and names
run forward ([`cdname.md`](../../formats/cdname.md#numbering-space)).

Its operands identify it as world-map code: the location table pointer `DAT_80073EE0`, the kingdom
filter `uRam8007b970`, the camera translation pair `_DAT_80089118` / `_DAT_80089120` and the
eye-space `TR` trio `0x800840B8`. The bytes at `0x801CE9C4` (the place-label arm) occur in no
other PROT entry.

The image holds **one framed function and three frameless leaves**:

| Entry | Bytes | What it is |
|---|---|---|
| `0x801CE850` | 3164 | The display tick, and the prologue the table above names. It dispatches on six modes: `sltiu a0, 6` against the mode word `0x801CF76C`, table at `0x801CE838`. All six cases are `jr $v0` targets inside this one body, so `0x801CE9C4` is a case and not a function head. |
| `0x801CF4AC` | 316 | Enter / reset. Zeroes the mode word, sets the record cursor `0x801CF77C` and its neighbour to `-1`, and snapshots the live world-map state - the `0x800840B8` quad, the scroll trio `0x8007B790`, the camera pair `0x80089118`, the projection word `0x8007B6F4` and four scratchpad bytes - into the image's own zeroed block at `0x801CF70C..0x801CF790`. Sets the game-mode word `0x8007B83C = 0x0D`. |
| `0x801CF5E8` | 144 | The location-record stepper. Walks the `DAT_80073EE0` table (count byte at `[0]`, `0x20` stride) backward (`a0 != 0`, wrapping from below zero to the last record) or forward (running off the end sets it to `-1`) until a record's `region` matches `uRam8007b970`, and stores the index back. |
| `0x801CF678` | 112 | The camera clamp: bounds `_DAT_80089118` to `[-0x3380, -0xD00]` and `_DAT_80089120` to `[-0x3580, -0xC00]`. |

All four are ported in `legaia_engine_field::map_display`; [the map
display](map-display.md#the-map-display---prot-0981) describes what they do.

PROT 0981 and the head of PROT 0897 are never in memory together, because both load into
slot A. The mode-12 handler swaps 0981 in over 0897's first `0x4000` bytes and restores
them on exit
([per-frame dispatch](render-dispatch.md#per-frame-dispatch-scus-resident)).
