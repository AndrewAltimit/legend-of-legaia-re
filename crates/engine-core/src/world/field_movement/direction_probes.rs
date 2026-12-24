//! Directional blocking probes: the player's pad-direction remap and slide
//! resolve, and the actor, NPC, prop and interaction probes.

use super::*;

/// How far along its axis a free-angle press travels past the wall it slid
/// round before its lean counts again: two wall sub-cells, so a wall that
/// steps every sub-cell keeps the press on the same side.
const PRECISE_SLIDE_CLEAR: i32 = 128;

/// Result of one direction's prop-collision probe
/// ([`World::field_prop_dir_probe`]): whether a solid prop box blocks the
/// step, and - for a static-class (auto-touch) hit - which prop-bank entry
/// the contact posts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PropDirProbe {
    /// A solid prop box overlaps a probe point: the 2-unit step is refused
    /// (retail result bits `1`/`4` both gate the commit).
    pub blocked: bool,
    /// Static-class hit with a bank entry: the anchor whose record the
    /// contact auto-posts (`None` for interact-class or unbound props).
    pub touch: Option<(u8, u8)>,
}

impl World {
    /// Retail's static-wall direction test: from the CURRENT position
    /// `(x, z)`, probe the three leading-edge points of `FIELD_WALL_PROBES`
    /// row `dir` (`0` = Z-, `1` = X-, `2` = Z+, `3` = X+) through
    /// [`Self::field_tile_is_wall`]; the direction is blocked when any probe
    /// lands on a wall sub-cell.
    ///
    /// PORT: FUN_801cfe4c
    /// REF: FUN_801cfc40
    ///
    /// This is the static-wall arm of `FUN_801cfe4c` (result bit `2`): the
    /// probes are taken at the player's pre-step position, so a step commits
    /// while the edge is still clear and the next step from the deeper
    /// position blocks - the player rests 47-48 units off the wall plane,
    /// step-exact (pinned by the `rimelm_wall_press_left`/`_down` captures).
    /// The actor-collision arm (result bits `1`/`4`) is
    /// [`Self::field_actor_dir_blocked`].
    #[inline]
    pub fn field_dir_blocked(&self, x: i16, z: i16, dir: usize) -> bool {
        FIELD_WALL_PROBES[dir & 3]
            .iter()
            .any(|&(dx, dz)| self.field_tile_is_wall(x.saturating_add(dx), z.saturating_sub(dz)))
    }

    /// Camera-relative pad-direction remap: rotate a held direction mask by
    /// the field camera's rotation index `rot` (0..7 eighth-turns) around the
    /// eight-direction ring [`FIELD_DIR_RING`], so "screen up" always walks
    /// away from the camera regardless of azimuth. Returns the input mask
    /// unchanged when `rot == 0` (identity camera) or no direction is held.
    ///
    /// PORT: FUN_800467e8
    ///
    /// Faithful to the retail path (`func_0x800467e8(&_DAT_8007b850)`, called
    /// at the top of the free-movement controller `FUN_801d01b0` before the
    /// wall-slide resolve): retail finds the held direction's index in the
    /// ring, adds the camera step (`gp+0x2d8`), wraps `& 7`, and writes the
    /// rotated mask back over the direction nibble (`held & 0xffff0fff | new`).
    /// This is a **45°** remap - it rotates diagonals as first-class ring
    /// entries, unlike [`World::decode_field_direction`]'s 90°-quantised
    /// screen-vector rotation, which the two agree on for even `rot` (the
    /// axis-aligned cameras every retail field scene actually uses).
    ///
    /// The live pad path calls this every frame through
    /// [`Self::decode_field_direction`], with the rotation index
    /// [`Self::field_pad_ring_rotation`] derives from the port's own camera
    /// azimuth. `precise_movement` keeps its continuous decode, which no ring
    /// index can express.
    ///
    /// **Where retail's `gp+0x2D8` comes from.** Not from the camera. Its
    /// disc-wide writers are a field-VM arm and the tile-board walker: the
    /// `0x4C` outer-nibble-`2` arm at `0x801E0EB8` stores `sub_op & 7` there
    /// (and, when `0x8007B6B0` reads `-1000`, turns the player with it -
    /// `actor[+0x26] += (new - old) * 0x200`), and the tile-board walker
    /// derives it from the terrain type. So the index is **authored**, per
    /// scene, to match the camera the same script installed; there is no
    /// azimuth-to-octant arithmetic anywhere in retail. A port whose camera
    /// free-orbits has no authored index to read, so it derives one from the
    /// azimuth instead - which is a port decision, not a retail one, and is
    /// why `field_pad_ring_rotation` is separate from this routine.
    pub fn remap_pad_direction(held: u16, rot: u32) -> u16 {
        if rot == 0 {
            return held;
        }
        let dir = held & 0xF000;
        if dir == 0 {
            return held;
        }
        // Locate the held direction in the ring (retail's linear scan; a valid
        // direction mask is always one of the eight entries).
        let idx = FIELD_DIR_RING.iter().position(|&m| m == dir).unwrap_or(8);
        let rotated = FIELD_DIR_RING[(idx as u32).wrapping_add(rot) as usize & 7];
        // Retail rewrites the 0xf000 direction nibble in place (32-bit
        // `held & 0xffff0fff`); on the 16-bit mask that clears the top nibble.
        (held & 0x0FFF) | rotated
    }

