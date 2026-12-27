//! Per-part render types: render mode, special render nodes, the part runtime, the draw record and its morph.

use super::*;

/// Upper bound on a `model_sel` that names a real mesh (`DAT_8007C018[model_sel
/// + base]`). The model library is small (~30 entries), so a part whose
/// `model_sel` is `-1` (transform node) or a large sentinel (`0x1000`, `0x4000`,
/// `0x4001` - special render-mode markers, per the summon-overlay decode) binds
/// no mesh. Mesh parts have `0 <= model_sel < MAX_MESH_SEL`.
pub const MAX_MESH_SEL: i16 = 0x100;

/// `true` when `model_sel` names a real library mesh (vs. a transform/pivot node
/// or a special-mode sentinel).
pub(super) fn is_mesh_sel(model_sel: i16) -> bool {
    (0..MAX_MESH_SEL).contains(&model_sel)
}

/// A move-VM scene-graph part's **render mode** - the `actor[+0x5A]` discriminant
/// the per-frame part tick `FUN_80021DF4` dispatches on. Each value integrates a
/// different channel set and selects a different draw/emit path; see
/// [`docs/subsystems/move-vm.md`](../../../docs/subsystems/move-vm.md) §
/// "Part render-tail" for the full table.
///
/// Only the two values the spawner `FUN_80021B04` seeds from a record's
/// `model_sel` sentinel ([`legaia_overlay_images::summon_overlay::RENDER_NODE_MODE_A`] `0x4000`, [`legaia_overlay_images::summon_overlay::RENDER_NODE_MODE_B`]
/// `0x4001`) are classified statically here - the rest of the `+0x5A` space is
/// rebound at runtime by move-VM anim ops, which the engine abstracts
/// away (it carries no `+0x5A` cell), so this is the faithful static surface.
///
/// The important fact this captures: **`SoundEmitter` (`0x4001` → `+0x5A = 5`)
/// is not a visual node** - it is a 3D positional sound-effect emitter (range /
/// volume attenuation + SE trigger), so it must be excluded from the mesh draw
/// list and routed to the audio host instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    /// `0x4000` → `+0x5A = 3`: CLUT-cell HSV cycler, not a moving particle. The
    /// `(hue, sat, val)` channels `+0x90` / `+0x92` / `+0x94` integrate by frame
    /// delta and `FUN_80019D50` recolours an image rect with them; it spawns and
    /// moves nothing (`docs/subsystems/move-vm.md`, "Mode 3").
    Particle,
    /// `0x4001` → `+0x5A = 5`: 3D positional **sound** emitter - no mesh draw.
    SoundEmitter,
}

impl RenderMode {
    /// Classify the `+0x5A` render mode `FUN_80021B04` seeds from a part record's
    /// `model_sel`. Returns `None` for ordinary mesh parts (`0 <= sel < 0x100`)
    /// and transform nodes (`-1`), whose render mode is the move-VM-driven
    /// default the engine models through its normal part transform.
    // PORT: FUN_80021B04 (the +0x5A seeding: 0x4000 -> 3, 0x4001 -> 5);
    // REF: FUN_80021DF4 (the per-mode draw/emit dispatch, host-delegated).
    ///
    /// The classification is the spawn's own: `SpawnSubmode::classify` (the
    /// init-word test at `0x80021cc0`) is the one decoder, and the two
    /// render-mode-node arms it names are the two values here.
    pub fn from_model_sel(model_sel: i16) -> Option<Self> {
        use legaia_engine_vm::move_vm::SpawnSubmode;
        match SpawnSubmode::classify(model_sel as u16) {
            SpawnSubmode::Keyframe => Some(RenderMode::Particle),
            SpawnSubmode::Tween => Some(RenderMode::SoundEmitter),
            SpawnSubmode::Negative | SpawnSubmode::Default => None,
        }
    }

    /// The raw retail `actor[+0x5A]` value (`3` for [`RenderMode::Particle`],
    /// `5` for [`RenderMode::SoundEmitter`]).
    pub fn raw(self) -> i16 {
        match self {
            RenderMode::Particle => 3,
            RenderMode::SoundEmitter => 5,
        }
    }
}

