//! Ambient field-effect parts - the scene-entry move-VM effect tree.
//!
//! Retail stages a scene's ambience through the prescript stager bundle: at
//! scene entry each MAN partition-1 **effect-actor** script (a dedicated
//! `install id N` + infinite-loop record) installs one stager record via
//! field-VM op `0x34` sub-3 → `FUN_800252EC` → the part stager
//! `FUN_80021B04`, which runs the record's move-VM bytecode **once
//! immediately** and then every game tick. Installer records fan out with
//! op `0x25` child spawns (each child also first-run at spawn), building the
//! scene's ambient tree - for jou: the lightning director, fifteen CLUT-cell
//! cyclers tiling the flesh palette row, the flag-gated lightning palette,
//! and the ambient SFX loop. See `docs/subsystems/field-ambient-fx.md`.
//!
//! Two properties force this path off the [`legaia_engine_effects::summon::SummonScene`]
//! stand-in and onto the shared bundle:
//!
//! 1. **In-place self-modification.** The spawn fan-out relies on ext op
//!    `0x1E` patching the shared bundle between spawns (jou's cycler record
//!    steps its own op-`0x2C` capture `x` by 16 per instance, tiling the
//!    CLUT row). Parts therefore snapshot their bytecode **at spawn time**
//!    from the live bundle, and a part steps one opcode at a time with every
//!    bytecode write landed in both the bundle and its own snapshot before
//!    the next fetch ([`ambient_actor_tick`]) - retail's direct memory
//!    writes, so a later op of the same run reads the patched operand.
//! 2. **The mode-3 render tail.** `0x4000` render-mode parts run the
//!    per-frame CLUT-cell integrator (`FUN_80021DF4` mode-3 arm) and emit
//!    HSV palette rewrites ([`legaia_engine_field::clut_cell_fx`]), which need a VRAM
//!    surface - the renderer drives [`World::step_ambient_fx`] with its
//!    software VRAM exactly like the scripted-CLUT sibling
//!    [`World::step_clut_fx`].
//!
//! 3. **The mode-4 render tail.** The scroller sibling ([`legaia_engine_field::vram_scroll`])
//!    rotates an authored VRAM rect in place once per fired period. That
//!    write is *destructive* rather than recomputed-from-capture, so its
//!    requests are queued per game tick and drained against the same VRAM
//!    surface in tick order.
//!
//! Retail reaches this chain from exactly **one** site. The field VM's op
//! `0x34` sub-3 arm is `0x801E00B0`'s `jal 0x800252EC`, and the scene-entry
//! installer `FUN_8003A1E4` has no install code of its own - it calls
//! `FUN_801DE840`, the same dispatcher, for one frame slice per just-spawned
//! placement. Scene-entry and runtime installs are therefore the same thing
//! seen at two moments, and both land here
//! ([`World::spawn_ambient_record_at`]). The `SummonScene`-backed
//! [`World::spawn_field_stager`] is an earlier, thinner port of the same
//! `FUN_800252EC` chain that carries neither render tail; it survives only as
//! the play-window's `J`-key debug exerciser and is not on any retail path.
//!
//! PORT: FUN_80021B04 (spawn-time first run + per-tick move-VM drive for
//! the prescript-record parts; the per-tick half runs the part tick's
//! channel and motion blocks around the VM - [`legaia_engine_effects::part_motion`])
//! REF: FUN_800252EC, FUN_80021DF4, FUN_80019D50, FUN_801DE840

use super::*;
use legaia_engine_field::clut_cell_fx::{self, ClutCellFx};
use legaia_engine_field::vram_scroll::{self, VramScrollFx};
use legaia_engine_vm::move_vm::{self, ActorState, ActorTickOutcome};

/// The bundle words a part's run keeps readable ahead of its PC: more than any
/// op but the keyframe lists reads.
const PART_WORDS_AHEAD: usize = 64;

/// Per-tick opcode budget for one ambient part (the records are small; the
/// budget only guards a malformed stream).
const AMBIENT_PART_BUDGET: usize = 512;

/// What one entry of the move VM ran: its passes and their price
/// ([`move_vm::op_pass_cycles`]).
#[derive(Debug, Clone, Copy, Default)]
struct VmRun {
    ops: u16,
    cycles: u32,
}

/// [`move_vm::actor_tick`] for an ambient part, with retail's **in-place**
/// bytecode writes: retail's ops write `_DAT_8007B8D0` memory directly, so an
/// op that patches a later operand of its own record is read by that later op
/// in the same run. The VM fetches operands from a slice, so the port steps
/// one opcode at a time and lands every self-write into the part's buffer
/// (and the shared bundle) before the next fetch. jou's flesh cyclers depend
/// on it: each instance's ext `0x1E` bumps its own following op-`0x2C` capture
/// `x` by 16 and the capture then reads the bumped value, so the fifteen
/// instances tile cells `0x10..=0xF0` of CLUT row 502, as in retail.
///
/// An op-`0x25` child is seated and runs its spawn-time first run **inside**
/// the spawn op, as `FUN_80021B04` does from the op's arm (`0x80023900`):
/// its `rand()` draws land between the parent's, and the parent's later ops
/// read the shared bundle words the child wrote. `uru2`'s rain record
/// `0x6A2` spawns a splash (`25 0C`) and then draws the three picks that
/// choose the system flag its second spawn (`25 0D`) tests; with the child
/// run after the parent's whole pass, the picks drew the splash's values and
/// the second spawn went the other way.
///
/// `buf` is left as the run left it. It starts as the part's own record and
/// takes the words behind it as the PC reaches them: retail's PC runs over
/// the bundle in memory, and a program that falls off its end runs the next
/// record's words. `map01`'s record `0x3AE` ends on op `0x19` with no halt;
/// when its loop is spent the PC skips the next record's `0xFFFF` and reads
/// its header and body as `00 18 0A 09` (a velocity), `05 09 50 25` (a
/// rotation) and `0E 08` (a scale), which send the part and the beams it
/// spawns out along a line.
///
/// PORT: FUN_80021DF4 (the move-VM gate + call, `0x80022B94..0x80022BBC`)
/// REF: FUN_80021B04, FUN_80023070 (op `0x25`, `0x800238D8..0x80023908`)
fn ambient_actor_tick(
    host: &mut MoveVmHostImpl<'_>,
    state: &mut ActorState,
    buf: &mut Vec<u16>,
    record_words: usize,
    run: &mut VmRun,
    depth: usize,
) -> ActorTickOutcome {
    use legaia_engine_vm::move_vm::StepResult;
    *run = VmRun::default();
    if state.wait_timer >= 0 {
        return ActorTickOutcome::Waiting;
    }
    let mut result = StepResult::Pending { opcode: 0xFFFF };
    let mut frame = move_vm::FrameStep::default();
    for _ in 0..AMBIENT_PART_BUDGET {
        let want = usize::try_from(state.pc).map_or(0, |pc| pc + PART_WORDS_AHEAD);
        if buf.len() < want {
            let from = (record_words + buf.len()) * 2;
            let to = (record_words + want) * 2;
            let bundle = &host.world.props.stager_bytes;
            let tail = bundle.get(from..to.min(bundle.len())).unwrap_or(&[]);
            buf.extend(
                tail.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c)),
            );
        }
        // Every pass of the dispatch loop counts, a skipped word included:
        // each runs the fetch at `0x800230B0`.
        run.ops = run.ops.saturating_add(1);
        run.cycles += buf
            .get(state.pc as usize)
            .map_or(0, |&w| move_vm::op_pass_cycles(w));
        let Some(r) = frame.step(host, state, buf) else {
            continue;
        };
        for (word, value) in std::mem::take(&mut host.deferred_writes) {
            if let Some(slot) = buf.get_mut(word) {
                *slot = value;
            }
            let byte = (record_words + word) * 2;
            if let Some(b) = host.world.props.stager_bytes.get_mut(byte..byte + 2) {
                b.copy_from_slice(&value.to_le_bytes());
            }
        }
        let spawns = std::mem::take(&mut host.child_spawns);
        if !spawns.is_empty() {
            host.world.spawn_ambient_children(spawns, depth);
            // The children wrote the shared bundle; the parent's next fetch
            // reads it there.
            for (i, w) in buf.iter_mut().enumerate() {
                let byte = (record_words + i) * 2;
                if let Some(b) = host.world.props.stager_bytes.get(byte..byte + 2) {
                    *w = u16::from_le_bytes([b[0], b[1]]);
                }
            }
        }
        if !matches!(r, StepResult::Advance) {
            result = r;
            break;
        }
    }
    if state.flags & 0x8 != 0 {
        return ActorTickOutcome::Halted;
    }
    match result {
        StepResult::Wait => ActorTickOutcome::WaitSeeded,
        StepResult::EndOfBuffer { opcode } => ActorTickOutcome::EndOfBuffer { opcode },
        StepResult::Pending { opcode: 0xFFFF } | StepResult::Advance => {
            ActorTickOutcome::BudgetExhausted
        }
        StepResult::Pending { opcode } => ActorTickOutcome::Pending { opcode },
        StepResult::Halt => ActorTickOutcome::Halted,
    }
}

/// The cull radius (`+0x58`) an ambient part carries into `FUN_801D79E8`.
/// The port does not model the byte; every stager part in the noaru and
/// kor5 captures reads `0x7F`, which widens the window test past any reach,
/// so only the region box culls a part.
const AMBIENT_PART_CULL_RADIUS: i16 = 0x7F;

/// Recursion guard for op-`0x25` spawn chains within one tick.
const MAX_SPAWN_DEPTH: usize = 16;

/// Cap on simultaneously live ambient parts, taken from retail's own actor
/// pool: `FUN_800203EC` seeds the free stack with `0x8E` down to `0`, i.e.
/// **143 slots** of `0xD8` bytes, and `FUN_80020454` hands them out one at a
/// time. That pool is shared with every other actor in the scene, so 143 is a
/// ceiling the ambient tree alone never has, not a budget it is entitled to.
///
/// Exhausting it is an error path in retail too - `FUN_80020DE0` prints a
/// diagnostic through `FUN_800567A8` and returns null - so
/// [`World::push_ambient_part`] logs rather than dropping the spawn silently,
/// and [`World::ambient_pool_exhausted`] makes the state queryable.
pub const MAX_AMBIENT_PARTS: usize = 143;

/// The bit the actor-list walk `FUN_8002519C` raises on a halted node the
/// first time it reaches it (`lui s3,0x200`, `or` at `0x800252A0`); the walk
/// after that tears the node down and frees its slot.
pub(super) const HALT_SEEN_FLAG: u32 = 0x0200_0000;

/// Cap on a mode-4 part's undrained strip rotations. Retail applies each
/// one inside the tick that fired it; this only bounds a host that banks
/// ticks without ever passing a VRAM surface (headless sims, tests).
const MAX_PENDING_SCROLLS: usize = 64;

/// One live draw-kind-4 sprite-arm node of a **retail** state, as the
/// retail comparison's image child installs it
/// ([`World::install_sprite_arm_snapshot`]): the stager record it runs
/// (`+0x48` less the bundle base `_DAT_8007B8D0`), its position, rotation
/// banks, render scale `+0x72`, far colour `+0x74` and depth-cue level
/// `+0x78` - what the sheet's draw reads - and, for a keyframe-pose node
/// (`+0x5A == 6`), the 8-byte clip entries the mode-6 tail packed into its
/// `+0x4C` block (entries from `+8`, `FUN_80021DF4` `0x80022EFC..`): where
/// each of the node's sheets stands relative to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteArmSeed {
    pub record_off: u32,
    pub pos: [i16; 3],
    pub rot: [i16; 3],
    pub scale: u16,
    pub colour: u32,
    pub level: u16,
    pub pose: Vec<[u8; 8]>,
    /// For a default-arm node (no sprite-arm bit), the builder's growing
    /// channels as the displayed frame drew them: the radii `+0xB4` /
    /// `+0xB6`, the heights `+0xB8` / `+0xBA` and the length `+0xC8`, each
    /// taken back the display lag along its own rate `+0xC0..+0xCA`. For a
    /// sheet, the same words (its size `+0xB4 / +0xB6`) where a capture's
    /// sidecar recorded them. `None` keeps the engine's own.
    pub shape: Option<[i16; 5]>,
    /// For a default-arm node, the columns its builder cuts the ring into
    /// (`+0x9C`, `FUN_80028158`), a stager op's operand, which a record may
    /// draw at random: `garmel`'s arcs hold `64..95`. `None` keeps the
    /// engine's own draw.
    pub columns: Option<u16>,
    /// For a flipbook sheet (`+0x5A == 2`), the texture cell `+0xA8..+0xAE`
    /// its program had turned to on the displayed frame: a torch's page is
    /// time since the entry. `None` keeps the engine's own.
    pub cell: Option<[i16; 4]>,
}

/// A turning ambient part's render banks `+0x24..+0x28` as a capture's
/// displayed frame drew them ([`World::seat_ambient_part_banks`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmbientBankSeed {
    /// The part's record offset inside the stager bundle (`+0x48` less
    /// `_DAT_8007B8D0`), the key [`AmbientPart::record_off`] carries.
    pub record_off: u32,
    pub rot: [i16; 3],
}

impl AmbientBankSeed {
    /// The [`Self::record_off`] of the map display's pointer, whose record is
    /// the display's own and lies in no stager bundle.
    pub const MAP_POINTER: u32 = u32::MAX;
}

/// A live ambient part's move-VM program state as a retail state holds it
/// ([`World::seat_ambient_part_vm`]): where its program stands and what it is
/// counting, the words a part's next tick reads before it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmbientVmSeed {
    /// The part's record offset inside the stager bundle, as
    /// [`AmbientBankSeed::record_off`].
    pub record_off: u32,
    /// `+0x70`, the PC in u16 units over the record.
    pub pc: i16,
    /// `+0x54`, the wait timer (`WAIT_SET v` stores `v << 3`).
    pub wait_timer: i16,
    /// `+0x88` / `+0x8A`, the saved loop PCs; `+0x8C` / `+0x8E`, the loop
    /// counters (ops `0x18`..`0x1B`).
    pub loops: [u16; 4],
    /// `+0x5C`, the anim-loop counter.
    pub field_5c: i16,
    /// `+0x14` / `+0x16` / `+0x18`, where the part stands: what a part
    /// stood up for the state ([`World::seat_ambient_part_vm`]) is seated
    /// on, since the draw walk prices it by it (drawn or near-rejected).
    pub pos: [i16; 3],
    /// A mode-3 CLUT-cell cycler's levels where the seed carries them
    /// ([`AmbientCellSeed`]); `None` keeps the engine's.
    pub cell: Option<AmbientCellSeed>,
    /// A mode-4 scroller's period countdown `+0xC6` where the seed carries
    /// it; `None` keeps the engine's. The countdown is time since the part's
    /// spawn, which a respawned tree does not replay: `tunnelc`'s two
    /// scrollers fired a game frame after retail's on every period.
    pub scroll_countdown: Option<i16>,
}

/// A live ambient part a retail state holds, whole
/// ([`World::stand_up_ambient_parts`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmbientPartSeed {
    /// As [`AmbientVmSeed::record_off`].
    pub record_off: u32,
    /// The actor record's halfwords from `+0x00` (`0xD8` bytes).
    pub words: Vec<u16>,
}

/// A keyframe-pose part's pose block and cursor as a retail state holds them
/// ([`World::seat_ambient_part_keyframes`]). `map01`'s mist sheets drift on
/// these for the scene's life, so where they stand is time since the entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmbientKeyframeSeed {
    /// As [`AmbientVmSeed::record_off`].
    pub record_off: u32,
    /// The blend cursor `+0x22`.
    pub cursor: i16,
    /// `+0xCC` / `+0xCE`, the latched PCs, the cursor rate `+0xD0` and
    /// `+0xD2`.
    pub latch: [u16; 4],
    /// The block's 24-byte records: six halfwords of the current keyframe,
    /// six of the target.
    pub frames: Vec<[i16; 12]>,
}