    /// The eighth-turn index [`Self::decode_field_direction`] rotates the held
    /// d-pad mask by. Under the retail follow view it is `gp+0x2D8`, which a
    /// scene's field-VM arm authors (op `4C 2x`) and the camera never writes
    /// (see [`Self::remap_pad_direction`]). A camera the player or a host has
    /// turned has no authored index that fits it, so there the azimuth
    /// ([`crate::world::FieldLocomotion::camera_azimuth`], 12-bit, `0` = the
    /// follow default) rounds to the nearest of eight compass steps, which
    /// keeps "screen up walks away from the camera" true at every orbit.
    pub(crate) fn field_pad_ring_rotation(&self) -> u32 {
        if self.locomotion.pad_octant_live {
            return self.locomotion.pad_octant & 7;
        }
        ((self.locomotion.camera_azimuth as u32).wrapping_add(0x100) >> 9) & 7
    }

    /// Retail's wall-slide direction resolver: given the post-remap held mask
    /// and the player's current position, return the mask the per-axis step
    /// loop actually walks on - the held direction, plus a perpendicular
    /// **slide** bit when the held direction is blocked but there is open
    /// space to one side, so the player skids along a wall instead of
    /// sticking to it.
    ///
    /// PORT: FUN_80046494
    /// REF: FUN_801d56c4
    ///
    /// Two short-circuits return the raw mask untouched, exactly as retail:
    /// the no-clip pad bit (`held & 0x2`), and any of the four pure diagonals
    /// (`0x9000`/`0xc000`/`0x3000`/`0x6000`) - a diagonal already offers two
    /// axes for the collision step to resolve independently. Otherwise, for
    /// each held cardinal ([`FIELD_SLIDE_DIRS`]):
    ///
    /// 1. **Three-point block test** at the ±62-unit candidate point: the
    ///    point offset `±FIELD_SLIDE_LATERAL` perpendicular to travel, plus
    ///    dead centre, sampled through [`World::field_tile_is_wall`] (retail's
    ///    walkability probe `func_0x801d56c4`). Clear on all three -> just OR
    ///    the direction bit and move on.
    /// 2. **Slide search**: sweep the perpendicular axis over
    ///    [`FIELD_SLIDE_SWEEP`], summing the offsets that come back walkable.
    /// 3. **Sign picks the slide**: a negative sum ORs the row's negative
    ///    slide bit, a positive sum the positive one ([`FIELD_SLIDE_BITS`]); a
    ///    sum of exactly zero (symmetric dead end) adds nothing. The original
    ///    direction bit is ORed in regardless.
    ///
    /// Live on the pad path: [`Self::step_field_locomotion`] resolves the
    /// camera-remapped mask through this function and feeds the result to
    /// [`Self::advance_with_collision`], the same order retail uses
    /// (`jal 0x80046494` at `0x801D03EC` inside `FUN_801D01B0`, result kept
    /// in `s0` at `0x801D0404`). Everything after it reads the resolved mask:
    /// the clip base, the heading, the diagonal speed cut and the step. The
    /// precise free-angle path keeps its own vector step and does not resolve.
    ///
    /// The "wiring it moves every pinned wall rest" worry was measured and
    /// is false for the oracle that carried it: on the live grid of both
    /// wall-press captures the resolver hands back exactly the held cardinal
    /// at the captured rest position, so the pinned legs of
    /// `parity/tests/field_collision_discriminator.rs` are
    /// slide-neutral. The same grid carries thousands of sliding positions,
    /// and `wall_slide_wire_skids_where_the_bare_stepper_sticks` drives one
    /// of them through this path against the bare stepper.
    pub fn resolve_field_slide(&self, held: u16, x: i16, z: i16) -> u16 {
        // No-clip pad bit: pass the raw mask through untouched.
        if held & 0x2 != 0 {
            return held;
        }
        // Pure diagonals are never slide-resolved.
        if matches!(held & 0xF000, 0x9000 | 0xC000 | 0x3000 | 0x6000) {
            return held;
        }
        let px = x as i32;
        let pz = z as i32;
        // The walkability probe: retail `func_0x801d56c4` returns "blocked"
        // for a wall sub-cell, which is exactly `field_tile_is_wall` (same
        // `+2` Z / `ceil-1` X biased sub-cell derivation). Coords stay well
        // inside i16 for field-sized worlds; clamp defensively.
        let wall = |wx: i32, wz: i32| -> bool {
            self.field_tile_is_wall(
                wx.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                wz.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            )
        };
        let mut out = 0u16;
        for (i, &(mask, dx, dy)) in FIELD_SLIDE_DIRS.iter().enumerate() {
            if held & mask == 0 {
                continue;
            }
            // Lateral offset perpendicular to the travel axis.
            let (latx, latz) = if dx != 0 {
                (0, FIELD_SLIDE_LATERAL)
            } else {
                (FIELD_SLIDE_LATERAL, 0)
            };
            let (cx, cz) = (px + dx, pz + dy);
            let blocked = wall(cx + latx, cz + latz) || wall(cx - latx, cz - latz) || wall(cx, cz);
            if !blocked {
                out |= mask;
                continue;
            }
            // Sweep the perpendicular axis; sum the walkable offsets.
            let mut total = 0i32;
            for &off in FIELD_SLIDE_SWEEP.iter() {
                if dx == 0 {
                    // Z-travel -> sweep in X.
                    if !wall(cx + off, cz) {
                        total += off;
                    }
                }
                if dy == 0 {
                    // X-travel -> sweep in Z.
                    if !wall(cx, cz + off) {
                        total += off;
                    }
                }
            }
            let (neg_bit, pos_bit) = FIELD_SLIDE_BITS[i];
            if total < 0 {
                out |= neg_bit;
            }
            if total > 0 {
                out |= pos_bit;
            }
            out |= mask;
        }
        out
    }

