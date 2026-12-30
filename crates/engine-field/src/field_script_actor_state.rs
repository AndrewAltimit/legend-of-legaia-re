//! Field script actors: the pool actors the field VM spawns onto a target
//! actor - the op `0x43` sub-0/1/A/B **arc jump** (`FUN_801D25EC` and its two
//! records) and the op `0x34` sub-1 **attached light** (`FUN_801E5668`,
//! ticked by `FUN_801E4470`).
//!
//! One subsystem's state, held as a unit on the composite `World`.
//! Fields keep their retail provenance notes.

use legaia_engine_vm::field_actor_billboard::AttachedSprite;
use legaia_engine_vm::field_ledge_hop_arc::{HopArc, HopEmitter};

/// The actor a field-script pool actor rides - retail's `+0x90` back-link.
///
/// The engine has no field actor pool: the player is its actor slot, a field
/// NPC its placement slot and a placed object its bind channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptActorRef {
    /// `_DAT_8007C364` - the player (extended channel `0xF8`).
    Player,
    /// A field NPC by placement slot (`World::npcs.positions` key).
    Npc(u8),
    /// A placed object by its bind channel's key.
    Object(u16),
}

/// One in-flight scripted arc: the `0x801F227C` arc helper and the
/// `0x801F22AC` release watcher `FUN_801D25EC` allocates, as one record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldScriptArc {
    /// The arced actor (the arc helper's `+0x90`).
    pub actor: ScriptActorRef,
    /// The Bezier clip.
    pub arc: HopArc,
    /// The watcher's fields.
    pub watcher: HopEmitter,
    /// The watcher's `+0x94` as the engine can name it: the placement slot
    /// whose script channel(s) the landing un-halts - the arced NPC's own, or
    /// for a player arc the channel that ran the op (retail halts the caller
    /// with the player). `None` for a caller outside the channel set (the
    /// cutscene timeline, which parks on the arc instead).
    pub release_channel: Option<u8>,
    /// The arced actor's halt bit `+0x10 & 0x400`, raised by the acquire.
    /// The VM prologue's busy gate and the acquire refusal read the bit, not
    /// the arc: a halt clear `32 <id> 0A` lowers it while the arc flies on,
    /// and from then on records drive the actor mid-flight.
    pub halt: bool,
    /// The helper and watcher sit at the tail of list `0` (`FUN_80020454`)
    /// behind a node the frame's actor-list walk has already passed: the walk
    /// reads each node's next pointer before it runs the node
    /// (`FUN_8002519C`, `0x800251D8`), so a pair a record context links on
    /// the arming frame with nothing after it is first visited a game frame
    /// later. Cleared by the first frame's tick, which steps nothing.
    pub fresh: bool,
}

/// One live attached light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAttachedLight {
    /// The actor the light rides (`+0x90`).
    pub parent: ScriptActorRef,
    /// The light's own record.
    pub sprite: AttachedSprite,
    /// The offset the frame's draw folds onto the parent: `FUN_801E4470`
    /// adds `+0x14..+0x18` to the parent's position (`0x801E44C0..0x801E44F8`)
    /// before it runs the keyframe script (`jal 0x801E3E00` at `0x801E450C`),
    /// so the light draws at the offset the previous tick left, with this
    /// tick's extents and colours.
    pub fold_offset: (i16, i16, i16),
}

/// Field script actors: scripted arcs, the height channel they leave NPCs
/// on, and attached lights.
#[derive(Debug, Clone, Default)]
pub struct FieldScriptActorState {
    /// In-flight arcs, in spawn order.
    pub arcs: Vec<FieldScriptArc>,
    /// A field NPC's height, keyed by placement slot, as `(x, z, y)`: the
    /// arc writes all three of the actor's `+0x14..+0x18` every frame, and
    /// the NPC position map carries X / Z only. The Y stays authoritative for
    /// as long as the NPC stands on the `(x, z)` it was written at - a walk
    /// leg that moves it hands the height back to the floor sampler.
    pub npc_heights: std::collections::BTreeMap<u8, (i16, i16, i16)>,
    /// Live attached lights, in spawn order.
    pub lights: Vec<FieldAttachedLight>,
    /// A player arc with the follow camera landed on this game frame: its
    /// watcher ran the follow ease (`FUN_801DB510`) on the landing frame
    /// before it retired (`FUN_801D5D60` calls the ease ahead of its retire
    /// test), so the camera follows the landed player once more.
    pub follow_landed: bool,
    /// The world tick ([`legaia_engine_vm::frame_clock::FrameClock::sim_ticks`])
    /// whose arc walk has run. The helpers sit on list `0`, ahead of the
    /// placements' list, so a placement's walk kernel reads an arced bind
    /// after that frame's arc step; a leg the port steps ahead of the arc
    /// walk reads the step ahead while this is behind the clock.
    pub arcs_walked_tick: Option<u32>,
}