/// A live special render-mode node (a `0x4000`/`0x4001` part), surfaced for the
/// renderer (HSV recolour) / audio (positional SE) host. These carry no library mesh
/// so they never appear in [`SummonScene::part_draws`]; this is the channel a
/// host consumes them through instead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecialRenderNode {
    /// Which non-mesh behaviour the node drives (recolour or positional SE).
    pub mode: RenderMode,
    /// The node's current world position (move-VM `world_x/y/z`).
    pub world_pos: [f32; 3],
}

/// Runtime state of one staged summon part.
#[derive(Debug, Clone)]
pub struct SummonPartRuntime {
    /// `record[+0]` mesh selector (`-1` = transform/pivot node).
    pub model_sel: i16,
    /// `record[+2]`, the reserved halfword.
    pub reserved: u16,
    /// The part's move buffer (its record bytes as a u16 array; PC indexes this).
    pub buf: Vec<u16>,
    /// Live move-VM actor state.
    pub state: ActorState,
    /// `true` once the part's program halted or ran off its buffer.
    pub finished: bool,
    /// The point this part's translation glide is anchored on, when it is
    /// not the scene's [`SummonScene::origin`] - a part seated later than
    /// the scene's first, on its own spawn position ([`SummonScene::push_parts`]).
    pub origin: Option<[i16; 3]>,
    /// A label the code that seated the part keeps to find it again - a
    /// module that writes into its own spawned parts every frame (PROT 0954
    /// places its wheel icons through their `+0x14` / `+0x16`). `None` for
    /// a part nobody addresses.
    pub tag: Option<u32>,
    /// Halfword stores the code that seated the part makes into it right
    /// after the seater's own move-VM run, as `(actor offset, value)`: a
    /// stager arm writing into the part `FUN_80021B04` handed back
    /// ([`SummonScene::seat_run`] applies them once, after that run).
    pub seat_pokes: Vec<(u16, u16)>,
    /// Halve the part's speed `+0x98` after the seat run (PROT 0908's
    /// stager arm 2, `0x801F84E0..0x801F8500`).
    pub seat_halve_speed: bool,
    /// Walks begun since the part halted (`0` while it runs and on the walk
    /// it halts on). Retail's walk `FUN_8002519C` keeps a halted node linked
    /// for two more walks - the first ORs `0x2000000` into `+0x10`, the
    /// second unlinks it (`FUN_800204A4`) - so it still stands behind the
    /// parts before it until then ([`SummonScene::tick`]).
    pub halted_walks: u8,
    /// Seated during this frame's walk by a part that had a node behind it
    /// ([`ActorState::walk_successor`]): retail's walk reaches it and gives
    /// it the part tick on the frame it was seated
    /// ([`SummonScene::seat_walk`]).
    pub walk_reached: bool,
    /// Seated after this frame's walk, from a draw-time call (Deadly Rain's
    /// splashes, `FUN_80021B04` from `FUN_801F7B88` inside the battle draw
    /// tick, which runs behind the part walk): the seater's run is its only
    /// step on that frame, and the walk first reaches it on the next
    /// ([`SummonScene::tick`] skips its part tick once and clears this).
    pub after_walk: bool,
    /// The battle frame's price has met this part
    /// (`World::count_part_births`): a part costs its seating once.
    pub priced: bool,
}

impl SummonPartRuntime {
    /// Whether the part's record seats a library mesh.
    pub fn holds_mesh(&self) -> bool {
        is_mesh_sel(self.model_sel)
    }

    /// Whether retail's walk still holds this part's node: a running part,
    /// or a halted one fewer than three walks on ([`Self::halted_walks`]).
    pub fn walk_linked(&self) -> bool {
        !self.finished || self.halted_walks <= 2
    }