    /// The free-angle sibling of [`Self::resolve_field_slide`]: resolve the
    /// world-space walk vector `(wx, wz)` at `(x, z)` the way retail resolves
    /// the d-pad mask it would have quantised to. Returns the vector to walk,
    /// its sign bits and its heading.
    ///
    /// Retail resolves only the four cardinals; a pure diagonal passes
    /// through, its two per-axis steps resolving each axis on its own
    /// (`FUN_80046494`). The generalisation keeps that split by the same
    /// boundary the eight-way decode draws:
    ///
    /// - a vector within 22.5 degrees of an axis is a **cardinal press**:
    ///   the axis's bit goes through the retail resolver. Clear, the vector
    ///   walks as it is. Blocked with a slide side, the vector turns onto the
    ///   diagonal of the axis and the side the sweep picked - what the
    ///   resolved mask walks - whichever way the small lean pointed; a
    ///   symmetric dead end (no side) leaves the vector alone, and the
    ///   per-axis step stops it as retail's does.
    /// - any other vector is a **diagonal press**: it passes through, and the
    ///   per-axis step ([`Self::advance_with_collision_vector`]) slides it
    ///   along a wall by committing the free axis alone.
    ///
    /// The step that walks the result runs the walk's own probes, so the
    /// resolve only ever picks among moves the collision then allows: it
    /// cannot carry the player off the mesh.
    ///
    /// REF: FUN_80046494
    pub fn resolve_field_slide_vector(
        &self,
        (wx, wz): (f32, f32),
        x: i16,
        z: i16,
    ) -> ((f32, f32), u16, i16) {
        let (v, bits, heading, _) = self.resolve_slide_vector_parts((wx, wz), x, z);
        (v, bits, heading)
    }

    /// [`Self::resolve_field_slide_vector`] for the frames of one held press.
    ///
    /// The vector turned onto a slide drops its lean, and the frame the
    /// corner is behind the player walks it again. When the lean points back
    /// at the wall the slide just left, that frame walks into the wall, the
    /// next slides off it, and the player and the camera shake for as long as
    /// the press is held (`town01`'s village under the wide camera, any
    /// D-pad press beside a tree). The eight-way decode has no lean to walk
    /// back on. So a press that slid keeps to its bare axis - retail's step -
    /// while its lean opposes the side it slid to, until it has travelled
    /// [`PRECISE_SLIDE_CLEAR`] units past the wall's last answer or turns to
    /// another axis.
    ///
    /// REF: FUN_80046494
    pub(super) fn resolve_field_slide_press(
        &mut self,
        v: (f32, f32),
        x: i16,
        z: i16,
    ) -> ((f32, f32), u16, i16) {
        let (rv, bits, heading, slid) = self.resolve_slide_vector_parts(v, x, z);
        let Some((cardinal, side)) = slid else {
            self.locomotion.precise_slide = None;
            return (rv, bits, heading);
        };
        if side != 0 {
            self.locomotion.precise_slide = Some(crate::world::field_locomotion::PreciseSlide {
                cardinal,
                side,
                at: (x, z),
            });
            return (rv, bits, heading);
        }
        let Some(held) = self.locomotion.precise_slide else {
            return (rv, bits, heading);
        };
        let along = if cardinal & 0x5000 != 0 {
            i32::from(z) - i32::from(held.at.1)
        } else {
            i32::from(x) - i32::from(held.at.0)
        };
        if held.cardinal != cardinal || along.abs() >= PRECISE_SLIDE_CLEAR {
            self.locomotion.precise_slide = None;
            return (rv, bits, heading);
        }
        let opposes = match held.side {
            0x1000 => v.1 < 0.0,
            0x4000 => v.1 > 0.0,
            0x2000 => v.0 < 0.0,
            _ => v.0 > 0.0,
        };
        if !opposes {
            return (rv, bits, heading);
        }
        let bare = match cardinal {
            0x1000 => (0.0, 1.0),
            0x4000 => (0.0, -1.0),
            0x2000 => (1.0, 0.0),
            _ => (-1.0, 0.0),
        };
        (bare, cardinal, Self::heading_of_direction_mask(cardinal))
    }