/// A mode-3 CLUT-cell cycler's own words (`clut_cell_fx::mode3_integrate`
/// reads them every tick): where its adds stand, how fast they move, its
/// white blend and its gate. Rogue's Tower's torch rows ease on these, so a
/// part seated on its program alone draws the head-of-tree level
/// (`World::seat_ambient_part_vm`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmbientCellSeed {
    /// `+0x90` / `+0x92` / `+0x94`, the H / S / V adds.
    pub adds: [i16; 3],
    /// `+0x96` / `+0x98` / `+0x9A`, their rates.
    pub rates: [i16; 3],
    /// `+0x68` / `+0x6A`, the white amount and its rate.
    pub white: [i16; 2],
    /// `+0x9C`, the frame gate (low halfword).
    pub gate: i16,
    /// `+0x9E`, the blend mode.
    pub mode: u16,
}

/// A positional sound emitter retail holds, for
/// [`World::seat_missing_emitters`]: its program words, its world position
/// (`+0x14`, `+0x16`, `+0x18`) and its left / right levels (`+0x90`,
/// `+0x92`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AmbientEmitterSeed {
    pub vm: AmbientVmSeed,
    pub pos: [i16; 3],
    pub levels: (i16, i16),
}

/// Seat a keyframe-pose node so its mode-6 pack reproduces `entries`: each
/// part's current and target keyframes both hold the packed values, so the
/// blend at any cursor packs them back byte for byte.
fn seat_pose(st: &mut ActorState, entries: &[[u8; 8]]) {
    if st.move_submode != 6 || entries.len() != st.keyframe_pose.len() {
        return;
    }
    for (kf, e) in st.keyframe_pose.iter_mut().zip(entries) {
        let x = i16::from(e[0]) | (i16::from(e[2] & 0x0F) << 8);
        let y = i16::from(e[1]) | (i16::from(e[2] & 0xF0) << 4);
        let z = i16::from(e[3]) | (i16::from(e[4] & 0x0F) << 8);
        let (rxz, ry) = (i16::from(e[5]) << 4, i16::from(e[6]) << 4);
        for base in [0usize, 6] {
            kf[base + 1] = rxz;
            kf[base + 2] = ry;
            kf[base + 3] = x;
            kf[base + 4] = y;
            kf[base + 5] = z;
        }
    }
}

/// One live ambient move-VM part.
#[derive(Debug, Clone)]
pub struct AmbientPart {
    /// Byte offset of the part's record inside the shared stager bundle
    /// (`World::props.stager_bytes`) - the base `move_bytecode_*` word
    /// offsets translate against.
    pub record_off: usize,
    /// `record[+0]` mesh selector (`-1` transform node, `0x4000`/`0x4001`
    /// render-mode nodes, `>= 0` library mesh).
    pub model_sel: i16,
    /// `record[+2]`, the reserved halfword.
    pub reserved: u16,
    /// Snapshot of the record's u16 words (header + bytecode), taken from
    /// the live bundle at spawn time and kept in sync with flushed
    /// bytecode writes.
    pub buf: Vec<u16>,
    /// Move-VM actor state (PC in u16 units over `buf`).
    pub state: ActorState,
    /// Set once the part halts / runs off its buffer.
    pub finished: bool,
    /// Latest mode-3 CLUT-cell write this part emitted (refreshed per game
    /// tick; applied to VRAM by [`World::step_ambient_fx`]).
    pub cell_fx: Option<ClutCellFx>,
    /// The part's op-`0x2C` capture and this tick's upload, for the mode-3
    /// arm ([`CyclerCapture`]).
    pub cycler: CyclerCapture,
    /// Mode-4 strip rotations this part has fired but not yet applied to
    /// VRAM. Each entry is one game tick's rotate; [`World::step_ambient_fx`]
    /// drains them in tick order (the writes are destructive, so unlike
    /// [`cell_fx`](Self::cell_fx) they cannot be recomputed from a capture).
    pub scroll_fx: Vec<VramScrollFx>,
    /// Morph-lane weight snapshot from the previous tick (change detection
    /// for the VDF render substitution's dirty set).
    pub prev_morph_weights: Vec<u16>,
    /// The passes of the move-VM dispatch loop the part's last tick that
    /// entered the VM ran (`0` before it first ran): what the frame-cost
    /// model prices a tick that enters it by.
    pub last_vm_ops: u16,
    /// What those passes cost, by their opcodes
    /// ([`move_vm::op_pass_cycles`]).
    pub last_vm_cycles: u32,
    /// Whether the part's last tick entered the move VM. A frame priced after
    /// its own tick reads it: the wait has moved on to the next one's.
    pub vm_entered: bool,
    /// How many of those passes were op `0x40`, libgpu's `MoveImage`
    /// (`FUN_80058490`), which costs far more than a pass.
    pub last_image_moves: u16,
    /// Whether the part's last tick fired its mode-4 strip rotation: the
    /// tick ran the rotate's `MoveImage` passes (`FUN_80021DF4`'s mode-4
    /// arm), which the frame-cost model prices
    /// ([`super::WorldToggles::field_cost_scroll_fire`]).
    pub scroll_fired: bool,
    /// Seated by a list-`2` context on a pass whose part walk was already
    /// over in retail's order: the walk this pass still owes here skips the
    /// part once ([`World::with_list_two_context`]).
    pub behind_walk: bool,
}

/// A mode-3 part's own capture buffer and what its arm did this tick.
///
/// Op `0x2C` takes the part's rect out of VRAM with `StoreImage`
/// (`FUN_8005842C` at `0x80023A30`) into a buffer of the part's own, and the
/// arm recolours that buffer on every upload (`FUN_80019D50`, its
/// `LoadImage` onto the same rect). A capture is the rect as it stands when
/// the op runs, a recolour another part uploaded there included: `opstati`'s
/// record 4 greys the scene's CLUT rows (`2B 00 FC00 00`), and the part it
/// spawns as it halts captures the grey rows and tints them (`2B 38 80 00`),
/// so the scene draws in sepia.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CyclerCapture {
    /// The captured texels, `None` before the part's op `0x2C` has been
    /// read out of VRAM.
    pub texels: Option<Vec<u16>>,
    /// Of [`Self::texels`], the non-zero ones: what the recolour converts
    /// (a zero texel is copied through).
    pub lit: u32,
    /// Of [`Self::lit`], the achromatic ones (`r == g == b`): the
    /// recolour's `RGB -> HSV` leaves them on its saturation test, before
    /// the hue division ([`achromatic_texels`]).
    pub grey: u32,
    /// What the recolour of [`Self::texels`] under the arm's last effect
    /// costs (`clut_cell_fx::hsv_cell_cycles`): its adds decide which wraps,
    /// clamps and sextants the texels take.
    pub cycles: u32,
    /// Op `0x2C` ran on this tick: the capture is read once the tick's
    /// uploads have landed.
    pub due: bool,
}

impl AmbientPart {
    /// Price the arm's recolour into [`CyclerCapture::cycles`]: its captured
    /// texels under the effect it last wrote, or under none before the first.
    fn price_recolour(&mut self) {
        let Some(texels) = &self.cycler.texels else {
            return;
        };
        let idle = clut_cell_fx::ClutCellFx {
            rect: (0, 0, 0, 0),
            h_add: 0,
            s_add: 0,
            v_add: 0,
            mode: 0,
            white: 0,
        };
        let fx = self.cell_fx.unwrap_or(idle);
        self.cycler.cycles = clut_cell_fx::hsv_cell_cycles(texels, &fx) as u32;
    }
}

/// The non-zero texels of a capture whose three 5-bit channels are equal.
///
/// The recolour `FUN_80019D50` converts each non-zero texel with
/// `FUN_8001A78C`, which stores `S = (max - min) * 256 / max` and returns at
/// once when it is zero (`bne v0,zero` at `0x8001A804`, `jr ra` at
/// `0x8001A80C`); only a chromatic texel goes on to the hue division of its
/// largest channel (`0x8001A814..0x8001A890`). The New Game opening's tint
/// parts capture the rows its grey parts left achromatic, so they take that
/// return on every texel.
///
/// REF: FUN_8001A78C, FUN_80019D50
pub fn achromatic_texels(texels: &[u16]) -> u32 {
    texels
        .iter()
        .filter(|&&c| c != 0 && c & 0x1F == (c >> 5) & 0x1F && c & 0x1F == (c >> 10) & 0x1F)
        .count() as u32
}

/// A mesh-bearing ambient part with armed VDF morph lanes - the input the
/// render substitution consumes ([`World::current_morph_deltas`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbientMorphPart {
    /// Scene environment-pack slot the part's mesh binds
    /// (`model_sel - 5`: the retail global-TMD table keeps the 5
    /// character meshes ahead of the scene pack, `DAT_8007B6F8`).
    pub pack_slot: usize,
    /// `(vdf_sub_entry_index, weight)` per armed lane.
    pub lanes: Vec<(u8, u16)>,
}

impl World {
    /// Seat the live sprite-arm nodes on a retail state's own
    /// ([`SpriteArmSeed`]), record by record, in list order: where an
    /// emitter has put each sheet and how far its fade has come is the
    /// `rand()` stream's history since the entry, which no seed replays
    /// (`garmel`'s cave mist, `map01`'s ridge bank). A record with more
    /// retail nodes than live ones clones one of its own, or - holding none
    /// (`kor`'s steam emitter picks each sheet's record at random) - spawns
    /// one from the stager record; surplus live nodes and nodes of a record
    /// retail holds none of are retired. The image
    /// child of the retail comparison calls this on the frame it captures,
    /// as it installs the fog pool. An empty snapshot is a state that holds
    /// no sheet, and retires every live one: `bubu2`'s entry loop drops a
    /// breath puff (stager record 2, two record-8 sheets) at the player
    /// whenever its counter wraps, so a child that ran the scene from its
    /// entry holds puffs the captured frame had already lost.
    ///
    /// The draw-kind-4 parts without the sprite-arm bit - `vozz`'s sparkles
    /// round Ozma's egg, `garmel`'s light bars round Zeto - are seated the
    /// same way, record by record, but keep the engine's own colour word and
    /// fade level: their programs fade them on every pass, so the RAM's level
    /// stands two passes past the displayed frame, and a level seated from it
    /// lit `garmel_zeto_appears_rising`'s floor ring brighter than retail's
    /// frame shows (image `.966` placement only, `.954` with the level). Seated
    /// and retired, the two sparkles the engine's own stream had put beside
    /// Gala on `vozz_ozma_hatching_crawl` leave the frame (`.953` to `.975`).
    pub fn install_sprite_arm_snapshot(&mut self, seeds: &[SpriteArmSeed]) {
        let is_sheet = |p: &AmbientPart| !p.finished && p.state.move_substate == 4;
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        for seed in seeds {
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let live: Vec<usize> = (0..self.ambient.fx.len())
                .filter(|&i| self.ambient.fx[i].record_off == off && is_sheet(&self.ambient.fx[i]))
                .collect();
            let idx = match live.get(*n) {
                Some(&i) => i,
                None => match live.first() {
                    Some(&first) => {
                        let clone = self.ambient.fx[first].clone();
                        self.ambient.fx.push(clone);
                        self.ambient.fx.len() - 1
                    }
                    // No live sheet of this record to clone: the emitter
                    // re-seats itself and picks its next record at random,
                    // so at the captured frame the engine may hold none.
                    // Seat a fresh one from the stager record itself.
                    None => match self.spawn_sprite_arm_sheet(off, seed.pos, seed.rot) {
                        Some(i) => i,
                        None => continue,
                    },
                },
            };
            *n += 1;
            let st = &mut self.ambient.fx[idx].state;
            [st.world_x, st.world_y, st.world_z] = seed.pos;
            st.world_y_mirror = seed.pos[1];
            [st.render_24, st.render_26, st.render_28] = seed.rot;
            st.field_72 = seed.scale;
            if st.field_9e & 0x4000 != 0 {
                st.field_74 = seed.colour;
                st.field_78 = seed.level;
                // A sheet's size words `+0xB4 / +0xB6` (and the rest of the
                // block), where the capture's sidecar recorded what the
                // displayed pass drew.
                if let Some(shape) = seed.shape {
                    for (off, v) in [0xB4, 0xB6, 0xB8, 0xBA, 0xC8].into_iter().zip(shape) {
                        st.set_actor_u16(off, v as u16);
                    }
                }
                if let Some(cell) = seed.cell {
                    for (off, v) in [0xA8, 0xAA, 0xAC, 0xAE].into_iter().zip(cell) {
                        st.set_actor_u16(off, v as u16);
                    }
                }
            } else if let Some(shape) = seed.shape {
                // A default-arm node's rings grow by their rates every pass
                // from the spawn, and the spawn falls on the frame clock:
                // where each ring stands is the frame-step history since the
                // entry, which a child running at a steady step does not
                // replay. Seated with the level the displayed frame drew.
                for (off, v) in [0xB4, 0xB6, 0xB8, 0xBA, 0xC8].into_iter().zip(shape) {
                    st.set_actor_u16(off, v as u16);
                }
                st.field_78 = seed.level;
                if let Some(columns) = seed.columns {
                    st.set_actor_u16(0x9C, columns);
                }
            }
            seat_pose(st, &seed.pose);
        }
        // Retire what retail does not hold: a seeded record's surplus, and
        // every sheet of a record the state has none of.
        let mut kept: std::collections::HashMap<usize, usize> = Default::default();
        for p in self.ambient.fx.iter_mut() {
            if !is_sheet(p) {
                continue;
            }
            let k = kept.entry(p.record_off).or_insert(0);
            *k += 1;
            if *k > used.get(&p.record_off).copied().unwrap_or(0) {
                p.finished = true;
            }
        }
    }

    /// Seat the live mesh-bearing ambient parts (`model_sel >= 5`, the ones
    /// [`Self::ambient_mesh_part_draws`] draws) on a retail state's own,
    /// record by record, in list order: position, render banks, colour word
    /// and depth-cue level ([`SpriteArmSeed`] without pose or shape). The
    /// scale stays the engine's. A record whose live parts the engine already
    /// holds in retail's number and colour words is left alone: its program
    /// moves it, and the RAM stands two passes past the displayed frame
    /// (`eddoman`'s record `0x3A0` rises out of the ground; seated, image
    /// `.992` to `.989`).
    /// Where an emitter has put each mesh is the `rand()` stream's history
    /// since its spawn, which no seed replays: `juui1`'s vortex shards
    /// (stager record `0x3D0`, mesh `6`) each take a random roll about the
    /// tunnel axis and a random colour word when they spawn, so a child that
    /// ran the scene from its entry draws the same number of shards in other
    /// places and other hues. A record with more retail parts than live ones
    /// clones one of its own; the surplus of a seeded record is retired, and
    /// a record the snapshot does not name keeps the engine's parts. The image
    /// child of the retail comparison calls this on the frame it captures.
    pub fn install_mesh_part_snapshot(&mut self, seeds: &[SpriteArmSeed]) {
        let is_mesh =
            |p: &AmbientPart| !p.finished && pack_slot_of_model_sel(p.model_sel).is_some();
        // A record the engine already holds in retail's number and colour
        // words is its program's own work, not the stream's: left alone.
        let colours = |words: Vec<u32>| {
            let mut w = words;
            w.sort_unstable();
            w
        };
        let mut rolled: std::collections::HashSet<usize> = Default::default();
        for off in seeds.iter().map(|s| s.record_off as usize) {
            let retail = colours(
                seeds
                    .iter()
                    .filter(|s| s.record_off as usize == off)
                    .map(|s| s.colour)
                    .collect(),
            );
            let live = colours(
                self.ambient
                    .fx
                    .iter()
                    .filter(|p| p.record_off == off && is_mesh(p))
                    .map(|p| p.state.field_74)
                    .collect(),
            );
            if retail != live {
                rolled.insert(off);
            }
        }
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        for seed in seeds {
            let off = seed.record_off as usize;
            if !rolled.contains(&off) {
                continue;
            }
            let n = used.entry(off).or_insert(0);
            let live: Vec<usize> = (0..self.ambient.fx.len())
                .filter(|&i| self.ambient.fx[i].record_off == off && is_mesh(&self.ambient.fx[i]))
                .collect();
            let idx = match live.get(*n) {
                Some(&i) => i,
                None => match live.first() {
                    Some(&first) => {
                        let clone = self.ambient.fx[first].clone();
                        self.ambient.fx.push(clone);
                        self.ambient.fx.len() - 1
                    }
                    None => continue,
                },
            };
            *n += 1;
            let st = &mut self.ambient.fx[idx].state;
            [st.world_x, st.world_y, st.world_z] = seed.pos;
            st.world_y_mirror = seed.pos[1];
            [st.render_24, st.render_26, st.render_28] = seed.rot;
            st.field_74 = seed.colour;
            st.field_78 = seed.level;
        }
        let mut kept: std::collections::HashMap<usize, usize> = Default::default();
        for p in self.ambient.fx.iter_mut() {
            if !is_mesh(p) {
                continue;
            }
            let Some(&want) = used.get(&p.record_off) else {
                continue;
            };
            let k = kept.entry(p.record_off).or_insert(0);
            *k += 1;
            if *k > want {
                p.finished = true;
            }
        }
    }