    /// Store halfword `value` at actor offset `off` - the offsets a stager
    /// arm writes into a part it seated: `+0x14..+0x18` (position), `+0x28`
    /// (roll), `+0x3C..+0x40` (velocity), `+0x42`, `+0x54` (wait), `+0x72`
    /// (scale), `+0x84`, `+0x96` (heading), `+0x98` (speed) and the
    /// `+0x9C..` block - and, for a capture's snapshot of a part standing
    /// inside its program, the program counter `+0x70`, the colour word
    /// `+0x74` (two halves) and the per-tick rates `+0x90..+0x94`.
    pub fn poke(&mut self, off: u16, value: u16) {
        let s = &mut self.state;
        match off {
            0x70 => s.pc = value as i16,
            0x74 => s.field_74 = (s.field_74 & 0xFFFF_0000) | u32::from(value),
            0x76 => s.field_74 = (s.field_74 & 0xFFFF) | (u32::from(value) << 16),
            0x90 => s.tween_src_x = value as i16,
            0x92 => s.tween_src_y = value as i16,
            0x94 => s.tween_src_z = value as i16,
            0x14 => s.world_x = value as i16,
            0x16 => s.world_y = value as i16,
            0x18 => s.world_z = value as i16,
            0x24 => s.render_24 = value as i16,
            0x26 => s.render_26 = value as i16,
            0x28 => s.render_28 = value as i16,
            0x3C => s.anim_3c = value as i16,
            0x3E => s.anim_3e = value as i16,
            0x40 => s.anim_40 = value as i16,
            0x42 => s.field_42 = value,
            // The one byte store a seater makes: the deformation-table row
            // `+0x6D` names (`sb`), its low byte.
            0x6D => s.face_rotation = value as u8,
            0x54 => s.wait_timer = value as i16,
            0x72 => s.field_72 = value,
            0x78 => s.field_78 = value,
            0x80 => s.anim_80 = value as i16,
            0x82 => s.anim_82 = value as i16,
            0x84 => s.anim_84 = value as i16,
            0x96 => s.tween_scale_x = value as i16,
            0x98 => s.tween_scale_y = value as i16,
            0x9A => s.tween_scale_z = value as i16,
            o if o >= 0x9C => s.set_actor_u16(usize::from(o), value),
            _ => {}
        }
    }
}

/// One live cast part as a retail state holds it: the record it runs
/// (`+0x48`, the slot-B VA the engine keeps as [`SummonPartRuntime::tag`])
/// and the halfwords [`SummonPartRuntime::poke`] seats - position, rotation
/// banks, wait and the `+0x9C..+0xCC` channel block. Installed by
/// [`crate::summon::SummonScene::install_part_snapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastPartSeed {
    pub tag: u32,
    pub pokes: Vec<(u16, u16)>,
}

/// The actor offsets a [`CastPartSeed`] carries.
pub const CAST_PART_SEED_OFFSETS: [u16; 31] = [
    0x14, 0x16, 0x18, 0x24, 0x26, 0x28, 0x54, 0x9C, 0x9E, 0xA0, 0xA2, 0xA4, 0xA6, 0xA8, 0xAA, 0xAC,
    0xAE, 0xB0, 0xB2, 0xB4, 0xB6, 0xB8, 0xBA, 0xBC, 0xBE, 0xC0, 0xC2, 0xC4, 0xC6, 0xC8, 0xCA,
];

/// `DAT_1F800393 * DAT_1F80037D` at one vsync per frame and the rate byte's
/// boot value `8` (planted at `0x80055FB4` / `0x80055FBC`).
pub const RETAIL_CHANNEL_DELTA: u16 = 8;

