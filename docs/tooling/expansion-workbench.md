# Expansion workbench

The site page `tooling/expansion-workbench.html` builds, checks, previews and
exports an [expansion pack](../formats/expansion-pack.md) in the browser,
against the visitor's own disc. The disc is read once, in the tab, and nothing is uploaded, as in the
[translation workbench](translation/index.md).

| Part | Where |
|---|---|
| Page | `site/_content/tooling/expansion-workbench.html` |
| App, state, history, persistence, shortcuts, templates, export | `site/js/expansion-workbench-app.js` |
| The frame: area and page navigation, breadcrumb, map picker, mode toolbar, catalog strip | `site/js/expansion-workbench-shell.js` |
| The object palette's pictures (work queue, shared GL context, IndexedDB cache) | `site/js/expansion-workbench-palette.js` |
| Validation and bundle worker | `site/js/expansion-workbench-validate-worker.js` |
| Find and cross-reference | `site/js/expansion-workbench-xref.js` |
| Rename with references | `site/js/expansion-workbench-rename.js` |
| Flow tab (the progression graph) | `site/js/expansion-workbench-graph.js` |
| Form kit and section editors | `site/js/expansion-workbench-forms.js` |
| Tile painter | `site/js/expansion-workbench-map.js` |
| Map detail layer (prop sources, lights, fog, emitters, entrances) | `site/js/expansion-workbench-detail.js` |
| Map detail list forms (decorations, brushes, edge runs, decals, animated materials, animators, the texture-cell picker) | `site/js/expansion-workbench-detail-forms.js` |
| Point lists with a 2D pad (race centre lines, prop-hunt blockers) | `site/js/expansion-workbench-points.js` |
| Contextual help (the "?" per tab and section) | `site/js/expansion-workbench-help.js` |
| Sharing: import gates, drop, Share panel | `site/js/expansion-workbench-share.js` |
| Pack library (shared with the play page) | `site/js/play-pack-library.js` |
| 3D preview and Play here | `site/js/expansion-workbench-preview3d.js`; on the play page `site/js/play-expansion-live.js` and `site/js/play-view-editor-overlay.js` |
| Editing in the 3D preview (gizmos, brushes, multi-select) | `site/js/expansion-workbench-gizmos.js`; on the play page `site/js/play-view-editor-gizmos.js` |
| Layout helpers (snap, align, spread, repeat, fill between, mirror) | `site/js/expansion-workbench-layout.js` |
| Authoring hints (walk-through props, walk-on text) | `site/js/expansion-workbench-hints.js` |
| Map terrain (sculpt brush, materials, water, horizon) | `site/js/expansion-workbench-terrain.js` |
| wasm session | [`crates/web-expansion`](../../crates/web-expansion/README.md) (`ExpansionWorkbench`) |
| Example pack | `site/packs/sample.json`, written by `site/_gen.py` from [`packs/sample/`](../../packs/sample/README.md) |

## The session

`ExpansionWorkbench` (`legaia_web_expansion::wasm`, over the native-testable
`session::Core`) keeps three things: the disc catalog, the files the pack was
loaded from, and the pack's `assets/` and documentation files. The page holds the pack itself, as serde's JSON form of `ExpansionPack`, with the
same keys as the TOML. Every export converts the JSON to `ExpansionPack` and then
calls `ExpansionPack::to_files`, so the files that are checked are the files that
are written.