    /// [`Self::resolve_field_slide_vector`] with the cardinal the vector
    /// resolved as and the side it slid to (`0` for none); `None` for a
    /// diagonal press, which the resolver passes through.
    #[allow(clippy::type_complexity)]
    fn resolve_slide_vector_parts(
        &self,
        (wx, wz): (f32, f32),
        x: i16,
        z: i16,
    ) -> ((f32, f32), u16, i16, Option<(u16, u16)>) {
        let bits_of = |wx: f32, wz: f32| -> u16 {
            let mut b = 0u16;
            if wz > f32::EPSILON {
                b |= 0x1000;
            } else if wz < -f32::EPSILON {
                b |= 0x4000;
            }
            if wx > f32::EPSILON {
                b |= 0x2000;
            } else if wx < -f32::EPSILON {
                b |= 0x8000;
            }
            b
        };
        let heading_of = |wx: f32, wz: f32| -> i16 {
            ((wx.atan2(wz) / std::f32::consts::TAU * 4096.0).round() as i32 & 0x0FFF) as i16
        };
        let unchanged = |slid| ((wx, wz), bits_of(wx, wz), heading_of(wx, wz), slid);
        // tan(22.5 degrees): the eight-way decode's cardinal / diagonal edge.
        const CARDINAL_SLOPE: f32 = 0.414_213_57;
        let (ax, az) = (wx.abs(), wz.abs());
        let cardinal = if az > 0.0 && ax <= az * CARDINAL_SLOPE {
            if wz > 0.0 { 0x1000 } else { 0x4000 }
        } else if ax > 0.0 && az <= ax * CARDINAL_SLOPE {
            if wx > 0.0 { 0x2000 } else { 0x8000 }
        } else {
            return unchanged(None);
        };
        let resolved = self.resolve_field_slide(cardinal, x, z);
        let side = resolved & !cardinal & 0xF000;
        if side == 0 {
            return unchanged(Some((cardinal, 0)));
        }
        let unit = |b: u16, pos: u16, neg: u16| -> f32 {
            if b & pos != 0 {
                1.0
            } else if b & neg != 0 {
                -1.0
            } else {
                0.0
            }
        };
        let rx = unit(resolved, 0x2000, 0x8000);
        let rz = unit(resolved, 0x1000, 0x4000);
        (
            (rx, rz),
            resolved & 0xF000,
            heading_of(rx, rz),
            Some((cardinal, side)),
        )
    }

