# World map: chapter-1 hub and Uru Mais

Part of [the world map subsystem](../world-map.md): every scene reachable from the chapter-1 Drake
overworld with its doors and gates, and the five Uru Mais and Drake Castle scenes whose exits are
in a second trigger table.

<a id="chapter-1-drake-hub-sweep"></a>

## Drake hub

The Drake overworld is a hub: its `.MAP` walk-on triggers install one `OverworldPortal` per
entrance.
[`chapter1_hub_sweep_oracle.rs`](../../../crates/engine-shell/tests/chapter1_hub_sweep_oracle.rs)
drives five of the legs from disc bytes: it walks `town01 -> map01`, steps onto the leg's portal
tile and checks that the scene loads in `SceneMode::Field` with its MAN present.

| leg | map01 portal tile | entrance record | bundle | MAN partitions | onward `0x3F` |
|---|---|---|---|---|---|
| `cave01` | `(37,110)` | `P2[5]` | Scripted (PROT 38) | `[1,13,18]` | `map01` |
| `vell` | `(77,97)` | `P2[6]` | Scripted (PROT 45) | `[8,17,13]` | `map01` |
| `vozz` | `(107,91)` | `P2[8]` | Scripted (PROT 103) | `[4,24,20]` | `map01` |
| `suimon` | `(57,61)` | `P2[19]` | Scripted (PROT 77) | `[10,7,3]` | `map01` |
| `jou` | `(95,23)` | `P2[37]` | Scripted (PROT 630) | `[15,8,7]` | `map01`, `jouina` |

`dolk2` (the post-boss `dolk` variant; its MAN is the streaming carrier
extraction 70, partitions `[29,73,17]`) lists a single `0x3F`, back to
`map01`.

### Gates on the hub

Two flags carry the chapter-1 story order on this hub. All five swept entrance records are ungated
(empty `C1`/`C2`). On `map01` the only C1-gated entrance is `keikoku` (`C1=[0x193]`), and the only
op-`0x70` branch among the entrances is the `dolk` / `dolk2` switch on `0x142`.

