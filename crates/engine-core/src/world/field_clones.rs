//! The field VM's after-images as the hosts draw them: op `4C 14`'s clones
//! ([`World::spawn_actor_clone`], `FUN_801D835C`), one draw each.
//!
//! A clone is a kind-`1` node of list `0`, so the draw walk `FUN_8001ADA4`
//! takes it through the animated renderer `FUN_8001B964` like any body:
//!
//! - **Colour.** The dispatcher gets `+0x74` as its colour word and `+0x78` as
//!   its blend (`0x8001BC7C` / `0x8001BC80`): the far colour and `IR0` of the
//!   depth-cued leaves. The word's top byte is zero, so every primitive keeps
//!   its own blend bit and the copy is opaque; at fraction `0` the plain leaves
//!   draw it, an exact copy.
//! - **Life.** A node whose tick raised `+0x10 & 8` is passed over
//!   (`andi v0,v0,0xa` at `0x8001AE54`), so the retiring frame draws none.
//! - **Cull.** The allocator clears the cull bit (`0x80021128`) and the fade
//!   handler never asks `FUN_801D79E8`, so neither the region box nor the tile
//!   window drops a clone. The near reject (`0x8001AE9C`) does.
//! - **Link.** List `0` is the walk's first: a clone links behind the player and
//!   ahead of every placement. Its flag word (`0x08000880` in retail RAM) has
//!   no `0x80800000` bit, so it takes none of the ten-entry step a placement's
//!   does (`0x8001B9B0..0x8001B9CC`).
//! - **Shadow.** None: the blob needs `+0x10 & 0x01020000` (`0x8001BE24`).
//!
//! REF: FUN_8001ADA4, FUN_8001B964, FUN_80043390, FUN_80020F88, FUN_801D820C

use super::{EasedMoveTarget, NpcDrawPose, World};

/// One live after-image ([`World::field_clones`]).
#[derive(Debug, Clone, Copy)]
pub struct FieldCloneDraw<'a> {
    /// The pool slot it stands on.
    pub actor: usize,
    /// Its spawn's serial: a host's mesh for `actor` holds while this does.
    pub serial: u32,
    /// The placement whose body it draws.
    pub source: u8,
    /// Where it stands.
    pub pose: NpcDrawPose,
    /// Each bone's `(T, R)` (a source that plays no clip leaves no copy).
    pub bones: &'a [([i16; 3], [i16; 3])],
    /// The clip cursor the pose was read at (`+0x68`).
    pub cursor: u32,
    /// `(+0x74, +0x78)`: the far colour and the blend, the words op `4C 81`
    /// leaves on a tinted body.
    pub tint: (u32, u16),
    /// Its place in the frame's link order
    /// (`legaia_engine_field::camera_frame::field_clone_link_rank`).
    pub link_rank: u32,
}

impl World {
    /// The live after-images of a placement, in pool order. Costs one flag
    /// test on a frame that has none.
    pub fn field_clones(&self) -> impl Iterator<Item = FieldCloneDraw<'_>> {
        let pool: &[super::Actor] = if self.field_vm.clones_seen {
            &self.actors
        } else {
            &[]
        };
        let live = |a: &super::Actor| {
            a.active
                && a.clone_of.is_some()
                && a.handler == legaia_engine_field::actor_handler::ActorHandler::ClipFade
        };
        pool.iter()
            .enumerate()
            .filter(move |(_, a)| live(a))
            .filter_map(move |(actor, a)| {
                let Some(EasedMoveTarget::Placement(source)) = a.clone_of else {
                    return None;
                };
                if a.clone_pose.bones.is_empty() {
                    return None;
                }
                let [r, g, b] = a.modulation_rgb.unwrap_or_default().map(u32::from);
                // The list is in spawn order: the clones ahead of this one.
                let ahead = pool
                    .iter()
                    .filter(|o| live(o) && o.clone_pose.serial < a.clone_pose.serial)
                    .count() as u32;
                Some(FieldCloneDraw {
                    actor,
                    serial: a.clone_pose.serial,
                    source,
                    pose: a.clone_pose.at?,
                    bones: &a.clone_pose.bones,
                    cursor: a.clone_pose.cursor,
                    tint: (r | g << 8 | b << 16, a.physics.focal_envelope as u16),
                    link_rank: legaia_engine_field::camera_frame::field_clone_link_rank(ahead),
                })
            })
    }

    /// [`Self::field_clones`] as a host draws them this vsync: the near reject
    /// at retail's `vantage`, as the placements take it, and under the smooth
    /// field actors no copy ahead of the body it was taken from, which those
    /// draw one game frame behind.
    pub fn field_clones_drawn(&self, vantage: bool) -> impl Iterator<Item = FieldCloneDraw<'_>> {
        self.field_clones().filter(move |c| {
            !(vantage && self.field_clone_near_rejected(c.pose.pos))
                && !self
                    .field_present
                    .holds_back(self.actors[c.actor].clone_pose.display_frame)
        })
    }

    /// Whether the draw walk's near reject drops a clone standing at `pos`
    /// ([`Self::field_npc_near_rejected`]'s test).
    // REF: FUN_8001ADA4
    pub fn field_clone_near_rejected(&self, pos: [f32; 3]) -> bool {
        self.npcs.cull_camera.as_ref().is_some_and(|cam| {
            let depth = super::field_frame_cost::placed_cull_gte(cam)
                .rtps(pos.map(|c| c as i16))
                .mac[2];
            super::field_frame_cost::walker_near_rejected(depth, true, false)
        })
    }
}