    /// Retail's actor-collision direction test: from the CURRENT position
    /// `(x, z)`, take the three probe points of `FIELD_ACTOR_PROBES` row
    /// `dir` (same `(x + dx, z - dz)` convention as the wall probes) and
    /// box-test each against every field NPC's position
    /// ([`crate::world::FieldNpcState::positions`]); the direction is blocked when any
    /// probe lands within `FIELD_NPC_BOX_HALF` (40 units) of an NPC on
    /// both axes (strict).
    ///
    /// PORT: FUN_801cfc40
    /// REF: FUN_801cfe4c
    ///
    /// Covers both entity classes of `FUN_801cfc40`:
    ///
    /// - the **moving-actor arm** (result bit `1`) - the class village NPCs
    ///   belong to, capture-pinned by `rimelm_npc_press_tetsu` (the sparring
    ///   partner's `flags+0x10 = 0x08020884` carries the `0x20000` class
    ///   bit, and the mutual `+0x98` collision link is live in-frame). The
    ///   positions are LIVE: `Self::tick_field_npc_motions` walks
    ///   scripted NPCs through the motion VM and writes back into
    ///   [`crate::world::FieldNpcState::positions`], so a moving NPC's
    ///   ±`FIELD_NPC_BOX_HALF` (40) box follows it, exactly as retail
    ///   probes the live `+0x14`/`+0x18`.
    /// - the **static-entity arm** (result bit `4`) - placed `.MAP` props,
    ///   box ±`FIELD_PROP_BOX_HALF` (80) around the record-derived
    ///   footprint centre ([`crate::world::FieldPropState::colliders`]).
    ///
    /// The locomotion-path touch dispatches are modelled alongside: the
    /// button-press interact (facing probe + event + face-the-NPC,
    /// `Self::tick_field_interaction_probe`) and the no-button prop
    /// walk-touch event post (`Self::check_field_walk_touch`, the
    /// `FUN_801d5b5c` analogue for the decoded script classes). Not
    /// modelled: the mutual `+0x98` partner-link bookkeeping itself and the
    /// `_DAT_8007b6b8 == 0x20` full-table delegation to `FUN_801cf9f4`.
    /// Faithful quirk kept: the probe has no near-side clamp, so a position
    /// already deep inside a box (past the probe reach) reads clear -
    /// exactly as retail's forward-only probe behaves.
    pub fn field_actor_dir_blocked(&self, x: i16, z: i16, dir: usize) -> bool {
        self.field_npc_dir_blocked(x, z, dir) || self.field_prop_dir_probe(x, z, dir).blocked
    }

    /// The actor / prop sweep at **one exact world point** - retail
    /// `FUN_801cfc40` invoked with a single offset pair, which is how the
    /// ledge classifier calls it.
    ///
    /// PORT: FUN_801cfc40
    /// REF: FUN_801d1878
    ///
    /// `FUN_801cfc40` takes no footprint. It stages **one** probe point into
    /// scratchpad `0x1F800020` - `+0 = actor.x + a2`, `+2 = actor.y`,
    /// `+4 = actor.z - a3` (`0x801CFCA0..0x801CFCCC`; the `a3` subtraction is
    /// why callers pass the Z offset negated) - and box-tests every candidate
    /// against that single point. The half-extent is `0x40` widened by the
    /// caller's two stack words (`0x801CFD6C..0x801CFDD0`), and the ledge
    /// classifier passes `0` for both at each of its two call sites
    /// (`sw zero, 0x10(sp)` / `sw zero, 0x14(sp)` at
    /// `0x801D1A88`+`0x801D1A90` and `0x801D1AAC`+`0x801D1AB4`, the second of
    /// each pair in the `jal`'s delay slot) - the same zero-extent call the
    /// walk controller makes, so the boxes are the established
    /// [`FIELD_NPC_BOX_HALF`] / [`FIELD_PROP_BOX_HALF`].
    ///
    /// [`Self::field_actor_dir_blocked`] is the *walk controller's* shape of
    /// the same routine - three points off a compass table, taken at the
    /// actor's own position - and the two are not interchangeable.
    pub fn field_actor_point_blocked(&self, px: i32, pz: i32) -> bool {
        if self.npcs.solid
            && self.field_moving_actor_centres().any(|(ax, az)| {
                (px - ax).abs() < FIELD_NPC_BOX_HALF && (pz - az).abs() < FIELD_NPC_BOX_HALF
            })
        {
            return true;
        }
        self.props.colliders.iter().any(|c| {
            if !c.solid {
                return false;
            }
            let ((cx, cz), half) = if c.moving_box {
                (c.live, FIELD_NPC_BOX_HALF)
            } else {
                (c.center, FIELD_PROP_BOX_HALF)
            };
            // The exemptions are lookups; the box test is two compares, so
            // it goes first (both are pure: the order changes no result).
            (px - cx).abs() < half
                && (pz - cz).abs() < half
                && !self.collider_arrival_exempt(c)
                && !self.prop_collider_exempt(c)
        })
    }

    /// The **moving-NPC arm** of the actor-collision direction test (retail
    /// result bit `1` for the village-NPC class): the three probe points
    /// against every live NPC position at ±[`FIELD_NPC_BOX_HALF`].
    ///
    /// PORT: FUN_801cfc40
    pub fn field_npc_dir_blocked(&self, x: i16, z: i16, dir: usize) -> bool {
        let centres: Vec<(i32, i32)> = self.field_moving_actor_centres().collect();
        if centres.is_empty() {
            return false;
        }
        FIELD_ACTOR_PROBES[dir & 3].iter().any(|&(dx, dz)| {
            let px = x.saturating_add(dx) as i32;
            let pz = z.saturating_sub(dz) as i32;
            centres.iter().any(|&(ax, az)| {
                (px - ax).abs() < FIELD_NPC_BOX_HALF && (pz - az).abs() < FIELD_NPC_BOX_HALF
            })
        })
    }