    /// Spawn the stager record at bundle offset `record_off` as a fresh
    /// ambient part (its first move-VM slice run, as `FUN_80021B04` runs
    /// it) and return its index when that slice made it a sprite-arm sheet;
    /// anything else it seated is retired. The snapshot install's fallback
    /// for a record the engine holds no live sheet of.
    fn spawn_sprite_arm_sheet(
        &mut self,
        record_off: usize,
        pos: [i16; 3],
        rot: [i16; 3],
    ) -> Option<usize> {
        let id = self
            .props
            .stagers
            .iter()
            .position(|r| r.record_off == record_off)?;
        let first_new = self.ambient.fx.len();
        if !self.spawn_ambient_record_at(id, pos, rot) {
            return None;
        }
        let sheet = |p: &AmbientPart| {
            !p.finished && p.state.move_substate == 4 && p.state.field_9e & 0x4000 != 0
        };
        let found = (first_new..self.ambient.fx.len())
            .find(|&i| self.ambient.fx[i].record_off == record_off && sheet(&self.ambient.fx[i]));
        for i in first_new..self.ambient.fx.len() {
            if Some(i) != found {
                self.ambient.fx[i].finished = true;
            }
        }
        found
    }

    /// Seat the render banks of the live ambient parts that turn on a
    /// retail state's own ([`AmbientBankSeed`]), record by record, in list
    /// order. A part with a bank rate `+0x80..+0x84` turns by it every pass
    /// from its spawn, so the angle it stands at is time since the scene
    /// entry - `noaru`'s ice-floor bowl turns `-1` a vsync about Y - which a
    /// seed that settles on its own clock does not reproduce. Only the banks
    /// are written; the program, its waits and the rates stay the engine's.
    /// The image child of the retail comparison calls this on the frame it
    /// captures. A no-op for an empty snapshot.
    pub fn seat_ambient_part_banks(&mut self, seeds: &[AmbientBankSeed]) {
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        for seed in seeds {
            if seed.record_off == AmbientBankSeed::MAP_POINTER {
                let scene = self.world_map.pointer.as_mut();
                if let Some(part) = scene.and_then(|s| s.parts.first_mut()) {
                    let st = &mut part.state;
                    [st.render_24, st.render_26, st.render_28] = seed.rot;
                }
                continue;
            }
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let Some(part) = self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| !p.finished && p.record_off == off)
                .nth(*n)
            else {
                continue;
            };
            *n += 1;
            let st = &mut part.state;
            [st.render_24, st.render_26, st.render_28] = seed.rot;
        }
    }

    /// Seat the pose blocks of the live keyframe-pose parts (`+0x5A == 6`) on
    /// a retail state's own, record by record in list order. A seed whose
    /// part count is not the engine part's is left alone. Returns how many
    /// were seated.
    pub fn seat_ambient_part_keyframes(&mut self, seeds: &[AmbientKeyframeSeed]) -> usize {
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        let mut seated = 0;
        for seed in seeds {
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let part = self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| !p.finished && p.record_off == off && p.state.move_submode == 6)
                .nth(*n);
            *n += 1;
            let Some(st) = part.map(|p| &mut p.state) else {
                continue;
            };
            if st.keyframe_pose.len() != seed.frames.len() {
                continue;
            }
            st.keyframe_pose.clone_from(&seed.frames);
            st.y_rot = seed.cursor;
            for (at, word) in [0xCC, 0xCE, 0xD0, 0xD2].into_iter().zip(seed.latch) {
                st.set_actor_u16(at, word);
            }
            seated += 1;
        }
        seated
    }

    /// Seat the program state of the live ambient parts on a retail state's
    /// own ([`AmbientVmSeed`]), record by record, in list order. A part's
    /// waits run on the game pass from its spawn, so which pass its next
    /// `rand()` op or VRAM write lands on is time since the scene entry,
    /// which a seed that settles on its own clock does not reproduce. The
    /// program words and the position `+0x14..+0x18` are written; banks and
    /// render state stay the engine's. The position is what the frame-cost
    /// model's draw walk prices a sprite part by (drawn, or built and dropped
    /// at the near reject): `doman_arrival_from_korb2`'s thirty-nine sparks
    /// all stand behind the camera on retail (`705` cycles each on its draw
    /// walk), and left where the seed's settle had them most were priced
    /// drawn (`3300`), `43` hblanks over.
    ///
    /// A record retail holds more live parts of than the engine stands the
    /// surplus up as copies of the engine's first live part of that record,
    /// seated the same way: a spawner whose children outlive the seed's
    /// settle holds more of them on the state than the seed has grown
    /// (`map02`'s record `0x148` spawns a pair of `0x1D6` children every
    /// `144` and the state holds eighteen, the seed eight), and each child's
    /// random-operand op draws `rand()` on its own pass (`0x801D371C`). A
    /// record the engine runs no part of is left alone, and one it holds
    /// more of than retail sheds the surplus, the last in list order
    /// (`garmel_zeto_appears_rising`'s spark record `0x728`: thirty-six
    /// against retail's twenty-nine). So goes every part of a record the
    /// state holds none of: each takes a node of the actor pool, and a
    /// spawner's guard counts them (`kor_field_route_walk` holds fourteen
    /// parts, the seed's settle twenty-two, and the Door of Light's sparkles
    /// then met `2F 37 0078` two parts early). Returns `(seated, retail
    /// parts)`.
    pub fn seat_ambient_part_vm(&mut self, seeds: &[AmbientVmSeed]) -> (usize, usize) {
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        let mut seated = 0;
        for seed in seeds {
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let have = self
                .ambient
                .fx
                .iter()
                .filter(|p| !p.finished && p.record_off == off)
                .count();
            if have == *n && have > 0 && self.ambient.fx.len() < MAX_AMBIENT_PARTS {
                let template = self
                    .ambient
                    .fx
                    .iter()
                    .find(|p| !p.finished && p.record_off == off)
                    .cloned();
                if let Some(mut part) = template {
                    part.cell_fx = None;
                    part.scroll_fx.clear();
                    let st = &mut part.state;
                    [st.world_x, st.world_y, st.world_z] = seed.pos;
                    st.world_y_mirror = seed.pos[1];
                    self.ambient.fx.push(part);
                }
            }
            let Some(part) = self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| !p.finished && p.record_off == off)
                .nth(*n)
            else {
                continue;
            };
            *n += 1;
            seated += 1;
            let st = &mut part.state;
            st.pc = seed.pc;
            st.wait_timer = seed.wait_timer;
            [st.field_88, st.field_8a, st.field_8c, st.field_8e] = seed.loops;
            st.field_5c = seed.field_5c;
            [st.world_x, st.world_y, st.world_z] = seed.pos;
            st.world_y_mirror = seed.pos[1];
            if let Some(count) = seed.scroll_countdown
                && st.move_submode == vram_scroll::RENDER_MODE_SCROLL
            {
                st.anim_block_u16_set(vram_scroll::COUNTDOWN_OFFSET, count as u16);
            }
            if let Some(c) = seed.cell {
                [st.tween_src_x, st.tween_src_y, st.tween_src_z] = c.adds;
                [st.tween_scale_x, st.tween_scale_y, st.tween_scale_z] = c.rates;
                [st.field_68, st.field_6a] = c.white;
                st.field_9c = i32::from(c.gate);
                st.field_9e = c.mode;
            }
        }
        for (&off, &n) in &used {
            for part in self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| !p.finished && p.record_off == off)
                .skip(n)
            {
                part.finished = true;
            }
        }
        if !seeds.is_empty() {
            for part in &mut self.ambient.fx {
                if !part.finished && !used.contains_key(&part.record_off) {
                    part.finished = true;
                }
            }
        }
        (seated, seeds.len())
    }

    /// Stand up the parts of a retail state whose record the engine runs no
    /// live part of, each on the state's own words (`words` from `+0x00`):
    /// `kor`'s mist sheets live a few seconds behind a spawner that waits as
    /// long, and a seed that settles between two of its turns holds none.
    /// The part takes no first run: the state's ran at its spawn. Runs ahead
    /// of [`Self::seat_ambient_part_vm`], which would leave them out.
    /// Returns how many stood up.
    pub fn stand_up_ambient_parts(&mut self, seeds: &[AmbientPartSeed]) -> usize {
        let held: std::collections::HashSet<usize> = self
            .ambient
            .fx
            .iter()
            .filter(|p| !p.finished)
            .map(|p| p.record_off)
            .collect();
        let mut stood = 0;
        for seed in seeds {
            let off = seed.record_off as usize;
            if held.contains(&off) {
                continue;
            }
            let Some(id) = self.props.stagers.iter().position(|r| r.record_off == off) else {
                continue;
            };
            let word = |off: usize| seed.words.get(off / 2).copied().unwrap_or(0);
            // A posed part stands on a block the words only point at.
            if word(0x5A) == 6 {
                continue;
            }
            let pos = [0x14, 0x16, 0x18].map(|o| word(o) as i16);
            if let Some(i) = self.push_ambient_part(id, pos, [0; 3]) {
                self.ambient.fx[i].state.load_actor_words(word);
                stood += 1;
            }
        }
        stood
    }

    /// Retire the live parts whose record no seed names: the parked pool of a
    /// battle state is every part the field ran, so a sheet of the engine's
    /// own entry that it lacks had already left. Returns how many retired.
    pub fn retire_unparked_ambient_parts(&mut self, seeds: &[AmbientVmSeed]) -> usize {
        let held: std::collections::HashSet<usize> =
            seeds.iter().map(|s| s.record_off as usize).collect();
        let mut retired = 0;
        for part in self.ambient.fx.iter_mut() {
            if !part.finished && !held.contains(&part.record_off) {
                part.finished = true;
                retired += 1;
            }
        }
        retired
    }

    /// Put a retail state's own words on the live sprite sheets
    /// ([`AmbientPartSeed`]), record by record in list order, behind
    /// [`Self::seat_ambient_part_vm`]. A flipbook sheet's program adds one
    /// cell to its texture and palette words a turn, so a sheet put on the
    /// state's program over the engine's own words runs past the end of its
    /// strip: `deene`'s waterfall mist drew the cliff texture behind it.
    /// Returns how many were seated.
    pub fn seat_ambient_sheet_words(&mut self, seeds: &[AmbientPartSeed]) -> usize {
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        let mut seated = 0;
        for seed in seeds {
            let word = |off: usize| seed.words.get(off / 2).copied().unwrap_or(0);
            if word(0x56) != 4 || word(0x9E) & 0x4000 == 0 {
                continue;
            }
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let part = self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| {
                    !p.finished
                        && p.record_off == off
                        && p.state.move_substate == 4
                        && p.state.field_9e & 0x4000 != 0
                })
                .nth(*n);
            *n += 1;
            if let Some(part) = part {
                part.state.load_actor_words(word);
                seated += 1;
            }
        }
        seated
    }

    /// Turn the live parts to a retail state's own angles (`+0x24..+0x28`),
    /// record by record in list order, behind [`Self::seat_ambient_part_vm`]:
    /// a mesh that spins for the scene's life (`noaru`'s water) stands at the
    /// time since the entry. Returns how many were seated.
    pub fn seat_ambient_part_turns(&mut self, seeds: &[AmbientPartSeed]) -> usize {
        let mut used: std::collections::HashMap<usize, usize> = Default::default();
        let mut seated = 0;
        for seed in seeds {
            let word = |off: usize| seed.words.get(off / 2).copied().unwrap_or(0) as i16;
            let off = seed.record_off as usize;
            let n = used.entry(off).or_insert(0);
            let part = self
                .ambient
                .fx
                .iter_mut()
                .filter(|p| !p.finished && p.record_off == off)
                .nth(*n);
            *n += 1;
            if let Some(part) = part {
                let st = &mut part.state;
                [st.render_24, st.render_26, st.render_28] = [word(0x24), word(0x26), word(0x28)];
                seated += 1;
            }
        }
        seated
    }

    /// Rebase seeds whose `record_off` holds the record's absolute address
    /// onto the scene's stager bundle: the base most of them agree on, each
    /// address less the offset of a record the engine runs a live part of,
    /// or failing a single such base, of any record of the bundle. A seed no
    /// base puts on a record is dropped. Returns the base, `None` (seeds
    /// untouched) when no record matches or two bases tie, as a lone seed's
    /// do against several records. A battle state's parked field parts name
    /// their records this way, the bundle word having been repointed by the
    /// battle (`legaia_parity::retail_compare::retail_stashed_part_vm`).
    pub fn rebase_part_vm_seeds(&self, seeds: &mut Vec<AmbientVmSeed>) -> Option<u32> {
        let all: std::collections::BTreeSet<u32> = self
            .props
            .stagers
            .iter()
            .map(|r| r.record_off as u32)
            .collect();
        let live: std::collections::BTreeSet<u32> = self
            .ambient
            .fx
            .iter()
            .filter(|p| !p.finished)
            .map(|p| p.record_off as u32)
            .filter(|o| all.contains(o))
            .collect();
        let vote = |offs: &std::collections::BTreeSet<u32>| -> Option<u32> {
            let mut votes: std::collections::HashMap<u32, usize> = Default::default();
            for s in seeds.iter() {
                for &o in offs {
                    if let Some(base) = s.record_off.checked_sub(o) {
                        *votes.entry(base).or_insert(0) += 1;
                    }
                }
            }
            let best = votes.values().copied().max()?;
            let mut winners = votes.iter().filter(|&(_, &n)| n == best);
            let (&base, _) = winners.next()?;
            // A tie (a lone seed agrees with every record) names no base.
            winners.next().is_none().then_some(base)
        };
        let base = vote(&live).or_else(|| vote(&all))?;
        seeds.retain_mut(|s| {
            s.record_off = s.record_off.wrapping_sub(base);
            all.contains(&s.record_off)
        });
        Some(base)
    }

    /// Spawn each positional sound emitter retail holds (`+0x5A == 5`) whose
    /// record no live part of this world runs, at its retail position, and
    /// set its program words and levels to retail's. The emitter's own arm
    /// keys its voices on the next part tick, as it does once a spawn first
    /// finds the focus inside its box. Returns the records spawned.
    ///
    /// An emitter is scene history a card load does not replay: `garmel`'s
    /// `P2[12]` installs stager record 4 (`34 30 03`, cue `0x20C` on voices
    /// 19 / 20, looping while flag `0x363` is up), so the Zeto states hold it
    /// and an engine seeded from the card never spawned it.
    pub fn seat_missing_emitters(&mut self, seeds: &[AmbientEmitterSeed]) -> Vec<usize> {
        let mut spawned = Vec::new();
        for seed in seeds {
            let off = seed.vm.record_off as usize;
            if self
                .ambient
                .fx
                .iter()
                .any(|p| !p.finished && p.record_off == off)
            {
                continue;
            }
            let Some(id) = self.props.stagers.iter().position(|r| r.record_off == off) else {
                continue;
            };
            let before = self.ambient.fx.len();
            if !self.spawn_ambient_record_at(id, seed.pos, [0, 0, 0]) {
                continue;
            }
            let Some(part) = self
                .ambient
                .fx
                .get_mut(before)
                .filter(|p| p.record_off == off)
            else {
                continue;
            };
            let st = &mut part.state;
            st.pc = seed.vm.pc;
            st.wait_timer = seed.vm.wait_timer;
            [st.field_88, st.field_8a, st.field_8c, st.field_8e] = seed.vm.loops;
            st.field_5c = seed.vm.field_5c;
            (st.tween_src_x, st.tween_src_y) = seed.levels;
            spawned.push(off);
        }
        spawned
    }

    /// Retire a [`Self::seat_missing_emitters`] part once the world's own
    /// history spawns the same record (a seed whose replay reaches the
    /// installing op after the seat), without the release a freed emitter
    /// keys: the voices are the newer part's now. `seated` loses each record
    /// retired.
    pub fn retire_seated_emitter_duplicates(&mut self, seated: &mut Vec<usize>) {
        seated.retain(|&off| {
            let live: Vec<usize> = self
                .ambient
                .fx
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.finished && p.record_off == off)
                .map(|(i, _)| i)
                .collect();
            if live.len() < 2 {
                return true;
            }
            let p = &mut self.ambient.fx[live[0]];
            p.state.move_submode = 0;
            p.finished = true;
            false
        });
    }

    /// Spawn prescript stager record `id` as an ambient part at `origin`
    /// and run its first move-VM slice immediately (the `FUN_80021B04`
    /// spawn-time run - op-`0x25` children spawn recursively, each with its
    /// own immediate first run). Returns `false` when the id is out of
    /// range or no stager table is installed.
    pub fn spawn_ambient_record(&mut self, id: usize, origin: [i16; 3]) -> bool {
        self.spawn_ambient_record_at(id, origin, [0, 0, 0])
    }

    /// [`Self::spawn_ambient_record`] with the spawner's rotation banks as
    /// well as its position - the full retail seat.
    ///
    /// `FUN_800252EC(id, ctx + 0x14, ctx + 0x24)` hands `FUN_80021B04` two
    /// three-halfword windows off the **executing script's** context, and the
    /// stager copies both verbatim: `ctx[+0x14..+0x1A]` into the part's
    /// `+0x14/+0x16/+0x18` (world x / y / z, `0x80021B94..`) and
    /// `ctx[+0x24..+0x2A]` into `+0x24/+0x26/+0x28` (the render banks,
    /// `0x80021D8C..`). The scene-entry census passes zeroes for both because
    /// its installs run before any actor has moved.
    pub fn spawn_ambient_record_at(&mut self, id: usize, origin: [i16; 3], rot: [i16; 3]) -> bool {
        let Some(idx) = self.push_ambient_part(id, origin, rot) else {
            return false;
        };
        self.tick_ambient_part(idx, 0);
        true
    }

    /// Install the field overlay's scripted-scene part records: the bytes of
    /// [`legaia_engine_field::field_actor_program::RECORD_WINDOW`] as the
    /// disc's overlay image holds them. A window whose records do not read as
    /// part records (`model_sel` `-1` and a bytecode word behind it at each
    /// record the programs stage) is refused, so a build that moved the data
    /// stages nothing rather than garbage.
    pub fn install_program_part_window(&mut self, window: &[u8]) {
        use legaia_engine_field::field_actor_program as fap;
        let records = [
            fap::RECORD_TICK,
            fap::RECORD_PAIR_A.0,
            fap::RECORD_PAIR_A.1,
            fap::RECORD_PAIR_B.0,
            fap::RECORD_PAIR_B.1,
            fap::RECORD_PAIR_C.0,
            fap::RECORD_PAIR_C.1,
            fap::RECORD_PAIR_D.0,
            fap::RECORD_PAIR_D.1,
        ];
        let len = (fap::RECORD_WINDOW.end - fap::RECORD_WINDOW.start) as usize;
        let sane = window.len() == len
            && records.iter().all(|&va| {
                let off = (va - fap::RECORD_WINDOW.start) as usize;
                window.get(off..off + 2) == Some(&[0xFF, 0xFF][..])
            });
        self.props.program_part_window = if sane { window.to_vec() } else { Vec::new() };
        self.props.program_part_base = None;
    }

    /// Stage a scripted-scene program's part record (`FUN_80021B04(pos, rot,
    /// record, 0x1000)` from `FUN_801D4A60`) as an ambient part, and run its
    /// first move-VM slice as the stager does. The record is the field
    /// overlay's (`record` its retail address inside
    /// [`legaia_engine_field::field_actor_program::RECORD_WINDOW`]); the
    /// window is appended to the scene's bundle on the first stage, so the
    /// part reads and writes its record in place as retail's does the
    /// overlay's. `false` when no window is installed, the address is outside
    /// it or the pool is full.
    ///
    /// PORT: FUN_80021B04 (the stage `FUN_801D4A60`'s arms make)
    pub fn stage_program_part(&mut self, record: u32, origin: [i16; 3], rot: [i16; 3]) -> bool {
        use legaia_engine_field::field_actor_program::RECORD_WINDOW;
        if self.props.program_part_window.is_empty()
            || !RECORD_WINDOW.contains(&record)
            || self.ambient.fx.len() >= MAX_AMBIENT_PARTS
        {
            return false;
        }
        let base = match self.props.program_part_base {
            Some(b) => b,
            None => {
                // Word-aligned: the parts address their record in u16 words.
                if !self.props.stager_bytes.len().is_multiple_of(2) {
                    self.props.stager_bytes.push(0);
                }
                let b = self.props.stager_bytes.len();
                let window = std::mem::take(&mut self.props.program_part_window);
                self.props.stager_bytes.extend_from_slice(&window);
                self.props.program_part_window = window;
                self.props.program_part_base = Some(b);
                b
            }
        };
        let record_off = base + (record - RECORD_WINDOW.start) as usize;
        let end = base + self.props.program_part_window.len();
        let Some(head) = self.props.stager_bytes.get(record_off..record_off + 4) else {
            return false;
        };
        let model_sel = i16::from_le_bytes([head[0], head[1]]);
        let reserved = u16::from_le_bytes([head[2], head[3]]);
        let Some(idx) = self.seat_ambient_part(record_off, end, model_sel, reserved, origin, rot)
        else {
            return false;
        };
        self.tick_ambient_part(idx, 0);
        true
    }

    /// `true` when the ambient pool is full, so the next spawn is refused.
    /// The retail sibling is `FUN_80020454` returning null with the free
    /// stack empty; retail's own caller treats that as an error rather than
    /// as a quota, and so does this - see [`MAX_AMBIENT_PARTS`].
    pub fn ambient_pool_exhausted(&self) -> bool {
        self.ambient.fx.len() >= MAX_AMBIENT_PARTS
    }

    /// Seat record `id` as a new ambient part (no first run). Returns the
    /// part index.
    fn push_ambient_part(&mut self, id: usize, origin: [i16; 3], rot: [i16; 3]) -> Option<usize> {
        if self.ambient.fx.len() >= MAX_AMBIENT_PARTS {
            // Not a silent truncation: an ambient tree that reaches the pool
            // ceiling has stopped animating whatever it could not seat. No
            // retail scene comes near it once halted parts are freed - the
            // corpus peak is `uru2`'s emitter and everything else is a few
            // dozen (disc-gated `ambient_part_pool_disc`) - so reaching it
            // means something upstream is spawning what retail does not.
            // Retail reports its own allocation failure per attempt too
            // (`FUN_80020DE0` -> `FUN_800567A8`), so per-refusal is the
            // faithful cadence.
            log::warn!(
                "ambient part pool exhausted ({MAX_AMBIENT_PARTS} live): stager record {id} not seated"
            );
            return None;
        }
        let rec = self.props.stagers.get(id)?;
        let (record_off, end) = (rec.record_off, rec.bytecode.end);
        let (model_sel, reserved) = (rec.model_sel, rec.reserved);
        self.seat_ambient_part(record_off, end, model_sel, reserved, origin, rot)
    }

    /// Seat the move-VM part record at `record_off..end` of the scene's
    /// bundle ([`crate::world::FieldPropState::stager_bytes`]) as a new
    /// ambient part at `origin` / `rot` (no first run): `FUN_80021B04`'s seat
    /// at scale `0x1000`. Returns the part index.
    fn seat_ambient_part(
        &mut self,
        record_off: usize,
        end: usize,
        model_sel: i16,
        reserved: u16,
        origin: [i16; 3],
        rot: [i16; 3],
    ) -> Option<usize> {
        let bytes = self.props.stager_bytes.get(record_off..end)?;
        let buf: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let mut state = ActorState::new();
        // FUN_80021B04 stages PC = 2 (bytecode starts past [model_sel][flags])
        // and seats the part at the spawner's world position.
        state.pc = 2;
        state.world_x = origin[0];
        state.world_y = origin[1];
        state.world_z = origin[2];
        state.world_y_mirror = origin[1];
        state.wait_timer = -1;
        // The render scale `+0x72`: `FUN_80021B04` stores its fourth argument
        // there (`sh s4,0x72(s0)` at `0x80021DAC`, before the first move-VM
        // run), and both ambient seaters pass `0x1000` - the scene install
        // `FUN_800252EC` (`li a3,0x1000` at `0x80025330`) and op `0x25`'s child
        // spawn (`0x80023900`). Left at zero, a draw-kind-4 sprite node built
        // from it (`effect_sprite_arm`) collapses to a point: `map01`'s mist
        // puff column drew nothing.
        state.field_72 = 0x1000;
        // The rotation banks take the spawner's `+0x24 / +0x26 / +0x28`
        // (`0x80021D8C..0x80021DB8`), and every part but the two `0x4000` /
        // `0x4001` render modes also takes the yaw as its **motion heading**
        // `+0x96` (`andi v0,v0,0xfff` / `sh v0,0x16(a3)`, `a3 = actor + 0x80`,
        // `0x80021D54..0x80021D7C`) - the heading the motion block's `+0x98`
        // speed runs along. garmel's mist emitter turns itself to a random
        // yaw (`2F 05` into its `06` operand) before each `25 0F`, and every
        // sheet drifts off along it; seated at heading `0`, all forty slid up
        // the one Z line through the spawn point.
        state.render_24 = rot[0];
        state.render_26 = rot[1];
        state.render_28 = rot[2];
        if !(0x4000..=0x4001).contains(&(model_sel as u16)) {
            state.tween_scale_x = rot[1] & 0x0FFF;
        }
        // The draw kind `+0x56` and part-tick mode `+0x5A` the spawn leaves:
        // a library mesh keeps the spawn descriptor's draw kind `5` (the
        // walk's static-mesh case) on mode `1`; a transform node clears both;
        // the two special render-mode records take `0x4000` the CLUT-cell
        // cycler `3` (`0x80021CE4`) and `0x4001` the positional sound emitter
        // `5` (`0x80021D08`), on kind `0`. Both skip the motion block, and
        // mode 5 is what the emitter arm keys on.
        let (kind, mode) = legaia_engine_vm::move_vm::SpawnSubmode::classify(model_sel as u16)
            .draw_kind_and_mode();
        state.move_substate = kind;
        state.move_submode = mode;
        let behind_walk = self.seats_behind_part_walk();
        self.ambient.fx.push(AmbientPart {
            record_off,
            model_sel,
            reserved,
            buf,
            state,
            finished: false,
            cell_fx: None,
            cycler: CyclerCapture::default(),
            scroll_fx: Vec::new(),
            prev_morph_weights: Vec::new(),
            last_vm_ops: 0,
            last_vm_cycles: 0,
            vm_entered: false,
            last_image_moves: 0,
            scroll_fired: false,
            behind_walk,
        });
        Some(self.ambient.fx.len() - 1)
    }

    /// Tick one ambient part: drain the wait timer, run the move VM, flush
    /// bytecode self-writes into the shared bundle + the part's snapshot,
    /// spawn op-`0x25` children (recursively, spawn-time first run), and
    /// run the mode-4 scroller arm. The mode-3 CLUT-cell arm runs ahead of the
    /// VM, in [`Self::tick_ambient_fx`], as retail orders it.
    fn tick_ambient_part(&mut self, idx: usize, depth: usize) {
        if depth > MAX_SPAWN_DEPTH {
            return;
        }
        let Some(part) = self.ambient.fx.get(idx) else {
            return;
        };
        if part.finished {
            return;
        }
        let mut state = part.state.clone();
        let mut buf = part.buf.clone();
        let record_words = part.record_off / 2;
        let model_sel = part.model_sel;

        let image_moves_before = self.ambient.image_moves;
        let mut host = MoveVmHostImpl {
            world: self,
            current_slot: None,
            deferred_writes: std::collections::BTreeMap::new(),
            field_record_words: Some(record_words),
            child_spawns: Vec::new(),
        };
        let mut vm = VmRun::default();
        let outcome = ambient_actor_tick(
            &mut host,
            &mut state,
            &mut buf,
            record_words,
            &mut vm,
            depth,
        );
        drop(host);
        let image_moves = self
            .ambient
            .image_moves
            .wrapping_sub(image_moves_before)
            .min(u32::from(u16::MAX)) as u16;
        // The run landed every self-modifying write in the live bundle
        // (retail writes `_DAT_8007B8D0` memory directly) and in `buf`.
        self.ambient.fx[idx].buf = buf;

        let finished = matches!(
            outcome,
            ActorTickOutcome::Halted | ActorTickOutcome::EndOfBuffer { .. }
        );

        // Morph-lane ramp envelope: retail's per-frame part tick runs
        // `FUN_80020740` on a part on a non-zero draw kind `+0x56` whose
        // `+0x10` flag word carries the envelope-active bit `0x1000` (the
        // bit op `0x0A` sets; `vdf_morph::part_clip_tick`). This is what
        // moves the `+0xA0` lane weights the VDF render substitution reads
        // back.
        legaia_engine_vm::vdf_morph::part_clip_tick(&mut state, self.clock.frame_step.max(1));

        // Mode-4 render tail: the VRAM-rect scroller. Retail gates this arm
        // on `+0x5A == 4` alone (`0x80022CB8`) - no `model_sel` condition,
        // and jou's carrier is a plain transform node (`model_sel = -1`).
        let scroll_fx = (state.move_submode == vram_scroll::RENDER_MODE_SCROLL)
            .then(|| vram_scroll::mode4_integrate(&mut state, self.clock.frame_step.max(1)))
            .flatten();

        // VDF morph dirty tracking: when an armed part's lane weights moved
        // this tick, its mesh's `(pack_slot, group)` pairs need a re-stage.
        let mut dirty: Vec<(usize, u32)> = Vec::new();
        let mut new_weights: Option<Vec<u16>> = None;
        if state.flags & legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE != 0
            && let Some(pack_slot) = pack_slot_of_model_sel(model_sel)
        {
            let lanes = legaia_engine_vm::vdf_morph::actor_morph_lanes(&state);
            let weights: Vec<u16> = lanes.iter().map(|&(_, w)| w).collect();
            if self.ambient.fx[idx].prev_morph_weights != weights {
                for &(vdf_idx, _) in &lanes {
                    if let Some(entry) = self.vdf_record_bytes(vdf_idx) {
                        for rec in legaia_scene_formats::vdf_morph::vdf_morph_records(entry) {
                            if !dirty.contains(&(pack_slot, rec.group_id)) {
                                dirty.push((pack_slot, rec.group_id));
                            }
                        }
                    }
                }
                new_weights = Some(weights);
            }
        }
        self.ambient.morph_dirty_slots.extend(dirty);

        // The arm runs ahead of the VM and steps a live gate past `1`, so a
        // gate that reads `1` after the VM is an op `0x2C` this run took.
        let captured = state.move_submode == 3 && state.field_9c == 1;
        {
            let part = &mut self.ambient.fx[idx];
            part.state = state;
            part.finished = finished;
            part.vm_entered = vm.ops > 0;
            if vm.ops > 0 {
                part.last_vm_ops = vm.ops;
                part.last_vm_cycles = vm.cycles;
                part.last_image_moves = image_moves;
            }
            if captured {
                part.cycler.due = true;
            }
            part.scroll_fired = scroll_fx.is_some();
            if let Some(fx) = scroll_fx
                && part.scroll_fx.len() < MAX_PENDING_SCROLLS
            {
                part.scroll_fx.push(fx);
            }
            if let Some(w) = new_weights {
                part.prev_morph_weights = w;
            }
        }
    }

    /// Seat and run each op-`0x25` child a part's spawn op queued, in spawn
    /// order: the spawn-time first run happens inside the op
    /// ([`ambient_actor_tick`]).
    fn spawn_ambient_children(&mut self, spawns: Vec<(i16, [i16; 3], [i16; 3])>, depth: usize) {
        for (slot, origin, rot) in spawns {
            // Table entry 0 is not a stager record - it is the per-scene SFX
            // descriptor bank (`docs/formats/sfx-table.md`'s `>= 0x200` half;
            // `FUN_800250D4` and `FUN_80016B6C` both read it as 8-byte rows
            // through this same `offsets[0]` word). Walking it as move-VM
            // bytecode reads a row's `0x0003` category word as
            // `WORLD_ROTATE_ADD` and runs off into the next row, so a part
            // seated on it is pure noise that occupies a pool slot.
            //
            // The install op cannot name it (`FUN_800252EC` is called with
            // `arg + 1`), so only an op-`0x25` operand of 0 reaches it.
            //
            // No authored record asks for one: a census over all 100 scenes
            // and 2245 stager records finds no op-`0x25` spawn of slot 0 and
            // no negative slot. That census walks records standalone, so it
            // does not model the cross-record self-modification the live
            // chain performs, and a slot-0 operand could still be produced at
            // runtime - which is why the guard stays rather than becoming a
            // debug assert. The negative half is an ordinary bounds check.
            //
            // This guard predates the `0x2F` sub-opcode width fix and was
            // once load-bearing: `MoveExtResult::default_arm()` advanced one
            // word for 50 of 61 extension sub-ops, so `2F 25 <slot>` re-entered
            // the outer dispatcher on its own sub-opcode word and decoded as a
            // child spawn of record 0. That decoder defect is fixed; the guard
            // is now belt-and-braces, not a workaround.
            if slot <= 0 {
                continue;
            }
            if let Some(child) = self.push_ambient_part(slot as usize, origin, rot) {
                self.tick_ambient_part(child, depth + 1);
                self.note_field_part_child_spawned(child);
            }
        }
    }

    /// Free a part that halted on an earlier tick - retail's actor-list
    /// walk, not a housekeeping convenience.
    ///
    /// `FUN_8002519C` walks the live actor list once per frame and, **before**
    /// dispatching an actor's tick function, tests `actor[+0x10] & 0x8` - the
    /// bit move-VM op `0x08` HALT sets (`0x800251E8`). Only the not-halted
    /// branch reaches the `jalr` that runs the part at all, so a halted part
    /// renders once more on the tick it halts - inside the call that halted
    /// it - and never again: its CLUT-cell write stops and its strip rotation
    /// stops there.
    ///
    /// The teardown is one walk later than that. The halted arm tests bit
    /// `0x02000000` and, when it is **clear**, branches past the whole
    /// teardown to set it (`0x800251F4` `and`/`beq` against `lui s3, 0x200`);
    /// the next walk that still sees the actor halted runs `FUN_80024DFC`,
    /// releases the heap buffers - including the mode-3 capture at `+0xA8`
    /// when the tick word is the stager render tail `FUN_80021DF4` and
    /// `+0x5A == 3` - and pushes the pool slot back with `FUN_800204A4`.
    /// [`Self::tick_ambient_fx`] keeps that order, part by part where the walk
    /// reaches it: the slot stays occupied for those walks, and the move VM's
    /// pool guards (ext sub-ops `0x36` / `0x37`, which read the allocator's
    /// free-stack top) count it. A Door of Wind's sparkle stages refused by
    /// their guard (`2F 37 0078`) hold their slots through the next walk, and
    /// `map03`'s smoke emitter, whose spawn waits on the same count
    /// (`2F 36 0078`), reads them: a retail state at vsync `300` of the lift
    /// reads the top at `0x15`, `0x14`, `0x13` across the three stages and
    /// `0x13` at the emitter (`retail-exec frame-cost --marks 801D4778`).
    ///
    /// The free also silences a positional sound emitter. For a part whose
    /// tick word is `FUN_80021DF4` and whose `+0x5A` is `5`, the teardown
    /// calls `FUN_800250D4(+0xAC, +0xB0)` (`0x80025278..0x80025290`), keying
    /// off the cue's voices whatever the part's key-on latch says. The
    /// emitter arm itself only releases when the camera focus leaves its box
    /// or the side-band request goes unsettled, so a halted emitter is
    /// silenced here or nowhere: `rayman`'s collapse beats (`P2[7]`,
    /// `P2[19]`) seat a rumble emitter (cue `0x3E`, voices 16..17) that loops
    /// while system flag `0x5A0` or `0x5A1` is up and halts when both clear.
    ///
    /// Without this a scene whose tree spawns on an infinite loop grows a
    /// part per tick forever, because every child halts on its own first run
    /// and nothing ever removes it - which is what drove the corpus into the
    /// pool ceiling and made the ceiling look like an authored part count.
    ///
    /// A part still holding undrained mode-4 rotations is kept until they land
    /// (retail applies each inside the tick that fired it; the engine queues
    /// them for the next VRAM-bearing step, so retiring first would drop a
    /// write retail performed).
    ///
    /// PORT: FUN_8002519C (the halt arm of the per-frame actor-list walk)
    /// REF: FUN_800204A4, FUN_80020454, FUN_800203EC, FUN_800250D4
    /// Free every halted part ahead of the walk
    /// (`WorldToggles::part_teardown_walk` off).
    fn retire_halted_ambient_parts(&mut self) {
        let mut idx = 0;
        while idx < self.ambient.fx.len() {
            let p = &self.ambient.fx[idx];
            if p.finished && p.scroll_fx.is_empty() {
                self.retire_ambient_part_at(idx);
            } else {
                idx += 1;
            }
        }
    }

    fn retire_ambient_part_at(&mut self, idx: usize) {
        let p = self.ambient.fx.remove(idx);
        if let Some(op) = legaia_engine_vm::sfx_emitter::emitter_free(&p.state) {
            self.audio.sfx_emitter_ops.push(op);
        }
        // The freed part's `+0xA8` capture buffer goes with it. Keep the
        // engine's capture cache in step, but only for a rect no surviving
        // part still cycles (retail's buffers are per-actor; the cache is
        // keyed by rect and several parts may share one).
        if let Some(fx) = p.cell_fx
            && !self
                .ambient
                .fx
                .iter()
                .any(|q| q.cell_fx.is_some_and(|f| f.rect == fx.rect))
        {
            self.ambient.cell_captures.remove(&fx.rect);
        }
    }

    /// Advance every live ambient part one retail game tick.
    pub fn tick_ambient_fx(&mut self) {
        if !self.toggles.part_teardown_walk {
            self.retire_halted_ambient_parts();
        }
        // Retail's walk frees each halted part where it reaches it
        // (below, [`Self::retire_ambient_part_at`]), not all of them ahead
        // of the walk: a part halted at its seat since the last walk - a
        // stage the guard refused - holds its pool slot while the parts ahead
        // of it in the list tick, and the pool guards those run read it.
        // This tick's framebuffer grabs replace the last tick's: a host that
        // did not take them (no frame was drawn) has nothing to copy from.
        self.ambient.torn_down = 0;
        self.ambient.vram_grabs.clear();
        self.walk_ambient_parts(0);
        // The scene-entry VDF pulse (enhancement - `legaia_engine_field::vdf_pulse`) rides
        // the same ambient game tick.
        let step = self.clock.frame_step.max(1);
        if let Some(pulse) = self.ambient.entry_vdf_pulse.as_mut() {
            let dirty = pulse.tick(step);
            self.ambient.morph_dirty_slots.extend(dirty);
        }
    }

    /// Give the parts a list-`0` record seated behind the pass's part walk
    /// (index `from` on) the walk tick they would have had in it. Retail
    /// steps that record ahead of list `1`, and links each part at the
    /// list's tail; the port runs a walk-on record's first slice behind the
    /// tick, and holds the part walk for it on a tile crossing but not on a
    /// spawn by op `0x44`. `nilboa` `P2[81]`, which `P2[116]` spawns that way,
    /// opens on the wind loop (`34 30 0C`), whose
    /// first wait of `106` ends `106` vsyncs after its first cue on the film
    /// and every later one two vsyncs past its count.
    ///
    /// REF: FUN_80016444, FUN_8002519C, FUN_80021B04
    pub(crate) fn walk_parts_seated_behind_tick(&mut self, from: usize) {
        // A walk still banked or held for the crossing
        // ([`Self::run_owed_field_npc_ambient`]) reaches them itself.
        if from >= self.ambient.fx.len()
            || self.ambient.pending_game_ticks > 0
            || (self.npcs.ambient_owed && self.ambient.walk_pass_unbanked)
            || self.ambient.venue_restore.is_some()
        {
            return;
        }
        self.walk_ambient_parts(from);
        self.ambient.ticked_ahead = self.ambient.ticked_ahead.max(1);
    }

    /// One pass of the part list from index `from`.
    fn walk_ambient_parts(&mut self, from: usize) {
        // The wait-timer drain per game tick: retail decrements `+0x54` by
        // `DAT_1F800393 * DAT_1F80037D` (frame step x the rate byte `8`,
        // `clut_cell_fx::SPEED_SCALAR`) per tick, so `WAIT_SET v` holds `v`
        // vsyncs.
        let drain = u16::from(self.clock.frame_step.max(1)) * clut_cell_fx::SPEED_SCALAR as u16;
        let emitter_listener = self.sfx_emitter_listener();
        // The walk reaches a child a part spawns on this pass: the seater
        // links it behind the walk's cursor, so it takes a whole tick on its
        // spawn pass as well as the spawn-time run. `opstati`'s grey parts
        // halt into tint parts whose op `0x2C` lands on the same pass, and
        // retail's tint uploads two passes later (frames 3 and 4 of the
        // scene, `FUN_80019D50` stamped on PCSX-Redux); a pass later each
        // fell a frame behind.
        // REF: FUN_8002519C, FUN_80021B04
        let mut idx = from;
        while idx < self.ambient.fx.len() {
            if std::mem::take(&mut self.ambient.fx[idx].behind_walk) {
                idx += 1;
                continue;
            }
            if self.toggles.part_teardown_walk
                && self.ambient.fx[idx].finished
                && self.ambient.fx[idx].scroll_fx.is_empty()
            {
                // The halted arm (`0x800251E8..0x800251F8`): the first walk
                // that finds the part halted only raises `0x02000000` on it
                // (`0x80025298`); the next runs the teardown and frees the
                // slot (`FUN_800204A4` at `0x8002521C`).
                let flags = &mut self.ambient.fx[idx].state.flags;
                if *flags & HALT_SEEN_FLAG == 0 {
                    *flags |= HALT_SEEN_FLAG;
                    idx += 1;
                    continue;
                }
                self.retire_ambient_part_at(idx);
                self.ambient.torn_down += 1;
                continue;
            }
            let this = idx;
            idx += 1;
            let idx = this;
            if self.ambient.fx[idx].finished {
                continue;
            }
            // The rest of the part tick's pre-VM half, in retail order: the
            // mode-2/6 channel block (`0x80021E78..0x80021FA0`) and the
            // motion block every mode but 3 / 5 runs (`0x800228A0..
            // 0x80022B90`) - velocity, rotation, scale and level rates the
            // move VM only sets. Then the VM, then the level / scale clamps.
            {
                let st = &mut self.ambient.fx[idx].state;
                move_vm::decrement_wait_timer(st, drain);
                // The keyframe cursor `+0x22` steps by the op-`0x3D` rate
                // `+0xD0` (`0x80021E50..0x80021E74`): what spreads `map01`'s
                // puff sheets apart over a puff's life.
                move_vm::advance_keyframe_cursor(st, self.clock.frame_step.max(1));
                move_vm::integrate_draw_channels(st, drain);
                // The render-mode-5 arm - a positional sound emitter
                // (`0x800220D8..0x800226D4`) - sits between the channel block
                // and the motion block, which mode 5 skips. A stop request
                // leaves the tick from the arm (`0x800221FC`, `j 0x80023040`
                // to the epilogue): no move-VM run and no clamps that tick.
                let stopping = st.move_submode
                    == legaia_engine_vm::sfx_emitter::EMITTER_RENDER_MODE
                    && st.flags & legaia_engine_vm::sfx_emitter::EMITTER_STOP_FLAG != 0;
                if let Some(op) = legaia_engine_vm::sfx_emitter::emitter_tick(st, &emitter_listener)
                {
                    self.audio.sfx_emitter_ops.push(op);
                }
                if stopping {
                    continue;
                }
                // The mode-3 arm (`0x800226D8..`, keyed on `+0x5A == 3`): the
                // CLUT-cell cycler integrates its adds and uploads the cell
                // **before** the move VM runs (`0x80022B94`), every tick
                // regardless of the wait timer. So an op `0x2E` that changes
                // a velocity takes effect on the next tick's integrate, and
                // the spawn-time first run (`FUN_80021B04`, the VM alone)
                // does not integrate: an op-`0x2C` capture uploads on the
                // second part tick after it, when `+0x9C` passes 1.
                if st.move_submode == 3
                    && let Some(fx) =
                        clut_cell_fx::mode3_integrate(st, self.clock.frame_step.max(1))
                {
                    let part = &mut self.ambient.fx[idx];
                    if part.cell_fx.replace(fx) != Some(fx) {
                        part.price_recolour();
                    }
                }
                let st = &self.ambient.fx[idx].state;
                if legaia_engine_effects::part_motion::runs_motion_block(st) {
                    // Inside the motion block, before the position terms
                    // (`0x800228E4..0x80022914`): a part whose `+0x86`
                    // carries `0x2000` (move-VM op `0x43`) clears flag bit
                    // `2` and runs the field actor cull `FUN_801D79E8` on
                    // the position its last VM run left, which sets the bit
                    // again outside the region box or the widened window.
                    // `ambient_mesh_part_draws` skips a part with the bit
                    // up: kor5's sky bowl (stager record 4) sits south of
                    // the region box and retail draws none of it.
                    if st.field_86 & 0x2000 != 0 {
                        let culled = self.field_actor_culled_at(
                            st.world_x,
                            st.world_z,
                            AMBIENT_PART_CULL_RADIUS,
                        );
                        let st = &mut self.ambient.fx[idx].state;
                        st.flags &= !2;
                        if culled {
                            st.flags |= 2;
                        }
                    }
                    let st = &mut self.ambient.fx[idx].state;
                    legaia_engine_effects::part_motion::motion_block(st, drain);
                }
            }
            self.tick_ambient_part(idx, 0);
            if let Some(part) = self.ambient.fx.get_mut(idx) {
                legaia_engine_effects::part_motion::clamp_levels(&mut part.state);
                // The render-mode-7 arm (`0x80022C20..0x80022CB8`), after the
                // clamps: a framebuffer grab at the part's projected point.
                // The projection needs the frame's camera, so the request
                // waits for the host (`World::queue_vram_grabs`).
                if let Some(r) = legaia_engine_vm::vram_grab::grab_request(&part.state) {
                    self.ambient.vram_grabs.push(r);
                }
            }
        }
    }

    /// What the emitter arm reads of the world this tick: the stored camera
    /// focus, the voice-volume word, the field-mode and side-band gates, the
    /// frame step. The per-row scale table `0x80091658` reads `0x80` in every
    /// captured state and the port carries no writer of it, so it is that
    /// constant. Mono is the options screen's Sound word (`0x800846BC`,
    /// mirrored in [`super::WorldToggles::retail_options`]): the arm averages
    /// the two sides itself (`0x800224D4..0x800224E8`), and the direct voice
    /// write `FUN_800657D0` it then feeds never reads libsnd's fold flag.
    pub(in crate::world) fn sfx_emitter_listener(
        &self,
    ) -> legaia_engine_vm::sfx_emitter::EmitterListener {
        use legaia_engine_mode::mode::GameMode;
        legaia_engine_vm::sfx_emitter::EmitterListener {
            focus_stored: self.emitter_focus(),
            voice_volume: self.audio.levels.voice_volume,
            mono: self.toggles.retail_options.sound != 0,
            scale: (0x80, 0x80),
            // Retail's mode word leaves `3` at the encounter's `8` / `9`; the
            // scene mode here stays Field across the intro. The overworld
            // walks in mode `3` too (`map01` / `map02` / `map03` states all
            // hold it); only its map display is mode `0x0D`. `map01` `P2[31]`
            // seats the Genesis Tree's revival emitters on the overworld, and
            // retail keys four of their voices on the field bank.
            field_mode: (GameMode::for_scene_mode(self.mode) == Some(GameMode::MainMode)
                || (self.mode == legaia_engine_mode::mode::SceneMode::WorldMap
                    && self.world_map.map_display.is_none()))
                && !self.in_battle_intro(),
            stream_settled: self.audio.sound_stream.is_settled(),
            release_all: false,
            frame_step: i32::from(self.clock.frame_step.max(1)),
            speed: clut_cell_fx::SPEED_SCALAR as i32,
        }
    }

    /// The focus this pass's emitters measure against: the camera's stored
    /// one, carried by the player's walk or a script's cut of this pass.
    ///
    /// Retail's player tick pins the focus (`FUN_801DB510`) and a script's op
    /// `0x45` writes it on list `0`, ahead of the parts on list `1`. The
    /// port's camera ticks behind the world, so its stored focus is the last
    /// pass's, a step behind him ([`super::World::follow_focus_step`]).
    // REF: FUN_801DB510, FUN_801DE084, FUN_80021DF4
    fn emitter_focus(&self) -> (i32, i32) {
        let step = self.with_snapped_focus(self.cutscene.element_focus_step);
        // The step is off the published view's focus.
        let [x, z] = self
            .npcs
            .cull_view
            .map_or(self.camera.focus_stored, |v| v.focus_stored);
        (x + step[0], z + step[1])
    }

    /// The live ambient parts that are `0x4000` sprite-arm nodes (move-VM
    /// op `0x23`), each as its quad - one per posed part on a keyframe-pose
    /// node ([`legaia_engine_effects::effect_sprite_arm::sprite_arm_draws`]). Part of
    /// [`World::active_effect_kind4_draws`].
    pub fn ambient_sprite_arm_draws(
        &self,
    ) -> Vec<legaia_engine_effects::effect_ribbon::RibbonDraw> {
        self.ambient
            .fx
            .iter()
            .filter(|p| !p.finished)
            .flat_map(|p| legaia_engine_effects::effect_sprite_arm::sprite_arm_draws(&p.state))
            .collect()
    }

    /// The live ambient parts that are default-arm draw-kind-4 nodes
    /// (move-VM op `0x13`), each as its procedural mesh
    /// ([`legaia_engine_effects::effect_default_arm::default_arm_draw`]). Part of
    /// [`World::active_effect_kind4_draws`].
    pub fn ambient_default_arm_draws(
        &self,
    ) -> Vec<legaia_engine_effects::effect_ribbon::RibbonDraw> {
        self.ambient_default_arm_draws_in(&mut Default::default())
    }

    /// [`Self::ambient_default_arm_draws`], each build over the scratch block
    /// the ones before it left
    /// ([`legaia_engine_effects::effect_default_arm::DefaultArmScratch`]).
    pub fn ambient_default_arm_draws_in(
        &self,
        scratch: &mut legaia_engine_effects::effect_default_arm::DefaultArmScratch,
    ) -> Vec<legaia_engine_effects::effect_ribbon::RibbonDraw> {
        self.ambient
            .fx
            .iter()
            .filter(|p| !p.finished)
            .filter_map(|p| {
                // The field's other draw-kind-4 nodes store their builds too.
                if !legaia_engine_effects::effect_default_arm::is_default_arm(&p.state) {
                    scratch.walk(&p.state, false);
                    return None;
                }
                legaia_engine_effects::effect_default_arm::default_arm_draw_row_in(
                    &p.state,
                    Default::default(),
                    scratch,
                )
            })
            .collect()
    }

    /// The live ambient parts that carry a scene-pack mesh, as model draws
    /// whose `model_index` is the **pack slot** (`model_sel - 5`).
    ///
    /// The seater `FUN_80021B04` gives a record whose `model_sel` is not
    /// negative a model list: `+0x44[0]` is the group count of
    /// `DAT_8007C018[+0x64]` and `+0x44[1..]` its group descriptors
    /// (`0x80021BF4..0x80021C54`), with `+0x5A = 1` and flag `0x2` cleared
    /// (`0x80021CA8..0x80021CB0`), so the render dispatcher's case 5
    /// (`FUN_8001ADA4`) draws the mesh at the part's position, banks, scale
    /// `+0x72` and colour word `+0x74` / `+0x78` every frame until the
    /// part halts or a script raises `0x2`. `opdeene`'s light cone over the
    /// Seru (record `0x394`, `model_sel 0x4C`, an additive `GT4` fan) is one.
    pub fn ambient_mesh_part_draws(&self) -> Vec<legaia_engine_effects::summon::SummonPartDraw> {
        self.ambient
            .fx
            .iter()
            .filter(|p| !p.finished && p.state.flags & 0xA == 0)
            .filter_map(|p| {
                let pack_slot = pack_slot_of_model_sel(p.model_sel)?;
                let s = &p.state;
                Some(legaia_engine_effects::summon::SummonPartDraw {
                    model_index: pack_slot,
                    node: None,
                    world_pos: [s.world_x as f32, s.world_y as f32, s.world_z as f32],
                    rot: legaia_engine_effects::effect_ribbon::node_rotation(s),
                    flags_52: s.field_52,
                    morph: legaia_engine_effects::summon::PartMorph::of(s),
                    scale: s.field_72,
                    colour: legaia_render_kernels::sprite_arm::ColourWord::of(s),
                    shatter: legaia_engine_effects::part_shatter::part_shatter_word(s),
                    // The row the part's `+0x6D` names: move-VM op `0x21`
                    // writes it into the shared table (`MoveVmHostImpl`).
                    shatter_row: self.shatter_row(s.face_rotation),
                    shatter_sweep: None,
                    object_effect_kind: s.field_42,
                    near_buckets: legaia_engine_effects::effect_ribbon::links_near_buckets(s.flags),
                    near_reject_depth: legaia_engine_effects::effect_ribbon::node_near_reject_depth(
                        s,
                    ),
                })
            })
            .collect()
    }

    /// Every live mesh-bearing ambient part with the morph envelope armed
    /// (`+0x10` bit `0x1000`, op `0x0A`) - the retail VDF morph carriers
    /// (town0e's flesh lumps, rikuroa's generator sacs).
    pub fn ambient_morph_parts(&self) -> Vec<AmbientMorphPart> {
        self.ambient
            .fx
            .iter()
            .filter(|p| {
                !p.finished
                    && p.state.flags & legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE
                        != 0
            })
            .filter_map(|p| {
                let pack_slot = pack_slot_of_model_sel(p.model_sel)?;
                let lanes = legaia_engine_vm::vdf_morph::actor_morph_lanes(&p.state);
                (!lanes.is_empty()).then_some(AmbientMorphPart { pack_slot, lanes })
            })
            .collect()
    }

    /// Summed weighted VDF deltas for `n_verts` vertices of TMD group
    /// `group` under `lanes` (`(sub_entry_index, weight)` pairs resolved
    /// through the scene VDF buffer - retail's `0x80083E58` walk +
    /// `FUN_8005B038` blend). Lanes whose index doesn't resolve are
    /// skipped, matching the retail bail-through.
    pub fn morph_deltas_for(
        &self,
        lanes: &[(u8, u16)],
        group: u32,
        n_verts: usize,
    ) -> Vec<[i16; 3]> {
        let slots: Vec<(&[u8], i16)> = lanes
            .iter()
            .filter_map(|&(idx, w)| Some((self.vdf_record_bytes(idx)?, w as i16)))
            .collect();
        legaia_scene_formats::vdf_morph::sum_group_deltas(n_verts, group, &slots)
    }

    /// The combined live morph deltas for `(pack_slot, group)` - retail
    /// armed ambient parts plus the scene-entry pulse. `None` when no lane
    /// targets the pair (the mesh draws its rest pose).
    pub fn current_morph_deltas(
        &self,
        pack_slot: usize,
        group: u32,
        n_verts: usize,
    ) -> Option<Vec<[i16; 3]>> {
        let mut lanes: Vec<(u8, u16)> = Vec::new();
        for part in self.ambient_morph_parts() {
            if part.pack_slot == pack_slot {
                lanes.extend(part.lanes);
            }
        }
        // Placed objects whose bind record armed lanes with op `0x4B`
        // (`crate::world::npc_morph`).
        lanes.extend(self.object_morph_lanes_for(pack_slot));
        // The enhancement pulse stands aside wherever a retail carrier
        // already drives the slot (town01's shoreline objects run their own
        // tide envelope) - summing both doubled the swing.
        // Keyed on an armed owner, not a live weight, so the pulse never
        // fills in at the retail envelope's trough.
        if !self.slot_has_object_morph_owner(pack_slot)
            && let Some(pulse) = self.ambient.entry_vdf_pulse.as_ref()
        {
            lanes.extend(pulse.lanes_for(pack_slot, group));
        }
        if lanes.is_empty() {
            return None;
        }
        Some(self.morph_deltas_for(&lanes, group, n_verts))
    }

    /// Env-pack slot `pack_slot`'s TMD with every group's live morph deltas
    /// ([`Self::current_morph_deltas`]) staged onto its vertices - the mesh a
    /// host re-builds when [`Self::take_morph_dirty_slots`] names the slot
    /// (the `FUN_8001C604` render substitution). `None` when no lane targets
    /// any group of the slot (the mesh draws its rest pose). The rest TMD is
    /// never mutated.
    pub fn morphed_env_tmd(
        &self,
        pack_slot: usize,
        rtmd: &legaia_engine_scene::scene_resources::ResolvedTmd,
    ) -> Option<legaia_engine_scene::scene_resources::ResolvedTmd> {
        let deltas = self.morph_env_deltas(pack_slot, rtmd);
        (!deltas.is_empty()).then(|| {
            let mut morphed = rtmd.clone();
            for (group, d) in &deltas {
                morphed.stage_group_deltas(*group, d);
            }
            morphed
        })
    }

    /// The live deltas [`Self::morphed_env_tmd`] stages, `(group, deltas)` per
    /// group a lane targets; empty when none does. A host that holds a morph
    /// back while nothing can see it keeps these, because the mesh a morph
    /// leaves behind is its last state, and the lanes are gone by the time it
    /// is seen again.
    pub fn morph_env_deltas(
        &self,
        pack_slot: usize,
        rtmd: &legaia_engine_scene::scene_resources::ResolvedTmd,
    ) -> Vec<(u32, Vec<[i16; 3]>)> {
        rtmd.tmd
            .objects
            .iter()
            .enumerate()
            .filter_map(|(group, obj)| {
                let group = group as u32;
                let d = self.current_morph_deltas(pack_slot, group, obj.vertices.len())?;
                Some((group, d))
            })
            .collect()
    }

    /// Drain the `(pack_slot, group)` pairs whose morph deltas changed
    /// since the last call - the renderer re-stages just those meshes'
    /// positions (`current_morph_deltas` + the authored vertices).
    pub fn take_morph_dirty_slots(&mut self) -> Vec<(usize, u32)> {
        let out: Vec<(usize, u32)> = self.ambient.morph_dirty_slots.iter().copied().collect();
        self.ambient.morph_dirty_slots.clear();
        out
    }

    /// Install the scene-entry VDF pulse (enhancement) over the current
    /// scene's VDF buffer, targeting `pack_objects[pack_slot][group] =
    /// vertex_count`. No-ops (and returns `false`) when the entry-ambient
    /// tree already armed retail morph lanes - the pulse only stands in
    /// where retail's own entry ambience has no morph carrier (jou).
    ///
    /// Opt-in per scene: `scene` must be one the pulse is authored for
    /// ([`legaia_engine_field::vdf_pulse::entry_pulse_slots`]), and only that scene's
    /// listed env slots are targeted. Every other populated pack keeps
    /// retail's still geometry at entry.
    pub fn install_entry_vdf_pulse(&mut self, scene: &str, pack_objects: &[Vec<usize>]) -> bool {
        self.ambient.entry_vdf_pulse = None;
        if !self.toggles.entry_pulse_enabled {
            return false;
        }
        let Some(allowed) = legaia_engine_field::vdf_pulse::entry_pulse_slots(scene) else {
            return false;
        };
        let pack_objects: Vec<Vec<usize>> = pack_objects
            .iter()
            .enumerate()
            .map(|(slot, objs)| match allowed {
                Some(slots) if !slots.contains(&slot) => Vec::new(),
                _ => objs.clone(),
            })
            .collect();
        let pack_objects = pack_objects.as_slice();
        if !self.ambient_morph_parts().is_empty() {
            return false;
        }
        // Stand aside for scenes where the stager table carries op-0x0A
        // morph arming in ANY story state (rikuroa's flag-gated records) -
        // retail owns those morphs; the pulse is only for packs retail
        // never arms from the ambient tree (jou).
        if legaia_engine_field::vdf_pulse::stager_records_arm_morphs(
            &self.props.stagers,
            &self.props.stager_bytes,
        ) {
            return false;
        }
        let Some(count) = self
            .vdf_buffer
            .as_deref()
            .filter(|b| b.len() >= 4)
            .map(|b| u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize)
        else {
            return false;
        };
        let entries: Vec<&[u8]> = (0..count.min(u8::MAX as usize))
            .filter_map(|i| self.vdf_record_bytes(i as u8))
            .collect();
        self.ambient.entry_vdf_pulse =
            legaia_engine_field::vdf_pulse::EntryVdfPulse::build(&entries, pack_objects);
        self.ambient.entry_vdf_pulse.is_some()
    }

    /// Run the banked ambient part ticks where retail's actor walk runs
    /// them: the parts are list `1` (`0x8007C350`) and the placements list
    /// `2` (`0x8007C354`), and the frame's walk `FUN_80016444` hands
    /// `FUN_8002519C` list `0`, then list `1`, then lists `3` and `2`
    /// (`0x800165A0..0x8001661C`). So on a pass where a part's op and a
    /// wanderer both draw `rand()`, the part draws first; ticked in the
    /// host's frame tail, after the placements, the wanderer took the part's
    /// value (`koin6`'s flat `12` drew a `-Z` pick its one-tile box rejects,
    /// where retail's drew `+X` and walked). The VRAM half of each tick is
    /// left to [`Self::step_ambient_fx`] ([`AmbientFxState::ticked_ahead`]).
    ///
    /// [`AmbientFxState::ticked_ahead`]: crate::world::AmbientFxState::ticked_ahead
    // REF: FUN_80016444
    pub(crate) fn run_banked_ambient_part_ticks(&mut self) {
        if self.ambient.fx.is_empty() || self.ambient.venue_restore.is_some() {
            return;
        }
        let ticks = std::mem::take(&mut self.ambient.pending_game_ticks);
        if ticks == 0 {
            return;
        }
        // The previous tick's grabs wait for this frame's tail to queue them.
        let held = std::mem::take(&mut self.ambient.vram_grabs);
        for _ in 0..ticks {
            self.tick_ambient_fx();
        }
        self.ambient.grabs_ahead = std::mem::replace(&mut self.ambient.vram_grabs, held);
        self.ambient.ticked_ahead = (self.ambient.ticked_ahead + ticks).min(600);
    }

    /// Run a list-`2` context's slice: a placement's own record (a talk, or
    /// a stager resumed as the interaction timeline) or a placed object's.
    ///
    /// The frame's walk `FUN_80016444` hands `FUN_8002519C` the parts' list
    /// `1` ahead of the placements' list `2`, so a part such a record seats
    /// takes its spawn-time run and then waits for the next pass. The port
    /// steps the records ahead of the banked part walk, so the parts they
    /// seat are marked and that walk passes over them. `vozz`'s tree record
    /// (`P1[7]`) seats two parts at vsync `581` whose programs wait `32`
    /// vsyncs: retail's timers read `240` behind the pass at `583`, one
    /// step's drain off the `256` the seat left, and the flag their last
    /// sibling raises releases the record's `4C C5 0B 00` at `1041`.
    ///
    // REF: FUN_80016444, FUN_8002519C, FUN_80021B04, FUN_8003BC08
    pub(crate) fn with_list_two_context(&mut self, slice: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.ambient.list_two_runs, true);
        slice(self);
        self.ambient.list_two_runs = outer;
    }

    /// Whether a part seated now stands behind the pass's part walk while the
    /// port still owes that walk.
    fn seats_behind_part_walk(&self) -> bool {
        self.ambient.list_two_runs
            && (self.ambient.pending_game_ticks > 0 || self.ambient.walk_pass_unbanked)
    }

    /// Bank the part walk of a pass whose part list was empty when the actor
    /// pool fired but holds parts now: parts the list-`0` script contexts
    /// (the record contexts and the system script) seated on this pass.
    ///
    /// The part stager links each new part at the tail of list `1`
    /// (`FUN_80021B04` -> `FUN_80020DE0(.., _DAT_8007C350)`, `0x80021B6C..
    /// 0x80021B78`), and the frame's walk `FUN_80016444` hands `FUN_8002519C`
    /// list `0` before list `1` (`0x800165A0..`), whether or not list `1`
    /// held anything when the pass began. So the part takes its walk tick on
    /// the pass that seats it, after its spawn-time run. `nilboa` `P2[11]`
    /// seats a spark spawner (stager record `47`, under record `10`) at
    /// vsync `1191`: retail's first pass draws `54` move-VM `rand()` words
    /// (`ra 0x801D371C`; the spawn-time run's three sparks, the spawner's walk
    /// tick and its three more, and the walk ticks of all six), where a port
    /// that waited a pass for a part tick drew the spawn-time run's `18`.
    ///
    /// Only list-`0` installs: a placement's record runs on list `2`, after
    /// the part walk, and calls this too late to reach it.
    ///
    /// REF: FUN_80021B04, FUN_80016444, FUN_8002519C
    pub(crate) fn bank_part_walk_for_new_parts(&mut self, actor_tick_fired: bool) {
        if std::mem::take(&mut self.ambient.walk_pass_unbanked)
            && actor_tick_fired
            && !self.ambient.fx.is_empty()
            && self.ambient.pending_game_ticks == 0
        {
            self.ambient.pending_game_ticks = 1;
        }
    }

    /// Drain the banked game ticks and apply the live CLUT-cell effects to
    /// `vram`. Returns `true` when any texels changed (the caller re-uploads
    /// its GPU copy). The renderer-facing sibling of [`World::step_clut_fx`].
    pub fn step_ambient_fx(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let ticks = std::mem::take(&mut self.ambient.pending_game_ticks);
        let ahead = std::mem::take(&mut self.ambient.ticked_ahead);
        if ahead > 0 {
            // The host has queued the previous tick's grabs by now.
            self.ambient.vram_grabs = std::mem::take(&mut self.ambient.grabs_ahead);
        }
        if self.ambient.fx.is_empty()
            && self.ambient.cell_fx_seed.is_empty()
            && self.ambient.cell_restores.is_empty()
        {
            return false;
        }
        let mut wrote = false;
        // A part seated since the last step took its capture on its seat.
        self.take_cycler_captures(vram);
        // The ticks the world ran ahead of the placements
        // (`Self::run_banked_ambient_part_ticks`): their rotates land in
        // queue order, then the captures their ops made due.
        if ahead > 0 {
            wrote |= self.apply_ambient_scrolls(vram);
            self.take_cycler_captures(vram);
        }
        for _ in 0..ticks {
            self.tick_ambient_fx();
            // The mode-4 rotates are destructive and ordered: apply each
            // tick's before running the next, exactly as retail's render
            // tail does inside the tick that fired them.
            wrote |= self.apply_ambient_scrolls(vram);
            self.take_cycler_captures(vram);
        }
        // Whatever a headless tick banked up (a host that ticked without a
        // VRAM surface) still lands, in queue order.
        wrote |= self.apply_ambient_scrolls(vram);
        // A part whose op `0x30` ran has cleared its own `+0x9C`: its mode-3
        // arm no longer uploads, so its last recolour is not redrawn.
        let restores = std::mem::take(&mut self.ambient.cell_restores);
        if !restores.is_empty() {
            for p in self.ambient.fx.iter_mut() {
                if p.state.field_9c == 0
                    && p.cell_fx
                        .is_some_and(|f| restores.iter().any(|(r, _)| *r == f.rect))
                {
                    p.cell_fx = None;
                }
            }
        }
        // Each live cycler's latest upload, from its own capture: the part
        // index, or `None` for a seeded cell, which reads the rect cache.
        let mut fx: Vec<(ClutCellFx, Option<usize>)> = self
            .ambient
            .fx
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                (!p.finished || p.cell_fx.is_some())
                    .then_some(p.cell_fx)
                    .flatten()
                    .map(|f| (f, Some(i)))
            })
            .collect();
        // A seeded cycler the engine has no part for (a part a later script
        // beat spawns) still writes its cell: the seed is what the state's
        // own part wrote there.
        for seed in &self.ambient.cell_fx_seed {
            if !fx.iter().any(|(f, _)| f.rect == seed.rect) {
                fx.push((*seed, None));
            }
        }
        if !self.toggles.reduce_flashing && !self.ambient.flash_applied.is_empty() {
            self.ambient.flash_applied.clear();
        }
        for (mut f, owner) in fx {
            let mut owner = owner;
            if let Some(seed) = self
                .ambient
                .cell_fx_seed
                .iter()
                .rev()
                .find(|s| s.rect == f.rect)
            {
                f = *seed;
                owner = None;
            }
            let (x, y, w, h) = f.rect;
            if !cycler_rect_fits(f.rect) {
                continue;
            }
            let own = owner.and_then(|i| self.ambient.fx[i].cycler.texels.as_ref());
            let src = match own {
                Some(src) => src,
                None => self
                    .ambient
                    .cell_captures
                    .entry(f.rect)
                    .or_insert_with(|| read_rect(vram, x, y, w, h)),
            };
            // The photosensitivity guard (`OptionsState::reduce_flashing`):
            // the koin3 dance-floor records full-swing their cells' `v_add`
            // `-256 <-> 0` on consecutive game ticks, a 15 Hz bright/black
            // strobe on retail hardware, far past the
            // 3-flashes-per-second guideline. The move-VM simulation stays
            // retail-exact; only the written brightness follows its running
            // mean, by every tick this drain owes, the ones the world ran
            // ahead included.
            let out = if self.toggles.reduce_flashing {
                let mut cell = self.ambient.flash_applied.remove(&f.rect);
                let out = clut_cell_fx::SoftenedCell::apply(&mut cell, src, &f, ticks + ahead);
                self.ambient.flash_applied.extend(cell.map(|c| (f.rect, c)));
                out
            } else {
                clut_cell_fx::apply_hsv_cell(src, &f)
            };
            let cur = read_rect(vram, x, y, w, h);
            if cur != out {
                write_rect(vram, x, y, w, &out);
                wrote = true;
            }
        }
        // Op `0x30`'s `LoadImage` of the capture, after the recolours as its
        // packet follows the mode-3 arm's.
        // REF: FUN_800583C8
        // A rect another live part still cycles keeps that part's recolour.
        for (rect, src) in restores {
            if !self
                .ambient
                .fx
                .iter()
                .any(|p| p.cell_fx.is_some_and(|f| f.rect == rect))
            {
                let cached = self.ambient.cell_captures.remove(&rect);
                if let Some(src) = src.or(cached) {
                    wrote |= restore_rect(vram, rect, &src);
                }
            }
        }
        wrote
    }

    /// Read the capture of every part whose op `0x2C` ran since the last
    /// call: the rect as the GPU holds it once this tick's uploads have
    /// landed. Where another part has uploaded a recolour onto the same
    /// rect, that recolour is what `StoreImage` reads (`opstati`'s tint
    /// parts capture the rows their parent greyed); otherwise the VRAM.
    ///
    /// REF: FUN_8005842C (op `0x2C`'s `StoreImage`, `FUN_80023070`
    /// `0x80023A30`), FUN_80019D50
    fn take_cycler_captures(&mut self, vram: &psx_tim::Vram) {
        for i in 0..self.ambient.fx.len() {
            if !self.ambient.fx[i].cycler.due {
                continue;
            }
            self.ambient.fx[i].cycler.due = false;
            let d = self.ambient.fx[i].state.keyframe_desc;
            let rect = (d[0], d[1], d[2], d[3]);
            if !cycler_rect_fits(rect) {
                continue;
            }
            let shown = self
                .ambient
                .fx
                .iter()
                .enumerate()
                .rev()
                .filter(|&(j, _)| j != i)
                .find_map(|(_, p)| {
                    let f = p.cell_fx.filter(|f| f.rect == rect)?;
                    let src = p.cycler.texels.as_ref()?;
                    Some(clut_cell_fx::apply_hsv_cell(src, &f))
                });
            let texels = shown.unwrap_or_else(|| read_rect(vram, d[0], d[1], d[2], d[3]));
            // Op `0x30`'s restore reads the rect's newest capture.
            self.ambient.cell_captures.insert(rect, texels.clone());
            self.ambient.fx[i].cycler.lit = texels.iter().filter(|&&c| c != 0).count() as u32;
            self.ambient.fx[i].cycler.grey = achromatic_texels(&texels);
            self.ambient.fx[i].cycler.texels = Some(texels);
            self.ambient.fx[i].price_recolour();
        }
    }

    /// Apply every mode-4 part's queued strip rotations to `vram`, in part
    /// order. Returns `true` when any texels moved.
    ///
    /// PORT: FUN_80021DF4 (the mode-4 arm's StoreImage / MoveImage /
    /// LoadImage trio, `0x80022D08..` and `0x80022DF8..`)
    fn apply_ambient_scrolls(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let mut wrote = false;
        for idx in 0..self.ambient.fx.len() {
            if self.ambient.fx[idx].scroll_fx.is_empty() {
                continue;
            }
            let queued = std::mem::take(&mut self.ambient.fx[idx].scroll_fx);
            for fx in queued {
                if apply_scroll_fx(vram, &fx) {
                    // A rotated rect invalidates any mode-3 capture keyed on
                    // exactly this rect (no retail scene pairs the two on one
                    // rect; this keeps the cache honest if one ever did).
                    self.ambient.cell_captures.remove(&fx.rect);
                    wrote = true;
                }
            }
        }
        wrote
    }

    /// Snapshot of the live ambient CLUT-cell effects (for tests and the
    /// web viewer's status line).
    pub fn active_ambient_cell_fx(&self) -> Vec<ClutCellFx> {
        self.ambient.fx.iter().filter_map(|p| p.cell_fx).collect()
    }

    /// The VRAM rects the live mode-4 scroller parts animate, with each
    /// part's authored per-period steps - the seated `+0xD0..+0xD6` rect and
    /// `+0xCC`/`+0xCE` (for tests and viewer status lines).
    pub fn active_ambient_scroll_rects(&self) -> Vec<vram_scroll::ScrollSeat> {
        self.ambient
            .fx
            .iter()
            .filter(|p| !p.finished && p.state.move_submode == vram_scroll::RENDER_MODE_SCROLL)
            .map(|p| {
                let at = |off: usize| p.state.anim_block_u16(off - 0xAC);
                (
                    (at(0xD0), at(0xD2), at(0xD4), at(0xD6)),
                    at(0xCC) as i16,
                    at(0xCE) as i16,
                )
            })
            .collect()
    }
}