/// One mesh-bearing part's render draw. The transform is the engine's
/// interpretation of the move-VM state (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SummonPartDraw {
    /// Index into [`crate::world::World::global_tmd_pool`].
    pub model_index: usize,
    /// The node this draw comes from: the part's index in its scene, with
    /// the scene's own key above bit 16 once a world accessor tags it. A
    /// draw-side handle only (the smooth battle camera's lookup of where the
    /// node stood a frame ago); `None` for a draw no scene part made.
    pub node: Option<u32>,
    /// World position (move-VM `world_x/y/z`).
    pub world_pos: [f32; 3],
    /// Euler XYZ rotation in radians (from the move-VM rotation banks).
    pub rot: [f32; 3],
    /// The part's `+0x52` word (move-VM op `0x15`,
    /// `move_vm::ActorState::field_52`). Its `0x780` bits send the draw
    /// through retail's camera-relative rotation `FUN_8001CF50`; a host
    /// resolves them with `legaia_render_kernels::gte::camera_relative_model_prefix`.
    pub flags_52: u16,
    /// The part's armed VDF morph lanes - `(sub_entry_index, weight)` per
    /// lane op `0x0A` set up, while the envelope bit `0x1000` is raised.
    /// Empty (`count == 0`) for a part that draws its rest mesh. A host
    /// resolves the morphed mesh with
    /// [`crate::world::World::morphed_part_tmd`].
    pub morph: PartMorph,
    /// The part's render scale `+0x72` (`0x1000` = unit). The model draw at
    /// `0x8001B160` scales the mesh by `+0x72 / 0x1000` when it is not
    /// `0x1000` (`0x8001B240..0x8001B2C4`).
    pub scale: u16,
    /// The colour word `+0x74` and depth-cue level `+0x78` the model draw
    /// hands the prim dispatcher `FUN_80043390`: ABE / ABR ORed into every
    /// packet, each packet colour cued toward the word's far colour by the
    /// level. A black far colour under an additive ABR is how a part fades:
    /// the Spirit aura's op `0x0D` ramps the level from `0x1000` (black) to
    /// `0` and back.
    pub colour: legaia_render_kernels::sprite_arm::ColourWord,
    /// The part's shatter word `+0x7A`: non-zero breaks its mesh apart
    /// through the shatter renderer ([`crate::part_shatter`]).
    pub shatter: i16,
    /// The deformation-table row (`0x8007BE60`) the part's `+0x6D` names:
    /// the burst offset and the flag half of the shatter word. Zero for a
    /// part whose row nothing wrote.
    pub shatter_row: legaia_render_kernels::shatter::ShatterRow,
    /// The frame a sweep row measures its front in: the part's GTE matrix
    /// under the frame's camera, which a host that draws from retail's
    /// vantage stands in. `None` measures along the part's own axes
    /// ([`legaia_render_kernels::shatter::SweepFrame::MODEL`]).
    pub shatter_sweep: Option<legaia_render_kernels::shatter::SweepFrame>,
    /// The part's `+0x42`. Raised, the actor render's model loop sends it
    /// down its far arm (`bne s7,zero` at `0x8001B454`), through the table
    /// renderer `FUN_8002735C` instead of the prim dispatcher: row
    /// `+0x42 - 1` of the object-effect table clips the mesh, and every face
    /// takes the winding test whatever the colour word says.
    pub object_effect_kind: u16,
    /// The part's primitives link ten ordering-table buckets nearer
    /// ([`crate::effect_ribbon::links_near_buckets`]).
    pub near_buckets: bool,
    /// The view depth under which the dispatcher skips the part whole. A mesh
    /// part takes the same arm as a draw-kind-4 node
    /// ([`crate::effect_ribbon::node_near_reject_depth`]): any part
    /// whose origin stands behind the camera draws nothing.
    pub near_reject_depth: Option<f32>,
}

impl SummonPartDraw {
    /// Whether the part's primitives link at their farthest corner: its colour
    /// word asks for it and a leaf that reads the bit draws it
    /// ([`crate::effect_ribbon::node_reaches_dispatcher`]).
    pub fn links_at_far_corner(&self) -> bool {
        self.colour.links_at_far_corner() && self.shatter == 0 && self.object_effect_kind == 0
    }

    /// Whether the draw renders its pool mesh untouched: no morph lane, unit
    /// scale and a colour word that changes no packet. A host that keeps the
    /// pool meshes resident can draw such a part by index; any other part
    /// needs [`crate::world::World::part_draw_vram_mesh`].
    pub fn draws_rest_mesh(&self) -> bool {
        self.morph.count == 0
            && self.scale == SPAWN_RENDER_SCALE
            && !self.colour.semi
            && self.colour.abr == 0
            && self.colour.ir0 == 0
            && self.shatter == 0
            && self.object_effect_kind == 0
    }

    /// The colour word's depth cue over packet colours.
    pub fn cue_colours(&self, colours: &mut [[u8; 3]]) {
        if self.colour.ir0 != 0 {
            for c in colours {
                *c = self.colour.cue(*c);
            }
        }
    }

