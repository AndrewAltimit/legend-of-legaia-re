//! Content-keyed memos of the per-mesh derivations a scene build repeats.
//!
//! A field scene's static draws are built into several products besides the
//! drawn meshes, each derived mesh by mesh from the scene's resources: the
//! occlusion fade's occluder triangles ([`crate::field_occlusion`]), the fog
//! bank's surfaces ([`crate::fog_ground`]) and the coplanar pass's plane
//! summaries and lifts ([`crate::coplanar_draws`]). Each is a pure function
//! of the mesh's bytes and - for the texel-gated ones - of the VRAM it
//! samples. A scene built again from mostly the same meshes (a pack map
//! rebuilt after an edit in the expansion workbench's 3D preview, a map
//! re-entered) would derive them all again; a [`MeshMemo`] keeps the
//! products of the last builds by content instead (two, or
//! [`MeshMemo::keeping`]'s), so an unchanged mesh is derived once. A hit hands back the value a fresh derivation makes.
//!
//! A pack map prepared ahead of its entry derives its products on the
//! preload's worker inside [`warming`] ([`crate::expansion_map::warm`]):
//! those wait in the memo for the build that wants them, however many
//! others run first, and nothing a build of the scene on screen holds is
//! dropped for them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// `(tsb page and depth bits, cba) -> [u0, v0, u1, v1]`: the texels a mesh
/// can sample, by page and palette.
type TexelBoxes = std::collections::BTreeMap<(u16, u16), [u8; 4]>;

/// Each mesh's [`texel_boxes`] by its bytes. A scene build asks for one
/// mesh's key in several passes, and the walk over its prims is most of it.
static BOXES_MEMO: MeshMemo<TexelBoxes> = MeshMemo::new(4 << 20).keeping(KEEP_BUILDS);