/// Scene-pack slot a stager record's `model_sel` binds: the retail global
/// TMD table (`DAT_8007C018`) keeps the five character meshes ahead of the
/// scene pack (`DAT_8007B6F8 = 5`), so pack slot = `model_sel - 5`.
/// `None` for transform nodes (`-1`), the character meshes (`0..5`), and
/// the `0x4000`/`0x4001` render-mode sentinels.
pub(crate) fn pack_slot_of_model_sel(model_sel: i16) -> Option<usize> {
    (5..0x4000)
        .contains(&model_sel)
        .then(|| model_sel as usize - 5)
}

/// Whether a cycler rect is one the recolour can walk: non-empty and inside
/// VRAM. `FUN_80019D50` itself bounds nothing; `opstati`'s cyclers walk
/// `320`-wide strips of CLUT rows.
fn cycler_rect_fits((x, y, w, h): (u16, u16, u16, u16)) -> bool {
    w != 0
        && h != 0
        && usize::from(x) + usize::from(w) <= 1024
        && usize::from(y) + usize::from(h) <= 512
}

/// Read a `w x h` halfword rect out of the software VRAM.
/// One fired mode-4 tick against `vram`: rotate the part's rect by its strip
/// widths. `true` when any texel moved. Shared by the field ambient parts and
/// the battle effect parts ([`World::apply_battle_vram_moves`]).
pub(crate) fn apply_scroll_fx(vram: &mut psx_tim::Vram, fx: &vram_scroll::VramScrollFx) -> bool {
    let (x, y, w, h) = fx.rect;
    if w == 0 || h == 0 || w > 1024 || h > 512 {
        return false;
    }
    let src = read_rect(vram, x, y, w, h);
    let out = vram_scroll::rotate_rect(
        &src,
        usize::from(w),
        usize::from(h),
        usize::from(fx.strip_w),
        usize::from(fx.strip_h),
    );
    if out == src {
        return false;
    }
    write_rect(vram, x, y, w, &out);
    true
}

