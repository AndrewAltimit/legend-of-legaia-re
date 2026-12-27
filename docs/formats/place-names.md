# Place names

A place name - "Rim Elm", "Sol Tower", "Ancient Wind Cave" - is shown in three
different places in the game, and each reads its own copy off the disc. Editing
one copy changes one display, so a rename that only rewrites the well-known `SCUS_942.54` table
leaves the world map and the entry banner still saying the old name.

Parsers: `legaia_game_tables::worldmap_menu` (site 1),
`legaia_scene_formats::place_names` (sites 2 and 3). Modding path:
`legaia_patcher::location_name` + `legaia-patcher --rename-location`, which
edits all three together. Disc pins in `crates/patcher/tests/place_names_real.rs`.

## Contents

- [The three carriers](#the-three-carriers)
- [World-map location table](#site-2---the-world-map-location-table)
  - [Record layout](#record-layout) · [The label pass](#drawing-the-labels)
- [Scene display name](#site-3---the-scene-display-name)
  - [Latch](#the-latch-is-the-save-screens-not-the-banners) · [How it was pinned](#how-it-was-pinned) · [What else reads it](#what-else-reads-it)
- [Editing notes](#editing-notes)
- [Confidence](#confidence)

## The three carriers

| Site | What it draws | Stored in | Layout |
|---|---|---|---|
| 1 | the quick-travel / Door-of-Wind destination list | `SCUS_942.54` `0x80073B18` | 16 fixed `0x20`-byte NUL-padded cells ([`worldmap-menu`](#see-also)) |
| 2 | the labels drawn over the world map at each place's map position | the trailer of every **kingdom** MAN (`map01` / `map02` / `map03`) | `[u8 count][count x 0x20 record]` |
| 3 | the banner on entering a scene (a text balloon that the MAN loader opens), and the save-screen location row | each scene MAN's **section 2** | bare `strlen + 1` NUL-terminated string |

Sites 2 and 3 both live in a scene MAN and are found by the section reader [`man_section`](../../crates/scene-formats/src/man_section.rs), so no byte search is needed.

The three name spaces are not the same set. Site 1 holds 16 names; site 2
holds 29, including 14 places that are not in the quick-travel menu (Hunter's
Spring, Mt. Rikuroa, Snowdrift Cave, West/East Voz Forest, Zeto's Dungeon,
Shadow Gate, Mt. Letona, Dohati's Castle, Sol Tower, Nivora Ravine, Mt. Dhini,
Jette's Fortress, Snow Area). Site 3 holds one name per scene bundle, so a
multi-scene place repeats its name - Sol Tower across 13 bundles, Rim Elm
across 7, Bio Castle across 5.

Some names are similar but are different strings: site 1's
"Sol" is not site 2's "Sol Tower", and "Conkram" is not "Conkram (Past)".

`legaia-patcher locations --input <disc>` lists all three sites, ending with every scene's site-3 banner and its CDNAME id. The scene-name table
([`scene-names.md`](../reference/scene-names.md)) records each banner and is checked against the disc by `scene_name_table_banners_match_the_disc`.

<a id="site-2---the-world-map-location-table"></a>

## World-map location table

MAN section 5 is the chain terminator (`length == 0`) in every scene bundle, so its "body" is whatever follows it. In the three kingdom MANs this data is the location table, and the pointer `DAT_80073EE0` that `FUN_8003AEB0`
installs points at its count byte.

All three kingdom MANs have a **byte-identical copy of the whole 29-record table**. The game selects records by `region` when it draws them, so a rename must edit every kingdom MAN.

### Record layout

```text
DAT_80073EE0[0]                 u8    record count (retail 29)
DAT_80073EE0[1 + i*0x20]:
  +0x00  u8    region           0 = Drake, 1 = Sebucus, 2 = Karisto
  +0x01  u8    map x            world coordinate = x << 7
  +0x02  u8    map y            world coordinate = y << 7
  +0x03  u16   discovery flag   index queried through FUN_8003CE64
  +0x05  3     reserved         zero in every retail record
  +0x08  0x18  name             NUL-padded ASCII
```

The discovery flags run `0x0484..0x04A0`. They are not unique: the two element
caves (records 9 and 10, Ancient Wind Cave and Ancient Water Cave) share flag
`0x048E` and are told apart by `region`.

### Drawing the labels

The labels are drawn by the per-frame loop at `0x801CF368..0x801CF438` in the map
display module (PROT 0981, game mode `0x0D` - the screen L1 opens on a
kingdom map). Per record:

```c
if (record.region == current_kingdom &&
    (FUN_8003CE64(record.discovery_flag) || _DAT_8007B868 /* dev: show all */)) {
    pos = (record.map_x << 7, -0x200, record.map_y << 7);
    FUN_8003D368(&pos, &screen);             // RTPS, world -> screen
    FUN_80036888(&record.name, 0, 0, screen.x, screen.y - 1);  // the name
    FUN_80034B6C(0);                         // window style 0
    width = FUN_80035F04(&record.name);      // measure it
    FUN_8002C69C(screen.x, screen.y, width, 8);                // its box
}
```

So the name is drawn **at the place's own map position**, only after the player has discovered it, inside a class-0 window (opaque blue marble, gold border) as wide as the name. `see
ghidra/scripts/funcs/overlay_monster_test_0981_801ce850.txt`. The screen
around the loop, and the port, are on
[`world-map.md`](../subsystems/world-map/map-display.md#the-map-display---prot-0981).

<a id="site-3---the-scene-display-name"></a>

## Scene display name

MAN section 2's body is the scene's display name. `FUN_8003AEB0` installs the
body pointer into `_DAT_801C6EA0` and, at the end of the same load, puts the name on screen (`0x8003BB40..0x8003BBDC`, `see
ghidra/scripts/funcs/8003aeb0.txt`):

```asm
8003BB44  lw    s1,0x6ea0(v0)          ; s1 = _DAT_801C6EA0 (the name)
8003BB4C  lbu   v0,0x0(s1)
8003BB54  beq   v0,zero,0x8003BBC4     ; empty name -> no banner
8003BB5C  lbu   v0,0x1618(s0)          ; 0x80085758 byte 0
8003BB64  andi  v0,v0,0x20             ; system flag 2
8003BB74  beq   v1,zero,0x8003BBC4     ; flag clear -> no banner
8003BB80  jal   0x80020de0             ; spawn from template 0x8007431C
8003BB98  sw    a0,0x90(s0)            ; +0x90 = the name
8003BB9C  sw    zero,0x94(s0)          ; +0x94 = 0 (no parent link)
          ...                          ; +0x9C = 0x78, x centred, y = 0xB4
8003BBD4  andi  v1,v1,0xdf             ; clear system flag 2 - on every path
```

So the entry banner is not a panel of its own. It is the ordinary `4C E1`
text balloon - template `0x8007431C`, whose handler word is `0x801DA7F0` -
with the spawner `FUN_8003C764` inlined, one difference apart: the parent-link
word `+0x94` is stored zero. Without a parent, the balloon ends early when a new conversation starts, so talking to someone during the banner dismisses it, and so does opening the pause menu: opening the menu sets the same "engaged" bit ([`field-menu/pause-and-status.md`](../subsystems/field-menu/pause-and-status.md#the-party-readout-under-the-pause-wipe)),
so the banner disappears during the transition and does not come back when the menu
closes (`World::end_unlinked_balloon_on_engage`, called from the session's
`open_field_menu`). A record that runs on arrival hides the plate too; see
[below](#first-entry-records). See [`cutscene.md`](../subsystems/cutscene.md) and
`engine-dialog::text_balloon` for the balloon itself.

<a id="first-entry-records"></a>

**First-entry records.** The handler tests one bit of the player object,
`+0x10 & 0x80000` (`0x801DA848..0x801DA86C`), and ends an unlinked balloon when
it is up. The script runner raises that bit for every context it steps, with no
test of who spawned it (`0x80039DB8..0x80039DD4`), and drops it when the last
open context closes (`0x80039EE8..0x80039F14`). So a record the entry script
starts with op `0x44` counts like any other, and a scene whose first visit plays
one shows no banner on that visit. The entrance record of the overworld raises
the bit itself (`B1 F8 13`), and the install tail `FUN_8003ADAC` clears it on
arrival (`0x8003ADB8..0x8003ADE0`). *(disassembly)*

The same holds for a record that the arrival tile spawns, even one that is over
in its first slice: the spawn holds one share of the runner's depth
(`0x8003C0C0..0x8003C0CC`), so the bit stays up until the new record has run,
and the balloon's handler reads it before that. Filmed on retail, the doors to
`stone` (`P2[0]`, a bare `21`) and `bylon` (`P2[19]`) show no plate. Port:
`FieldVmState::spawn_held_player`.

Each pair below is the same door walked twice on retail, with the story flag the
entry script reads before its spawn clear, then set *(capture)*:

| Scene | Flag | First visit | Later visit |
|---|---|---|---|
| `rikuroa` (from `map01`) | `0x2FB` | no plate | Mt. Rikuroa |
| `dolk2` (from `map01`) | `0x178` | no plate | Drake Castle |
| `uru2` (from `map03`) | `0x39D` | no plate | Uru Mais |
| `korout` (flag `2` poked) | `0x408` | no plate | Sol Tower |
| `kor` (from `korout`) | - | no plate | - |
| `town0c`, `deene`, `uru` | none | plate | plate |

`korout`'s own overworld door never sets flag `2`, so in play it announces
nothing. The port agrees on every row (`World::player_engaged_bit`;
`place_name_banner_disc`).

**The plate and the entry fade.** The install tail also spawns the fade from
black, on ordering-table bucket `1` (`0x8003AE24`). The loader's own plate is
spawned after it (`0x8003BB80`, against `jal 0x8003ADAC` at `0x8003BAE0`), so it
fades in with the picture: every pixel of it, glyphs included, loses the fade's
level. The port draws that fade over its text layer while such a plate is up
(`engine-screens::screen_layers`).

A caption the entry script puts up with `4C E1` in its install slice
(`jal 0x8003AB2C` at `0x8003BAD8`) is spawned ahead of the fade and stands over
the black at full brightness. The plate at `jiji`'s door, "Ancient Wind Cave",
is one *(capture)*. Port: `TextBalloon::over_entry_fade`.

**How long it stands.** The handler steps its timer before it draws
(`0x801DA8D0..0x801DA8E4`): the first pass only takes the timer from `0` to `1`,
and the last drawn pass is the one whose step reaches the total. It runs once a
game pass and adds that pass's frame step. Port: `TextBalloon::drew`,
`World::text_balloon_drawing`.

The gate is **system flag `2`** (`0x80085758` bit `0x20`), which the loader clears after every load. Nothing sets it with a literal
index in the executable or the field overlay; scripts set it through the general flag routines. A disc-wide walk of every scene MAN's partitions
finds `SET` instructions for it in the three kingdom MANs (`map01` / `map02` /
`map03`) and in `koroutx2` - leaving the overworld for a place is what
announces the place.

The body is not padded: it is exactly `strlen + 1` bytes, so a longer name needs a larger section. See [editing notes](#editing-notes).

The engine port is `engine-scene-host::place_name_banner`, called from
`SceneHost::load_scene` right after the MAN loader's actor work; both hosts
draw the result through the shared balloon builders
(`engine-ui::text_balloon_box`). The engine's overworld entrances do not run
their records through the field VM - the world-map entity keeps only the
`0x3F` destination - so the scene change runs the flag operations at the start of the entrance record (`record_leading_flag_writes`: SETs and CLEARs in
order, TESTs handled as the VM's op `0x70` does, relative jumps followed, stopping at
the first other instruction). Four of `map03`'s entrances (`P2[2]`, `[3]`, `[5]`,
`[7]`) choose between two forms of a place with a test and a jump before the
SET. An entrance that plays a scene first runs as a script
([entity tick](../subsystems/world-map/entity-tick.md#an-entrance-that-plays-a-scene)). This raises flag 2 on the crossing. Disc tests: `crates/engine-scene-host/tests/place_name_banner_disc.rs`, including the walk
from `map01` into Rim Elm.

Retail draws the balloon with a fixed `0x58 x 0x90` frame, widget record `3`
(`FUN_80034B6C(3)` at `0x801DA904`): the class-0 frame, opaque blue marble with the gold border, unlike the translucent gradient of the dialogue box. It centres the line on the whole screen, so a line wider than the frame sticks out on both sides.
No retail name is that long: the longest measures 103 pixels in the dialog font. An expansion map's name (`Genesis Tower 7F - Sanctum of Echoes`) can be, so the port fits the frame to the line (`TextBalloon::fitted`): a line that leaves at least 8 pixels free on each side is drawn as in retail, a longer one gets a wider frame, up to 304 pixels, centred on the screen, and a line too wide for that is squeezed to fit. Tested on both sets of names by
`crates/engine-screens/tests/balloon_fit.rs`.

<a id="the-latch-is-the-save-screens-not-the-banners"></a>

### Saved copy of the name pointer

The field overlay's fill-fade actor `FUN_801EE5D4` - and two similar state machines, with stores at `0x801EAC7C` / `0x801EEAE4` - also read `_DAT_801C6EA0`, but not to open the banner. The panel script they
run, `0x801F32B4`, is a single `op 5` record (close every panel) followed by
the terminator, read out of the PROT 0897 image at its `0x801CE818` base. The actors copy the name pointer into `_DAT_8007B44C`, in the delay
slot of that script call:

```asm
801EE620  lui   $a0, 0x801f
801EE624  addiu $a0, $a0, 0x32b4      ; panel script: close all panels
801EE62C  lw    $v1, 0x6ea0($v0)      ; v1 = _DAT_801C6EA0
801EE634  jal   0x801e9b3c            ; panel command-script interpreter
801EE638  sw    $v1, -0x4bb4($v0)     ; _DAT_8007B44C = the name (delay slot)
```

and every reader of `_DAT_8007B44C` on the disc is the save screen (below).

### How it was pinned

The loader's banner tail is read off its disassembly. The live check predates
that read: breaking on the glyph renderer `FUN_80036888` across an
overworld-into-town transition shows the banner being drawn with `a0 == _DAT_801C6EA0`, which points at the scene's section-2 name - the balloon
handler draws its `+0x90` text through that leaf. Probe:
`scripts/pcsx-redux/autorun_location_banner_source.lua`.

### What else reads it

The menu overlay reads `_DAT_8007B44C` in two places, both in the save screen:

- `0x801E1D9C` - draws it as the save-slot **location row**.
- `0x801E1A28` - `FUN_8001A8B0(0x80084340, name, 0x24)`, the copy into the save
  block's location field (SC block `+0x200`; see
  [`save-screen.md`](../subsystems/save-screen.md)).

`0x80084340` therefore holds the *last scene entered* rather than the current
one in a save state captured mid-scene: the buffer is filled at save time from
the latch, not per frame.

## Editing notes

- Site 1 is a same-size overwrite of a 32-byte cell, zero-padded.
- Site 2 is a same-size overwrite of a record's fixed 24-byte name field,
  then an LZS re-pack of the kingdom MAN.
- Site 3 resizes the section when the name length changes. That needs no
  relocation work: the partition record-offset tables and the header's
  `u24_at_28` both address the region *before* section 0, and sections 3..5 are
  reached by walking the chain (`next = section + 3 + length`), so rewriting
  section 2's length prefix relocates every later section correctly, including the site-2 trailer. The MAN's **decompressed size** must be updated, which is stored only in the scene bundle's descriptor
  word: rewrite it with `scene_asset_table::encode_size_word` alongside the
  re-packed stream.
- The **shared cap is 23 characters**, the smallest of the three limits (site 2's
  24-byte field minus its NUL). Retail's longest name, "Zora's Floating
  Castle", is 22.
- Every scene MAN is the last asset in its bundle, so the re-packed stream can
  grow into the entry's sector padding; the smallest amount of free space on the disc is ~430 bytes. Limit the size to the entry's **true footprint** rather than to
  a `read_entry` length, which can over-read into the next entry (see
  [`prot.md`](prot.md)).
- Two count-5 scene bundles carry a MAN that the strict
  `scene_asset_table::detect` count allow-list (6/7) excludes - one of them
  `bubu1`, half of Buma. Reach them with `lenient_descriptor_walk`, which reads the table as the game's `FUN_80020224` does, and check each result (the stream must LZS-decode to its declared size, parse as a MAN, and give a printable name).
- Ten scene MANs have an **untranslated Shift-JIS** name in section 2 (the `ed*` ending scenes, plus `other7`), and seven have an empty one. Both
  read as "no name" rather than being mangled into ASCII.

## Confidence

Confirmed - the record layout, the section indices, the count byte, and
both consumers are read off the disc and verified end-to-end: the three kingdom
tables are byte-identical row for row, a rename re-parses at every site, and
both the resized banner and the edited world-map table were were read back from RAM on a patched disc.

## See also

- [`worldmap-menu`](../subsystems/field-menu.md) / `legaia_game_tables::worldmap_menu` - site 1's table and its placement records.
- [`man_section`](../../crates/scene-formats/src/man_section.rs) - the section chain both MAN-resident carriers hang off.
- [`world-map.md`](../subsystems/world-map.md) - the world-map band the label pass belongs to.
- [`randomizer/navigation.md`](../tooling/randomizer/navigation.md#location-names) - the `--rename-location` editor.
