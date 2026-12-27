# Engine: the hosts

Part of [the engine reimplementation](../engine.md): the desktop and browser hosts and what they share.

Three interactive hosts run one engine. None of them carries a second implementation of the game: each hands the engine a PSX pad word, ticks it, and draws what it reports.

```mermaid
flowchart LR
    subgraph hosts ["hosts"]
        PW["play-window<br/>(native, wgpu + cpal)"]
        PP["play page<br/>(WASM, WebGL + WebAudio)"]
        MP["minigames page<br/>(WASM)"]
        HL["headless: play, replay,<br/>parity oracles, tests"]
    end
    subgraph shared ["shared engine"]
        BS["BootSession<br/>engine-session"]
        SCR["engine-screens"]
        W["World + SceneHost<br/>engine-core, engine-scene-host"]
        MG["minigame rules<br/>engine-minigames"]
        UI["draw kernels<br/>engine-ui"]
    end
    PW --> BS
    PP --> BS
    HL --> BS
    PW --> SCR
    PP --> SCR
    BS --> W
    SCR --> W
    SCR --> UI
    PW --> UI
    PP --> UI
    MP --> MG
    MP --> UI
    W --> MG
```

| Host | Crate | Renders through | Notes |
|---|---|---|---|
| Native window | `engine-shell` (`legaia-engine play-window`) | `engine-render` (wgpu) | With no subcommand, `legaia-engine` runs a launcher that remembers the disc, edits the enhancement options and starts `play-window` on *Play*. |
| Browser play page | `web-play` (`runtime.rs` + `play_*.rs`) | the site's WebGL renderer | Runs the same `SceneHost`; see [The browser host](#the-browser-host). |
| Browser minigames page | `web-minigames` | the site's WebGL / canvas modules | Drives the minigame rules engines directly, outside a scene. |
| Headless | `engine-shell` (`play`, `record` / `replay`, `scenarios`), `parity`, test binaries | none, or an offscreen renderer | Same `BootSession`; this is what the oracles and replays measure. |

A feature wired into one host and not another is a defect class of its own. The [host-drift](../../tooling/host-drift.md) gates police it.

## The browser host

`legaia_web_play::runtime::LegaiaRuntime` owns a real [`SceneHost`](../../../crates/engine-scene-host/src/scene_host.rs), so the browser executes the same field / event VM, free-movement controller, floor sampler, NPC motion VMs, interaction probe and inline-dialogue runner as the native window. The per-frame contract is small: hand the engine a pad word, tell it the camera azimuth (so the d-pad remaps camera-relative), tick it, draw what it reports. Rendering goes through the site's shared WebGL TMD renderer rather than `engine-render`'s wgpu path.

It reaches field and town scenes (map, player, NPCs, doors, dialogue), live battles (`play_battle*`), the title and opening chain (`boot_title`, `play_cutscene`, `play_fmv`), the pause menu and shops (`play_menu`, `play_shop`), the minigames (`play_minigames`, `play_fishing`) and audio (`play_bgm`, `play_sfx`, `play_xa`). Each screen is drawn from engine state through the shared `engine-ui` builders.

Three responsibilities fall to any host that enters a scene without a door to arrive through - the browser's scene picker is the case that exists:

- **Seating.** A picker entry seats the party where the disc's doors land them. Both hosts' scene selectors call `SceneHost::arm_picker_story_entry` before entering a picked scene (the page's `enter_field`, the native `--scene` entry and `F12` Scenes page): a scene with an [entry beat](picker-arrivals.md#selector-entry-beats) seats on that arrival, every other scene takes the first ranked door arrival its walkability grid accepts (`SceneHost::arm_picker_entry_seat`, which the viewer's live preview calls directly). See [Picker door arrivals](picker-arrivals.md#picker-door-arrivals) for the rule. A scene no door leads into, or whose every arrival is rejected, falls back to the cold seat below.
- **Story state.** A pick has no playthrough behind it, so both hosts' selectors stage it through `World::stage_picker_entry`: a field scene takes the free-roam baseline (`seed_free_roam_story_baseline`: the entry-window BGM pause dropped, the story-twin flags of `FREE_ROAM_TWIN_SEEDS`), and an overworld pick takes the flag half alone (`seed_picker_story_flags`).
  Every pick but the pre-departure ones (`PRE_DEPARTURE_PICKS`: the opening, `town01`, `town0b`) also raises Rim Elm's departure flags `0x147` (the Mist attack) and `0x141` (the village tree revived), which are set in retail on every visit after the village.
  They matter on the way back: `map01` `P2[0]` enters `town0c` with no flag test, and `town0c`'s Genesis Tree (`P1[41]`) runs out of the hide box into the plaza only while `0x141` is set, beside the south gate's `0x147` + `0x141` test. Disc pin: [`rim_elm_tree_picker_routes_disc.rs`](../../../crates/engine-scene-host/tests/rim_elm_tree_picker_routes_disc.rs).
- **The cold seat.** `enter_field_scene` seeds the player at the retail cold-boot spawn (`FIELD_COLD_SPAWN_XZ`), which is authored for `town01`, the one scene retail cold-boots into. Every other scene expects a door warp to override X/Z. `World::resolve_cold_field_spawn` then resolves a cold entry:
  - the retail seat is kept only when it is standable, inside the scene's **largest** connected walkable component (4-connected flood fill over the 64-unit sub-cell lattice: walk-visible floor, clear of the wall bits), and not a `.MAP` kind-0 teleport tile;
  - otherwise the spawn relocates to a kind-0 door-arrival destination inside that component, or to the component's centroid. A warp arrival still overrides X/Z afterwards.
  - Hosts seating a player by hand should also avoid gate-1 walk-on trigger tiles (`SceneHost::tile_has_walk_on_trigger`): the first tick would run it and warp to another scene.
  - If an entry-spawned record ends with the player parked inside a wall (a first-visit record's `MoveTo` choreography, e.g. izumi's spring), the helper-context teardown moves them back to the resolved spawn (`World::step_helper_contexts`).
- **Framing.** Both hosts run the engine's retail follow camera ([`camera_view`](../../../crates/engine-world-views/src/camera_view.rs)) and neither culls geometry. A wall or roof between the lens and the player is handled by the camera-occlusion fade, which the browser stages through `play_occlusion_fade`.