pub(crate) fn read_rect(vram: &psx_tim::Vram, x: u16, y: u16, w: u16, h: u16) -> Vec<u16> {
    let mut out = Vec::with_capacity(usize::from(w) * usize::from(h));
    for row in 0..h {
        for col in 0..w {
            out.push(vram.pixel(usize::from(x + col) & 0x3FF, usize::from(y + row) & 0x1FF));
        }
    }
    out
}

impl World {
    /// Seat the scene's TIM list for a battle's return
    /// ([`crate::world::AmbientFxState::tim_reload`]): each rect with the
    /// texels `vram` holds there now, the scene's load image.
    pub fn seat_field_tim_reload(&mut self, vram: &psx_tim::Vram, rects: &[(u16, u16, u16, u16)]) {
        self.ambient.tim_reload = rects
            .iter()
            .map(|&(x, y, w, h)| ((x, y, w, h), read_rect(vram, x, y, w, h)))
            .collect();
        self.ambient.tim_reload_due = false;
    }

    /// The battle return's TIM reload, owed once
    /// ([`crate::world::AmbientFxState::tim_reload_due`]): every rect of
    /// [`crate::world::AmbientFxState::tim_reload`] written back, in upload
    /// order; `true` when a texel changed. Rogue's Tower (`rugi`) comes back
    /// from a fight inside its rock hold drawing bricks, the disc's palette,
    /// until record 34's next step copies the rock palette in again
    /// (`docs/subsystems/field-ambient-fx.md`, "Rogue's Tower").
    ///
    /// REF: FUN_801D6704 (`0x801D6B0C`), FUN_80020224
    pub fn reload_field_tims(&mut self, vram: &mut psx_tim::Vram) -> bool {
        if !std::mem::take(&mut self.ambient.tim_reload_due) {
            return false;
        }
        let mut wrote = false;
        for (rect, texels) in &self.ambient.tim_reload {
            wrote |= restore_rect(vram, *rect, texels);
        }
        wrote
    }