`suimon` and `dolk2` are distinct MANs: `suimon` keeps its 2345-byte
`[10,7,3]` scripted bundle and `dolk2` resolves its own streaming carrier.
`Scene::load` converts CDNAME raw-TOC block ranges to the extraction frame
(`raw - 2`); a scene's `.MAP` is its block's first entry
([scene-v12-table.md](../../formats/scene-v12-table.md#the-embedded-man-at-0x1000-is-an-extended-footprint-over-read)).

<a id="chapter-1-hub-depth-vozz--jou---jouina"></a>

### `vozz`, `jou` and `jouina`

[`chapter1_hub_depth_oracle.rs`](../../../crates/engine-shell/tests/chapter1_hub_depth_oracle.rs)
drives one level deeper:

- **`vozz` unlocks the Ravine.** Its `0x3F` set is `{map01}` (exit `P2[10]`, gate-1 tiles
  `(60..62, 2)`). The only `0x193` SET on the disc is `vozz` `P1[7]` (`51 93` at MAN offset
  `0xDA6`, guarded by an op-`0x72` test on `0x2AC` with a companion `52 AC` SET), alongside three
  tests and one `P1[12]` clear. `P2` gates: seven records share `C1=[0x7]`; `P2[11..=13]` are
  self-latching one-shots (`0x2B2` / `0x2B3` / `0x2B4`); `P2[18]` is `C1=[0x2AC]` `C2=[0x2B3]`.
- **`jou`'s castle door depends on the chapter.** The `jouina` warp is `P2[5]` (`0x3F` index 655,
  gate-1 tiles `(93..95, 97)`) behind `C2=[0x44D]`. The opener chain is `P2[2]` (C1=[0x3E7], sets
  `0x3E7`) -> `P2[3]` (C1=[0x44C], C2=[0x44B], sets `0x44C`) -> `P2[4]` (C1=[0x44D], C2=[0x44B],
  sets `0x44D`, its only setter on the disc). `0x44B`'s setters are `izumi` `P1[15]` / `noaru`
  `P2[31]` (the Noa beat). In-engine a fresh walk-on installs nothing; with `0x44D` set the same
  walk-on spawns `P2[5]`.
- **`jouina`** lists `{jou, jouinb}`, both ungated; `P2[0..=19]` all carry the
  `C1=[0xF]` busy-latch pattern.
- **`jou`'s door cutscene drives the player.** `P2[5]` uses the player channel
  (`A2 F8 06` ExecMove + `C3 F8 ...` HaltAcquire). The timeline stepper models it
  (ExecMove starts a countdown for the move, HaltAcquire waits for it and then steps
  past by its encoded width; [cutscene.md](../cutscene.md)), so the record reaches its
  trailing `0x3F`.

<a id="chapter-1-hub-breadth-cave01--vell--suimon--the-drake-castle-chain"></a>

### `cave01`, `vell`, `suimon` and Drake Castle

[`chapter1_hub_breadth_oracle.rs`](../../../crates/engine-shell/tests/chapter1_hub_breadth_oracle.rs)
drives the remaining legs:

- **`cave01`** is a passage with two mouths and one destination (`map01`). It has two
  exit records (`P2[0]` gate-0 trigger `(8, 89)`, `P2[1]` gate-1 band `(93..94, 96)`).
  Nine of 18 `P2` records are gated. Six are one-shots that set their own flag. The
  other three run in order: `P2[13]` (C1 `0x15E` / C2 `0x15D`) -> `P2[14]` (C1 `0x169` /
  C2 `0x15E`) -> `P2[15]` (C1 `[0x13, 0x142]` / C2 `0x169`; it stops replaying once
  `0x142`, the flag set after the Caruban fight, is set). Ungated `P2[16]` sets `0x15D`, the flag that starts the sequence.
- **`vell`** has a single exit, `P2[10]` (band `(88..92, 7)`). `P2[11]` is a one-shot
  gated on its own flag, C1=[`0x2AF`]. `P2[7]` has `C1=[0x63A, 0x7]`, byte-identical to
  `vozz` `P2[7]`'s gate; `0x63A` is written only late in the game, so the gate passes
  for the whole first visit
  ([settled](../../reference/re-settled-threads.md#flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer)).
  `vell` also has a gate-4 trigger family (record 53, five scattered tiles).
- **`suimon`** has three ungated `0x3F` exits to `map01` ([it joins the kingdom's two
  halves](walking.md#the-overworld-is-not-one-walk-component)).
- **Drake Castle** is a chain of scenes: `jou -> jouina -> jouinb -> jouinc -> jouind`.
  `jouinb` (`[19,7,13]`) is ungated: `P2[9]` leads back to `jouina`, `P2[10]` on to
  `jouinc` (`[43,18,60]`, lists `{jouinb, jouind}`). The oracle test goes through
  `jou -> jouina -> jouinb -> jouinc` in one session. The `P2` records of `jouinc` and
  `jouind` choreograph the doors and are not story gates. They use a `0x00F` busy flag
  and a per-visit `0x4BE..0x4C2` band
  ([`script-vm/flag-writers.md`](../script-vm/flag-writers.md#door-choreography-record-families-the-0x00f-busy-mutex--the-jouind-per-visit-band)).

<a id="uru-mais-and-jouine-exits-carried-by-the-pch-sidecar"></a>

## Exits in the `.PCH` sidecar

Five scenes keep exits in a **second** trigger table. A decoder that reads only the `.MAP`
sees `uru`, `urudre1`, `urudre3` and `jouine` as one-way, and finds only one of the two exit
tiles of `urudre2`. `uru`, `urudre1`, `urudre2`, `urudre3` and `jouine` each carry a
walk-on exit band in the scene's [`.PCH` sidecar](../../formats/scene-v12-table.md), a one-sector
file with the same four-kind header shape. The `.PCH` is the next PROT entry after the `.MAP`, and
the loader stages it at `+0x12000` inside the `0x28`-sector window it reads from the `.MAP`'s LBA.
The per-tile lookup searches it whenever the map's own table misses
([`field-map.md`](../../formats/field-map.md#trigger-block-0x10000)).

| scene | exit record | gate-1 band (tile) | carrier | tail op (MAN offset) | destination |
|---|---|---|---|---|---|
| `uru` | `P2[42]` | `(36..39, 5)` | `.PCH` | `0x3F` `0x0D4B7` | `MAP03` at `(0x24,0x46)` |
| `uru` | `P2[37]` | `(37..39, 44)` | `.PCH` | `4C E2 07` `0x0CB11` | `uru2` via FMV 7 |
| `urudre1` | `P2[2]` | `(35..37, 22..24)` | `.PCH` | `0x3F` `0x01804` | `uru` at `(0x40,0x40)` |
| `urudre2` | `P2[9]` | `(26,14)` + `(24,13)` | `.MAP` + `.PCH` | `0x3F` `0x01D78` | `map01` at `(0x26,0x51)` |
| `urudre3` | `P2[0]` | `(51,90)` | `.PCH` | `0x3F` `0x02461` | `uru` at `(0x40,0x40)` |
| `jouine` | `P2[16]` | `(17, 17..19)` | `.PCH` | `4C E2 08` `0x03E90` | `town0e` via FMV 8 |

### `uru` and the dream scenes

`uru` is the hub and has five records that leave the scene: the `MAP03` exit, the story-gated
FMV record (`C2=[0x36F]`), and three dream entrances: `P2[29]` `(110..112, 35)` to
`urudre1`, `P2[33]` `(10..12, 98)` to `urudre2`, `P2[31]` `(80..82, 99)` to `urudre3`.
All five bands are in the `.PCH` only; `uru`'s exit band is `.PCH` records 23..26,
`jouine`'s is records 3..5.

No dream band can be walked to from the hub. Each is in a wing the hub reaches only through a door
object, `P0[16]` (west), `P0[18]` (east) or `P0[20]` (south), bound by gate-0 kind-1 records at
`(30, 49..50)`, `(45..46, 49..50)` and `(37..39, 63)`. Touching one fades white and moves the
player into its wing (`A3 F8`: `(30, 90)`, `(82, 4)`, `(119, 91)`).

The doorways are walls until flag `0x3FC` is set. With the flag set, the entry script
(`P1[0]` `+0x63..+0x81`) rewrites `(29..30, 48..50)`, `(46, 48..49)`, `(47, 50)` and
`(37..39, 64)` with op `0x4C` nibble 7. The spoken scene `P2[38]` (walk-on
`(37..39, 52..53)`, `C1=[0x3FC]`, `C2=[0x379, 0x4FF]`) runs the same five writes live
(`+0x54E..+0x567`) and sets `0x3FC` at `+0x8B7`. `0x379` is set by Dr. Usha's talk
(`doman` `P1[15]` `+0x1A43`) and `0x4FF` by Mrs. Usha's quiz (`P1[3]` `+0x8F2`, rows 2,
1, 3, 1). The `urudre*` retail states were made by playing this chain on the pad.

### Exit record format

The four `0x3F` records end the same way: `B1 F8 13` (set the player's control flag),
`34 05 FF FF FF 41 00` (white fade), the `0x3F` op, then the `26 FF FF` / `21` /
`26 FE FF` pair that parks the script. `uru` `P2[42]` is 41 bytes: that ending plus a
leading `0x379` flag test and a `0x6E6` set.

`jouine` has no `0x3F`. Its `P2[16]` is a 6809-byte cutscene record (the evolved-Cort boss fight)
whose tail fades, stops the BGM and fires the FMV-trigger op `4C E2 08`. `fmv_id 8` plays
`MOV/MV6.STR` and returns to `town0e` with door word `0x2E5`
([`str-fmv-table.md`](../../formats/str-fmv-table.md#authoritative-runtime-mapping)); port
`engine-system::movie::cutscene::fmv_post_play_handoff`.

When decoding these records, walk each one on its own and re-synchronise after text: every exit
here is a `P2` record, and three are `0x124C`, `0x1A8F` and `0x2034` bytes into their bodies, past
kilobytes of `0x1F` text. The `.PCH` rows sort after the `.MAP`'s (deduplicated gate-1 tile
counts: 118 for `uru`, 186 for `urudre2`, 55 for `jouine`; `uru`'s `MAP03` band is at positions
63..66 and its FMV band at 73..75). The records run long: `urudre1` `P2[2]` spends 240 + 60 + 60
frames in explicit `WaitFrames` before its `0x3F`.

### Verification

**On retail (`uru`).** Walking four tiles north from the arrival tile `(38, 6)` under PCSX-Redux
fires the door: `FUN_8003BDE0(36, 5, 42, 1)` spawns the record and `FUN_8001FD44("MAP03")` is
called with `ra = 0x801DEB1C`, the instruction after the `jal` in the field VM's `0x3F` arm
(`0x801DEB14`; see `ghidra/scripts/funcs/overlay_0897_801de840.txt`). `(36, 5, 42, 1)` exists only
in the `.PCH`, which also confirms that the lookup continues into the sidecar. Probe:
`scripts/pcsx-redux/autorun_uru_exit_probe.lua`, scenario `uru_field_run`. `jouine`'s exit is
established from the bytes plus the FMV hand-off; its catalogued state is already inside `P2[16]`.

**In the engine.** All five leave headlessly to the destinations above (`uru` -> `map03`,
`urudre1` / `urudre3` -> `uru`, `urudre2` -> `map01`, `jouine` -> FMV 8 -> `town0e`), measured by
`chapter1_frontier_ladder`. They depend on three behaviours:

- The destination case fold in `clean_scene_name`.
- Authored `0x4A` waits are not counted against the timeline's anti-hang cap.
- The field VM's op `0x45` sub-`0xC0` arm is a four-byte fall-through whose `s16` is the camera
  apply trigger and not a jump target
  ([`script-vm/opcodes-actor-ctrl.md`](../script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths)).
  The King Nebular dream carries `45 C0 00 00` about `0x670` bytes before its `0x3F` tail.