    /// Apply the model draw's per-part render state to a local-space mesh:
    /// the shatter word, the render scale, then each packet's colour
    /// through the colour word's depth cue with its ABE / ABR ORed into the
    /// TSB (the dispatcher ORs both into the packets it writes,
    /// `0x80043504..0x80043510`).
    pub fn apply_render_state(&self, mesh: &mut legaia_tmd::mesh::VramMesh) {
        // The shatter works on the object-local vertices, ahead of the
        // object matrix that carries the scale.
        if let Some(m) = crate::part_shatter::shatter_part_mesh_swept(
            mesh,
            self.shatter,
            self.shatter_row,
            self.shatter_sweep
                .unwrap_or(legaia_render_kernels::shatter::SweepFrame::MODEL),
        ) {
            *mesh = m;
        }
        if self.scale != SPAWN_RENDER_SCALE {
            let k = f32::from(self.scale) / 4096.0;
            for p in &mut mesh.positions {
                *p = p.map(|v| v * k);
            }
        }
        self.cue_colours(&mut mesh.colors);
        let abr = u16::from(self.colour.abr) << 5;
        let semi = if self.colour.semi {
            legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT
        } else {
            0
        };
        if abr | semi != 0 {
            for ct in &mut mesh.cba_tsb {
                ct[1] |= abr | semi;
            }
        }
    }

    /// [`Self::apply_render_state`] for the mesh's **untextured** prims - the
    /// `F*` / `G*` packets the colour pipeline draws
    /// ([`legaia_tmd::mesh::ColorMesh`]): the render scale, the colour word's
    /// depth cue on the packet colour (an untextured prim has no texel to
    /// modulate, so the cued colour is the fill) and its ABE, and **not** its
    /// ABR. The dispatcher stages the two apart (`0x80043504..0x8004351C`:
    /// ABR `<< 21` to `0x1F800030`, ABE `<< 25` to `0x1F800034`), and the
    /// untextured leaves read only the ABE word, ORed into the code byte
    /// (`lw v0,-0x2e0(t2)` / `or t8,t8,v0` at `0x800449B8` in the kind-12
    /// leaf, `0x80044B94` in kind 13); only the textured leaves read the ABR
    /// word into their page halfword. An `F*` / `G*` packet has no page, so
    /// it blends in the ABR the GPU's texpage register holds when it is
    /// drawn - the last `E1` or textured polygon before it in the table -
    /// which is mode `0` for every part the hosts draw this way: the map
    /// display's pointer (`0xC9000000`, ABR `1`) follows the ground's ABR-0
    /// packets in retail's table, an average, not an add
    /// (`docs/subsystems/renderer-port/psx-rendering.md`, "The GPU carries its draw mode").
    ///
    /// The shatter word is not applied here: no shipped part that carries
    /// one draws untextured prims, and the shatter kernel splits a
    /// [`legaia_tmd::mesh::VramMesh`].
    pub fn apply_render_state_color(&self, mesh: &mut legaia_tmd::mesh::ColorMesh) {
        if self.scale != SPAWN_RENDER_SCALE {
            let k = f32::from(self.scale) / 4096.0;
            for p in &mut mesh.positions {
                *p = p.map(|v| v * k);
            }
        }
        self.cue_colours(&mut mesh.colors);
        if self.colour.semi {
            mesh.blend.resize(mesh.positions.len(), 0);
            for b in &mut mesh.blend {
                *b |= legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT;
            }
        }
    }
}

/// A part's live morph lanes, carried by value on [`SummonPartDraw`] (the
/// retail arrays op `0x0A` writes: `+0x6C` count, `+0xB0 + lane` index byte,
/// `+0xA0 + lane*2` weight - [`legaia_engine_vm::vdf_morph::actor_morph_lanes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PartMorph {
    pub lanes: [(u8, u16); legaia_engine_vm::vdf_morph::ACTOR_MORPH_LANES],
    pub count: u8,
}

impl PartMorph {
    /// The armed lanes of a part state, or the empty morph when its envelope
    /// bit is clear.
    pub fn of(state: &ActorState) -> Self {
        let mut out = Self::default();
        if state.flags & legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE == 0 {
            return out;
        }
        for (i, lane) in legaia_engine_vm::vdf_morph::actor_morph_lanes(state)
            .into_iter()
            .take(out.lanes.len())
            .enumerate()
        {
            out.lanes[i] = lane;
            out.count = i as u8 + 1;
        }
        out
    }