    /// Write [`crate::world::AmbientFxState::vram_rect_seed`] over the
    /// engine's VRAM; `true` when a texel changed. Capture alignment only.
    pub(crate) fn apply_vram_rect_seed(&mut self, vram: &mut psx_tim::Vram) -> bool {
        let mut wrote = false;
        for ((x, y, w, h), texels) in &self.ambient.vram_rect_seed {
            if texels.len() != usize::from(*w) * usize::from(*h) {
                continue;
            }
            if read_rect(vram, *x, *y, *w, *h) != *texels {
                write_rect(vram, *x, *y, *w, texels);
                wrote = true;
            }
        }
        wrote
    }
}

/// Write a `w`-wide halfword rect into the software VRAM.
pub(crate) fn write_rect(vram: &mut psx_tim::Vram, x: u16, y: u16, w: u16, texels: &[u16]) {
    for (row, chunk) in texels.chunks(usize::from(w.max(1))).enumerate() {
        let bytes: Vec<u8> = chunk.iter().flat_map(|t| t.to_le_bytes()).collect();
        vram.write_block(x, y + row as u16, w, 1, &bytes);
    }
}

/// Write an op-`0x2C` capture back over its rect (op `0x30`); `true` when a
/// texel changed.
pub(crate) fn restore_rect(
    vram: &mut psx_tim::Vram,
    (x, y, w, h): (u16, u16, u16, u16),
    src: &[u16],
) -> bool {
    if w == 0 || h == 0 || src.len() != usize::from(w) * usize::from(h) {
        return false;
    }
    if read_rect(vram, x, y, w, h) == src {
        return false;
    }
    write_rect(vram, x, y, w, src);
    true
}