    /// The live centres of the partition-1 actors `FUN_801CF754` admits to
    /// the collision candidate table, all of them moving-class.
    ///
    /// Every placement actor is moving-class: `FUN_8003A1E4` ORs `0x20000`
    /// into its `+0x10` at spawn (with `0x1000000` for a special model), so
    /// `FUN_801CFC40` boxes it at its live `+0x14` / `+0x18`. The table
    /// builder skips an actor whose `+0x10 & 3` is non-zero, and nothing
    /// else. Bit 0 is the script's: a placement is solid whether or not it
    /// talks, until its script raises it (`31 00`), and solid again once a
    /// script drops it. Bit 1 is the visibility cull's: `FUN_801D79E8`
    /// rewrites it on every actor tick from the region box and the camera's
    /// tile window, so an actor outside either is not a candidate however
    /// near it stands. The port's channel words carry bit 0 and leave bit 1
    /// to [`Self::field_npc_culled`], the same kernel the height arm reads.
    /// Across the library's field captures the engine's bit 0 matches
    /// retail's on every placement but one mid-load capture
    /// (`parity/tests/field_npc_state_parity_disc.rs`). `rayman`'s plank bridges are the case that shows it: each
    /// plank's spawn section runs `31 00`, leaving the ledge row walkable, and
    /// once the collapse flag (`0x1EB`, `0x1FC`) is up the same section runs
    /// `32 00`, so the fallen planks wall the row off where the bridge stood.
    ///
    /// A placement's centre is its live position in
    /// [`crate::world::FieldNpcState::positions`] where the port tracks one
    /// (talk NPCs, walkers) and its context's own `+0x14` / `+0x18`
    /// otherwise; one parked on the off-map hide box is far from any probe
    /// and is skipped. A position with no placement channel behind it (a
    /// stand-in a host or test seats directly) keeps the moving-class box.
    ///
    /// PORT: FUN_801CF754 (the `flags & 3` filter), FUN_801CFC40 (the moving arm)
    /// REF: FUN_8003A1E4, FUN_801D79E8
    pub fn field_moving_actor_centres(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.field_moving_actors().map(|(_, centre)| centre)
    }