    /// The armed lanes.
    pub fn lanes(&self) -> &[(u8, u16)] {
        &self.lanes[..usize::from(self.count)]
    }
}

/// The prim kind handler bank 3 tessellates: `19`, the gouraud-textured quad
/// (`GT4`), taken by the prim dispatcher as the group flags `>> 1`
/// (`srl s5,s7,0x11` at `0x800435A4`).
pub const BANK3_SPLIT_KIND: u16 = 19;

/// Draw a part mesh's `GT4`s the way handler bank 3 draws them: a colour
/// word carrying `0x20000000` (`ColourWord::split_quads`) sends the model
/// draw's prims to bank 3, whose kind-19 leaf `FUN_80045BB4` splits each
/// quad into sixteen `POLY_GT3`s
/// ([`legaia_render_kernels::sprite_arm::subdivide_quad`]); every other kind
/// takes bank 1's leaf and stays whole. Each `GT3` is then its own primitive
/// to the near reject and the GPU's size limit, and is mapped affinely on its
/// own: over a quad that spans a large depth range, retail's sixteen
/// triangles follow the perspective where two would smear the texture.
///
/// `mesh` is a [`legaia_tmd::mesh::tmd_to_vram_mesh`] build (a quad is four
/// fresh vertices indexed `0, 1, 2, 1, 3, 2`), `group_flags` its per-vertex
/// group flags ([`legaia_tmd::mesh::tmd_to_vram_mesh_with_group_flags`]).
/// Positions are the TMD's integer vertices, so the split's `sra` halvings
/// see the words retail's leaf reads.
///
/// The split alone, every quad kept; the live draw takes
/// [`split_bank3_quads_kept`].
pub fn split_bank3_quads(mesh: &mut legaia_tmd::mesh::VramMesh, group_flags: &[u16]) {
    split_bank3_quads_kept(mesh, group_flags, |_| true);
}