fn texel_boxes(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> TexelBoxes {
    let mut boxes = TexelBoxes::default();
    let _ = legaia_tmd::mesh::tmd_to_vram_mesh_filtered_no_normals(tmd, raw, |cba, tsb, uvs| {
        let b = boxes
            .entry((tsb & 0x19F, cba & 0x7FFF))
            .or_insert([u8::MAX, u8::MAX, 0, 0]);
        for &(x, y) in uvs {
            *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        false
    });
    boxes
}

/// Start a scene build for the keys' own memo.
pub(crate) fn begin_keys_build() {
    BOXES_MEMO.begin_build();
}

/// A content key: two independent 64-bit hashes of the bytes and their
/// length. Not a cryptographic digest - the inputs are the engine's own
/// meshes, not an adversary's - but two lanes over 128 bits leave a chance
/// collision out of reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ContentKey(u64, u64, usize);

const K1: u64 = 0x51_7c_c1_b7_27_22_0a_95;
const K2: u64 = 0x9e_37_79_b9_7f_4a_7c_15;

impl ContentKey {
    /// The key of `parts` read as one byte string.
    pub fn of(parts: &[&[u8]]) -> Self {
        let (mut a, mut b, mut n) = (0u64, 0x2545_f491_4f6c_dd1du64, 0usize);
        for p in parts {
            let (words, tail) = p.as_chunks::<8>();
            for w in words {
                let w = u64::from_le_bytes(*w);
                a = (a.rotate_left(5) ^ w).wrapping_mul(K1);
                b = (b ^ w).wrapping_mul(K2).rotate_left(29);
            }
            for &t in tail {
                a = (a.rotate_left(5) ^ u64::from(t)).wrapping_mul(K1);
                b = (b ^ u64::from(t)).wrapping_mul(K2).rotate_left(29);
            }
            // The part boundary, so `["ab", "c"]` and `["a", "bc"]` differ.
            a = (a.rotate_left(5) ^ p.len() as u64).wrapping_mul(K1);
            n += p.len();
        }
        Self(a, b, n)
    }

    /// The key of a mesh and of the VRAM its prims can sample: per texture
    /// page and palette, the texels of the box round every UV the mesh holds
    /// there, and the palette's entries, with their written marks. A
    /// derivation gated on whether and how opaquely the mesh's prims draw
    /// reads nothing else, so a word that changes elsewhere - a palette
    /// cycler's, or what a scene before left where this one writes nothing -
    /// leaves the key as it was.
    pub fn of_mesh_in_vram(tmd: &legaia_tmd::Tmd, raw: &[u8], v: &psx_tim::Vram) -> Self {
        let bytes = Self::of_tmd(tmd, raw);
        let boxes = BOXES_MEMO.get_or(bytes, || {
            let boxes = texel_boxes(tmd, raw);
            let size = boxes.len() * 32 + 64;
            (boxes, size)
        });
        let (pixels, written) = (v.as_bytes(), v.written_bytes());
        const W: usize = 1024;
        const H: usize = 512;
        let mut rows: Vec<&[u8]> = Vec::new();
        // One row's words and their marks, the marks as whole bitmap bytes.
        let row = |rows: &mut Vec<_>, x: usize, y: usize, w: usize| {
            if x >= W || y >= H || w == 0 {
                return;
            }
            let (a, b) = (y * W + x, y * W + (x + w).min(W));
            rows.push(&pixels[a * 2..b * 2]);
            rows.push(&written[a / 8..b.div_ceil(8)]);
        };
        for (&(tsb, cba), &[u0, v0, u1, v1]) in &*boxes {
            let shift = match (tsb >> 7) & 3 {
                0 => 2,
                1 => 1,
                _ => 0,
            };
            let (px, py) = (
                usize::from(tsb & 0xF) * 64,
                usize::from((tsb >> 4) & 1) * 256,
            );
            let (x0, x1) = (usize::from(u0) >> shift, usize::from(u1) >> shift);
            for y in v0..=v1 {
                row(
                    &mut rows,
                    px + x0,
                    py + usize::from(y),
                    (x1 + 1).saturating_sub(x0),
                );
            }
            let entries = match shift {
                2 => 16,
                1 => 256,
                _ => 0,
            };
            let (cx, cy) = (
                usize::from(cba & 0x3F) * 16,
                usize::from((cba >> 6) & 0x1FF),
            );
            row(&mut rows, cx, cy, entries);
        }
        Self::pair(bytes, Self::of(&rows))
    }

    /// The key of a mesh: its file's bytes and which of the file's objects it
    /// holds. A cell's copy of a model keeps the whole file and draws the
    /// first object alone ([`crate::field_env::lay_cell_meshes`]).
    pub fn of_tmd(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> Self {
        let mut held = Vec::with_capacity(tmd.objects.len() * 16);
        for o in &tmd.objects {
            held.extend_from_slice(&(o.primitives_byte_offset as u64).to_le_bytes());
            held.extend_from_slice(&(o.primitives_byte_size as u64).to_le_bytes());
        }
        Self::of(&[raw, &held])
    }

    /// The key of a byte string.
    pub fn of_bytes(raw: &[u8]) -> Self {
        Self::of(&[raw])
    }

    /// The key as 48 hex digits (a JS map key).
    pub fn to_hex(&self) -> String {
        format!("{:016x}{:016x}{:016x}", self.0, self.1, self.2 as u64)
    }

    /// The key of two keys together (a mesh and the VRAM it samples).
    pub fn pair(a: Self, b: Self) -> Self {
        Self::of(&[&[a.to_bytes(), b.to_bytes()].concat()])
    }

    /// The key as bytes, to key something made from what it names.
    pub fn to_bytes(&self) -> [u8; 24] {
        let mut w = [0u8; 24];
        for (at, v) in (w.as_chunks_mut::<8>().0.iter_mut()).zip([self.0, self.1, self.2 as u64]) {
            at.copy_from_slice(&v.to_le_bytes());
        }
        w
    }
}

/// Triangles of a mesh as its file places them: whole `i16` units, no index
/// list. What a memo keeps for a mesh whose built stream it only instances;
/// the stream itself (12-byte positions a corner, then the indices) is four
/// times the size, and a pack map's meshes come to tens of MB of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackedTris(Vec<[[i16; 3]; 3]>);

impl PackedTris {
    /// The triangles `indices` makes of `positions`, a mesh build's before
    /// anything has nudged them off the file's units. One naming a corner
    /// past the stream is left out.
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Self {
        let corner = |i: u32| {
            let p = positions.get(i as usize)?;
            debug_assert!(p.iter().all(|&v| f32::from(v as i16) == v), "{p:?}");
            Some(p.map(|v| v as i16))
        };
        let tris = indices.as_chunks::<3>().0.iter();
        Self(
            tris.filter_map(|t| Some([corner(t[0])?, corner(t[1])?, corner(t[2])?]))
                .collect(),
        )
    }

    /// The triangles, as the build had them.
    pub fn iter(&self) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        self.0.iter().map(|t| t.map(|p| p.map(f32::from)))
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The bytes they take.
    pub fn bytes(&self) -> usize {
        self.0.len() * std::mem::size_of::<[[i16; 3]; 3]>()
    }
}

thread_local! {
    /// The [`warming`] under way on this thread, as [`Entry::build`] marks
    /// its products: `0` for none.
    static WARMING: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The warmings started so far.
static WARMINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Run `f` with every [`MeshMemo`] product it makes on this thread kept for
/// a build to come: [`MeshMemo::begin_build`] does nothing inside, and what
/// `f` puts stays until a build uses it (then it ages as that build's own)
/// or the budget needs the room, the oldest warming's going first.
pub fn warming<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(u64);
    impl Drop for Reset {
        fn drop(&mut self) {
            WARMING.set(self.0);
        }
    }
    let n = WARMINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _reset = Reset(WARMING.replace(WARM + n));
    f()
}

/// [`Entry::build`] of a product made by [`warming`] and not used yet: this
/// plus the warming's number, past any count of builds.
const WARM: u64 = 1 << 63;

struct Entry<V> {
    value: Arc<V>,
    /// The build that last used it, or the warming that made it ([`WARM`]).
    build: u64,
    bytes: usize,
}

struct Inner<V> {
    map: HashMap<ContentKey, Entry<V>>,
    build: u64,
    bytes: usize,
}

/// How many builds the products of a scene's static draws are kept for: an
/// author who edits one map and goes back to the one before finds its
/// products still made.
pub const KEEP_BUILDS: u64 = 8;

/// Products keyed by [`ContentKey`], kept for the build that made or used
/// them and the one after ([`Self::keeping`] for longer). Past `budget`
/// bytes the entries of the oldest build go first, then nothing new is kept
/// until the next build.
pub struct MeshMemo<V> {
    inner: Mutex<Option<Inner<V>>>,
    budget: usize,
    keep: u64,
}

impl<V> MeshMemo<V> {
    /// An empty memo holding at most about `budget` bytes.
    pub const fn new(budget: usize) -> Self {
        Self {
            inner: Mutex::new(None),
            budget,
            keep: 2,
        }
    }

    /// The memo with its products kept for `builds` builds, the one that
    /// used them last among them.
    pub const fn keeping(mut self, builds: u64) -> Self {
        self.keep = builds;
        self
    }

    /// How many builds have started.
    pub fn builds(&self) -> u64 {
        self.with(|m| m.build)
    }

    fn with<R>(&self, f: impl FnOnce(&mut Inner<V>) -> R) -> R {
        let mut g = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let inner = g.get_or_insert_with(|| Inner {
            map: HashMap::new(),
            build: 0,
            bytes: 0,
        });
        f(inner)
    }

    /// Start a build: what none of the last builds used goes.
    pub fn begin_build(&self) {
        if WARMING.get() != 0 {
            return;
        }
        self.with(|m| {
            m.build += 1;
            let keep = m.build.saturating_sub(self.keep - 1);
            m.map.retain(|_, e| e.build >= keep);
            m.bytes = m.map.values().map(|e| e.bytes).sum();
        });
    }

    /// The product for `key`, if kept (marked as used by this build, or
    /// inside [`warming`] as wanted by a build to come).
    pub fn get(&self, key: &ContentKey) -> Option<Arc<V>> {
        self.with(|m| {
            let build = m.build;
            m.map.get_mut(key).map(|e| {
                match WARMING.get() {
                    0 => e.build = build,
                    // The next build would drop it before it asks.
                    warm if e.build < build => e.build = warm,
                    _ => {}
                }
                e.value.clone()
            })
        })
    }

    /// Keep `value` (about `bytes` bytes) for `key`.
    pub fn put(&self, key: ContentKey, value: Arc<V>, bytes: usize) {
        let warm = WARMING.get();
        self.with(|m| {
            // What waits unused makes the room, the oldest warming's first,
            // and never a build's own.
            while warm != 0 && m.bytes + bytes > self.budget {
                let oldest = m.map.values().map(|e| e.build);
                let Some(oldest) = oldest.filter(|b| (WARM..warm).contains(b)).min() else {
                    return;
                };
                m.map.retain(|_, e| e.build != oldest);
                m.bytes = m.map.values().map(|e| e.bytes).sum();
            }
            // Then the older builds', the oldest first; what waits for a
            // build to come goes last.
            while m.bytes + bytes > self.budget {
                let build = m.build;
                let ages = m.map.values().map(|e| e.build);
                let Some(oldest) = ages.filter(|&b| b != build).min() else {
                    return;
                };
                m.map.retain(|_, e| e.build != oldest);
                m.bytes = m.map.values().map(|e| e.bytes).sum();
            }
            let build = if warm != 0 { warm } else { m.build };
            if let Some(old) = m.map.insert(
                key,
                Entry {
                    value,
                    build,
                    bytes,
                },
            ) {
                m.bytes -= old.bytes;
            }
            m.bytes += bytes;
        });
    }

    /// The product for `key`: kept, or made by `make` (and kept).
    pub fn get_or(&self, key: ContentKey, make: impl FnOnce() -> (V, usize)) -> Arc<V> {
        if let Some(v) = self.get(&key) {
            return v;
        }
        let (v, bytes) = make();
        let v = Arc::new(v);
        self.put(key, v.clone(), bytes);
        v
    }

    /// How many products are kept.
    pub fn len(&self) -> usize {
        self.with(|m| m.map.len())
    }

    /// Whether nothing is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_tell_contents_apart() {
        let a = ContentKey::of_bytes(b"0123456789abcdef");
        assert_eq!(a, ContentKey::of_bytes(b"0123456789abcdef"));
        assert_ne!(a, ContentKey::of_bytes(b"0123456789abcdeg"));
        assert_ne!(a, ContentKey::of_bytes(b"0123456789abcde"));
        assert_ne!(
            ContentKey::of(&[b"ab", b"c"]),
            ContentKey::of(&[b"a", b"bc"])
        );
    }

    #[test]
    fn a_memo_keeps_two_builds_within_its_budget() {
        let m: MeshMemo<u32> = MeshMemo::new(100);
        let k = |n: u8| ContentKey::of_bytes(&[n]);
        m.begin_build();
        m.put(k(1), Arc::new(1), 10);
        m.begin_build();
        assert_eq!(m.get(&k(1)).as_deref(), Some(&1));
        m.put(k(2), Arc::new(2), 10);
        m.begin_build();
        m.begin_build();
        // Build 3 used neither; build 4 keeps what build 3 used.
        assert!(m.get(&k(1)).is_none());
        assert!(m.get(&k(2)).is_none());
        // Over budget: the older build's products go, then nothing is kept.
        m.put(k(3), Arc::new(3), 60);
        m.begin_build();
        m.put(k(4), Arc::new(4), 60);
        assert!(m.get(&k(3)).is_none());
        assert_eq!(m.get(&k(4)).as_deref(), Some(&4));
        m.put(k(5), Arc::new(5), 60);
        assert!(m.get(&k(5)).is_none());
        let made = m.get_or(k(6), || (6, 1));
        assert_eq!(*made, 6);
    }

    #[test]
    fn a_keeping_memo_holds_more_builds_and_drops_the_oldest_for_room() {
        let m: MeshMemo<u32> = MeshMemo::new(100).keeping(4);
        let k = |n: u8| ContentKey::of_bytes(&[n]);
        for n in 1..=4 {
            m.begin_build();
            m.put(k(n), Arc::new(u32::from(n)), 30);
        }
        // The fourth did not fit: the first build's went, not all of them.
        assert!(m.get(&k(1)).is_none());
        m.begin_build();
        assert_eq!(m.get(&k(2)).as_deref(), Some(&2));
        for _ in 0..3 {
            m.begin_build();
        }
        assert!(m.get(&k(2)).is_some());
        assert!(m.get(&k(3)).is_none());
        assert_eq!(m.builds(), 8);
    }

    #[test]
    fn a_warmed_product_waits_for_its_build_and_then_ages() {
        let m: MeshMemo<u32> = MeshMemo::new(100);
        let k = |n: u8| ContentKey::of_bytes(&[n]);
        m.begin_build();
        m.put(k(1), Arc::new(1), 10);
        warming(|| {
            m.begin_build();
            m.begin_build();
            m.put(k(2), Arc::new(2), 10);
            assert_eq!(m.get(&k(2)).as_deref(), Some(&2));
        });
        // The scene's own product was not aged by the warming's builds.
        m.begin_build();
        assert!(m.get(&k(1)).is_some());
        for _ in 0..4 {
            m.begin_build();
        }
        assert!(m.get(&k(1)).is_none());
        // The warmed one waited; used, it ages like any other.
        assert!(m.get(&k(2)).is_some());
        m.begin_build();
        m.begin_build();
        assert!(m.get(&k(2)).is_none());
        // Warming past the budget costs the waiting products, not a build's.
        m.put(k(3), Arc::new(3), 60);
        warming(|| m.put(k(4), Arc::new(4), 30));
        warming(|| m.put(k(5), Arc::new(5), 30));
        assert!(m.get(&k(3)).is_some());
        assert!(m.get(&k(4)).is_none());
        assert!(m.get(&k(5)).is_some());
    }
}