    /// [`Self::field_moving_actor_centres`] with each actor's placement slot.
    pub(crate) fn field_moving_actors(&self) -> impl Iterator<Item = (u8, (i32, i32))> + '_ {
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        let channels = self.field_vm.channels.iter().filter(|c| !c.object_bind);
        let placed = channels.clone().filter_map(move |c| {
            if c.ctx.flags & 3 != 0 {
                return None;
            }
            let slot = u8::try_from(c.placement_index).ok()?;
            let (x, z) = self
                .npcs
                .positions
                .get(&slot)
                .copied()
                .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
            (!(x == hide && z == hide) && !self.field_npc_culled(x, z))
                .then_some((slot, (i32::from(x), i32::from(z))))
        });
        let bare = self
            .npcs
            .positions
            .iter()
            .filter_map(move |(&slot, &(x, z))| {
                (!channels
                    .clone()
                    .any(|c| c.placement_index == usize::from(slot))
                    && !self.field_npc_culled(x, z))
                .then_some((slot, (i32::from(x), i32::from(z))))
            });
        placed.chain(bare)
    }

    /// The **placed-prop arms** of the actor-collision direction test: the
    /// three `FIELD_ACTOR_PROBES` points of `dir` box-tested against every
    /// solid prop collider. A static-class hit (`+0x10` clear of the
    /// `0x40020000` interact bits - retail contact result bit `4`) also
    /// surfaces the touched prop's bank anchor, which the locomotion
    /// auto-posts (`FUN_801D01B0` `0x801d0800` -> `FUN_801D5B5C`); an
    /// interact-class hit (bit `1`) blocks silently - only the button-gated
    /// facing probe fires it.
    ///
    /// Box classes per collider (see [`FieldPropCollider`]): static = ±80
    /// around the footprint centre; moving-box = ±40 around the live
    /// position. A non-solid collider (script ran `31 00`) is skipped
    /// entirely, exactly as `FUN_801CF754`'s `flags & 3` filter drops the
    /// opened door from the candidate list.
    ///
    /// PORT: FUN_801cfc40
    /// REF: FUN_801CF754, FUN_801D5B5C
    pub(crate) fn field_prop_dir_probe(&self, x: i16, z: i16, dir: usize) -> PropDirProbe {
        let mut out = PropDirProbe::default();
        if self.props.colliders.is_empty() {
            return out;
        }
        for &(dx, dz) in &FIELD_ACTOR_PROBES[dir & 3] {
            let px = x.saturating_add(dx) as i32;
            let pz = z.saturating_sub(dz) as i32;
            for c in &self.props.colliders {
                if !c.solid {
                    continue;
                }
                let ((cx, cz), half) = if c.moving_box {
                    (c.live, FIELD_NPC_BOX_HALF)
                } else {
                    (c.center, FIELD_PROP_BOX_HALF)
                };
                // The box test before the exemption lookups: both are pure,
                // so testing the cheap one first changes no result.
                if (px - cx).abs() < half
                    && (pz - cz).abs() < half
                    && !self.collider_arrival_exempt(c)
                    && !self.prop_collider_exempt(c)
                {
                    out.blocked = true;
                    if !c.interact && out.touch.is_none() {
                        out.touch = c.anchor;
                    }
                }
            }
        }
        out
    }

    /// Retail's interact probe: from the player's position, take the single
    /// [`FIELD_FACING_PROBES`] compass point 64 units ahead along the
    /// current facing and return the NPC whose ±[`FIELD_INTERACT_BOX_HALF`]
    /// (72-unit) box contains it, if any.
    ///
    /// PORT: FUN_801cf9f4
    /// REF: FUN_801d01b0
    ///
    /// The engine's field heading ([`decode_field_direction`]
    /// (Self::decode_field_direction)) stores `0` = Z+ while the retail
    /// facing byte stores `0` = Z- (a Z+ walk writes `0x800` to `+0x26`), so
    /// the sector index adds the half-turn before quantising.
    ///
    /// On overlapping boxes the **last** hit in actor-list order answers:
    /// the walk over list 2 (`_DAT_8007C354`, passed by `FUN_801D01B0` at
    /// `0x801D0344`) stores every hit into the player's `+0x98`
    /// (`0x801CFB40`) and never leaves the loop early (`0x801CFB64`). A dump
    /// of that list on `retock_field_card_boot`, `koin1_field_route_walk`
    /// and `son_field_door_hop` holds the player first, then the
    /// partition-1 placements the spawner seated in index order
    /// (`retock` flats `26..=84`, `P1[0..=58]`), then the partition-0
    /// objects; a placement a script seats later is linked at the tail
    /// (`son` flats `10`, `12`, `29`, `30`, `8`, `9`, `5` follow `35`). The
    /// port ranks a hit by its placement index, the spawner's order, so a
    /// probe that boxes two placements answers with the higher index:
    /// `koin1`'s probe from door `P1[56]` that also boxes `P1[63]` talks to
    /// `P1[63]`, and `retock`'s innkeeper `P1[26]` approached from the south
    /// yields to `P1[29]`, as the state's capture notes. A talk proxy ranks
    /// at its own index, where its actor sits in the list. The late-seated
    /// tail is not modelled. The retail differential `interact_probe` pins
    /// the last-hit rule.
    /// The compass point (`FIELD_FACING_PROBES` index) the action button's
    /// probe takes for a player facing `heading` (`+0x26`).
    ///
    /// Retail truncates: `(+0x26 & 0xFFF) >> 9` (`0x801D081C` /
    /// `0x801D0828`, then the `0x801F2254` table), which the port's
    /// half-turn heading convention reads as `((h + 0x800) & 0xFFF) >> 9`.
    /// The retail walk only ever writes a heading on a `0x200` step, so the
    /// truncation never bites there. Free-angle movement writes any angle,
    /// and a heading a few degrees east of an axis truncates onto the
    /// diagonal beside it: the probe point swings up to 45 degrees off the
    /// player's facing and misses the person straight ahead (walking up to
    /// Tetsu from the south under `town01`'s follow camera faces `1945` and
    /// probes north-east). Under [`crate::world::FieldLocomotion::precise_movement`]
    /// the heading rounds to the nearest compass point instead; off, the
    /// retail truncation is unchanged.
    ///
    /// REF: FUN_801d01b0 (`0x801D0810..0x801D0848`)
    pub(crate) fn facing_probe_sector(&self, heading: i16) -> usize {
        let round = if self.locomotion.precise_movement {
            0x100
        } else {
            0
        };
        (((i32::from(heading) + 0x800 + round) & 0xfff) >> 9) as usize
    }

    pub fn field_interact_probe_slot(&self) -> Option<u8> {
        self.field_interact_probe_hit().map(|(slot, _)| slot)
    }

    /// [`Self::field_interact_probe_slot`] with the position of the actor
    /// the probe point landed in: the touch post's `+0x98` partner, which
    /// for a talk proxy is the proxy itself, not the speaker its talk runs.
    pub fn field_interact_probe_hit(&self) -> Option<(u8, (i16, i16))> {
        let slot = self.player_actor_slot? as usize;
        if slot >= self.actors.len() || !self.actors[slot].active {
            return None;
        }
        let ms = &self.actors[slot].move_state;
        let (x, z) = (ms.world_x, ms.world_z);
        let sector = self.facing_probe_sector(ms.render_26);
        let (dx, dz) = FIELD_FACING_PROBES[sector];
        let px = x.saturating_add(dx) as i32;
        let pz = z.saturating_sub(dz) as i32;
        // `(list rank, answering slot, the hit's position)`: the last hit in
        // list order wins, the list ranked by placement index.
        let mut best: Option<(u8, u8, (i16, i16))> = None;
        // The walk skips an actor whose `+0x10 & 3` is up before its box test
        // (`0x801CFA4C..0x801CFA50`): a placement its record made
        // touch-exempt with `31 00` / `31 01` neither answers nor shadows the
        // one beside it. `vell` `P1[4]` (`.. 31 00 31 1D ..`) stands on
        // `P1[3]`'s seat, and ranked above it would take every press meant
        // for `P1[3]`.
        let exempt: Vec<u8> = self
            .channel_view()
            .iter()
            .filter(|c| !c.object_bind && c.ctx.flags & 3 != 0)
            .filter_map(|c| u8::try_from(c.placement_index).ok())
            .collect();
        let consider =
            |rank: u8, slot: u8, ax: i16, az: i16, best: &mut Option<(u8, u8, (i16, i16))>| {
                let (ex, ez) = ((px - ax as i32).abs(), (pz - az as i32).abs());
                if ex < FIELD_INTERACT_BOX_HALF
                    && ez < FIELD_INTERACT_BOX_HALF
                    && !exempt.contains(&rank)
                    && best.is_none_or(|(br, _, _)| rank >= br)
                {
                    *best = Some((rank, slot, (ax, az)));
                }
            };
        for (&npc_slot, &(ax, az)) in &self.npcs.positions {
            consider(npc_slot, npc_slot, ax, az, &mut best);
        }
        // Retail's probe walks the **actor list** and box-tests every placed
        // actor, with no "is this one a talk NPC" filter - the touched actor's
        // own record is what the dialog SM then runs. The engine's
        // `field_npc_positions` is seeded only for text-bearing NPC placements,
        // so a **minigame door** (a casino cabinet, the dance-hall desk) sat
        // outside the probe entirely and pressing the action button at one did
        // nothing at all. Its placement anchor is already carried by
        // `field_walk_touch`; admit exactly the slots that also carry an
        // interaction record and are not already NPC anchors, which is the door
        // set and nothing else.
        // REF: FUN_801cf9f4 (the actor-list walk), FUN_80039B7C
        for (&slot, &((ax, az), _)) in &self.props.walk_touch {
            if self.npcs.positions.contains_key(&slot)
                || !self.npcs.dialog_prologue.contains_key(&slot)
            {
                continue;
            }
            consider(slot, slot, ax, az, &mut best);
        }
        // A talk proxy is box-tested at its own seat and answers
        // with the actor whose conversation its touch runs: `concnow`
        // P1[26], one tile in front of the gate, for guard P1[13], who
        // stands in the wall line beyond the probe's reach.
        // REF: FUN_801cf9f4, FUN_801D5B5C
        for (&proxy, &(target, _)) in &self.npcs.talk_proxies {
            if self.npcs.positions.contains_key(&target)
                && let Some((ax, az)) = self.talk_proxy_seat(proxy)
            {
                consider(proxy, target, ax, az, &mut best);
            }
        }
        best.map(|(_, s, at)| (s, at))
    }
}