#[cfg(test)]
mod tests {
    use crate::world::World;

    /// The emitter arm's mono input is the options screen's Sound word the
    /// world mirrors (`0x800846BC`), so the in-game Monaural row reaches the
    /// arm's own `(l + r) >> 1` on both hosts.
    #[test]
    fn the_emitter_listener_reads_the_sound_option() {
        let mut w = World::new();
        assert!(!w.sfx_emitter_listener().mono, "stereo at cold reset");
        let opts = legaia_engine_menus::options::OptionsState {
            audio: legaia_engine_system::option_values::AudioMode::Mono,
            ..Default::default()
        };
        crate::options::apply_to_world(&opts, &mut w);
        assert!(w.sfx_emitter_listener().mono);
    }

    /// The overworld walks in game mode `3`, the mode the emitter arm keys
    /// in; only its map display (`0x0D`) is another.
    #[test]
    fn the_overworld_keys_emitters_and_its_map_display_does_not() {
        use legaia_engine_mode::mode::SceneMode;
        let mut w = World::new();
        w.mode = SceneMode::Field;
        assert!(w.sfx_emitter_listener().field_mode);
        w.mode = SceneMode::WorldMap;
        assert!(w.sfx_emitter_listener().field_mode, "overworld walk");
        w.world_map.map_display = Some(legaia_engine_field::map_display::MapDisplay::enter());
        assert!(!w.sfx_emitter_listener().field_mode, "map display");
        w.mode = SceneMode::Battle;
        w.world_map.map_display = None;
        assert!(!w.sfx_emitter_listener().field_mode);
    }

