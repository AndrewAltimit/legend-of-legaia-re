# Cast-sequence oracle: traces and diagnostic files

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): why a traced recording does not score, the engine's diagnostic CSVs and the capture-class roll.

<a id="a-traced-recording-is-not-a-scoring-recording"></a>

## Traced recordings

A breakpoint-core flag stops the
emulator on every hit of their breakpoints, and that moves retail's own frames: a Mule
(`0x9B`) recording with `--retail-parts --fx-spawns` enters arm 15 five vsyncs later than a
plain one and draws none of its words.
Read a traced recording's CSVs; score against a recording made without breakpoints.

The engine recorder also writes `rates.csv` (no header), per tick and per retail seat the
animation rate `+0x21D` and the node cursor `+0x68`, the engine half of the probe's file,
and a `guard` column in `meta.csv`, the party seats in the Spirit stance. A reaction's pace
reads off the first: on Water Crystals both sides walk Vahn's knockdown through the same
cursors (`0, 8, .. 32, 44, 54, 62, 68, 72, 74`), the engine one step-`4` pass ahead, which
is the pairing rule's offset.

`LEGAIA_DIAG_CAST_PARTS=1` beside the engine recorder (`--engine-env`) adds
`parts.csv`: every live part of the cast's scene graph each tick - record
`model_sel`, halted, colour word `+0x74`, level `+0x78`, `+0x9E`, the packed
colours `+0xA0` / `+0xA4`, the radius and height channels `+0xB4..+0xBA`, the
position, then the draw kind `+0x56`, scale `+0x72`, `+0x52`, the count
`+0x9C`, the UV words `+0xA8` / `+0xAC`, tpage `+0xB0`, CLUT `+0xB2`, the
default-arm mesh's vertex count, the spawn record's address, the flag word
`+0x10`, the angle trio `+0x24..+0x28`, `+0x7A`, a mode-3 cycler's H / S / V adds
`+0x90..+0x94`, its gate `+0x9C`, the in-plane scales `+0xBC` / `+0xBE`, the draw-kind-4 phase `+0xC8` and rate `+0xCA`, and the sprite
arm's `V` words `+0xAA` / `+0xAE` - the engine half of a
part-by-part comparison. It writes `fxpool.csv` beside it, the effect pool's live
children (tick, slot, frame count, cursor, position, anim id), and
`creature_tint.csv`, the summon creature's colour word `+0x04`, render flag
`+0x21C`, the tint pass's `+0x74` / `+0x78`, whether the draw takes that cue,
and its view depth: the engine half of a RAM image's node words. It is how Neo
Star Slash's arm-6 excess was traced to one cylinder's back faces
([renderer](../../subsystems/renderer/culling.md#the-field-pass-culls-back-faces)).

`LEGAIA_DIAG_CAST_BODIES=1` (also through `--engine-env`) adds `bodies.csv`, a row a
body a tick with no header: tick, actor slot, monster flag, drawn flag, triangles (a
monster's mesh, the objects a party seat draws), the raw position trio, the render
radius and HP. With `cam.csv`'s pose it is what a frame-cost term can read of a shot
([the step agreement table](strict-score.md#the-step-agreement-table)).

`LEGAIA_DIAG_HUD=1` (also through `--engine-env`) adds `hud.csv`, a row a tick: the
action state, whether the roster panels are up, the readout bar's seat (`-1` none), the
multi readout's rows, and the glyphs of the move name, the acting and target plaques, the
message bar and the banner (`-1` none): the surfaces the battle template's tick links, which
the leaves price ([the HUD a frame shows](../../subsystems/battle-stage-camera/frame-cost-hud.md#the-hud-a-frame-shows)).

`LEGAIA_DIAG_CAST_HIDE=<va>,..` (also through `--engine-env`) leaves the cast
scene's parts seated from those record addresses out of the draw lists while
their programs run on: a film whose frame shows something no retail frame
holds is re-recorded with candidate records hidden until the shape goes, or
stays. Aluru's arm-11 dark triangle stayed with every arm-11 record hidden,
which put it on the creature rather than the cast. The record addresses come
off `parts.csv` and read with `asset move-disasm slot-b`
([move VM](../../subsystems/move-vm.md#reading-a-program-asset-move-disasm)).
Retail `parts.csv` recordings older than the probe's `s16` position columns
hold `s32(+0x14)`, `s32(+0x18)`, `s32(+0x1C)` under `x`, `y`, `z`: their `y`
is `+0x18`.
The probe walks the lists the frame driver walks (`FUN_80016444`: slots `0` to `5` of
`0x8007C34C` and `0x8007C36C`). Slots `6` and `7` are not list headers: in a battle slot `6`
holds a part node, and older recordings that walked it list that node's chain a second
time, its freed nodes included (`battle_doman_freed_water_crystals_mid_cast`'s
`0x80083794`, `0x800821A4` and `0x80081D6C`, dead and marked from arm 2 to the cast's end,
are no longer on any walked list).

Set against a retail recording made with `--retail-parts`, the file reads a mechanism
off directly: Spoon's fans stood at scale `0x400` beside retail's `0x666`, Barra's cone
at `z = 0` beside `456`, the Rogue's ray emitter on the floor beside retail's
`(28, -388, 1007)`, the caster's display trio. The position columns are the halfwords
`+0x14 / +0x16 / +0x18` on both sides. Each retail part appears once per list walk of its vsync, so
compare by value, not by count. The same goes for `cam.csv` against the pairs of
`report.json` (`shown_vsync`, `engine_tick`): a constant difference through an arm names
a store or a drift, one that grows names a rate.

`LEGAIA_DIAG_CAST_VRAM_AT=<tick>[,<tick>..]` writes the battle VRAM at those ticks as
`engine/vram_<tick>.bin`, to hold against a retail recording's
`LEGAIA_RAM_AT` state through `sstate_vram.py`. A byte comparison of the side-band pages
and CLUT rows is how a palette or texture reading is settled before a frame's colours are
argued over: Iota's cycler rows match the kernel entry for entry.

`LEGAIA_DIAG_CAST_WASH=1` writes `engine/wash.csv`, one row a tick: whether the module's
colour wash drew, its block (`ctx[+0x27A..+0x286]`, the scroll `+0x32A` and its rate
`+0x32C`), then the stage's stored ambient and the backdrop pair's cue weight. A
`LEGAIA_RAM_AT` image reads the same bytes off `ctx`, `0x8007B7B0` and the records' `+0x78`,
so a wash that scrolls or dims off retail's is a store to name, not a picture to read. The
wash's screen row `0` against the page it samples says which side moves: Genocidal
Cannon's starfield stood on retail's `v` base and left it only through the page's own
scroller.

The same pair settles how a recorded pixel was built.
[`ot_layers.py`](../../../scripts/pcsx-redux/ot_layers.py) walks the ordering table the
recording's frame handed the GPU, out of `ram_<vsync>.bin`, and prints every polygon
covering a pixel in draw order (its colour there, its blend mode, the texel it samples
from the state's VRAM) beside the pixel the VRAM holds. An untextured prim's blend mode
is the one the GPU's texpage register carries to it, from the last `E1` or textured
polygon ([renderer](../../subsystems/renderer-port/psx-rendering.md#the-gpu-carries-its-draw-mode)), and
the line names which set it. `LEGAIA_RAM_AT` counts vsyncs
past the cast's begin. Viguro's arm-12 green floor was read this way
([cast module](../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)).

## A capture-class roll against retail's

A `--wrapper-trace` recording reads a cast's damage off its inputs rather than off the HP columns. V-Windhash from `battle_kor_ghost_knight_v_windhash_mid_cast` enters `FUN_801DD4B0` with power `0x7B`, the Ghost Knight's INT `+0x168 = 302` and Vahn guarding (`+0x1DE = 4`), leaves the roll at `750` against `500` and the finisher at `625`, so `125` lands. The engine on the same draws reads the same three pairs. A film whose child command was seeded before the seat pin (`LEGAIA_BATTLE_SEATS`) seats the fight in the formation's order, so the cast came from the other monster (INT `140`) and landed `63`: re-seed (`--reseed`) a recording copied from an older run before reading its numbers.