#[cfg(test)]
mod octant_tests {
    use super::*;
    use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
    use legaia_engine_vm::field::FieldCtx;

    /// Op `4C 2x` stores the octant (arm `0x801E0EB8`), and under the retail
    /// follow view the remap reads it however the camera has swept; a turned
    /// camera falls back to the azimuth.
    #[test]
    fn the_remap_reads_the_authored_octant_under_the_follow_view() {
        let mut w = World::default();
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        field_step_routed(&mut host, &mut ctx, &[0x4C, 0x26], 0);
        assert_eq!(w.locomotion.pad_octant, 6);
        w.locomotion.camera_azimuth = 3585; // yaw `511`: nearest step `7`.
        assert_eq!(w.field_pad_ring_rotation(), 7, "a turned camera derives");
        w.locomotion.pad_octant_live = true;
        assert_eq!(w.field_pad_ring_rotation(), 6, "retail's view reads it");
    }

    /// On a landing tick (`_DAT_8007B6B0 == -1000`) the store turns the
    /// player by the octants it moved (`0x801E0EE4..0x801E0EFC`).
    #[test]
    fn a_landing_turns_the_player_with_the_octant() {
        let mut w = World::default();
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.locomotion.warp.timer = legaia_engine_field::field_warp_tile::WARP_LANDED_SENTINEL;
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        field_step_routed(&mut host, &mut ctx, &[0x4C, 0x22], 0);
        assert_eq!(w.actors[0].move_state.render_26, 2 * 0x200);
    }
}