    /// The encounter's load window is mode `8`: no emitter keys in it, and
    /// its cues drain under the wider voice limit, though the scene mode is
    /// still the field's and the spin has not started.
    #[test]
    fn the_encounters_load_window_is_not_the_field_mode_to_the_sound_gates() {
        use legaia_engine_mode::mode::SceneMode;
        let mut w = World::new();
        w.mode = SceneMode::Field;
        assert!(w.sfx_emitter_listener().field_mode && w.cue_ring_in_field_family());
        w.encounters.intro_load_hold = Some(3);
        assert!(w.battle.intro.is_none());
        assert!(!w.sfx_emitter_listener().field_mode);
        assert!(!w.cue_ring_in_field_family());
        w.encounters.intro_load_hold = None;
        assert!(w.cue_ring_in_field_family());
    }
}

#[cfg(test)]
mod part_vm_seat_tests {
    use super::*;

    fn part(record_off: usize) -> AmbientPart {
        AmbientPart {
            record_off,
            model_sel: -1,
            reserved: 0,
            buf: vec![0; 8],
            state: ActorState::new(),
            finished: false,
            cell_fx: None,
            cycler: CyclerCapture::default(),
            scroll_fx: Vec::new(),
            prev_morph_weights: Vec::new(),
            last_vm_ops: 0,
            last_vm_cycles: 0,
            vm_entered: false,
            last_image_moves: 0,
            scroll_fired: false,
            behind_walk: false,
        }
    }

    fn seed(record_off: u32, pc: i16, wait_timer: i16, x: i16) -> AmbientVmSeed {
        AmbientVmSeed {
            cell: None,
            record_off,
            pc,
            wait_timer,
            loops: [0; 4],
            field_5c: 0,
            pos: [x, 0, 0],
            scroll_countdown: None,
        }
    }

    /// A state holding more children of a spawner than the seed grew
    /// (`map02`: eighteen of record `0x1D6` against eight) stands every one
    /// of them up, each on its own program, so each child's random-operand
    /// op draws on retail's pass. A record the engine runs no part of stays
    /// unseated.
    #[test]
    fn a_state_holding_more_parts_of_a_record_stands_them_all_up() {
        let mut w = World::new();
        w.ambient.fx = vec![part(0x148), part(0x1D6), part(0x1D6)];
        let seeds = [
            seed(0x148, 41, 32, 0),
            seed(0x1D6, 75, 40, 1),
            seed(0x1D6, 75, 184, 2),
            seed(0x1D6, 51, 96, 3),
            seed(0x1D6, 51, 240, 4),
            seed(0x999, 2, 8, 5),
        ];
        assert_eq!(w.seat_ambient_part_vm(&seeds), (5, 6));
        let kids: Vec<(i16, i16)> = w
            .ambient
            .fx
            .iter()
            .filter(|p| p.record_off == 0x1D6)
            .map(|p| (p.state.pc, p.state.wait_timer))
            .collect();
        assert_eq!(kids, [(75, 40), (75, 184), (51, 96), (51, 240)]);
        let at: Vec<i16> = w
            .ambient
            .fx
            .iter()
            .filter(|p| p.record_off == 0x1D6)
            .map(|p| p.state.world_x)
            .collect();
        assert_eq!(
            at,
            [1, 2, 3, 4],
            "each part stands where the state holds it"
        );
        assert!(!w.ambient.fx.iter().any(|p| p.record_off == 0x999));
    }

    /// Two parts of one record take the state's angles in list order.
    #[test]
    fn a_states_parts_stand_at_its_own_angles() {
        let mut w = World::new();
        w.ambient.fx = vec![part(0x40), part(0x80), part(0x40)];
        let seed = |record_off: u32, yaw: i16| {
            let mut words = vec![0u16; 0xD8 / 2];
            words[0x26 / 2] = yaw as u16;
            AmbientPartSeed { record_off, words }
        };
        let seeds = [seed(0x40, -257), seed(0x40, 90), seed(0x99, 7)];
        assert_eq!(w.seat_ambient_part_turns(&seeds), 2);
        let yaws: Vec<i16> = w.ambient.fx.iter().map(|p| p.state.render_26).collect();
        assert_eq!(yaws, [-257, 0, 90]);
    }

    /// A battle's parked pool is the field's whole part list, so a part it
    /// does not name had left before the fight.
    #[test]
    fn a_part_the_parked_pool_lacks_retires() {
        let mut w = World::new();
        w.ambient.fx = vec![part(0x40), part(0x80), part(0x40)];
        let seeds = [AmbientVmSeed {
            record_off: 0x40,
            ..Default::default()
        }];
        assert_eq!(w.retire_unparked_ambient_parts(&seeds), 1);
        let live: Vec<bool> = w.ambient.fx.iter().map(|p| !p.finished).collect();
        assert_eq!(live, [true, false, true]);
    }

    /// A flipbook sheet turns by adding to its cell, so it takes the state's
    /// cell with the state's program; another kind of part keeps its words.
    #[test]
    fn a_states_sheets_stand_on_its_own_cells() {
        let words = |kind: u16, cell: u16| {
            let mut words = vec![0u16; 0xD8 / 2];
            (words[0x56 / 2], words[0x9E / 2], words[0xA8 / 2]) = (kind, 0x4000, cell);
            AmbientPartSeed {
                record_off: 0x40,
                words,
            }
        };
        let mut sheet = part(0x40);
        (sheet.state.move_substate, sheet.state.field_9e) = (4, 0x4000);
        let mut w = World::new();
        w.ambient.fx = vec![part(0x40), sheet.clone(), sheet];
        let seeds = [words(3, 7), words(4, 80), words(4, 120)];
        assert_eq!(w.seat_ambient_sheet_words(&seeds), 2);
        let cells: Vec<u16> = w
            .ambient
            .fx
            .iter()
            .map(|p| p.state.actor_u16(0xA8))
            .collect();
        assert_eq!(cells, [0, 80, 120]);
    }

    /// A program whose last op is a spent loop runs on into the record behind
    /// it: the `0xFFFF` selector is skipped by the loop op's width, and the
    /// zero after it is op `0x00` over the next three words.
    #[test]
    fn a_program_off_its_records_end_runs_the_next_records_words() {
        let mut w = World::new();
        let words: [u16; 11] = [0xFFFF, 0, 0x18, 0, 0x19, 0xFFFF, 0, 3, 4, 5, 8];
        w.props.stager_bytes = words.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut p = part(0);
        p.buf = words[..5].to_vec();
        p.state.pc = 2;
        p.state.wait_timer = -1;
        w.ambient.fx = vec![p];
        w.tick_ambient_part(0, 0);
        let p = &w.ambient.fx[0];
        let s = &p.state;
        assert_eq!([s.anim_3c, s.anim_3e, s.anim_40], [24, 32, 40]);
        assert!(p.finished, "the halt behind them ends the part");
    }

    /// A record the seed grew more parts of than the state holds sheds the
    /// surplus, the last in list order (`garmel`'s spark record `0x728`), and
    /// a record the state holds none of goes whole. No seeds at all is a
    /// caller with nothing to say, and leaves the pool alone.
    #[test]
    fn a_state_holding_fewer_parts_of_a_record_sheds_the_surplus() {
        let mut w = World::new();
        w.ambient.fx = vec![part(0x728), part(0x728), part(0x728), part(0x196)];
        assert_eq!(w.seat_ambient_part_vm(&[]), (0, 0));
        assert!(w.ambient.fx.iter().all(|p| !p.finished));
        assert_eq!(w.seat_ambient_part_vm(&[seed(0x728, 5, 8, 7)]), (1, 1));
        let live: Vec<(usize, i16)> = w
            .ambient
            .fx
            .iter()
            .filter(|p| !p.finished)
            .map(|p| (p.record_off, p.state.world_x))
            .collect();
        assert_eq!(live, [(0x728, 7)]);
    }

    /// A battle state's parked parts name their records by address; the
    /// base most of them agree on rebases them onto the scene's records, a
    /// seed off every record is dropped, and a lone seed names no base.
    #[test]
    fn parked_part_addresses_rebase_on_the_scene_records() {
        let mut w = World::new();
        w.props.stagers = [0x554usize, 0x79A, 0xCE4, 0x100E]
            .iter()
            .map(|&o| legaia_overlay_images::summon_overlay::SummonPart {
                record_off: o,
                model_sel: -1,
                reserved: 0,
                bytecode: o + 4..o + 8,
            })
            .collect();
        const BASE: u32 = 0x8014_BD30;
        let mut seeds: Vec<AmbientVmSeed> = [0x554, 0x79A, 0xCE4, 0x9999]
            .iter()
            .map(|&o| seed(BASE + o, 1, 0, 0))
            .collect();
        assert_eq!(w.rebase_part_vm_seeds(&mut seeds), Some(BASE));
        let offs: Vec<u32> = seeds.iter().map(|s| s.record_off).collect();
        assert_eq!(offs, [0x554, 0x79A, 0xCE4]);
        let mut lone = vec![seed(BASE + 0x554, 1, 0, 0)];
        assert_eq!(w.rebase_part_vm_seeds(&mut lone), None);
        assert_eq!(lone[0].record_off, BASE + 0x554);
        // ... unless the engine runs a single record's part: the lone seed
        // lands on it.
        w.ambient.fx.push(part(0x79A));
        assert_eq!(
            w.rebase_part_vm_seeds(&mut lone),
            Some(BASE + 0x554 - 0x79A)
        );
        assert_eq!(lone[0].record_off, 0x79A);
    }
}

#[cfg(test)]
mod program_part_tests {
    use super::*;
    use legaia_engine_field::field_actor_program as fap;

    /// A record span shaped like the overlay's: every record a transform
    /// node (`model_sel` `-1`), the per-frame record a bare `HALT` so its
    /// part halts on its seat run, as a stage the pool guard refuses does.
    fn window() -> Vec<u8> {
        let len = (fap::RECORD_WINDOW.end - fap::RECORD_WINDOW.start) as usize;
        let mut w = vec![0u8; len];
        for va in [
            fap::RECORD_TICK,
            fap::RECORD_PAIR_A.0,
            fap::RECORD_PAIR_A.1,
            fap::RECORD_PAIR_B.0,
            fap::RECORD_PAIR_B.1,
            fap::RECORD_PAIR_C.0,
            fap::RECORD_PAIR_C.1,
            fap::RECORD_PAIR_D.0,
            fap::RECORD_PAIR_D.1,
        ] {
            let off = (va - fap::RECORD_WINDOW.start) as usize;
            w[off..off + 2].copy_from_slice(&[0xFF, 0xFF]);
        }
        let off = (fap::RECORD_TICK - fap::RECORD_WINDOW.start) as usize;
        w[off + 4..off + 6].copy_from_slice(&8u16.to_le_bytes());
        w
    }

    #[test]
    fn a_stage_seats_its_record_from_the_overlay_window() {
        let mut w = World::new();
        assert!(
            !w.stage_program_part(fap::RECORD_TICK, [0, 0, 0], [0, 0, 0]),
            "no window installed, nothing staged"
        );
        w.install_program_part_window(&window());
        assert!(w.stage_program_part(fap::RECORD_TICK, [100, -64, 200], [0, 0x400, 0]));
        let p = w.ambient.fx.last().expect("seated");
        assert_eq!(p.model_sel, -1);
        assert_eq!(
            (p.state.world_x, p.state.world_y, p.state.world_z),
            (100, -64, 200)
        );
        assert!(p.finished, "the bare HALT ran on the seat");
        // The window went into the bundle once; a second stage reads it there.
        let len = w.props.stager_bytes.len();
        assert!(w.stage_program_part(fap::RECORD_TICK, [0, 0, 0], [0, 0, 0]));
        assert_eq!(w.props.stager_bytes.len(), len);
        assert!(!w.stage_program_part(fap::RECORD_WINDOW.end, [0, 0, 0], [0, 0, 0]));
    }

    #[test]
    fn a_window_that_does_not_read_as_records_is_refused() {
        let mut w = World::new();
        let mut bad = window();
        bad[0] = 0;
        w.install_program_part_window(&bad);
        assert!(!w.stage_program_part(fap::RECORD_TICK, [0, 0, 0], [0, 0, 0]));
        w.install_program_part_window(&bad[..16]);
        assert!(w.props.program_part_window.is_empty());
    }

    /// `FUN_8002519C`'s halted arm: the first walk to find a part halted
    /// raises `0x02000000` on it, the second frees its slot, and the pool
    /// count the move VM's guards read holds it until then.
    #[test]
    fn a_halted_part_holds_its_slot_until_the_second_walk() {
        let mut w = World::new();
        w.install_program_part_window(&window());
        assert!(w.stage_program_part(fap::RECORD_TICK, [0, 0, 0], [0, 0, 0]));
        let top = w.actor_pool_top();
        w.tick_ambient_fx();
        assert_eq!(w.ambient.fx.len(), 1, "the first walk only marks it");
        assert_ne!(w.ambient.fx[0].state.flags & HALT_SEEN_FLAG, 0);
        assert_eq!(w.actor_pool_top(), top);
        w.tick_ambient_fx();
        assert!(w.ambient.fx.is_empty(), "the second walk frees it");
        assert_eq!(w.actor_pool_top(), top + 1);

        w.toggles.part_teardown_walk = false;
        assert!(w.stage_program_part(fap::RECORD_TICK, [0, 0, 0], [0, 0, 0]));
        w.tick_ambient_fx();
        assert!(w.ambient.fx.is_empty(), "off: freed ahead of the walk");
    }
}
