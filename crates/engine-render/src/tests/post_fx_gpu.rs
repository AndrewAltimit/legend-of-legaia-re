//! Headless GPU run of the spatial post-processing chain
//! (`renderer::post_fx::PostFxPass`): the real WGSL, pipelines, lookup
//! textures and targets, on whatever adapter is present. Skips (passes
//! vacuously) with no adapter; `post_fx_parity` and the naga validation
//! cover the shader text without one.
//!
//! What it pins: with every knob off the renderer stages no chain at all
//! (the frame is the one drawn without the feature); each anti-aliaser
//! leaves a flat frame bit-identical and changes only pixels at an edge;
//! sharpening leaves a flat frame bit-identical; the grade moves colours.

use super::screen_overlay_gpu::headless_device;
use crate::renderer::post_fx::{ColorGrade, PostFx, PostFxPass, SpatialAa};

const W: u32 = 48;
const H: u32 = 32;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A frame with a diagonal and a box edge over a flat colour.
fn edged_frame() -> Vec<u8> {
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let c: [u8; 4] = if y * 3 > x * 2 + 4 && x < 30 {
                [230, 200, 80, 255]
            } else if (34..44).contains(&x) && (6..20).contains(&y) {
                [20, 30, 40, 255]
            } else {
                [70, 110, 150, 255]
            };
            px.extend_from_slice(&c);
        }
    }
    px
}

fn flat_frame() -> Vec<u8> {
    [90u8, 120, 60, 255].repeat((W * H) as usize)
}

/// Run the chain under `fx` over `input`, returning the presented RGBA8.
fn run(device: &wgpu::Device, queue: &wgpu::Queue, fx: PostFx, input: &[u8]) -> Vec<u8> {
    let mut pass = PostFxPass::new(device, queue, FORMAT);
    let _ = pass.prepare(device, queue, W, H, fx);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: pass.input_texture().expect("staged"),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        input,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(W * 4),
            rows_per_image: Some(H),
        },
        wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
    );
    let out = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("post fx test output"),
        size: wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    pass.encode(&mut enc, &view);
    let padded = (W * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("post fx readback"),
        size: u64::from(padded * H),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &out,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(H),
            },
        },
        wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(std::iter::once(enc.finish()));
    let (tx, rx) = std::sync::mpsc::channel();
    buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let data = buf.slice(..).get_mapped_range().expect("mapped readback");
    let mut frame = Vec::with_capacity((W * H * 4) as usize);
    for row in 0..H as usize {
        let start = row * padded as usize;
        frame.extend_from_slice(&data[start..start + (W * 4) as usize]);
    }
    drop(data);
    buf.unmap();
    frame
}

/// Pixels whose RGB differs by more than `tol` codes.
fn changed(a: &[u8], b: &[u8], tol: u8) -> Vec<usize> {
    a.chunks(4)
        .zip(b.chunks(4))
        .enumerate()
        .filter(|(_, (p, q))| {
            p[..3]
                .iter()
                .zip(&q[..3])
                .any(|(x, y)| x.abs_diff(*y) > tol)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Whether pixel `i` of the edged frame has a differing 8-neighbour.
fn near_edge(frame: &[u8], i: usize) -> bool {
    let (x, y) = ((i as u32 % W) as i32, (i as u32 / W) as i32);
    let at = |x: i32, y: i32| {
        let (x, y) = (x.clamp(0, W as i32 - 1), y.clamp(0, H as i32 - 1));
        let j = ((y as u32 * W + x as u32) * 4) as usize;
        &frame[j..j + 3]
    };
    let c = at(x, y);
    (-2..=2).any(|dy| (-2..=2).any(|dx| at(x + dx, y + dy) != c))
}

#[test]
fn an_off_chain_stages_nothing() {
    // The renderer's gate (`post_fx_scene_target`): every knob at its
    // default runs no pass and allocates no target, so the frame is drawn
    // straight onto the presented view exactly as without the feature.
    assert!(!PostFx::default().active());
    for fx in [
        PostFx {
            aa: SpatialAa::Fxaa,
            ..PostFx::default()
        },
        PostFx {
            sharpen: 1,
            ..PostFx::default()
        },
        PostFx {
            grade: ColorGrade::Warm,
            ..PostFx::default()
        },
    ] {
        assert!(fx.active(), "{fx:?}");
    }
}

#[test]
fn the_anti_aliasers_touch_only_edges_on_gpu() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let flat = flat_frame();
    let edged = edged_frame();
    for aa in [SpatialAa::Fxaa, SpatialAa::Smaa] {
        let fx = PostFx {
            aa,
            ..PostFx::default()
        };
        let out = run(&device, &queue, fx, &flat);
        assert_eq!(out, flat, "{aa:?} moved a flat frame");
        let out = run(&device, &queue, fx, &edged);
        let moved = changed(&out, &edged, 2);
        assert!(moved.len() > 10, "{aa:?} moved {} pixels", moved.len());
        let off_edge: Vec<_> = moved.iter().filter(|&&i| !near_edge(&edged, i)).collect();
        assert!(
            off_edge.is_empty(),
            "{aa:?} moved interior pixels {off_edge:?}"
        );
    }
}

#[test]
fn sharpening_and_grading_on_gpu() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let flat = flat_frame();
    let edged = edged_frame();
    let sharp = PostFx {
        sharpen: 100,
        ..PostFx::default()
    };
    assert_eq!(
        run(&device, &queue, sharp, &flat),
        flat,
        "RCAS on a flat frame"
    );
    assert!(!changed(&run(&device, &queue, sharp, &edged), &edged, 1).is_empty());
    for grade in ColorGrade::ALL.into_iter().skip(1) {
        let fx = PostFx {
            grade,
            ..PostFx::default()
        };
        let out = run(&device, &queue, fx, &flat);
        assert!(
            !changed(&out, &flat, 1).is_empty(),
            "{grade:?} left the frame"
        );
        // The whole chain at once composes without error.
        let all = PostFx {
            aa: SpatialAa::Smaa,
            sharpen: 60,
            grade,
        };
        let _ = run(&device, &queue, all, &edged);
    }
}
