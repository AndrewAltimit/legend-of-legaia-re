//! Recycled vertex and index buffers for the meshes a frame builds and drops.
//!
//! A posed body, a live prop and a morph are rebuilt into a fresh mesh per
//! frame, the same size as last frame's. Creating two GPU buffers for each is the
//! expensive half of that (allocator, memory, the submit's tracking of them), so
//! a buffer dropped within [`TRANSIENT_FRAMES`] of its birth comes back here and
//! the next mesh of its exact size takes it and writes over it. A long-lived
//! mesh (a scene's statics, a memoised pose) frees its buffers as ever.
//!
//! A buffer returned in frame `F` is taken no earlier than frame `F + 1`: a
//! `write_buffer` runs ahead of the next submit, so a mesh dropped mid-frame must
//! not have its bytes replaced under commands already recorded against it.
//!
//! A small buffer also keeps a copy of the bytes it holds. An effect sheet or a
//! sprite quad is rebuilt every frame with the bytes it had the frame before,
//! so the upload takes the free buffer that already holds them and writes
//! nothing: each `write_buffer` is a staging allocation in the driver. A mesh
//! whose buffer is rewritten in place ([`PooledBuffer::forget_contents`]) loses
//! its copy, so it can only be taken by size.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

/// A buffer dropped this many frames after its birth, or fewer, is recycled.
const TRANSIENT_FRAMES: u64 = 2;
/// A free buffer unclaimed this many frames is released to the driver.
const IDLE_FRAMES: u64 = 120;
/// Free bytes held at most: past this a returned buffer is simply dropped.
const MAX_FREE_BYTES: u64 = 256 << 20;
/// A buffer this size or smaller keeps a copy of its bytes for a content match.
const SHADOW_MAX_BYTES: usize = 4096;

/// What a mesh buffer is bound as.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MeshBufferKind {
    Vertex,
    Index,
}

impl MeshBufferKind {
    fn usage(self) -> wgpu::BufferUsages {
        match self {
            Self::Vertex => wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            Self::Index => wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        }
    }
}

type Key = (u64, MeshBufferKind);

/// Where [`BufferPool::upload`] defers a small write: the frame's staged
/// bytes and its `(target, offset into the staged bytes, size)` copies.
pub(crate) type Stage<'a> = (&'a mut Vec<u8>, &'a mut Vec<(wgpu::Buffer, u64, u64)>);

/// A free buffer: the buffer, the frame it came back, and the bytes it holds
/// when it is small enough to keep them (empty otherwise, or when unknown).
struct Free {
    buf: wgpu::Buffer,
    back: u64,
    shadow: Vec<u8>,
}

#[derive(Default)]
struct Inner {
    frame: u64,
    /// The free buffers, by exact size.
    free: HashMap<Key, Vec<Free>>,
    /// Returned this frame: not takeable until the frame's submit is past.
    returned: Vec<(Key, wgpu::Buffer, Vec<u8>)>,
    free_bytes: u64,
}

/// The pool a [`Renderer`](crate::Renderer) uploads through.
pub(crate) struct BufferPool {
    inner: Arc<Mutex<Inner>>,
}

impl BufferPool {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    /// Open a frame: last frame's returns become takeable, long-idle sizes go.
    pub(crate) fn next_frame(&self) {
        let Ok(mut g) = self.inner.lock() else { return };
        let inner = &mut *g;
        inner.frame += 1;
        let frame = inner.frame;
        for (key, buf, shadow) in inner.returned.drain(..) {
            inner.free.entry(key).or_default().push(Free {
                buf,
                back: frame,
                shadow,
            });
        }
        let mut released = 0;
        inner.free.retain(|key, list| {
            list.retain(|f| {
                let keep = frame - f.back <= IDLE_FRAMES;
                if !keep {
                    released += key.0;
                }
                keep
            });
            !list.is_empty()
        });
        inner.free_bytes -= released;
    }

