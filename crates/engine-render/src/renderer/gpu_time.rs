//! GPU time per render pass, for a benchmark run.
//!
//! `LEGAIA_DIAG_GPU_TIME=1` beside `LEGAIA_PROFILE=1` asks the device for
//! timestamp queries and has every pass of a frame stamp its begin and end.
//! Each frame is read back before the next one starts, so the frame rate of
//! such a run says nothing; the passes' own times do. The closing line is one
//! JSON object, milliseconds a frame by pass label:
//!
//! ```text
//! [gpu] {"frames":300,"total_ms":1.93,"passes":{"legaia frame pass":1.21,...}}
//! ```
//!
//! Off (the default) no query exists and [`pass`] is one load of a static.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::report;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use native::{end_frame, features, init, pass};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::{Mutex, OnceLock};

    /// Stamps a frame can hold: two a pass.
    const STAMPS: u32 = 128;

    struct Times {
        set: wgpu::QuerySet,
        resolve: wgpu::Buffer,
        read: wgpu::Buffer,
        period_ns: f64,
        state: Mutex<State>,
    }

    #[derive(Default)]
    struct State {
        /// This frame's passes, in stamp order.
        passes: Vec<&'static str>,
        /// Frames closed since the run began.
        seen: u64,
        /// `(label, milliseconds)` over the measured frames, first-seen order.
        sums: Vec<(&'static str, f64)>,
        frames: u64,
    }

    static TIMES: OnceLock<Option<Times>> = OnceLock::new();

    fn wanted() -> bool {
        crate::profile::enabled() && std::env::var_os("LEGAIA_DIAG_GPU_TIME").is_some()
    }

    /// The timestamp feature, on a run that asked for it and an adapter that has it.
    pub(in crate::renderer) fn features(adapter: &wgpu::Adapter) -> wgpu::Features {
        if wanted() {
            adapter.features() & wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        }
    }

    /// Make the queries on the first renderer's device.
    pub(in crate::renderer) fn init(device: &wgpu::Device, queue: &wgpu::Queue) {
        TIMES.get_or_init(|| {
            if !wanted() || !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
                return None;
            }
            let buffer = |label, usage| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: u64::from(STAMPS) * 8,
                    usage,
                    mapped_at_creation: false,
                })
            };
            Some(Times {
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("pass times"),
                    ty: wgpu::QueryType::Timestamp,
                    count: STAMPS,
                }),
                resolve: buffer(
                    "pass times resolve",
                    wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                ),
                read: buffer(
                    "pass times read",
                    wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                ),
                period_ns: f64::from(queue.get_timestamp_period()),
                state: Mutex::default(),
            })
        });
    }

    fn times() -> Option<&'static Times> {
        TIMES.get()?.as_ref()
    }

    /// The stamps of the pass about to begin, or none.
    pub(in crate::renderer) fn pass(
        label: &'static str,
    ) -> Option<wgpu::RenderPassTimestampWrites<'static>> {
        let t = times()?;
        let mut st = t.state.lock().ok()?;
        let at = st.passes.len() as u32 * 2;
        if at + 2 > STAMPS {
            return None;
        }
        st.passes.push(label);
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &t.set,
            beginning_of_pass_write_index: Some(at),
            end_of_pass_write_index: Some(at + 1),
        })
    }

    /// Read the frame's stamps back, once everything it drew is submitted.
    pub(in crate::renderer) fn end_frame(device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(t) = times() else { return };
        let Ok(mut st) = t.state.lock() else { return };
        let passes = std::mem::take(&mut st.passes);
        st.seen += 1;
        if passes.is_empty() {
            return;
        }
        let n = passes.len() as u32 * 2;
        let mut enc = device.create_command_encoder(&Default::default());
        enc.resolve_query_set(&t.set, 0..n, &t.resolve, 0);
        enc.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, u64::from(n) * 8);
        queue.submit(std::iter::once(enc.finish()));
        let slice = t.read.slice(..u64::from(n) * 8);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            return;
        }
        {
            let Ok(bytes) = slice.get_mapped_range() else {
                return;
            };
            let stamps: &[u64] = bytemuck::cast_slice(&bytes);
            if st.seen > crate::profile::skip_frames() {
                st.frames += 1;
                for (label, s) in passes.iter().zip(stamps.as_chunks::<2>().0) {
                    let ms = s[1].saturating_sub(s[0]) as f64 * t.period_ns / 1e6;
                    match st.sums.iter_mut().find(|(l, _)| l == label) {
                        Some((_, sum)) => *sum += ms,
                        None => st.sums.push((label, ms)),
                    }
                }
            }
        }
        t.read.unmap();
    }

    /// The run's `[gpu]` line, on a run that measured.
    pub(crate) fn report() -> Option<String> {
        let st = times()?.state.lock().ok()?;
        Some(line(st.frames, &st.sums))
    }

    pub(super) fn line(frames: u64, sums: &[(&'static str, f64)]) -> String {
        let n = frames.max(1) as f64;
        let passes: Vec<String> = sums
            .iter()
            .map(|(l, ms)| format!("\"{l}\":{:.4}", ms / n))
            .collect();
        format!(
            "{{\"frames\":{frames},\"total_ms\":{:.4},\"passes\":{{{}}}}}",
            sums.iter().map(|(_, ms)| ms).sum::<f64>() / n,
            passes.join(",")
        )
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    pub(in crate::renderer) fn features(_: &wgpu::Adapter) -> wgpu::Features {
        wgpu::Features::empty()
    }
    pub(in crate::renderer) fn init(_: &wgpu::Device, _: &wgpu::Queue) {}
    pub(in crate::renderer) fn pass(
        _: &'static str,
    ) -> Option<wgpu::RenderPassTimestampWrites<'static>> {
        None
    }
    pub(in crate::renderer) fn end_frame(_: &wgpu::Device, _: &wgpu::Queue) {}
    pub(crate) fn report() -> Option<String> {
        None
    }
}
#[cfg(target_arch = "wasm32")]
pub(crate) use web::report;
#[cfg(target_arch = "wasm32")]
pub(super) use web::{end_frame, features, init, pass};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    #[test]
    fn the_line_is_a_mean_per_frame() {
        assert_eq!(
            super::native::line(2, &[("a", 3.0), ("b", 1.0)]),
            r#"{"frames":2,"total_ms":2.0000,"passes":{"a":1.5000,"b":0.5000}}"#
        );
    }
}
