//! Field props + triggers: prop colliders and bank, walk-touch records, the scene's move-VM stager tables, boss stagers, live field effects and the resolved cold spawn.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

use super::*;

/// Field props + triggers: prop colliders and bank, walk-touch records, the scene's move-VM stager tables, boss stagers, live field effects and the resolved cold spawn.
#[derive(Debug)]
pub struct FieldPropState {
    /// Static prop colliders, one per placed object of the scene's field
    /// `.MAP` object grid - the engine's source for the **actor-collision
    /// arms** of the movement probe (retail `FUN_801CFC40`). Installed at
    /// field-scene entry from
    /// [`legaia_engine_scene::scene::Scene::field_object_placements`] (each placement's
    /// [`collider_x`](legaia_scene_formats::field_objects::Placement::collider_x) /
    /// `collider_z` = spawn position + the record's collision-footprint
    /// offset, live-verified against the spawned static actors of catalogued
    /// captures), with each bound placement's class bits decoded from its
    /// bind record's spawn prologue. **Solid by default** - retail's placed
    /// props always enter the collision candidate list (`FUN_801CF754`)
    /// unless their script sets `+0x10 & 3`; a closed door blocks the player
    /// until its touch pass runs `31 00`.
    pub colliders: Vec<FieldPropCollider>,
    /// The cold field-entry spawn `(x, z)` the scene host resolved at entry
    /// ([`crate::world::World::resolve_cold_field_spawn`]) - a standable, reachable spot in
    /// the scene's largest walkable component. Kept so the helper-context
    /// teardown can re-seat the player here if a partially-executed spawned
    /// record left them inside a wall (see [`crate::world::World::step_helper_contexts`]).
    /// `None` outside field scenes.
    pub resolved_cold_spawn: Option<(i16, i16)>,
    /// Per-scene bank of placed-prop animation + interaction runtimes (the
    /// door swings, the searchable cupboards), keyed by the placement's
    /// footprint-anchor tile. Built at field-scene entry
    /// ([`legaia_engine_scene::field_env::PropAnimBank::build`]); clips advance every field
    /// tick, and a touched / interacted prop's bind record runs through the
    /// field VM ([`crate::world::World::start_prop_interaction`]).
    pub bank: legaia_engine_scene::field_env::PropAnimBank,
    /// A prop the movement probe touched this tick (the `FUN_801CFC40`
    /// static-arm hit whose result bit `4` the locomotion auto-posts through
    /// `FUN_801D5B5C`): the anchor key of the touched [`crate::world::FieldPropState::bank`]
    /// entry. Drained by [`crate::world::World::tick_prop_interactions`], which starts the
    /// record's field-VM run.
    pub pending_touch: Option<(u8, u8)>,
    /// The placement a prop record raised the touched mark on (`B1 <id>
    /// 08`, `+0x10 |= 0x100`), whose conversation the context runner
    /// `FUN_80039B7C` steps once the prop's own run lets go: a shop
    /// counter's bind record hands the button press across the counter to
    /// its keeper (`dolk2` P0[26..=28] for P1[11..=13]). Drained by
    /// [`crate::world::World::step_prop_interaction`].
    pub proxy_talk: Option<u8>,
    /// Per-placement walk-touch events, keyed by placement `slot`: the
    /// placements whose script holds a warp or a player teleport ([`legaia_engine_field::man_field_scripts::placement_walk_touch_event`]),
    /// with the placement's spawn position as the contact-box centre. The
    /// locomotion's per-step touch dispatch (`Self::check_field_walk_touch`)
    /// posts these without a button press while the actor's live flags are
    /// off the touch class - retail's `FUN_801d5b5c` auto event post on the
    /// static-entity collision arm.
    pub walk_touch: std::collections::BTreeMap<u8, ((i16, i16), WalkTouchEvent)>,
    /// For each `.MAP`-object door bind ([`crate::world::World::install_trigger_walk_touch_with_records`]),
    /// the **flat** MAN record index the object's script is. A door record is a
    /// field-VM script whose opening `SysFlag.Test` chain selects the arm that
    /// runs, so the effect is re-resolved against the live story flags at
    /// contact time ([`legaia_engine_field::man_field_scripts::resolve_walk_touch_event`])
    /// rather than frozen at scene load; the `field_walk_touch` entry keeps the
    /// structural decode as the fallback.
    pub walk_touch_records: std::collections::BTreeMap<u8, usize>,
    /// Walk-touch edge latch: the slot whose contact box the player currently
    /// stands in, so a sustained press posts its event once (retail gates the
    /// per-step post on the player's `+0x10 & 0x80000` engaged flag, cleared
    /// by the dialog SM teardown - the engine latches per contact instead).
    pub active_walk_touch: Option<u8>,
    /// The **arrival bracket**: walk-touch binds a teleporting record made
    /// collision- and touch-exempt for the player's arrival, each with its
    /// contact centre. A lift record names its partner object with a
    /// cross-context `B1 <obj> 00` (`+0x10 |= 1`, the `flags & 3` filter
    /// `FUN_801CF754` / `FUN_801CF9F4` apply) before the walk-off and a
    /// `B2 <obj> 00` after it (`tower` P0[2] brackets P0[3]); the landing
    /// stands on the partner's platform, so without the bracket the first
    /// step off it re-fires the partner and rides straight back. An entry
    /// clears once no probe point of the player reaches its contact box -
    /// the player is off the platform, as after retail's `B2`.
    pub arrival_exempt: Vec<(u8, (i16, i16))>,
    /// How far each placed object's collider rows have been carried from
    /// their `.MAP` seat to follow the object's actor, keyed by the flat
    /// partition-0 record of its bind
    /// ([`crate::world::World::sync_prop_colliders_to_object_actors`]). Scene-scoped:
    /// cleared with [`Self::colliders`].
    pub object_shifts: std::collections::HashMap<usize, (i32, i32)>,
    /// The current scene's **field move-VM stager table** - the prescript
    /// records (`scene_event_scripts` / `scene_v12_table` offset `0x800`) parsed
    /// as summon-format move-VM stager records, the field-resident sibling of the
    /// per-summon stagers (see `docs/formats/scene-v12-table.md` +
    /// `legaia_scene_formats::scene_event_scripts::move_stager_records`). The field VM's
    /// op `0x34` sub-3 ("Play 3D animation") installs one by id through
    /// `FUN_800252EC` → the part-stager `FUN_80021B04` → the move VM; the engine
    /// mirrors that in [`crate::world::World::spawn_field_stager`]. Empty until
    /// [`crate::world::World::install_field_stagers`] runs at scene entry. Distinct from the
    /// field-VM bytecode the scene also runs (`field_bytecode`); these records are
    /// the move-VM side of the same prescript bundle.
    pub stagers: Vec<legaia_overlay_images::summon_overlay::SummonPart>,
    /// The prescript bundle bytes the [`field_stagers`](crate::world::FieldPropState::stagers)
    /// records index into (needed to seed a part's move buffer when spawning).
    pub stager_bytes: Vec<u8>,
    /// The field overlay's scripted-scene part records
    /// ([`legaia_engine_field::field_actor_program::RECORD_WINDOW`]), as the
    /// host read them off the disc's overlay image (PROT 0897). Empty until a
    /// host installs them ([`crate::world::World::install_program_part_window`]).
    pub program_part_window: Vec<u8>,
    /// Where [`Self::program_part_window`] sits in [`Self::stager_bytes`] once
    /// a stage has appended it there: the parts read and write their record
    /// in place, as every ambient part does its prescript record. Cleared
    /// with the scene's bundle ([`crate::world::World::install_field_stagers`]).
    pub program_part_base: Option<usize>,
    /// Live field move-VM scene-graph effects spawned by op `0x34` sub-3, each a
    /// one-part [`legaia_engine_effects::summon::SummonScene`]; ticked by
    /// [`crate::world::World::tick_field_fx`], drawn via [`crate::world::World::active_field_fx_part_draws`],
    /// with the non-visual nodes (the `0x4001` sound emitter) surfaced separately
    /// through [`crate::world::World::active_field_fx_render_nodes`]. A `Vec` because several
    /// can be live at once (the prescript triggers them independently).
    pub active_fx: Vec<legaia_engine_effects::summon::SummonScene>,
    /// Boss-stager bindings for the active scene, keyed by partition-1
    /// placement slot: the record an approach (walk-touch) or interact on
    /// that placed actor runs through the field VM. Derived from the scene
    /// MAN's own bytes at entry
    /// ([`crate::world::World::install_boss_stagers_from_man`]); consumed by
    /// [`crate::world::World::run_boss_stager_record`] (rikuroa's Caruban stager `P1[3]`:
    /// `52 89` staged-marker SET then `3E FF 11` battle entry - every flag
    /// in the chain lands from the record's own script bytes, nothing is
    /// engine-stamped).
    pub boss_stagers: std::collections::HashMap<u8, crate::world::FieldBossStager>,
    /// Up while a walk-on record's first slice runs behind the frame's
    /// placed-object clip tick
    /// ([`crate::world::World::step_walk_on_first_slice`]).
    pub late_slice: bool,
    /// Placed objects a record slice set moving after that tick, in the same
    /// game frame: each takes the step its own node gives it later in
    /// retail's walk once the slice ends
    /// ([`crate::world::World::tick_late_started_props`]).
    pub late_ticks: Vec<u16>,
}

impl FieldPropState {
    pub fn new() -> Self {
        Self {
            colliders: Vec::new(),
            resolved_cold_spawn: None,
            bank: Default::default(),
            pending_touch: None,
            proxy_talk: None,
            walk_touch: std::collections::BTreeMap::new(),
            walk_touch_records: std::collections::BTreeMap::new(),
            active_walk_touch: None,
            arrival_exempt: Vec::new(),
            object_shifts: Default::default(),
            stagers: Vec::new(),
            stager_bytes: Vec::new(),
            program_part_window: Vec::new(),
            program_part_base: None,
            active_fx: Vec::new(),
            boss_stagers: std::collections::HashMap::new(),
            late_slice: false,
            late_ticks: Vec::new(),
        }
    }
}

impl Default for FieldPropState {
    fn default() -> Self {
        Self::new()
    }
}
