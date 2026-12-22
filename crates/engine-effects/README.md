# legaia-engine-effects

The engine's effect kernels that never touch `World`: the battle action's
effect-script walk, the effect ribbon and the render-mode-4 emitters, the
summon creature's effect scene, the PROT-0900 screen-effect widgets, the
object-effect table and a move-VM part's motion block. Free of wgpu, winit and
cpal, so it builds for native and `wasm32` alike.

`legaia-engine-core` owns the composition - `World`'s cast / move-FX scene
graph, the field VM's screen-effect ops and the battle animation tick.
Consumers name the kernels here directly (`legaia_engine_effects::summon`).

## Scope

A module moves here when its whole dependency closure inside the engine is in
this crate, `legaia-engine-vm`, or the other `World`-free crates below
`engine-core` (`legaia-engine-battle-vm` for the battle actor and action
types, `legaia-render-kernels` for the shared colour word). It does not depend
on `legaia-engine-battle`: the summon catalogue names its creatures off
`legaia_actor_formats::summon_creatures`. Doc links that point
back up at `engine-core` are plain code spans, since rustdoc cannot resolve a
link into a dependent crate.

## Modules

- `action_effect_script` - the battle action's 8-byte **effect-script** record
  walk (`FUN_801DEA50`): frame gates, facing rotation via `engine-battle-vm`'s `RetailRotationLut`
  (the `0x80070A2C` trunc-sine pair), the move-power record index, and the
  target band the terminator's homing seed sweeps. Driven per battle frame by
  `World::tick_battle_animations` over each actor's committed clip
  (`MonsterAnimation::effect_script`); spawns drain via
  `World::drain_battle_effect_spawns`.
- `effect_ribbon` - the battle effect-**ribbon** geometry generator
  (`FUN_801CFA48`): a seeded random walk emitting six vertices per step with a
  tapering radius, plus the packet-chain layout its render half consumes.
  Geometry only; the GPU emit is render-track.
- `effect_default_arm` / `effect_sprite_arm` - the render-mode-4 emitters
  as per-frame meshes.
- `summon` - the Seru-magic summon scene-graph driver over the stager
  overlays' move-VM part records (an engine stand-in render; the retail
  player summon draws as an ordinary battle actor - see the module docs).
- `screen_fx` - the PROT-0900 screen-effect widget family (iris mask,
  sprites, panels, letterbox) the field VM drives.
- `battle_intro_parts` - the field-to-battle transition's own parts: the
  draw-kind-4 move-VM parts the transition init `FUN_801CE8CC` seats beside
  each style, ticked and drawn the way the field actor list does every part.
- `object_effect` - the `0x80083FF8` object-effect table.
- `part_cost` - what a battle move-VM part costs the frame that runs it, by the
  branches it takes: tick, seating, list walk and unlink.
- `part_motion` - a move-VM part's motion block between steps.
- `part_shatter` - the shatter gate on an effect part's model draw
  (`FUN_8001ADA4`'s `+0x7A` test into the shatter renderer `FUN_80029888`).

## See also

- [`docs/subsystems/effect-vm.md`](../../docs/subsystems/effect-vm.md)
- [`crates/engine-core`](../engine-core/README.md) - the `World` side.