| Export | Returns |
|---|---|
| `open_disc(image)` | The picker lists: monsters (id, name, base stats, element, drop, spells), items, spells, scenes, music. |
| `begin_files` / `add_file(path, bytes)` / `finish_files()` | Loads a pack tree (a folder pick or the example): `{ pack, files, issues }`. One leading directory shared by every path is dropped. |
| `load_bundle(bytes)` | The same from a `.lxpack`, unchecked (the resume path, over bytes it stored itself). |
| `import_bundle(bytes)` | A shared `.lxpack` through every [import gate](../formats/expansion-pack.md#sharing-and-trust): `{ ok, pack, files, issues, summary }`, or `{ ok: false, error: { kind, message } }`. |
| `share_status(pack)` | The Share panel's identity facts: engine and format gates, each dependency parsed, the cover's size. |
| `diff_against(old, pack)` | The pack against an older `.lxpack` of it: `{ diff, counts, bump, suggested_version, changelog, same_pack }`. |
| `set_doc(path, text)` / `doc_text(path)` | A documentation file (`CHANGELOG.md`) written into or read from the pack. |
| `sources_zip(pack)` | The source tree as a zip under one `<id>/` folder. |
| `start_fresh(id, name)` | A pack holding only its manifest. |
| `validate(pack)` | Every issue, `[{ severity, path, field, message }]`. |
| `open_disc_keep(image)` / `take_disc_parts()` / `open_disc_parts(parts)` | The disc opened keeping the files its catalog reads, handed over once, and a second session's catalog built from them (the validation worker). |
| `session_files()` / `set_session_files(data)` | The loaded tree, its canonical forms, the assets and documents, carried to a second session so it validates as this one does. |
| `files_view(pack)` | The exported tree, `[{ path, size, text }]`. |
| `export_bundle(pack)` | The `.lxpack` bytes; refused while the pack has an error. |
| `xp_chart(progression)` | Cumulative XP per level, retail and the pack's, and the enemy scaling per party level. |
| `check_dialog(line)` | A line's rows page by page: length, the row warning, markup that does not encode, the compiled size. |
| `map_preview(map)` | Per tile the floor tier and wall quarters, per cell the four corner heights and whether they agree. |
| `cutscene_timeline(pack, id, picks)` | A cutscene played on the engine's sequencer against a stand-in world (`legaia_engine_expansion::cutscene::preview`): each executed step with its frame and track, the frame it ends on, the flags it raises and the fight it ends on. `picks` is the option taken at each menu. |
| `asset_bytes(path)` / `audio_info(path)` | An asset's bytes (an audio preview) and an audio file's probe: `{ rate, channels, frames, seconds, loop }` or `{ error }`. |
| `xref_sites(pack)` | The reference model (`legaia_expansion_format::xref`): every site of every pack id, `{ kind, id, role, file, field, key, owner }`. |
| `rename_plan(pack, kind, old, new)` / `rename_id(...)` | A rename's changes (`{ file, field, role, key, before, after }`), or the pack with them made: `{ ok, pack, changes }`, or `{ ok: false, error }`. |
| `flow_graph(pack)` | The flow graph (`flow::graph`): nodes with their place, reachability and findings, and edges by role. |
| `scene_objects(scene)` | A base scene's geometry pack: per mesh its primitive count, extent, how often the retail scene places it, and its footprint seen from above; and `cells`, every texture cell (`tpage`, `clut`, `tile`) the pack's textured prims sample, most used first. |
| `scene_meshes(scene)` | A scene's VRAM and every mesh's vertex streams, packed (`catalog::pack_scene_meshes`): what the [palette's pictures](#the-object-palette) and the placement ghost draw. Disc-derived; it stays in the tab. |
| `mesh_catalog()` | The [mesh catalog](../formats/expansion-pack-maps.md#the-mesh-catalog) as JSON: the palette's names and categories. No disc. |
| `disc_key()` | The picture cache's key for this disc: its PROT table of contents and scene list, hashed. |
| `starter_map(name)` | The map **+ New map** adds, as `MapDef`'s JSON form (`starter`): gentle ground, three props by disc coordinate, a start point. |

A file the editor left unchanged exports as the bytes it was loaded from:
`pack_files` compares each file's canonical form (what `to_files` writes for
the edited pack) with the loaded pack's and keeps the original where they are
equal, so an unedited section keeps its comments and an edit that is
reverted gives the loaded bytes back. An edited one is re-serialised by `to_files`, which is deterministic,
so the same pack always gives the same `.lxpack`. A section file that was
loaded but holds only its default (an empty `battle.toml`) is kept too, so an
unedited pack exports exactly the layout files it came from: a `.lxpack`
imported and exported again is the same bytes.

The crate sits in the engine layer: it reads scene geometry through
`legaia-engine-scene` (`scene_assembly`, `expansion_map`) and the level curve
through `legaia-engine-expansion::progression::xp_table`, so the previews are
the engine's own kernels. It names no crate above the kernels.

<a id="the-disc-and-what-a-pack-never-holds"></a>

## Disc data in a pack

The disc gives the pickers their names and the validator its
[`DiscResolver`](../formats/expansion-pack.md#disc-references): a monster id is
a populated record of the PROT 867 archive, a scene a CDNAME block, an item a
named id, a PROT entry one the disc has. Only `PROT.DAT` stays resident; the
image is dropped once parsed.

A file that is no usable disc leaves the open pack and its disc alone, and the
page does not keep it for the next visit: `site/js/rom-cache.js` checks the file
before it caches it, and `openDisc` answers `{ rejected: true }` for one that
passes the check and still does not open. The
reason shown is `site/js/disc-problem.js`'s, shared with the translation
workbench.

A picker writes the coordinate (`{ kind = "monster", id = 109 }`) and never the
name beside it. A derived monster's name field shows the retail name as a
placeholder, not a value, so a pack carries a name only where the modder types
one. Every export also runs the validator's
[no-disc-bytes rule](../formats/expansion-pack.md#the-no-disc-bytes-rule).

## Editors

One page per file, grouped into areas (below), plus a Pack files page. Every field carries `data-path`, its dotted
path in the validator's spelling (`monsters.ogre.hp`,
`quests[2].objectives[0]`), so clicking an issue opens its tab, selects the item
it is in and focuses the field with the longest matching path. Pickers for pack
content offer only ids the pack defines.

| Page | Edits |
|---|---|
| Pack details | `pack.toml`. |
| Battle | Derived monsters (base picker, each stat unset / set / scaled with the retail value beside it, drop, steal, element, spells, the boss-script phase editor with the base's swings and the disc's spells in its move pickers and each phase's screen flash and tint), formations as four seats of pack or retail monsters and their later waves, encounter overrides per scene, bosses (music, intro and outro cutscenes, rewards), and a formation's or a boss's battle stage. |
| Progression | Multipliers, the curve (retail, scaled, banded, explicit) with a live chart against retail, enemy scaling, level-up rewards. |
| Quests | Quests (prerequisites, objectives by kind, rewards, repeat, dialogue and battle hooks) and challenges. |
| Dialog | Lines with a per-row check under the text: the 36-character row warning and any markup with no glyph. |
| Cutscenes | Cutscenes: the step list of the main track and each named track, a form per step following its `do` key, and the timeline preview (`cutscene_timeline`) with the menu picks to play it with. |
| Cards | Cards, boosters, sell prices, drop rules, the starter deck, dealers. |
| Items | Pack items (kind, look, prices, the effect of a consumable, the stats, passives, element and set of equipment), sets and their tiers, shops and their gated stock. Every item picker elsewhere (drops, steals, rewards, collect objectives) offers retail and pack items together. |
| Arts | Pack arts: the command string from arrow buttons labelled with the hero's arm mapping, checked against the disc's arts-name table (a combo equal to or containing a retail one is flagged); the segment list, each a retail clip of the hero picked by name, with its power bytes and beats; a damage preview through the retail melee kernel for an ATK and DEF; rider, learn conditions; chains and their finisher. |
| Spells | Pack Seru: the base Seru (named from the disc), MP, power and growth with the per-level table, element, target, rider, who learns it, and the learn conditions with the captured pack monster. |
| Modes | Poker tables, card duels (on a map: the table, its opponent, spectators, surface and sounds), golf courses and race tracks (on a map: spawn, surfaces, waypoints, the NPCs in the other seats), prop hunt arenas, party nights (rounds, prizes, and a podium in the world: its map, block tile, facing and the NPCs that stand in for the rivals). A centre line and a set of blockers are point lists on a 2D pad (below). |
| Audio | `audio.toml`: tracks and sounds (file, gain, normalisation, loop; an import into `assets/audio/`, a Play button through the browser's own decoder, the validator's probe of rate, length and the file's own loop), the battle / boss / victory picks and the music per mode kind or instance. Every music field picks retail cues by sound-test name or a pack track. |
| Maps | The tile painter; map settings with arrival cutscenes and the entrances from retail scenes; the detail layer; a Sound box for the map's `[audio]`: map music, the zone fade, music zones and ambient sources. |
| Flow | No file: the progression graph over the whole pack, with the flow lints on it (below). |
| Files | Each exported file, to copy or download on its own. |

## Layout

The page is a map builder first. A pack opens on the **Build** area in **Place
objects**, with its first map in the 3D view (`setView('3d')` on the preview);
a resumed pack returns to the page it was saved on. Every other editor sits
one level down, so the top row stays short.

| Area | Pages (the editor tab each is) |
|---|---|
| Build | Maps |
| Story | Quests, Dialogue, Cutscenes, Story map (the Flow graph) |
| Battle | Monsters & fights (`battle.toml`), Level curve (`progression.toml`), Arts, Seru spells |
| Items & cards | Items & shops, Trading cards |
| Modes & music | Game modes, Music & sound |
| Pack settings | Pack details (`pack.toml`), Pack files |

The area row carries each area's error count, the page row each page's,
and a line under the page row says what the page is for. The pack bar holds
the pack's name, a breadcrumb (area, page, the open map), Undo and Redo, the
**checks button** (the validator's count; a click shows or hides the Find and
problems column, which the Build area hides by default so the 3D view takes
the width), **Save .lxpack** and **Play pack**; Play this map, Live, Files,
Share, Keys and the disc and pack pickers follow, folded under **More** while
building and at phone width.

**The Build area.** The editor fills the window under the pack bar with no page
scroll (`body.xw-studio`, while the preview is open in the 3D or Split view): the
site's sidebar and the page header stand back, and the rows are the area
navigation, the Build head (a map picker, **+ New map**, the mode toolbar,
**Map settings** and **Fullscreen**), the picture, and the catalog docked along
the bottom, which **Hide catalog** folds away. Only errors colour the checks button; warnings do not. **Map settings** opens the drawer: the tile
painter and every form of the map, in a column beside the picture (the Split
view; the 3D view puts it away). The 2D view is the older page: the painter and
the forms first, the picture a dock above them. Below 44rem the page scrolls
again: the picture, the catalog, the drawer's forms.

What is only sometimes needed floats over the picture. **View** is one menu for
the layout, Top view, Fit map, the layers and how the preview rebuilds. The bar
beside it holds what the mode acts with, and only that: Move, Rotate, Scale and
the snap in Select & move, Sculpt and Paint with their brush in Paint terrain,
nothing in Place objects, NPCs, Zones & exits or Test-play, where the selection's
panel has the actions. The tile tools show with the painter, behind **Open the
tile painter** until then. Messages are toasts that move nothing and go by
themselves unless they are problems. A rebuild's time and the frame's cost are
developer text: **Build timings** under View shows them, and the 2D view's status
line always does. Under the editor camera the picture's backdrop is a calm neutral
of the page's theme (`xw-backdrop`, in place of the scene's clear); Test play
and Play draw the scene's own.

**+ New map** adds the starter (`legaia_web_expansion::starter`): 14 x 10 tiles
over `town01`, sculpted ground (two rises and a little noise, flattened where
the player starts), Rim Elm's turf, a tree, a mound and a barrel, and a start
point in the open, so a new modder has something to look at, move and test-play.
It is coordinates and numbers only, and a test validates it with and without
the disc. **Start a new pack** uses it for its first map.

**Fullscreen** (`F11`, or the button; `S.fs`, `setFullscreen` in the app) takes
the picture edge to edge through the Fullscreen API on `#xw-main`, and the `xw-fs`
class does the layout, so a browser that refuses the API still gets the whole
window. Everything else floats, translucent: one menu button for the area and
page tabs (leaving the Maps tab leaves fullscreen), the map picker and the mode
buttons (icons, the current mode named), Undo, Redo, the check count, Save, Play
and More as icons with tooltips, and the catalog over the bottom edge, which folds.
Escape takes one thing away at a time: what is being placed, then the selection,
then fullscreen itself, where the Keyboard Lock API holds Escape for the page.
Elsewhere the browser takes Escape and leaves at once, and placing stops with it.

| Mode | Fallback tools | Catalog |
|---|---|---|
| Place objects | painter Select, 3D Select until a piece is armed | [the object palette](#the-object-palette) |
| Select & move | painter Select, 3D Select | how to pick up, move, turn and scale |
| Paint terrain | painter Paint, 3D Sculpt on a terrain map | Paint tiles, Fill a rectangle, Pick a ground type, Sculpt |
| NPCs | painter NPC, 3D Select | the map's people |
| Zones & exits | painter Trigger, 3D Select | add an exit, start point, step-on event or monster zone; the map's own |
| Test-play | the preview's Test play | walk in 3D, play the map in a tab, play the pack |

**The build tools seam.** The toolbar never reaches into the painter or the
3D editor. A click calls the registered tools' `setMode(mode, env)` and then
their `catalog(mode, el, env)` (true when it filled the strip; otherwise the
fallback catalog draws). `env` is `{ map, preview, pack, rerender, jump,
playHere, playPack }`. `registerBuildTools(impl)` in the shell replaces the
fallback set, which is built on three one-function hooks: `setPainterTool`
(map.js), `setEditMode` (gizmos.js) and the preview's `setCamera('orbit' |
'player')`. Tools that change the mode themselves (a key) call
`syncBuildMode(mode)` so the toolbar follows. The 3D editor registers
itself through `window.xwBuild` (`expansion-workbench-gizmos.js`):
`setTool`, `catalog`, `arm`, `disarm`, `testPlay`, `topDown`, `barEl`,
`catalogEl`, `showCatalogInBar` and `state`.

### The object palette

The catalog of **Place objects** shows a picture of each object, drawn from the visitor's own disc by the renderer the 3D preview uses
(`TmdRenderer`, `site/js/webgl-tmd.js`). The names and categories are the
[mesh catalog](../formats/expansion-pack-maps.md#the-mesh-catalog)'s kinds
(Buildings, Plants & trees, Rocks, Furniture, Walls & structures, Lights,
Vehicles, Odds & ends, Ground pieces), with **On your maps** first (what the
pack already uses, copied with its settings) and **All** leaving out the odds
and the ground. The search box looks across every category, and the scene picker
narrows the palette to one scene or opens any scene on the disc, its unnamed
meshes listed by their pictures under Odds & ends. With no disc the palette says
where to choose one.

A picture costs nothing until it is seen. A tile asks for its picture when it
scrolls into view (an `IntersectionObserver`); the queue holds only what is
still in view and runs a few milliseconds a turn on the page's thread, one
scene at a time so the context keeps its VRAM. The worker assembles a scene
(`scene_meshes`, the same message path as the checks), and one WebGL context
draws each mesh into a WebP blob: an orthographic three-quarter view framed on the
model's own silhouette (`thumbMvp`, so a thin palm fills its tile as a cottage
does), then one exposure for all, a dark model's pixels raised to a common mean
brightness (`exposePixels`). Meshes that really do look alike, such as the four
palms, are told apart by their numbered name, the size in tiles on the tile
and the mesh number in its tooltip. Pictures go to IndexedDB (database
`legaia-expansion-thumbs`, store `thumbs`, key `<disc_key>|<version>|<scene>|<object>`),
so a later visit asks the worker for nothing. They are derived from the user's
disc in the user's browser: never bundled, committed or uploaded, and no pack
holds them.

**Placing** follows The Sims' loop. A click on a picture arms it: a translucent
copy of the real model (`xw-ghost`, its streams and its scene's VRAM, drawn with
`TmdRenderer.drawMeshOver` over the frame) follows the pointer, snapped to the
tile grid, with its tile outlined; red where it cannot stand and why in the
status line. A click puts it down as one undo step and stays armed; the piece
stands there at once as an opaque stand-in until the rebuild draws it. `R` turns
it a quarter (`Shift+R` 15 degrees, `Shift` + wheel), and Escape or a right click
puts it away, staying in the mode. Entering the mode arms nothing, so a stray
click on the map never places. A selected object gets a small panel over the
picture: **Move**, **Turn**, **Duplicate**, **Delete**, **More settings** (its
full form in the drawer) and the layout tools under a fold. A first-run hint
over the picture goes when dismissed or when the first object is placed. NPCs
and the zone markers keep their glyph tiles: their ghosts are boxes.

**Starting.** With no pack open the page offers three one-click starts, each
landing on the Build area: **Open the sample pack**, **Start a new pack**
(the minimal template under id `my_pack`, renamed later under Pack
settings) and **Import a .lxpack**. A line under them opens the new-pack
form (empty, minimal or a clone of the sample pack under an id of the modder's own)
or a pack folder.

## Coverage

Every part of the pack format against what edits it on the page. **Form**
is typed fields with pack and disc pickers; a **list** form adds, removes,
duplicates and reorders its items; a **point list** is a list of rows beside
a 2D pad that a click adds to and a drag moves; **JSON** a JSON box parsed on
change with the error shown in place. Every row's fields carry their
validator path, so a check clicks through to the field.

| File | Part | Editor |
|---|---|---|
| `pack.toml` | Manifest | Form |
| `battle.toml` | Derived monsters, stats, drop, steal | Form |
| `battle.toml` | Boss script: phases, moves, summons, immunities, last stand, each phase's screen flash and tint | Form (phase list) |
| `battle.toml` | Formations, seats | Form |
| `battle.toml` | Formation waves (`wipe` / `refill`, count, max standing) | Form (wave list) |
| `battle.toml` | Encounter overrides, bosses (intro / outro cutscenes), reward items | Form |
| `battle.toml` | Battle stage on a formation or a boss (scene, stage index, `keep_object_1`, tint) | Form: disc stage pickers, tint swatch, Fight in 3D |
| `progression.toml` | Multipliers, XP curve, enemy scaling, level rewards | Form, live chart |
| `quests.toml` | Quests, prerequisites, objectives, rewards, repeat | Form |
| `quests.toml` | Challenges: rules, score, rewards | Form |
| `dialog.toml` | Lines, choices | Form, per-row check |
| `cutscenes.toml` | Cutscenes, main and named tracks, steps (the `banner` step among them) | Form (step list), timeline |
| `cards.toml` | Cards, boosters, sell prices, drop rules (monster, formation, boss, mode) | Form |
| `cards.toml` | Starter deck | Form (ordered list) |
| `cards.toml` | Dealers | Form |
| `items.toml` | Items, effects, equipment, sets, shops, gated stock | Form |
| `arts.toml` | Arts, segments, learn conditions, chains | Form, damage preview |
| `spells.toml` | Pack Seru, growth, learn conditions | Form |
| `modes.toml` | Poker, on a map with a table (players, spectators, surface, sounds); prop hunt; party nights and their podium | Form |
| `modes.toml` | Card duels, on a map with a table (opponent, spectators, surface, sounds) | Form |
| `modes.toml` | Golf: hole grids, or a map course (spawn, surfaces, golfers, tee, cup, area) | Form |
| `modes.toml` | Races: centre-line points, or a map race (spawn, waypoints over the map's tiles, racers) | Point list / Form |
| `modes.toml` | Prop hunt blockers (drawn on the pad among the decoys) | Point list |
| `modes.toml` | Table seats: NPC, name, clips side by side | Form |
| `modes.toml` | A table's `hide`: the map props it hides while seated | Map of the props round the table, list by distance |
| `audio.toml` | Tracks, sounds, music picks | Form, playback |
| `maps/<id>.toml` | Settings, base, arrival cutscenes | Form |
| `maps/<id>.toml` | Entrances from retail scenes | Form (list) |
| `maps/<id>.toml` | Tiles, legend, spawns, exits, triggers, encounter zones, props, NPCs | Painter and selection form |
| `maps/<id>.toml` | Map `[audio]` | Form (Sound box) |
| `maps/<id>.toml` | Lighting (mood, lamps), fog regions, particle emitters | Form (lists) |
| `maps/<id>.toml` | Prop mesh source and light | Form |
| `maps/<id>.toml` | Resting: a prop's or decoration's `on` and `hangs`, a brush's or run's `hangs` | Form: support list, Pick on the painter, rest on what is under it |
| `maps/<id>.toml` | `[surround]` and its `backdrop` | Form, texture-cell picker |
| `maps/<id>.toml` | Terrain: sculpt strokes, resolution and settings | Sculpt tool, form |
| `maps/<id>.toml` | Terrain materials, cliff, water table, horizon, shape list | JSON |
| `maps/<id>.toml` | Decorations, scatter brushes (meshes, cluster), edge runs, decals, animated materials (cycle, hsv, tint, scroll), prop animators | Form (lists), tile and rectangle Pick on the painter, texture-cell picker |
| `assets/` | glTF models, audio | Import only |
| `README.md`, licences | Documentation | Carried unchanged |

What is not on the page: the run rules (difficulty, New Game+, ironman,
randomizer, Boss Rush) are a New Game screen choice of the player
([`run-rules.md`](../subsystems/run-rules.md)), not pack content, and the
terrain's tables stay JSON while the terrain editor's own tools are built.

## The page

**Before the disc.** A start chosen before the disc is read waits for
it and runs once the disc is in, instead of being refused; step 1 of the
panel says whether the disc is read. Once a pack is open, the disc picker and
the pack buttons fold to one summary line ("Disc and pack", the disc's file
name and the pack) that unfolds to open another pack or change the disc, and
the page scrolls to the editor.

**Checks on the field.** Every check on the open tab marks the field it names
(the longest `data-path` holding its field) with a red edge, amber for a
warning, and its message under the field until it is fixed; a click in the
Checks list still jumps there and flashes it. On the Maps tab the open map's
checks are marked (the other maps' stay in the Checks list). A fold built
late (below) takes its marks as it opens. A value the format's types refuse, such as
`999` in a `u8` field, fails the whole pack's parse in the session; the page
maps the column serde reports back to the JSON path it wrote and lists it as
an ordinary check on that field, with the field's range. **Save .lxpack**,
**Play pack** and **Play this map** refuse while the pack has an error and
open the first one, with `F8` to step through the rest.

**Hints.** Above the checks, a **Hints** fold lists advice that is not a
defect (`expansion-workbench-hints.js`): a pack with hints validates with no
warning and exports as it is, so the validator does not carry them. A click
opens what a hint names, selected in the painter.

| Hint | When |
|---|---|
| Walk-through | A prop that is not `solid`, has no standable `top` and stands on a tile its style leaves open, or a decoration not `solid` on an open tile, whose mesh is large: wider than half a tile both ways and taller than a step, from the floor. The size is the mesh's box in its scene's geometry pack (`scene_objects`, times the scale), built a scene at a time while the page is idle; a glTF or PROT mesh is not judged. |
| Walk-on text | A `dialog` trigger that is neither `press` nor `once`, so it stops the player on every visit; and a map with more than three walk-on dialogs (`TEXT_BUSY`), once or not. Each suggests an examine (`press`) or a `toast`. |

The painter's **Walk-through** box (on by default) marks the same objects
on the canvas: a red cross over a walk-through prop or decoration, an amber
corner on each walk-on dialog trigger, solid when it repeats.

**Trigger and exit forms.** A trigger's **Fires** picks *when the player
steps on it* or *when the player examines it* (`press`), **Once ever** says
the flag that remembers it, and **Raises** names `dialog` as the box that
stops the player and `toast` as the notice that stops nothing. Under a
dialog or toast trigger a line says what the player meets (an examined
dialog, a story beat once, a toast in passing), in amber for a walk-on
dialog that repeats. An exit's **While shut** box holds its `locked_line`
(**Says why**) and `locked_toast` (**As a toast**) under its **Open when**
gate, with a note saying whether the line is ever said (no gate: never) and
how.

**Long lists.** A list editor of more than twelve entries (monsters, dialogue
lines, quests) has a filter over its labels; `Enter` opens the first match,
and the text survives an edit's re-render. A list of folds - a boss script's
phases and each phase's moves, the encounter overrides - builds a fold's
fields the first time it opens (or when a check's jump lands in it), so a
re-render of the Battle tab builds the labels, not every phase's form.

**Validation off the main thread.** The validator costs a few hundred
milliseconds a run on a pack of the sample pack's size, so it runs in a module
worker (`expansion-workbench-validate-worker.js`) holding a second
`ExpansionWorkbench` session. The page's session opens the disc with
`open_disc_keep` and hands the three disc files its catalog reads
(`take_disc_parts`: `PROT.DAT`, `CDNAME.TXT`, `SCUS_942.54`) to the worker,
which builds the same catalog from them (`open_disc_parts`) without the
image; the loaded tree, its canonical forms, the assets and documents follow
as `session_files` / `set_session_files` whenever they change. The 3D
preview's `.lxpack` for each rebuild (and **Live**'s) is built there too, as
a `bundle` message answered with the bytes or the export's refusal, so a
rebuild does not hold the page's thread for the export; the frame then
hot-reloads it. An edit made while the bytes are built waits for them and
goes in next. A run starts
a moment after the last edit; an answer for a pack that changed since it was
asked is dropped. Typing never waits for a check. Without the worker (an
older bundle, a worker that failed) validation runs on the page, and an
export, a play or a hand-off still validates on the page at once, so it is
never refused on a stale answer.

The worker also builds the painter's `map_preview` (`map_preview`, answered
parsed) and the Find box's reference sites (`xref_sites`). It runs one
request at a time, in order, with two exceptions that keep it from working
for nobody: a `validate` or `xref_sites` drops an older one still waiting,
and a `map_preview` drops an older one of the same map and runs ahead of the
checks and bundles waiting, but never ahead of the `init`, `disc` and
`files` messages before it. With the worker up, a tree opened as a folder or
the example loads without its checks (`finish_files_unchecked`: the issues
come back only for a tree that does not load) and the worker's first answer
fills the Checks list. **Save .lxpack** builds its `.lxpack` there as well; the
page validates only when the export refuses or no check has answered the
pack as it stands, to open the first error. The Find box refreshes a moment
after an edit's re-render, from the worker's sites.

**Phone width.** Below 44rem the pack bar keeps Undo, Redo, the checks
button, Save .lxpack and Play pack and folds Play this map, Live,
Files, Share and Keys under **More**; the area row wraps, and the
mode toolbar and the palette's categories scroll sideways.

**Undo and redo** cover the whole pack: every edit, a painter stroke as one
step, a burst of typing as one step (`Ctrl+Z`, `Ctrl+Y` or `Ctrl+Shift+Z`;
in a text box the box's own undo runs first). The history holds up to 200
steps of the pack's JSON. An editor that fills in a default as it draws
(an empty gate box) is not an edit and makes no step.

**Find** (the box above the checks, `Ctrl+K` or `/`) lists every place a
value sits, as `file` and validator field path, so a hit is a jump target
exactly as a check is. An id lists, per kind, where it is defined, set, read
and referenced, from the format crate's reference model (`xref_sites`) - the
model the rename, the Flow tab and the validator's
[flow lints](../formats/expansion-pack.md#flow-lints) use, so the four
agree. `monster:109`, `item:5`, `scene:town01` or `bgm:12` list a retail
coordinate's users; anything else is a text search. Empty, it lists the
pack's flags and counters with their set and read counts, flagging one read
and never set.

**Rename.** Each kind an id has in Find carries a **Rename**: typing the new
id lists every field the rename rewrites (file, field, old and new value,
each a jump) before **Rename** applies it, as one step of the undo. The
definition, every reference and the engine flags named after the id
(`cutscene.<id>`, `map.<id>.<trigger>`) change together; a qualified
reference keeps its `pack:` prefix, and a taken or malformed id is refused.
Changing an id in a tab's own Id box (a monster, a quest, a line, a mode, a
map's file name) runs the same rename; **References** beside it opens Find
on the id. The sample pack's tests rename ids of every kind and check that the pack
still validates, that exactly the planned files export changed, and that
renaming back gives the pack again.

**Flow.** The Flow tab draws the pack's progression as a node graph: an entry
node for the retail game, the maps, quests, challenges, bosses, cutscenes and
modes, and the pack flags and counters between them. Edges are an entrance,
a lead (an exit, a trigger, a choice, a hook, a start), a write, a read (a
gate, an objective) and a giver offering its quest; lines, NPCs, formations
and the like fold into the node that holds them. The layout is longest-path
layers from the entry node with back edges set aside and barycentre sweeps
within a layer, drawn as SVG. A node the player cannot reach is dashed, one
with a flow lint finding is outlined with its count, and a click opens the
node's field; the findings are also listed under the graph. Chips hide a
kind, **findings only** fades the rest, and the zoom fits the graph to the
width.

**Help.** Each tab opens with the file it edits and a **?** to the format
reference's section for it, and each section heading with a reference
section of its own carries one too (the map detail boxes, a prop's
animators, the battle, quests, cards, items, arts, modes and audio
sections). The links open the site's format pages in a new tab.

The pack bar shows **unsaved changes** while the pack differs from what was
loaded or last downloaded, and the autosave's state (saved at a time, or
unavailable without browser storage). `Ctrl+S` downloads the `.lxpack`, `F8`
steps through the checks, `Alt+1` .. `Alt+6` switch areas, `Alt+[` /
`Alt+]` step through the pages, `1` .. `6` pick a build mode on the Build
area, `F11` toggles fullscreen there, and `?` opens the key list over the
page.

**New pack** starts empty (the manifest), from the **minimal template** (a
derived monster in a formation, a dialogue line, a quest to win the fight
and the starter map with trigger zones that show the line and start the
fight), or as a **clone of the sample pack** under the
modder's id, name and version 0.1.0; the clone's other files are the sample pack's
own bytes until edited.

## Point lists

A race's centre line (`points`, in the race's own units, or `waypoints`, the
tiles of its map) and a prop-hunt arena's `blockers` are rows of typed
numbers beside a 2D pad. The pad fits the arena's `bounds` (a race off a map
fits its points; a map race draws the map's tiles in the painter's
colours). A click on empty pad adds a point into the leg of the loop it
lengthens least (the end, while there are two points or fewer; a race's
`boost_segments` count legs, so check them after) and a drag draws a
blocker; a drag on a point or a blocker moves it; the row being edited is
outlined. Each row moves up and down, duplicates and removes, and its
validator path (`races[0].points[3]`) takes a check's click. A drag is one
step of the page's undo.

## Round trip

`crates/web-expansion/tests/sample_pack_round_trip.rs` pins the export:

- an unedited sample pack exports the `.lxpack` the CLI builds
  (`asset expansion bundle packs/sample`) byte for byte;
- an edit and its revert, in the manifest, a section, a cutscene and a map,
  export the loaded bytes again;
- every section file the page edits exports its edit;
- a shop row in either spelling (bare or `{ item }`) is the same row;
- opening every map's detail forms and the modes point lists, which fill an
  absent list with `[]` and the lighting and fog boxes with their defaults,
  exports the loaded bytes; so does a Duplicate and its Remove, a reorder
  and its reverse, and a material's kind switched and switched back;
- a battle stage unticked and ticked back, its tint box off and on, a fresh
  stage ticked and unticked, and a tint material re-coloured or switched to
  a cycle and put back, export the loaded bytes; each real edit touches its
  own file only.

A file keeps its loaded bytes while its canonical form (`to_files` of the
edited pack) equals the loaded pack's. An edited file is re-serialised
canonically: its comments go and its keys take the format's order. That is
the one loss, and it is per file - the files left alone keep theirs.

## The tile painter

The painter edits a `MapDef` 1:1: the canvas is `tiles.rows`, the palette is
`tiles.legend`. A legend entry sets its character, label, wall quarters (`tl`,
`tr`, `bl`, `br`; none and all write `"none"` / `"all"`), floor tier and ground
(a texture cell, a base-scene cell or a base-pack mesh). Tools: paint, fill
rectangle, pick, select / move, and place spawn, exit, trigger zone, encounter
zone, prop and NPC. An NPC's model picker lists the base scene's retail
placements by the first line each one says (the only name retail gives an
NPC) and stores only the `npc` coordinate; a selected prop edits its
standable `top` and footprint, and a legend entry its visible `wall` (a box or
a base-scene mesh). Each stroke is one step of the page's undo (`Ctrl+Z` / `Ctrl+Y`; the painter keeps no history of its own); `Ctrl+wheel`
zooms; a right or middle drag, or Space with a drag, pans. A placed prop draws
as its mesh's footprint, rotated by its yaw.

A selected prop's **mesh source** is the base scene's pack (the mesh list),
another scene's pack (`{ scene, object }`), a PROT coordinate, or a glTF model
in the pack's `assets/`; **Import glTF** reads a `.glb`, `.gltf` or `.png`
from the user's machine into `assets/models/` (`ExpansionWorkbench::add_asset`,
kept in the session's extras with the pack's other files and exported with
it - nothing is uploaded). The prop's **animators** (spin, sway, bob, orbit,
pulse, each with its period and phase) are a list form, and its light a form.

The **Detail layer** box under the selection holds the map's `decor`,
`scatter`, `edges`, `decals` and `materials` as list forms, then its
`lighting` (mood and lamps), `fog` regions and particle `emitters`, plus
quick adds for a scatter brush over the whole map and a lamp at its centre
([`expansion-pack-maps.md`](../formats/expansion-pack-maps.md#decorations)).
Every item adds, duplicates (a fresh id), moves up and down and removes;
every field is the TOML key with its validator path. A decoration, brush,
edge run or decal names its mesh with the prop's mesh-source editor. A
tile or rectangle field has a **Pick** button: the painter shows a prompt and
the next click (a drag, for a rectangle) on the canvas fills the field
(`Esc` cancels). A lamp's tile has one, and so does a party night's podium on
the Modes tab: its Pick opens the podium's map in the painter and comes back
once the tile is clicked. A decal is placed once on a tile or brushed over a
rectangle, with its further `cells`; a material switches between palette
cycle, hue cycle, standing tint (hue turn, brightness shift and a
per-channel multiply with a swatch) and texel scroll, and its palette picks from the palettes
the base scene samples. A **texture cell** (a decal's, a scroll's) picks from
the cells the base scene's meshes sample (`scene_objects`' `cells`, labelled
page, palette, cell and prim count), takes the three words by hand, and
shows the page's 8 x 8 atlas as a grid of buttons, the sampled cells marked:
a coordinate and a count, never a texel. An NPC's form has a **Scenery**
checkbox (draws and plays its clip, no talk, no collision). Under its clip fields
it lists the borrowed placement's clips by measured pose - standing,
walking, seated (wants a seat under it), crouched - from `scene_npcs`'
`postures`
([NPC clip postures](../formats/expansion-pack-maps.md#npc-clip-postures)). The canvas draws
every decoration (green dots) and decal (blue dots) where the map bakes it:
`map_preview` expands the map's `decor`, `scatter`, `edges` and `decals` and
returns the positions (`decor`), so a brush's coverage shows as it is
edited. It builds the field image without decorations and with every
non-base prop mesh as mesh `0` (neither touches the collision grid it reads).

A prop's selection form and each decoration's form have a **Rests on** box
([Resting placement](../formats/expansion-pack-maps.md#resting-placement)):
the support picked from the map's props and decorations (one with no id is
given one, since `on` names an id), **Pick on map** (the next click on the
canvas names the item standing on that tile), **Rest on what is under it**
(the surface its footprint is most over: `on` that item with `offset[1]`
`0`, or for a wall box the lift onto its top), the **Hangs** checkbox, and a
line saying where its base and top stand and what is under it. A scatter
brush and an edge run have **Hangs** too, and each brush mesh and run shows
its resting report under its fields. The figures come from `map_preview`'s
`rest` and `rest_issues` (`map_rest::rest_report` and `rest_issues` over the
disc catalog's `mesh_shape`, which measures each scene's geometry pack the
way the engine does at map load), so they are measured in the worker and the
boxes refresh when a preview lands. The canvas draws a dashed line from each
item resting `on` another to its support (red when the id names nothing)
and a red ring round each item the check reports; the same reports are
warnings in the Checks list (the validator over the same resolver), and a
click opens the field.

The **Surround** box turns the map's `[surround]` on and off and edits its
drop ground, edge faces, depth, reach and shade, then its `backdrop` wall:
its texture cell, height, distance, shade, fade and the four sides as
checkboxes, with a warning when the north side, the follow camera's, is
walled ([`expansion-pack-maps.md`](../formats/expansion-pack-maps.md#surround)).

The **Terrain** box turns a map's `[terrain]` on and holds its knobs, the
water level, and the `materials`, `cliff`, `water`, `sky` and `shapes`
tables as JSON editors
([`expansion-pack-maps.md`](../formats/expansion-pack-maps.md#terrain)). The
**Sculpt** tool (`K`) writes strokes into `shapes`: a click stamps the
brush (raise, lower, smooth, or flatten to the mean under it), a drag with
raise or lower lays a ridge along it; **Remove last stroke** pops one. The
3D preview's **Sculpt** and **Paint** modes are the full brush set
([Editing in 3D](#editing-in-3d)). **Heightmap** imports a grayscale PNG
into `assets/terrain/` and adds a `heightmap` stroke naming it, black at
**Low** and white at **High** over the whole map; **Boundary detail** is
the terrain's `detail`. The
canvas shades the relief and the water from `map_preview`'s `terrain` - the
heightfield the engine's floor sampler and meshes are built from - and the
painter's wall quarters include the ones the terrain adds (too steep, too
deep), so what is walkable reads off the canvas. The relief is one image a
`map_preview` (a pixel per heightfield sample inside the skirt, built once
and kept with that preview) drawn scaled over the tiles, so a hover's redraw
costs one image draw.

The canvas keeps its **tile layer** (colours, tiers, walls, slope hatching)
in a canvas of its own, keyed by everything it reads - the rows, the legend,
the preview, the cell size and the Heights toggle - so a selection, a drag or
a hover redraws only the objects and zones over one image of the tiles. A
drag's edits draw once a frame, so a painted tile is on the canvas the next
frame. The `map_preview` behind the overlays is built in the validation
worker and drawn when it lands. The first edit after a pause asks at once;
the rest of a burst (a drag edits every frame) ask when it pauses, and a
stroke's end asks at once. A map whose JSON (and the session's files) are what
the last request was made from is not asked again, so a re-render of the tab
costs none, and an answer for a map edited since it was asked is dropped. A
map opened for the first time draws from its legend until its first preview
lands. `__xwValidator.previewDrawnMs` holds the last edits' times to their
preview on the canvas and `previewMs` the worker's part;
[`pack-bench-web.mjs`](frame-bench.md#expansion-packs) reads both.

A preview after a tile edit builds the map's heightfield once: the relief, the
terrain's wall quarters and the rest checks read the one field
(`MapDef::terrain_field`, kept by content for an equal input), and none of them
reads the painted surface, which the preview does not build. It is a whole
build, never a patched one, so what the painter shows is what the entry makes.

The 3D preview draws the
sculpted ground as the engine builds it, and its volumes stand on the
terrain's floor.

The **Heights** overlay is read back from `map_preview`, which builds the
synthetic field image the engine enters
([`expansion-pack-maps.md`](../formats/expansion-pack-maps.md#the-synthetic-field-image))
and reads its collision grid. Each tile shows its tier, lighter for higher, and
a cell whose four corner heights disagree is hatched. That is the
[corner rule](../formats/expansion-pack-maps.md#tiers-and-corner-heights): a
tile's tier is the height of its low-X / low-Z corner, so along a raised
block's top and left edges the cell outside the block ramps up onto it, and
along its bottom and right edges the block's own last row and column ramp down.
The hover line gives the tile, its tier and height, its wall quarters and the
cell's four corner heights.

## The 3D preview

**Open 3D preview** on the Maps tab (and the Cutscenes, Battle, Cards and Modes tabs) frames the play
page itself, as `play.html?xwpreview=1`, above the editor, on its own module: the
play bundle, beside the tool bundle the workbench holds. The framed page runs its own `LegaiaRuntime`, reads the disc from
the site's shared disc cache, loads the working pack's `.lxpack` and enters
the map through the play page's own entry
(`LegaiaRuntime::enter_expansion_map`, the scene build of
[`browser-host.md`](../subsystems/browser-host.md#expansion-packs-play_expansion)).
So the picture is the engine's build of the map - tiles, walls, props,
decorations, scatter, decals, materials, emitters and animators running,
lights, mood and fog - drawn by the play page's renderer with its default
enhancements.

| Control | Does |
|---|---|
| Edit | The editor camera, with no player on the map: right drag orbits, middle drag (or Space with a drag) pans, the wheel zooms; W A S D and the arrows move the view the way they point, Q / E turn, T looks straight down, F frames the selection. Opens on the whole map. |
| Match painter | On (the default), the orbit view reads as the painter's grid: row 0 the far edge at the top, columns left to right. Off, the map from its low-Z side with the game's own handedness, as the field camera looks. |
| Arrival | Off (the default), the preview enters a map without its arrival cutscene and place-name banner. Ticked, the map is entered again at its spawn as a player arrives. |
| Fit map | Back to the whole map in the orbit camera. |
| Test play | Stands the party on the selected tile (else the first spawn), switches to the field camera and hands the keys to the game; **Stop test** comes back to Edit. The one time the lead is on the map. |
| Top view | The editor camera straight down (`T`); again to tilt back. |
| 3D / Split / 2D | The layout on the Maps tab (kept per browser): the [Build area](#layout) with the picture filling the page; the same with the painter and the forms in a drawer beside it; or the painter first with the picture a dock above it. 3D and Split open the preview, in the editor's **Select** mode. |
| View | A menu holding the layout switch, **Top view**, **Fit map**, **Auto**, **Match painter**, **Arrival**, **Reload**, **Build timings** and the layers: the tile grid, walls, encounter zones, triggers and exits, NPCs (with their patrol loops), spawns (with their facing), props, collision, translucent volumes over the picture. All layers start off; each box turns one on. |

**No player while editing.** Under the editor camera (`PlayView.editorNoPlayer`) the
lead is not drawn, the pad
word the engine ticks with is zero, and every key but the function keys is
taken by the editor before the page's pad and hotkeys see it, so nothing an
editor presses walks anyone. The preview also plays no sound until its first Test play: the BGM mixer runs on the page's main
thread, which the framed page shares with the workbench.

**Orientation.** The game draws the world with screen X mirrored (the
retail horizontal flip, `buildWorldOrbitVp`), so its picture of a map seen
from above is the painter's grid flipped top to bottom - no camera turn makes
the two agree. *Match painter* turns the orbit to the map's high-Z side and
mirrors the frame's canvas back (a CSS flip, so the renderer's winding parity
is untouched): screen right is +X and row 0 is at the top, as painted. The
click-to-tile pick and the pan read the flip back (`mirrorView`); the Test play
camera is never flipped.

**Arrivals.** The preview sets `SceneHost::quiet_expansion_arrivals`
(`LegaiaRuntime::expansion_set_quiet_arrivals`), so an entry skips the map's
`enter_cutscenes` and its place-name balloon; a player's entry, and the
preview with *Arrival* ticked, play both.

**Layouts.** The frame never moves in the page (moving an iframe reloads
it): the layouts are classes on the page (`xw-studio`, `xw-view-split`,
`xw-view-3d`) whose rules `expansion-workbench-preview3d.js` installs, and the
framed page takes the frame's own shape, sizing its canvas to it, up to 1600
wide. Split's divider sits at the edge of the drawer: a drag, or the arrow keys
on it, sets the drawer's share of the editor (kept per browser), and a
double-click resets it. 3D and Split open the 3D editor in **Select** unless a
mode was picked by hand; 2D opens it in **View**.

**The grid.** The Grid layer draws each tile's edges at its four corner
heights, and fills a cell whose corners disagree - a ramp, by the
[corner rule](../formats/expansion-pack-maps.md#tiers-and-corner-heights).
The heights are `map_preview`'s `corners` (the synthetic field image's
tiers), or on a terrain map its heightfield sampled at each tile corner, so
the grid is the one the Heights overlay shades in 2D.

The volumes are read back from the engine, not from the editor:
`expansion_overlay_json` is the definition the engine runs, with each tile's
floor height from the world's floor sampler, so a volume stands on the floor
the player walks. They draw twice over the finished frame, faint through
everything and solid where nothing is in front, in the scene's log-depth
space. Their colours are the painter's.

**Edits** re-export the pack once the editing pauses for 120 ms (`RELOAD_MS`)
and post the bytes to the frame, which hot-reloads them. The new version is
staged beside the one on screen (`stage_expansion_reload`), prepared in slices
(`step_expansion_reload`) while the old picture goes on drawing, and swapped in
at the end (`commit_expansion_reload`): the pack
activates again and the map is re-entered with the player where they stood,
the follow camera's framing kept and no place-name banner. A slice is 40 ms
while the picture stands still and 8 ms while the pointer turns or drags it. A reload is not an
arrival, so the picture does not come up out of black: the MAN installer's
entry fade pair and its pad hold (`World::seat_map_install_tail`, retail's
`FUN_8003ADAC`) are taken back on the re-entry
(`SceneHost::settle_expansion_reload`), and a quiet arrival (the preview's
own entry of a map, **Arrival** off) drops them too. A pack with an
error is not sent; the preview keeps the last good build and says why. While
a fight is armed or running in the frame the reload answers busy and is
retried (the frame closes a card binder it opened itself first). What
is not an edit rebuilds nothing: the selection, the layers, the camera and a
cutscene's path are messages to the frame.

**Object-only edits move, they do not rebuild.** An edit since the last
build that only moved or turned props, NPCs, spawns and lamps of the open
map - the pack's JSON with those poses blanked (each prop's tile, offset X /
Z and turn, each NPC's and spawn's tile and facing, each lamp's tile and
offset) is the text the build was sent - goes to the frame at once as
`xw-move`, and the engine's copy of each object follows:

| Object | In the frame | In the engine |
|---|---|---|
| Prop | Its placed draw, found by where it stands, moves to its new world position, turns, and rises by the floor's change between the two tiles (the grid's corner heights). | `expansion_place_prop`: the definition (what the overlay, the prop's light and the floor read); a standable top follows (`ActiveMap::refresh_floor_tops`); for a solid prop the collision grid is written again by the build's own code (`expansion_map::collision_grid`, from the `CollisionInputs` the entry kept: the terrain's walls and each solid mesh's bytes), so its tile and its mesh's footprint move and turn with it. |
| NPC | - | `expansion_place_npc`: its anchor (what the draw, the collision box and the talk probe read), heading and definition. |
| Spawn | - | `expansion_place_spawn`: the definition the overlay and the next arrival read. |
| Lamp | - | `expansion_place_lamp`: the definition, which the scene's lights read every frame. |

`play_expansion_live::tests::props_lamps_spawns_moved_in_place_match_a_rebuild`
(disc-gated) moves a solid prop, a standable prop, a lamp and a spawn of
each sample-pack map in place and checks the whole collision grid, the standable
tops, the lights and the overlay's spawns against a rebuild with the edited
definition. A move costs a few milliseconds where a rebuild costs seconds,
so **Test play** right after a move walks into the moved prop.
A prop with no single plain draw at its old place (a tilted or script-moved
one), an NPC that patrols or is scenery, or a frame without the export
answers `ok: false` and the map rebuilds; a frame whose bundle has no
`expansion_place_prop` moves the draw only, and **Test play** rebuilds first. Decorations are baked into their
tile's cell mesh at the build, so moving one rebuilds.

**Drafts.** Between rebuilds the volumes follow the editor at once: each
`map_preview` the painter computes (a moment after an edit) goes to the
frame with the map's object lists (`xw-overlay` `grid` and `defs`), and the
frame draws that draft - spawns, exits, triggers, encounter zones, props
and NPCs, and each tile whose walls, void or corner heights differ from the
`map_preview` of the pack the last rebuild was sent (its floor the mean of
its corners) - in place of its reading of the last build. Tiles the edit
left alone keep the engine's reading. The rebuild's own reading replaces the draft when it lands. A
draft of a map of another size than the built one waits for the rebuild.

**Collision.** The Collision layer (off by default) draws what the player
bumps into: the overlay's `blocked`, each tile's four quarter bits read from
the collision grid the world walks (`terrain.collision_grid`, one byte row
below the tile) - the tile walls, every solid prop's tile and mesh
footprint, every solid decoration's footprint and a terrain's walls - as
red quarter-tile blocks, leaving out the quarters the Walls layer draws
while it is on. It is the engine's reading of the last build, or of the
last in-place move (which writes the grid again), never the draft. The
frame also posts it to the workbench (`xw-collision`), and the painter's
**Collision** box marks the same quarters in red beyond each tile's own
walls, so a house the player walks into shows as a house with no red
under it. Ticking the box opens the preview when no build has reported.
`play_expansion_live::tests::overlay_blocked_layer_is_the_walked_collision_grid`
(disc-gated) checks that every tile wall is in the layer, that a solid prop
closes its tile, and that a prop moved in place closes its new one.

**Selection is shared.** A click in the picture ray-casts the frame's
own view-projection against the tile floors and selects that tile in the
painter (the first object on it, as the Select tool picks, else the tile);
selecting in the painter outlines the object's tile or zone in 3D.

**Cutscenes.** The timeline preview of a cutscene with a `map` has a scrub
slider: the 3D preview draws the camera's path over that map (each camera
step's focus, an actor focus at the actor's tile) and a marker where the
camera looks at the scrubbed frame, and the timeline row running at that
frame is highlighted. **Play in 3D** plays the cutscene in the frame through
the engine (`expansion_preview_cutscene`, the trigger path).

**Battles and cards.** The same frame previews what a pack adds outside a
map. A formation's or a boss's **Fight in 3D** starts that fight in the frame
(`expansion_preview_fight`, the path a map trigger's `battle` / `boss` event
takes), so the monsters are the engine's battle models with their
animations, and a boss runs its script, music and phases. A fight's
**Battle stage** box (absent until ticked) picks the scene from the disc's
blocks that carry battle-stage streams and the stage from that block's
streams (the catalog's `stages` per scene, listed without filling the PROT
entry cache, and `stage_pick`, the one left-out `index` means), with the
`keep_object_1` box and a tint: three channels, `128` neutral, and a swatch
that is also a picker (the colour a mid-grey texel takes). Its **Fight on
this stage in 3D** starts the fight on the stage as set. **Card faces in
3D** on the Cards tab puts one of each pack card into the frame's collection
and opens the binder (`expansion_preview_cards`): the card faces the engine
draws, portraits included. Each mode instance on the Modes tab has **Play in 3D** (**Sit at the table in
3D** for a poker table or a card duel on a map, **Play on the map in 3D** for
a course): the preview builds the instance's map and enters it through the
play page's own mode entry (`play_pack_mode_enter`), so the table, its
seats, the opponents and the seat camera are the engine's, with the editor's
volumes off until the mode ends. Start leaves it; the next rebuild leaves a
mode the preview started by itself. The frame's world belongs to the workbench and is never a player's save. With no map open on the Maps tab, the pack's first map stands
in under the fight or the binder.

The frame reports its cost once a second (`frameMs`, the CPU time of one
page frame, its worst, and the display rate) beside the last build's time.
Closing the preview removes the frame, and with it the second engine and its
copy of the disc. The frame runs on the workbench's own main thread (a
same-origin frame shares its parent's), so it limits its own work: its loop
stops on a tab without the preview, while the dock is scrolled out of view and
through a painter stroke. While the picture stands it draws at most every other
display frame, and one that cost more than a display frame is followed by up to
three idle ones (the sim clock is wall time, so the world keeps its speed).
While the camera moves or an object is dragged it draws every display frame,
whatever one costs. The canvas draws at the size the frame shows rather than the
play page's 960 x 720. With **Auto** cleared only **Reload** rebuilds. The
palette's thumbnails share the thread and the GPU with the preview, so they are
drawn when no build is running, and their pixels are fetched after a fence
rather than waited for.

**Opening a map.** A change of map is sent at once and built in slices of
about 30 ms (`expansionMapSlices` in `play-app.js`, `envMeshSlices` in
`play-view-scene-build.js`): the map's preparation, the entry, then its meshes.
The entry itself is one slice. The editor answers between slices, the last
map's picture stays up, and the status line says how far the build is
(`xw-progress`). Messages that arrive meanwhile wait for the map
(`play-expansion-live.js`), and a later build replaces an earlier one that has
not started. Nothing of this touches the pack, which stays in the workbench.

A map opened before opens from what its last visit left. The engine keeps the
maps it prepared, up to 192 MB while the neighbouring maps are not prepared
(`PICKED_MAP_BUDGET`, `expansion_preload.rs`), and what it derived from their
draws for eight builds (`mesh_memo::KEEP_BUILDS`); a later visit derives the
dropped part again in slices. The frame keeps the uploaded meshes of the maps
left, by content key, up to 640 MB on a machine that reports 8 GB of memory or
more, 256 MB on one that reports 4 GB or nothing, and none below that
(`_parkEnvMeshes`). An edit's rebuild parks nothing.

### Editing in 3D

The **Edit** bar under the preview's head turns the picture into an editor.
**View** leaves it a picture (a click picks a tile, as above). The other
modes take the left button; the right drag turns the camera, and a click on
empty ground drops the selection.

The editor belongs to the Maps tab: on the Cutscenes, Battle and Cards tabs
the frame drops to **View** and the bar hides (`suspendEdit`), and back on
Maps both return as they were. While a mode other than **View** is on, and
under the editor camera in any mode, the field HUD - the party readout and
the passive-ability badges - stays off the frame (`set_editor_hud_hidden`),
so it never covers the map being edited; Test play shows it.

| Mode | Does |
|---|---|
| Select | A click picks the object under it - a prop, decoration, NPC, spawn, lamp, emitter, trigger, exit or encounter zone; Shift or Ctrl adds or takes away. The selection gets a gizmo: **Move** (two arrows for one axis, a square for both; dragging an object moves it), **Rotate** (a ring: props and decorations in 15-degree steps, NPCs and spawns by facing sector), **Scale** (a corner handle: props and decorations; a zone's corner resizes it). A drag snaps to the tile or to the 32-unit sub-tile grid (**Snap**); Shift places freely. **Duplicate** (Ctrl+D) copies the selection one tile over (a prop to the nearest free tile); **Delete** removes it. |
| Place | A piece from the catalog under the picture: a ghost of it (the [real model](#the-object-palette) for a mesh off the disc) follows the pointer snapped to the tile grid, red where it cannot stand (off the map or over void, another prop on the tile, a solid footprint over another solid one, a person on a wall block or another person). A click places it (one undo step) and keeps it armed; `R` turns it a quarter turn (`Shift+R` 15 degrees, `Shift` + wheel a quarter turn); Escape or a right click puts it away. |
| Sculpt | A ring cursor of the brush's radius rides the ground, an inner ring at its strength; `[` and `]` size it. A drag lays one stroke: raise, lower, smooth and flatten write a `stroke` along the drag (a click writes the single-point shape), flatten levelling to the height where the drag starts; ridge and ramp drag from one point to another (a ramp from the ground under its start to the ground under its end plus **Height**); plateau and noise drag a rectangle. |
| Paint | The tiles under the ring take a legend character: a terrain material's (named by the material) or any walkable style's. |

**The catalog** groups what can be placed: the
[object palette](#the-object-palette) for props, People (the pack's NPCs, then
the base scene's retail placements by what each first says) and Markers (spawn,
lamp, trigger zone, encounter zone, exit). A placed piece copies the pack's own
example where there is one (scale, solid, top, light, clip and line); a piece
off the palette is `solid` where the mesh catalog says so or the walk-through
hint would flag it.

**Keys.** With the picture focused in **Select**, `G` picks Move, `R` turns
the selection a quarter turn (`Shift+R` 15 degrees), `Escape` drops the
selection, and a drop where a piece cannot stand puts it back. Under the
editor camera the arrow keys nudge the selection a tile (a quarter tile with
Shift or the 32-unit snap) along the map axis whose direction on screen is
closest to the arrow, so they follow a turned camera; under Test play they
walk. In the painter, with its canvas focused, the arrows nudge
along its rows and columns. A select-tool drag or a paint stroke edits the
map and redraws the canvas only; validation, the 3D preview's in-place move
and the history hear of it once, on release. A nudge is `nudge` in
`expansion-workbench-layout.js` (an object that would leave the map stays)
and one undo step a press; its moves go to the frame in place.

Objects stand on the ground: the frame samples the heightfield `map_preview`
returns (with the terrain map's `origin` and `step`) the way
`Heightfield::sample_world` does, or a tile map's floors from the overlay.
A prop moved onto a tile that holds another prop keeps its own tile and
reaches over with its `offset` (one prop a tile); NPCs and spawns stand on
whole tiles; zones move by whole tiles.

**Nothing in the frame writes the pack.** A finished drag is a message to
the workbench (`xw-transform` with each object's new world pose, `xw-sculpt`
with the shape, `xw-paint` with the tiles), which writes the map definition
the painter edits, one page-history step a drag (`ctx.commit` before and
after it), so the edit shows in the painter, its forms and the TOML at
once and `Ctrl+Z` takes it back from either view. The rebuild takes about a
second on a big map, so the frame draws a **proxy** until it lands: the objects' boxes at
their new poses (the start pose faint), the sculpted ground as a patch at
its new heights - the stroke run over the frame's copy of the heightfield
(`play-view-editor-gizmos.js` repeats the format's stroke kernels for this
only), tinted by which way it moved - and the painted tiles tinted.

The painter shares the selection: in its **Select** tool a drag on empty
ground draws a box that selects what it holds, Shift adds, a drag on one
object of several moves them all, and Delete and Ctrl+D act on the whole
selection.

**Layout.** With something selected, a **Layout** row joins the Select bar,
and the painter's selection box carries the same row
(`expansion-workbench-layout.js`, pure edits of the map, one undo step
each). Positions are tile units, the object's tile plus its offset; an
object with an `offset` (props, decorations, lamps) keeps a fraction of a
tile in it, NPCs and spawns stand on whole tiles, a zone moves by whole tiles.

| Button | Does |
|---|---|
| Snap | Each selected object onto its tile centre (offset X / Z zero). |
| Align rows / Align cols | The selection on one row or one column: the middle of theirs. |
| Spread across / Spread down | Three or more objects spaced evenly between the outer two, in their order. |
| Repeat | **Count** copies of the selection in a row, **Step** tiles apart (across, down). |
| Fill between | Two selected objects: copies of the first so that **Count** stand evenly from one to the other, both ends included - six pillars along a wall from the first and the last. |
| Mirror L-R / Mirror T-B | Across the map's middle column or row; a prop's yaw and an NPC's or spawn's facing turn with it, a patrol is mirrored. With **as copies** (the default) the originals stay, and one on the axis itself is not copied. |

One prop a tile: a prop is never moved or copied onto a tile another prop
holds; it stays, and the row's account says how many stayed.

The undo seam is `snapshot` and `refresh` in the editor's `api`
(`expansion-workbench-gizmos.js`, `mountMapEditor`): they close the page
history's step around each 3D edit (`ctx.commit`).

### Cost on a big map

Measured headless (Chromium with SwiftShader, the software GL, on the real
disc) on the largest map the format allows: 120 x 120 tiles, walls round the
edge and a wall pillar every 8 tiles, and a scatter brush at density 0.6 over
its top half - 1152 draws. The sample pack's atrium (29 x 13) is the small case.

| Step | Atrium | 120 x 120 |
|---|---|---|
| `map_preview`, `validate` (in the worker), `export_bundle` (each rebuild, in the worker) | - | 20 - 100 ms, 26 - 127 ms, 66 - 321 ms |
| Painter redraw on a hover | - | 1 - 6 ms |
| Hot reload, native build of the same call (`big_map_reload_cost`), of which the coplanar pass | - | 0.92 s, 0.30 s (2.5 s, 1.8 s with the bucket walk) |
| Hot reload, the page's GL upload after it (`PlayView._rebuild`) | - | 0.4 s |
| One preview frame: sim, scene sync and draw list, no GL | - | 4 ms |
| One preview frame under SwiftShader, `gl.finish` included | - | 46 - 244 ms |
| Editor overlay | - | 15 357 vertices |

The ranges are the same steps on an idle and a busy machine. Every
workbench-side step stays a few frames long, so painting a big map stays
live. The hot reload rows are the whole build in one call; the page runs an
edit's rebuild [in slices](#the-3d-preview) and
[keeps what the edit left alone](#play-here). The
largest part of a whole build is the scene build's cross-draw coplanar pass
([`renderer.md`](../subsystems/renderer.md#coplanar-surfaces-retails-ordering-model-the-ports-depth-policy)):
94 006 planes, each bucketed under 81 keys of a normal-and-distance
straddle. Walked bucket by bucket it sorted 7.6 million entries and met the
ground's tiles again in every bucket of the straddle (1.8 s natively, 12 s
before the in-bucket sweep). The pass now gathers each normal key's planes
once (`coplanar_draws::grouped_pair_hits`): two planes share a bucket of a key
exactly when their distance quanta along it are at most two apart, so a pair
is met once per key, cut on both in-plane axes, and the hits sorted by the
bucket the walk would have met them in give its order - the same pairs, the
same offsets, in 0.3 s. The headless **frame** is GL fill on a software
rasteriser, which the throttles above keep off the editor's input; a hardware
GPU draws the same 1152 draws in a few milliseconds.
`play_expansion_live::tests::big_map_reload_cost` (ignored, disc-gated)
builds the same map natively and splits the reload into the engine's map
entry and the page's scene build.
`isles_map_entry_cost` does the same for the Lantern Isles maps, with a hash of
the arrays the page uploads, which the grouped pass leaves unchanged on every
map. The pass's share of each entry:

| Map | Coplanar pass, bucket walk | Grouped | Page build after |
|---|---|---|---|
| Thornwood (262 087 planes) | 4.9 s | 1.1 s | 3.1 s |
| Village, beach, grotto | 0.7 - 0.9 s | 0.2 - 0.3 s | 0.8 - 0.9 s |

On Thornwood what remains of the build is spread out: the plane summaries
(0.7 s, the meshes' own planes), the rest of the scene build (1.4 s) and the
uploaded arrays (1.5 s), beside 0.8 s of engine map entry.

## Sharing

**Open .lxpack** and a drop anywhere on the page (an `.lxpack`, or a pack
folder) go through `import_bundle`, which runs the
[import gates](../formats/expansion-pack.md#sharing-and-trust) before
anything is parsed; a refusal names its gate and what it means ("It needs a
newer engine than this one", "Packs are data only: ..."), and the pack you had open stays
open. A folder drop is walked with the File and Directory
Entries API and loads like **Open folder**; a dropped disc image is pointed at
the disc picker.

**Share** opens a panel over the pack:

- **Identity**: the cover (set from a PNG, stored as `assets/cover.png`),
  the version, authors, the pack format and minimum engine against this
  engine, and each dependency as parsed. The Pack details page edits the fields.
- **Compare with an older .lxpack**: the
  [diff](../formats/expansion-pack.md#diff-and-changelog) file by file and
  entry by entry, each changed field with its old and new value, the bump it
  calls for with a button that sets the suggested version, and an editable
  changelog draft to copy or put at the top of `CHANGELOG.md` (which then
  ships in the next export).
- **Download sources (.zip)**: the editable tree under one `<id>/` folder,
  deterministic; unzipped, **Open folder** reads it back.
- **Add to play library** stores the bundle as an installed pack and makes it
  active; **Play** is Play pack.

## Play here

**Play this map** plays the map the Maps tab is on in a play tab, for an
edit-and-look loop with the game's own controls (the native window's twin is
`--expansion-watch`, [below](#native-hot-reload)). It posts the bundle on
BroadcastChannel `legaia-expansion-live` as `{ type: "reload", nonce, id,
map, bytes }`; a play tab whose active pack has that id hot-reloads it in
place (`PlayView.reloadExpansion`, the preview's call) and answers `{ type:
"reloaded", nonce, ok, map, reentered, ms, errors }` - on the map it was on,
with the player where they stood. With no answer the bundle goes to the
hand-off slot below and a play tab opens as
`play.html?expansion=1&map=<id>`, which enters that map once the pack loads.
The opened tab is `play.html?expansion=1&lib=<id>&map=<id>`: the bundle went
into the pack library first (below). With **Live** ticked every edit goes to
the open play tab as it is made.

**What a rebuild keeps.** A rebuild runs the whole map entry, and each pass
takes what an earlier build made when its input is the same (`MeshMemo`,
`crates/engine-scene/src/mesh_memo.rs`). Every key is the content
the result is made from, so a kept result equals a fresh one:

| Kept | Key |
|---|---|
| A terrain tile's mesh | The corner heights, paints and blend palettes it reads |
| A mesh's uploaded arrays, occluder triangles, fog split and lamp samples | Its bytes, and the VRAM texels and palettes it samples |
| The terrain surface | The heights and paints; an edit computes the samples within reach of what changed |
| A sculpt stroke's effect | The samples within the stroke's reach; the others keep their height |
| A tile's baked decorations | The meshes baked into it, their poses and the ground under them |
| A mesh's resting shape | The mesh, its turn and its scale |
| The pairs of the coplanar pass | The draws; the search runs again only for planes near a draw that changed |
| A pack file's compressed bytes in the exported bundle | The file's bytes |

A painted tile can change more than itself: scatter is drawn from one random
sequence over the brush's tiles, so a tile that joins or leaves the brush moves
the pieces after it, and their cell meshes are baked again. On Thornwood one
repainted tile changes 114 of 424 draws this way.

`play_expansion_live::tests::a_run_of_staged_edits_builds_what_a_fresh_page_builds`
(disc-gated) runs random paints, strokes and undos on four maps and compares
each result - the uploaded arrays, the overlay, the collision grid and the
frame cost table - with a fresh process that opens the edited pack.

A moved prop, NPC, spawn or lamp does not rebuild. An animated prop's model is
composed by the engine each frame, so its move goes to the engine's placement
too (`expansion_move_prop_draw`).

The sample pack's largest maps in the browser, hardware GPU, on a loaded
machine (the `--fast` bundle; medians of three runs):

| Step, to the picture showing it | Thornwood | Village | Grotto | Beach |
|---|---|---|---|---|
| Open for the first time | 3.3 s | 1.9 s | 1.4 s | 1.1 s |
| Open again | 0.6 s | 0.5 s | 0.6 s | 0.4 s |
| Longest single stretch an opening holds the page | 0.17 s | 0.10 s | 0.11 s | 0.10 s |
| Repaint a tile | 0.9 s | 1.0 s | 0.7 s | 0.8 s |
| Undo the repaint | 0.9 s | 0.9 s | 0.7 s | 0.8 s |
| Sculpt a stroke | 0.9 s | 0.7 s | 0.6 s | 0.8 s |
| Longest single stretch an edit holds the page | 0.08 s | 0.07 s | 0.07 s | 0.08 s |
| Display gap while orbiting | 33 ms | 31 ms | 26 ms | 26 ms |
| Display gap while panning | 32 ms | 31 ms | 28 ms | 26 ms |
| Display gap while zooming | 32 ms | 27 ms | 25 ms | 22 ms |

Beach is measured with `geometry = "keep"` over `town01`. The preview's script
takes 5 to 9 ms of an orbiting frame; the rest of the gap is the GPU, which
other programs share on this machine (44 to 87% busy when sampled).

**What a frame draws.** The standing placements' blended prims share one vertex
buffer (`webgl-tmd-blend-pool.js`) and one sorted index list, so the frame draws
them in runs of one blend mode instead of one call for each prim and placement.
PSX rasterisation keeps the separate draws. The order is a function of the
camera, the placements and the shadows between them, so while none of them
moves the frame draws from the list already on the GPU. Placements wholly off
the screen are left out of the sort. A turning editor camera keeps one order
until it has turned 6 degrees or 250 ms have passed (`_turnBatches`), so where
two blended prims change places the picture can be a moment behind: up to 0.4%
of the pixels in a test turn. The first frame of a camera that stands sorts
exactly. The play page sorts every frame.

The opaque meshes are drawn twice, in the scene pass and in the depth pre-pass
of the ambient occlusion. Their vertices carry the corners of their primitive
for the retail draw rules, so no two triangles share one, and Thornwood runs the
vertex shader 3.2 million times a pass. On a clean frame the shader reads those
corners only near the camera. After a map opens, `webgl-tmd-weld.js` merges
equal vertices a few meshes a frame, which leaves about 36% of them, and a mesh
whose box is clear of the near limit draws from the merged list. PSX
rasterisation and the overworld draw the lists as uploaded. The corner words
themselves (52 of a vertex's 92 bytes) are sent by the first draw that reads
them.

**What the painter draws.** The tiles are a layer of their own, and a tile is
painted again only when its character, tier, walls, void or slope changed
(`tileLayer` in `expansion-workbench-map.js`), so a brush stroke costs its own
tiles on a map of any size.

[`workbench-work-web.mjs`](../../scripts/ci/workbench-work-web.mjs) holds this
by counts on Thornwood: draw calls and bytes a frame, the share of vertices
left once merged, blend orders made and display frames left out by a turning
camera, index bytes sent under a still camera, bytes and meshes sent by a first
and a second opening, meshes sent and painter fills for one repainted tile, the slices
a map opens and an edit rebuilds in, rebuilds for moved props, and pictures the
page reads back while it waits. It needs the disc and a built bundle, and is a
gate of `full-gate.py`.

### Native hot reload

The native window reloads the pack it was started with in place: `End`
(`HostHotkey::ReloadPack`) re-reads `--expansion`'s folder or bundle, and
`--expansion-watch` polls the pack's files every 200 ms (no file-system
notification dependency) and reloads once a change has held still for 120 ms,
so an editor's save-and-rename lands as one reload. A worker thread reads and
checks the pack and prepares the map (`stage_expansion_reload`) while the game
plays on; the window's thread then swaps it in. A newer change replaces a
reload under way. The reload is the page's: the validator first (a pack with an error is refused and the running
pack stays), the one activation path, then the map re-entered seated where
the player stood (`SceneHost::expansion_reload_seat`, the reading both hosts
take), the follow camera's framing kept, no banner and no entry fade, and the window's scene
render state rebuilt. In a fight, a screen or one of the pack's cutscenes it
waits and is retried: re-entering under a cutscene dropped the run, so the
camera snapped from its shot to the follow framing and the scene never
finished (the sample's `tower_intro` arrival, watched with the workbench's
arrivals on). Both
hosts word the outcome through `hotkeys::pack_reload_notice`; on the play page
`End` reloads the library's copy of the active pack the same way.

## Persistence and the play hand-off

The working pack autosaves to IndexedDB database `legaia-expansion-workbench`,
store `autosave`: key `current` holds `{ json, label, savedAt, tab, edited,
clean }`, key `source` the tree or bundle it was loaded from. `edited` says
whether the pack differs from what was opened or last downloaded, and
`clean` holds that baseline while it does. A returning visitor who loads a
disc is offered the pack back: an edited one as unsaved changes to resume (a
discard asks first), an unedited one as "pick up where you left off". A
resume reopens the tab it was on and keeps the **unsaved changes** mark. A
record without `edited` counts as edited. Every access is wrapped; without
storage the page still works.

**Play pack** (and Play here with no play tab open) exports the bundle
and installs it in the play page's pack library below - an older version
under the same id replaced, the pack made active - then opens
`play.html?expansion=1&lib=<id>`, which plays the library's copy once its
disc is up through `LegaiaRuntime::load_expansion`, the same call as its own
*Install a pack* file input ([`browser-host.md`](../subsystems/browser-host.md)).
The bundle is also written to the older hand-off slot (database
`legaia-expansion`, store `packs`, key `play`, `{ id, name, version, bytes,
savedAt }`), which a play page opened as plain `?expansion=1` reads.

The play page's **installed packs** (`site/js/play-pack-library.js`) live in
the same database and store, so neither side bumps its schema version: key
`lib:<id>` holds `{ id, name, version, authors, description, requires,
conflicts, bytes, cover, installedAt }` and key `active` the active pack's id.
Each row runs the format's dependency check against the rest of the library
(`LegaiaRuntime::expansion_library_check`, over
`manifest::check_dependencies`) and lists an unmet requirement and a conflict
with an installed pack, the active one in red; several enabled packs play as
one composed set ([one active pack](../formats/expansion-pack.md#one-active-pack)). Installing (the file
input, or a drop on the expansion card) reads the bundle through the import
gates with `LegaiaRuntime::expansion_bundle_info` / `expansion_bundle_cover`,
replaces any version installed under the same id, and plays it; the list shows
each pack's cover, version and authors with Enable and Remove, and marks the
pack the engine has loaded as on. Nothing loads a pack on its own: with no
`?expansion=1` hand-off every visit starts with the original game, without a pack, and
only a row's **Enable** turns a pack on (its maps and custom game modes then
join the Scenes list as a section marked experimental); **Disable** turns it
off. Every load re-reads the stored bytes
through the engine, never trusting the stored copy.

## The example pack

`site/_gen.py` writes `site/packs/<id>.json` for each id in `EXAMPLE_PACKS`:
`{ id, files: [{ path, text } | { path, base64 }] }`, every file of
`packs/<id>/` in path order. The page loads it the way it loads a picked
folder. The packs are the project's own content; the file is generated, not
committed.

## Tests

- `crates/web-play/src/play_expansion_live.rs` (`play_expansion_live::tests`,
  disc-gated): the hot reload is the play page's own build - entering the
  The sample pack atrium twice uploads the same scene arrays, a reload keeps the
  player's seat and uploads exactly what a fresh entry uploads, an edited
  tile shows in the overlay the engine reads back, a reload waits as busy
  while the card binder is up or a fight is armed, and a pack with an error
  leaves the running map alone; a reload and a quiet arrival draw no entry
  fade and leave no pad hold, where an arrival draws both. Disc-free: a
  reload with no disc refuses.

- `crates/web-expansion/tests/sample_pack_round_trip.rs` (disc-free): the sample pack
  loads, validates clean and exports its own bytes; an edit to a monster and a
  map round-trips through the bundle and touches only those two files; the
  tower map's preview shows the corner rule; the XP chart and the dialog check.
- The same file, sharing (disc-free): a sample-pack `.lxpack` imported and
  exported again is the same bytes, and its sources zip holds every file; an
  empty section file survives the round trip; cutscene and audio edits reach
  the export; refused imports name their gate; the diff against an older
  bundle counts, bumps and drafts the changelog.
- `crates/web-expansion/tests/disc_catalog.rs` (`LEGAIA_DISC_BIN`): the catalog
  lists, the sample pack with no coordinate error on the real disc, the tower scene's
  geometry pack, the preview with the base scene's ladder.
