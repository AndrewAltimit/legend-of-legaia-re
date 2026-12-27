# legaia-engine-scene-host

The scene host: the one owner of a running `World` and the disc index it
loads from. `engine-core` holds the `World` and everything that reads or
writes it; this crate is what a host drives that world through - enter a
scene, tick it, drain what the tick queued.

## Contents

- **`scene_host`** - `SceneHost`, which owns the `World`, the `ProtIndex`,
  the loaded scene and its model bank, and:
  - enters field, world-map and battle scenes (`scene_entry`): resources,
    placed objects, walk-on triggers, the entry seat, the battle inputs the
    loader reads off the disc, the FMV hand-off;
  - seats a scene-picker entry on a door arrival into the picked scene
    (`arm_picker_entry_seat`, both hosts' picker), falling back to the
    cold-entry seat when no door leads in, with a reviewed seat for the
    scenes that rule fails (`PICKER_SEAT_OVERRIDES`);
  - ticks a loaded scene and routes what the tick raised: door warps and
    minigame warps, dialog, BGM through the host's `BgmDirector`, sustained
    SFX, the battle stage and intro inputs;
  - registers the effect-model library in the global pool (`effects`) and
    builds the player's rig mesh (`player_rig`);
  - adds the field-overlay strings to the submode screens' line lists
    (`submode_lines`: the code lock, the flag window, the coin counter).
- **`draw_mode_walk`** - the GPU draw mode each textured packet of a battle
  frame's ordering table leaves behind, read by the untextured packets that
  bring none (the weapon trail's bands).
- **`expansion_preload`** - expansion-pack maps prepared ahead of their
  entry: `PreparedMap` (everything the entry builds off the disc and the
  pack alone, the scene's resource build included), the bounded cache
  `MapPreloader` every entry fills, and the background preparation of the
  maps an entered map's exits lead to (a worker thread natively, idle-tick
  phases on the browser build). Reads no `World`; a map entered from it plays
  as one built cold
  ([`expansion-pack-maps.md`](../../docs/formats/expansion-pack-maps.md#load-time-and-preparing-maps-in-advance)).
- **`resume`** - where a loaded save resumes and where a New Game starts:
  the scene-entry choreography both hosts run, and the card-load seam
  (`CardLoadHost`).
- **`scene_live`** - the headless live-scene preview the viewers animate: a
  scene entered through the real `SceneHost` and ticked with no pad.
- **`battle_link_census`** - what a battle frame links into its ordering
  table, counted from world state (the stage, the grid, each posed body, the
  ghosts, the shadows, the effects) over geometry built once a fight off the
  disc; the count the battle frame cost prices from, the same on every host
  ([the census](../../docs/subsystems/battle-stage-camera/frame-cost-census.md#the-census)).
- **`disc_readers`** - the PROT reads that feed parsed tables to kernels at
  scene entry (the battle tutorial script, the field MAN encounter table).
- **`fishing_venue`** - the fishing venue's floor and per-frame tick read off
  the host's world and loaded scene.
- **`place_name_banner`** - the MAN loader's place-name balloon
  (`FUN_8003AEB0`'s tail): the scene name off the MAN, the banner seated when
  `PLACE_NAME_BANNER_FLAG` is armed, the flag cleared, and the leading flag writes
  a scene-entry record makes. Its only callers are this crate's scene load
  and entry tick.

## Crate boundary

A rule that reads or writes `World` without the loaded scene or the disc
index stays in `engine-core`: the tick, New Game seeding (`engine-core::new_game`), the
player-rig source (`World::player_rig_source`). What
this crate adds is the part only the scene's owner can do - reading the disc
at entry, swapping scenes, handing events to the host's audio. The `World`
fields it seeds at entry are public for that reason.

## Layering

```text
engine-shell / web-play / web-viewer          hosts
engine-session, engine-screens, parity          host-shared top
engine-menu-runtime                             the pause menu over World
engine-scene-host                               SceneHost, resume, live preview
engine-core                                     World, the tick, battle loop
engine-scene, engine-* kernels                  World-free rules + scene loading
```

Nothing in `engine-core` names this crate. The hosts, `engine-session`,
`engine-capture`, `engine-screens`, `engine-menu-runtime` and `parity` hold a
`SceneHost`.

## Tests

`tests/*.rs` are mounted into the library's unit-test target (`src/lib.rs`,
`mod integration`) rather than built as an integration binary, so a test
build compiles the crate once; select a file by module path
(`cargo test -p legaia-engine-scene-host --lib integration::foo::`). These
are the engine's scene-level chains, a scene entered and ticked off the disc,
so most of them read a disc and skip and pass when `LEGAIA_DISC_BIN` is
unset.

## Where the behaviour is documented

| Topic | Page |
|---|---|
| Architecture, frame model, hosts | [`engine.md`](../../docs/subsystems/engine.md) |
| Scene bundles and the asset loader | [`scene-bundles.md`](../../docs/formats/scene-bundles.md), [`asset-loader.md`](../../docs/subsystems/asset-loader.md) |
| BGM routing and the cold scene entry | [`audio.md`](../../docs/subsystems/audio.md) |
| Cutscenes and the FMV hand-off | [`cutscene.md`](../../docs/subsystems/cutscene.md) |
| Battle entry from the field | [`battle-round-loop.md`](../../docs/subsystems/battle-round-loop.md) |