/// [`split_bank3_quads`] with the leaf's whole-quad rejects ahead of the
/// split: `keep` sees each bank-3 quad's four corners (the mesh's local
/// positions, corner order `0..=3`) and a quad it refuses is not drawn at
/// all - retail's leaf drops it on its winding and on the four corners all
/// lying off one screen edge before it splits anything
/// ([`legaia_render_kernels::prim_near_reject::bank3_quad_rejected`]). The
/// other kinds pass as they are.
///
/// PORT: FUN_80045BB4 (the model draw's kind-19 prims on bank 3)
pub fn split_bank3_quads_kept(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    group_flags: &[u16],
    mut keep: impl FnMut(&[[f32; 3]; 4]) -> bool,
) {
    use legaia_render_kernels::sprite_arm::{SplitVertex, subdivide_quad_quad_wound};
    let is_quad = |ix: &[u32], k: usize| {
        let a = ix[k];
        ix.get(k..k + 6) == Some(&[a, a + 1, a + 2, a + 1, a + 3, a + 2][..])
    };
    let splits = |ix: &[u32], k: usize| {
        is_quad(ix, k) && group_flags.get(ix[k] as usize).map(|f| f >> 1) == Some(BANK3_SPLIT_KIND)
    };
    let corners_of = |m: &legaia_tmd::mesh::VramMesh, a: u32| -> [[f32; 3]; 4] {
        std::array::from_fn(|c| m.positions[a as usize + c])
    };
    // The output's size, so the per-frame build allocates once.
    let (mut verts, mut k) = (0, 0);
    while k + 3 <= mesh.indices.len() {
        let (n, step) = if splits(&mesh.indices, k) {
            let kept = keep(&corners_of(mesh, mesh.indices[k]));
            (if kept { 16 * 3 } else { 0 }, 6)
        } else if is_quad(&mesh.indices, k) {
            (4, 6)
        } else {
            (3, 3)
        };
        verts += n;
        k += step;
    }
    let src = std::mem::replace(
        mesh,
        legaia_tmd::mesh::VramMesh {
            positions: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            cba_tsb: Vec::with_capacity(verts),
            indices: Vec::with_capacity(verts * 2),
            normals: Vec::with_capacity(verts),
            colors: Vec::with_capacity(verts),
        },
    );
    // Copy vertex `i` and return its new index.
    let copy = |m: &mut legaia_tmd::mesh::VramMesh, i: usize| -> u32 {
        m.positions.push(src.positions[i]);
        m.uvs.push(src.uvs[i]);
        m.cba_tsb.push(src.cba_tsb[i]);
        m.normals.push(src.normals[i]);
        m.colors.push(src.colors[i]);
        (m.positions.len() - 1) as u32
    };
    let ix = &src.indices;
    let mut k = 0;
    while k + 3 <= ix.len() {
        let a = ix[k];
        if splits(ix, k) {
            if !keep(&corners_of(&src, a)) {
                k += 6;
                continue;
            }
            let a = a as usize;
            let corners: [SplitVertex; 4] = std::array::from_fn(|c| SplitVertex {
                pos: src.positions[a + c].map(|v| v as i16),
                rgb: src.colors[a + c],
                uv: src.uvs[a + c],
            });
            for tri in subdivide_quad_quad_wound(corners) {
                for v in tri {
                    mesh.indices.push(mesh.positions.len() as u32);
                    mesh.positions.push(v.pos.map(f32::from));
                    mesh.uvs.push(v.uv);
                    mesh.cba_tsb.push(src.cba_tsb[a]);
                    mesh.normals.push([0.0; 3]);
                    mesh.colors.push(v.rgb);
                }
            }
            k += 6;
        } else if is_quad(ix, k) {
            // A whole quad keeps its four shared corners, so the hosts still
            // read it as one primitive.
            let b = copy(mesh, a as usize);
            for c in 1..4 {
                copy(mesh, a as usize + c);
            }
            mesh.indices
                .extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
            k += 6;
        } else {
            for j in 0..3 {
                let v = copy(mesh, ix[k + j] as usize);
                mesh.indices.push(v);
            }
            k += 3;
        }
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    /// A `tmd_to_vram_mesh`-shaped quad (four fresh corners, `0, 1, 2, 1,
    /// 3, 2`) followed by a triangle.
    fn quad_and_tri() -> legaia_tmd::mesh::VramMesh {
        let corner = |x: f32, y: f32| [x, y, 0.0];
        legaia_tmd::mesh::VramMesh {
            positions: vec![
                corner(0.0, 0.0),
                corner(64.0, 0.0),
                corner(0.0, 64.0),
                corner(64.0, 64.0),
                corner(0.0, 0.0),
                corner(8.0, 0.0),
                corner(0.0, 8.0),
            ],
            uvs: vec![[0, 0], [32, 0], [0, 32], [32, 32], [0, 0], [1, 0], [0, 1]],
            cba_tsb: vec![[1, 2]; 7],
            indices: vec![0, 1, 2, 1, 3, 2, 4, 5, 6],
            normals: vec![[0.0; 3]; 7],
            colors: vec![
                [0, 0, 0],
                [128, 128, 128],
                [128, 128, 128],
                [64, 64, 64],
                [9, 9, 9],
                [9, 9, 9],
                [9, 9, 9],
            ],
        }
    }

    #[test]
    fn a_gt4_splits_into_sixteen_gt3s_and_other_kinds_stay_whole() {
        let mut m = quad_and_tri();
        split_bank3_quads(&mut m, &[0x26; 7]);
        assert_eq!(m.indices.len(), 16 * 3 + 3);
        // The split's centre: the corners' mean position and colour.
        assert!(m.positions.contains(&[32.0, 32.0, 0.0]));
        assert!(m.colors.contains(&[80, 80, 80]));
        // The triangle passes through untouched.
        assert_eq!(
            m.positions[16 * 3..],
            [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 8.0, 0.0]]
        );

        // A quad the leaf rejects whole draws nothing; the triangle stays.
        let mut dropped = quad_and_tri();
        split_bank3_quads_kept(&mut dropped, &[0x26; 7], |c| c[3] != [64.0, 64.0, 0.0]);
        assert_eq!(dropped.indices.len(), 3);
        assert_eq!(dropped.positions.len(), 3);

        // A flat-textured quad (kind 15, flags `0x1E`) takes bank 1's leaf.
        let mut flat = quad_and_tri();
        split_bank3_quads(&mut flat, &[0x1E; 7]);
        assert_eq!(flat.indices.len(), 9);
        assert_eq!(flat.positions, quad_and_tri().positions);
    }
}