    /// A buffer holding `contents`: a free one that already holds them, else a
    /// free one of the exact size written over, else a new one.
    ///
    /// A small write over a free buffer goes into `stage` when there is one:
    /// its bytes onto the frame's staged bytes and a copy into the buffer
    /// onto its copies, which the frame's first encoder lands ahead of every
    /// draw (`Renderer::record_mesh_rewrites`). One queue write then carries
    /// a frame's small meshes, where a queue write each had the driver
    /// allocate a staging buffer per mesh. The buffer holds the same bytes
    /// when the frame draws either way.
    pub(crate) fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &'static str,
        kind: MeshBufferKind,
        contents: &[u8],
        stage: Option<Stage<'_>>,
    ) -> PooledBuffer {
        use wgpu::util::DeviceExt as _;
        let size = contents.len() as u64;
        let key = (size, kind);
        let small = contents.len() <= SHADOW_MAX_BYTES;
        let (reused, born) = {
            let mut g = self.inner.lock().expect("buffer pool lock");
            let born = g.frame;
            let reused = g.free.get_mut(&key).and_then(|list| {
                // The newest free buffer already holding `contents`, else the
                // newest of the size.
                let at = small
                    .then(|| list.iter().rposition(|f| f.shadow == contents))
                    .flatten();
                match at {
                    Some(i) => Some((list.remove(i), true)),
                    None => list.pop().map(|f| (f, false)),
                }
            });
            if reused.is_some() {
                g.free_bytes -= size;
            }
            (reused, born)
        };
        let (buf, shadow) = match reused {
            Some((f, true)) => (f.buf, f.shadow),
            Some((f, false)) => {
                match stage {
                    Some((staged, copies))
                        if small && size.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT) =>
                    {
                        let at = staged.len() as u64;
                        staged.extend_from_slice(contents);
                        copies.push((f.buf.clone(), at, size));
                    }
                    _ => queue.write_buffer(&f.buf, 0, contents),
                }
                let mut shadow = f.shadow;
                shadow.clear();
                if small {
                    shadow.extend_from_slice(contents);
                }
                (f.buf, shadow)
            }
            None => (
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage: kind.usage(),
                }),
                if small { contents.to_vec() } else { Vec::new() },
            ),
        };
        PooledBuffer {
            buf: Some(buf),
            key,
            born,
            home: Arc::downgrade(&self.inner),
            shadow: Mutex::new(shadow),
        }
    }
}

/// A mesh's buffer, which goes home on drop if it lived only a frame or two.
pub struct PooledBuffer {
    buf: Option<wgpu::Buffer>,
    key: Key,
    born: u64,
    home: Weak<Mutex<Inner>>,
    /// The bytes the buffer holds, for a small one; empty once unknown.
    shadow: Mutex<Vec<u8>>,
}

impl PooledBuffer {
    /// The buffer's bytes are about to change behind the pool's back (an
    /// in-place re-placement's copy): it no longer matches its copy of them.
    pub(crate) fn forget_contents(&self) {
        if let Ok(mut shadow) = self.shadow.lock() {
            shadow.clear();
        }
    }
}

impl std::ops::Deref for PooledBuffer {
    type Target = wgpu::Buffer;
    fn deref(&self) -> &wgpu::Buffer {
        self.buf.as_ref().expect("held until drop")
    }
}

impl Drop for PooledBuffer {
    fn drop(&mut self) {
        let (Some(buf), Some(home)) = (self.buf.take(), self.home.upgrade()) else {
            return;
        };
        let Ok(mut g) = home.lock() else { return };
        if g.frame.saturating_sub(self.born) <= TRANSIENT_FRAMES
            && g.free_bytes + self.key.0 <= MAX_FREE_BYTES
        {
            g.free_bytes += self.key.0;
            let shadow = self
                .shadow
                .get_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            g.returned.push((self.key, buf, shadow));
        }
    }
}
