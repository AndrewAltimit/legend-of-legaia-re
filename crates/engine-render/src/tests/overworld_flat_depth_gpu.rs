//! Headless GPU check of the VRAM-mesh shader's overworld flat depth: a
//! continent cell carrying its four corners draws at its ordering-table
//! bucket's depth, one value across the whole cell - retail's
//! `(max corner SZ >> 5) + 14` (`FUN_801F89B8`), mapped back through the
//! draw's own matrix (`legaia_engine_field::overworld_draw_order`, which
//! computes the same number on the CPU for the fog sheets). Skips (passes
//! vacuously) with no GPU adapter.

use super::screen_overlay_gpu::headless_device;
use crate::renderer::{GuardLevel, VRAM_VERTEX_STRIDE};
use crate::shaders::{VRAM_MESH_SHADER_SRC, compose_psx_shader};
use wgpu::util::DeviceExt;

const SIDE: u32 = 16;

thread_local! {
    /// The GPU-driver guard level the cells' module is built at.
    static GUARD_LEVEL: std::cell::Cell<GuardLevel> = const { std::cell::Cell::new(GuardLevel::Off) };
}
const NEAR: f32 = 1.0;
const FAR: f32 = 10_000.0;

/// A perspective looking down `+z` with the retail projection's depth row:
/// `z = a * w + b`, `w = z_eye`.
fn mvp() -> [f32; 16] {
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let k = 3.0;
    [
        k, 0.0, 0.0, 0.0, //
        0.0, k, 0.0, 0.0, //
        0.0, 0.0, a, 1.0, //
        0.0, 0.0, b, 0.0,
    ]
}

/// Draw one sloped cell and read the depth attachment back; `sz_scale` is
/// the frame's `clip.w`-to-`SZ` factor (`MeshUniforms.flags.w`), `refs`
/// whether the vertices carry the cell's corners.
fn draw_cell(device: &wgpu::Device, queue: &wgpu::Queue, sz_scale: f32, refs: bool) -> Vec<f32> {
    render_cell(device, queue, sz_scale, refs, 0x7FFF, FarBucket::None).0
}

/// [`draw_cell`] over a VRAM filled with the 15bpp `texel`, returning the
/// depth attachment and the colour target (`RGBA8`, row-major).
/// Which far-bucket marker [`render_cell`]'s refs carry
/// (`legaia_engine_scene::field_ground::flat_refs`).
#[derive(Clone, Copy, PartialEq)]
enum FarBucket {
    None,
    /// The sloped cell's marker: the x pair swapped.
    Sloped,
    /// The flat cell's marker: the z pair swapped.
    Flat,
    /// No marker: the vertices carry the primitive's corners instead
    /// (`prim_mean_depth`, a battle shell quad).
    MeanPrim,
}

fn render_cell(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    sz_scale: f32,
    refs: bool,
    texel: u16,
    far: FarBucket,
) -> (Vec<f32>, Vec<[u8; 4]>) {
    render_cell_flags(device, queue, sz_scale, 0.0, refs, texel, far)
}

/// [`render_cell`] with `flags.z` set: the world map's order word above the
/// occlusion bit.
fn render_cell_flags(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    sz_scale: f32,
    flags_z: f32,
    refs: bool,
    texel: u16,
    far_bucket: FarBucket,
) -> (Vec<f32>, Vec<[u8; 4]>) {
    // The cell: x in -100..100, z in 400..600, rising from y -80 at the near
    // edge to +80 at the far one, so it faces the eye.
    let (x0, z0, x1, z1) = (-100.0f32, 400.0f32, 100.0f32, 600.0f32);
    let ys = [-80.0f32, -80.0, 80.0, 80.0];
    let pos = [
        [x0, ys[0], z0],
        [x1, ys[1], z0],
        [x0, ys[2], z1],
        [x1, ys[3], z1],
    ];
    let flat = if far_bucket == FarBucket::Sloped {
        // `legaia_engine_scene::field_ground::flat_refs`'s marker: the x pair
        // swapped.
        [x1, z0, x0, z1, ys[0], ys[1], ys[2], ys[3]]
    } else if far_bucket == FarBucket::Flat {
        [x0, z1, x1, z0, ys[0], ys[1], ys[2], ys[3]]
    } else if refs {
        [x0, z0, x1, z1, ys[0], ys[1], ys[2], ys[3]]
    } else {
        [0.0; 8]
    };
    let mut bytes = Vec::new();
    for p in pos {
        bytes.extend_from_slice(bytemuck::cast_slice(&p));
        bytes.extend_from_slice(&[0, 0, 0, 0]); // uv
        bytes.extend_from_slice(&0u16.to_le_bytes()); // cba
        bytes.extend_from_slice(&0x100u16.to_le_bytes()); // tsb: 15bpp
        bytes.extend_from_slice(bytemuck::cast_slice(&[0.0f32; 3])); // normal
        bytes.extend_from_slice(&[0x80, 0x80, 0x80, 0]); // prim colour
        bytes.extend_from_slice(bytemuck::cast_slice(&flat));
        if far_bucket == FarBucket::MeanPrim {
            let c = [
                pos[0][0], pos[0][1], pos[0][2], 4.0, pos[1][0], pos[1][1], pos[1][2], pos[2][0],
                pos[2][1], pos[2][2], pos[3][0], pos[3][1], pos[3][2],
            ];
            bytes.extend_from_slice(bytemuck::cast_slice(&c));
        } else {
            // No primitive-corner record: the near reject never fires.
            bytes.extend_from_slice(&[0u8; crate::renderer::PRIM_REF_BYTES as usize]);
        }
    }
    assert_eq!(bytes.len(), 4 * VRAM_VERTEX_STRIDE as usize);
    let indices: [u32; 6] = [0, 1, 2, 1, 3, 2];

    // MeshUniforms: mvp, then twelve vec4s - depth_cue, psx_params,
    // tex_window, grade, flags, ...; `flags.w` is the curvature scale.
    let mut uniforms = [0f32; 64];
    uniforms[..16].copy_from_slice(&mvp());
    uniforms[16 + 4 * 4 + 3] = sz_scale;
    uniforms[16 + 4 * 4 + 2] = flags_z;

    // The module as the GPU-driver guard's level builds it (`gpu_guard`).
    let level = GUARD_LEVEL.with(std::cell::Cell::get);
    let shader = crate::renderer::pipes::create_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some("flat depth test shader"),
            source: wgpu::ShaderSource::Wgsl(
                crate::renderer::guarded_source(compose_psx_shader(VRAM_MESH_SHADER_SRC), level)
                    .into(),
            ),
        },
        level >= GuardLevel::Unchecked,
    );
    let ubgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let vbgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Uint,
            },
            count: None,
        }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&ubgl), Some(&vbgl)],
        immediate_size: 0,
    });
    let attrs = [
        (0, 0, wgpu::VertexFormat::Float32x3),
        (12, 1, wgpu::VertexFormat::Uint8x4),
        (16, 2, wgpu::VertexFormat::Uint16x2),
        (20, 3, wgpu::VertexFormat::Float32x3),
        (32, 4, wgpu::VertexFormat::Uint8x4),
        (36, 5, wgpu::VertexFormat::Float32x4),
        (52, 6, wgpu::VertexFormat::Float32x4),
        (68, 7, wgpu::VertexFormat::Float32x4),
        (84, 8, wgpu::VertexFormat::Float32x3),
        (96, 9, wgpu::VertexFormat::Float32x3),
        (108, 10, wgpu::VertexFormat::Float32x3),
    ]
    .map(|(offset, shader_location, format)| wgpu::VertexAttribute {
        offset,
        shader_location,
        format,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: VRAM_VERTEX_STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attrs,
            })],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&uniforms),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    // A white 15bpp VRAM, so every fragment is opaque and writes depth.
    let vram = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 1024,
            height: 512,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R16Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &vram,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &texel.to_le_bytes().repeat(1024 * 512),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(2048),
            rows_per_image: Some(512),
        },
        wgpu::Extent3d {
            width: 1024,
            height: 512,
            depth_or_array_layers: 1,
        },
    );
    let ubg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &ubgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: ubuf.as_entire_binding(),
        }],
    });
    let vview = vram.create_view(&wgpu::TextureViewDescriptor::default());
    let vbg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &vbgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&vview),
        }],
    });
    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    let extent = wgpu::Extent3d {
        width: SIDE,
        height: SIDE,
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let cview = color.create_view(&wgpu::TextureViewDescriptor::default());
    let dview = depth.create_view(&wgpu::TextureViewDescriptor::default());
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &cview,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &dview,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        rp.set_pipeline(&pipeline);
        rp.set_bind_group(0, &ubg, &[]);
        rp.set_bind_group(1, &vbg, &[]);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        rp.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..6, 0, 0..1);
    }
    let row = 256u32; // SIDE * 4 bytes, padded to the copy alignment
    let rb = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &depth,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::DepthOnly,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &rb,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIDE),
            },
        },
        extent,
    );
    let crb = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &color,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &crb,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIDE),
            },
        },
        extent,
    );
    queue.submit(std::iter::once(enc.finish()));
    let (tx, rx) = std::sync::mpsc::channel();
    rb.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let (ctx, crx) = std::sync::mpsc::channel();
    crb.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = ctx.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    crx.recv().unwrap().unwrap();
    let data = rb
        .slice(..)
        .get_mapped_range()
        .expect("mapped depth readback");
    let mut out = Vec::new();
    for y in 0..SIDE as usize {
        let r = &data[y * row as usize..y * row as usize + SIDE as usize * 4];
        out.extend(bytemuck::cast_slice::<u8, f32>(r).iter().copied());
    }
    let cdata = crb
        .slice(..)
        .get_mapped_range()
        .expect("mapped colour readback");
    let mut rgba = Vec::new();
    for y in 0..SIDE as usize {
        let r = &cdata[y * row as usize..y * row as usize + SIDE as usize * 4];
        rgba.extend(r.as_chunks::<4>().0.iter().copied());
    }
    (out, rgba)
}

#[test]
fn a_continent_cell_draws_flat_at_its_bucket_depth() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("[skip] no GPU adapter");
        return;
    };
    let covered = |d: &[f32]| d.iter().copied().filter(|&z| z < 1.0).collect::<Vec<_>>();

    // Overworld frame, corners carried: one depth, the bucket's.
    let flat = covered(&draw_cell(&device, &queue, 1.0, true));
    assert!(flat.len() > 20, "the cell covers the target");
    // The farthest corner is 600 deep: SZ 600, bucket (600 >> 5) + 14 = 32,
    // drawn at SZ 32 * 32 + 32.
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let want = a + b / 1056.0;
    for z in &flat {
        assert!(
            (z - want).abs() < 1e-5,
            "flat cell depth {z}, bucket depth {want}"
        );
    }

    // A 1x frame (SZ = 6 w): SZ 3600, bucket 126, drawn at w = 4064 / 6.
    let six = covered(&draw_cell(&device, &queue, 6.0, true));
    let want6 = a + b / (4064.0 / 6.0);
    for z in &six {
        assert!((z - want6).abs() < 1e-5, "1x frame: {z} vs {want6}");
    }

    // Without the corners the cell keeps its per-pixel depth, on the
    // overworld and off it.
    for d in [
        covered(&draw_cell(&device, &queue, 0.0, false)),
        covered(&draw_cell(&device, &queue, 1.0, false)),
    ] {
        let (lo, hi) = d
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &z| (l.min(z), h.max(z)));
        assert!(hi - lo > 1e-5, "per-pixel depth varies across the slope");
        assert!(hi < want, "and sits in front of the bucket depth");
    }
}

/// The field ground's sorted cells (`legaia_engine_scene::field_ground::
/// flat_refs`, object-grid bit `0x8000`): retail `FUN_801F6D48` links such a
/// cell at `(max corner SZ >> 5) + 2`, so off the overworld a cell carrying
/// its corners (unmarked: `x0 < x1`, `z0 < z1`) draws at one depth, two
/// buckets behind its farthest corner, with the field frame's `SZ = 6 w`.
#[test]
fn a_sorted_field_cell_draws_flat_two_buckets_behind_its_far_corner() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("[skip] no GPU adapter");
        return;
    };
    let field = draw_cell(&device, &queue, 0.0, true);
    let covered = field
        .iter()
        .copied()
        .filter(|&z| z < 1.0)
        .collect::<Vec<_>>();
    assert!(covered.len() > 20, "the cell covers the target");
    // The farthest corner is 600 deep: SZ 3600, bucket (3600 >> 5) + 2 =
    // 114, drawn at SZ 114 * 32 = 3648, w = 608.
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let want = a + b / 608.0;
    for z in &covered {
        assert!(
            (z - want).abs() < 1e-5,
            "sorted cell depth {z}, bucket depth {want}"
        );
    }
    // Behind every point of the cell: anything standing on it, or sunk
    // below it, paints over it.
    let plain = draw_cell(&device, &queue, 0.0, false);
    let nearest_far = plain
        .iter()
        .copied()
        .filter(|&z| z < 1.0)
        .fold(f32::MIN, f32::max);
    assert!(want > nearest_far, "{want} behind the cell's own depths");
}

/// The overworld ground's depth cue (`legaia_engine_field::overworld_ground_cue`,
/// retail `FUN_801F89B8`'s `DPCS`): with the corners carried on an overworld
/// frame the cell's packet colour is pushed toward the far colour `0x1000` by
/// `IR0 = max(SZ1 - 0x5000, 0) >> 3`, `SZ1` the depth of corner `(x1, z0)`;
/// the modulated texel brightens by the same ratio. A mid-grey texel keeps
/// the product below saturation.
#[test]
fn a_distant_continent_cell_is_depth_cued_toward_white() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("[skip] no GPU adapter");
        return;
    };
    // BGR555 (12, 12, 12): texel * packet / 128 stays under 255 up to 0xFF.
    let grey = 12 | (12 << 5) | (12 << 10);
    let red = |px: &[[u8; 4]]| {
        px.iter()
            .filter(|p| p[3] != 0 && p[0] != 0)
            .map(|p| p[0])
            .collect::<Vec<_>>()
    };
    // Corner (x1, z0) sits 400 deep: at 64 SZ per clip w, SZ1 = 25600,
    // IR0 = (25600 - 0x5000) >> 3 = 640, packet 128 + 640 / 32 = 148.
    let cued = red(&render_cell(&device, &queue, 64.0, true, grey, FarBucket::None).1);
    let plain = red(&render_cell(&device, &queue, 64.0, false, grey, FarBucket::None).1);
    assert!(
        cued.len() > 20 && plain.len() > 20,
        "the cell covers the target"
    );
    let (c, p) = (f32::from(cued[0]), f32::from(plain[0]));
    assert!(
        cued.iter().all(|&v| v == cued[0]),
        "one colour per cell: {cued:?}"
    );
    let want = 148.0 / 128.0;
    assert!(
        ((c / p) - want).abs() < 0.02,
        "cued {c} / plain {p} = {}, want {want}",
        c / p
    );
    // Nearer than SZ 0x5000 the cue is the identity.
    let near = red(&render_cell(&device, &queue, 32.0, true, grey, FarBucket::None).1);
    assert!(near.iter().all(|&v| v == plain[0]), "near cell unchanged");
}

/// The field ground's far bucket (`legaia_engine_scene::field_ground::
/// flat_refs`, retail `FUN_801F6D48`'s fixed far bucket): a sloped cell whose
/// refs carry the swapped-x marker keeps its per-pixel depth order but is
/// scaled into the thin slice at the far end of the renderer's reversed-Z
/// range - here a plain scale of the same depths, since this harness projects
/// forward-Z. Only off the overworld: on an overworld frame the swapped pair
/// is no key at all and the cell keeps its per-pixel depth.
#[test]
fn a_sloped_far_bucket_field_cell_draws_in_the_far_slice() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("[skip] no GPU adapter");
        return;
    };
    let plain = render_cell(&device, &queue, 0.0, false, 0x7FFF, FarBucket::None).0;
    // A flat far-bucket cell takes the same slice: a decal authored under
    // the floor plane (`conc`'s shadow strips) paints over it, as retail's
    // far bucket lets it.
    for marker in [FarBucket::Sloped, FarBucket::Flat] {
        let far = render_cell(&device, &queue, 0.0, false, 0x7FFF, marker).0;
        let mut n = 0;
        for (p, f) in plain.iter().zip(&far) {
            if *p < 1.0 {
                n += 1;
                assert!((f - p * 0.001).abs() < 1e-6, "far {f} vs plain {p}");
            } else {
                assert_eq!(*f, 1.0, "the marker moves depth, never coverage");
            }
        }
        assert!(n > 20, "the cell covers the target");
    }
    // On the overworld the swapped pair fails both the flat-depth gate and
    // the far-bucket gate: per-pixel depth.
    let ow = render_cell(&device, &queue, 1.0, false, 0x7FFF, FarBucket::Sloped).0;
    assert_eq!(ow, draw_cell(&device, &queue, 1.0, false));
}

/// A battle shell quad under the mean-depth word (`flags.w < 0`) draws at one
/// depth, the mean of its corners' `w` (`500` here), the key retail links it
/// by; the same quad with the word off keeps its per-pixel depth.
#[test]
fn a_shell_quad_sorts_as_its_corners_mean() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let (flat, _) = render_cell(&device, &queue, -1.0, false, 0x7FFF, FarBucket::MeanPrim);
    let drawn: Vec<f32> = flat.iter().copied().filter(|&d| d < 1.0).collect();
    assert!(!drawn.is_empty());
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let want = a + b / 500.0;
    for d in &drawn {
        assert!((d - want).abs() < 1.0e-5, "{d} against {want}");
    }
    let (perpixel, _) = render_cell(&device, &queue, 0.0, false, 0x7FFF, FarBucket::MeanPrim);
    let drawn: Vec<f32> = perpixel.iter().copied().filter(|&d| d < 1.0).collect();
    let spread = drawn.iter().cloned().fold(f32::MIN, f32::max)
        - drawn.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 1.0e-4, "per-pixel spread {spread}");
}

/// The world map keeps `flags.w` for its curve, so its order word rides in
/// `flags.z / 2`: the same links, the ten buckets scaled by the frame's
/// `SZ` per unit.
#[test]
fn a_world_map_prim_order_word_picks_its_link() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let scale = 3.0_f32;
    for (word, want_w) in [(4.0, 600.0), (6.0, 500.0 - 320.0 / scale)] {
        let (flat, _) = render_cell_flags(
            &device,
            &queue,
            scale,
            word,
            false,
            0x7FFF,
            FarBucket::MeanPrim,
        );
        let drawn: Vec<f32> = flat.iter().copied().filter(|&d| d < 1.0).collect();
        assert!(!drawn.is_empty());
        let want = a + b / want_w;
        for d in &drawn {
            assert!((d - want).abs() < 1.0e-5, "word {word}: {d} against {want}");
        }
    }
}

/// `flags.w = -2`, `DRAW_ORDER_FAR_CORNER`: a field prim of a record carrying
/// `0x800` sorts at its farthest corner (`FUN_80045194`'s max of `SZ0..SZ3`),
/// and `-3`, `DRAW_ORDER_NEAR_BUCKETS`, ten buckets nearer than its mean;
/// `-9`, `DRAW_ORDER_FAR_BUCKETS`, twenty battle buckets (`320` `SZ`) deeper,
/// the ghost's table offset, read at the battle camera's slots while the
/// near-reject parameters are off.
#[test]
fn a_field_prim_order_word_picks_its_link() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    for (word, want_w) in [
        (-2.0, 600.0),
        (-3.0, 500.0 - 320.0 / 6.0),
        (-4.0, 600.0 - 320.0 / 6.0),
        (-9.0, 500.0 + 320.0),
    ] {
        let (flat, _) = render_cell(&device, &queue, word, false, 0x7FFF, FarBucket::MeanPrim);
        let drawn: Vec<f32> = flat.iter().copied().filter(|&d| d < 1.0).collect();
        assert!(!drawn.is_empty());
        let want = a + b / want_w;
        for d in &drawn {
            assert!((d - want).abs() < 1.0e-5, "word {word}: {d} against {want}");
        }
    }
}

/// `flags.w = -16`, `DRAW_ORDER_NEAR_CLEAN` on a clean frame: the draw keeps
/// its per-pixel depth, each point tested ten buckets (`320 / 6` units)
/// nearer than it stands - a seated NPC paints over the throne it sits in.
#[test]
fn a_clean_near_word_shifts_every_pixel_ten_buckets_nearer() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let a = FAR / (FAR - NEAR);
    let b = -NEAR * FAR / (FAR - NEAR);
    let (plain, _) = render_cell(&device, &queue, 0.0, false, 0x7FFF, FarBucket::MeanPrim);
    let (near, _) = render_cell(
        &device,
        &queue,
        crate::CLEAN_NEAR_FLAG_W,
        false,
        0x7FFF,
        FarBucket::MeanPrim,
    );
    let mut checked = 0;
    for (&d0, &d1) in plain.iter().zip(&near) {
        if d0 >= 1.0 {
            assert!(d1 >= 1.0, "the shift moves depth, not coverage");
            continue;
        }
        let w = b / (d0 - a);
        let want = a + b / (w - 320.0 / 6.0);
        assert!(d1 < d0, "{d1} not nearer than {d0}");
        assert!(
            (d1 - want).abs() < 2.0e-4,
            "{d1} against {want} (plain {d0})"
        );
        checked += 1;
    }
    assert!(checked > 0);
}

/// Every GPU-driver guard level draws the VRAM-mesh picture of level 0, bit
/// for bit: colour and depth, over the flat, sorted, mean-corner and plain
/// cells (`renderer/gpu_guard.rs`; an Adreno 7xx jumps to level 2 on its
/// first crash on the strength of this).
#[test]
fn every_gpu_guard_level_draws_level_zeros_picture() {
    let Some((device, queue)) = headless_device() else {
        return;
    };
    let draw = |level: GuardLevel| {
        GUARD_LEVEL.with(|l| l.set(level));
        let out: Vec<_> = [
            (1.0, 0.0, true, FarBucket::None),
            (0.5, 0.0, false, FarBucket::None),
            (1.0, 0.0, true, FarBucket::Sloped),
            (1.0, 0.0, true, FarBucket::Flat),
            (1.0, 0.0, true, FarBucket::MeanPrim),
        ]
        .into_iter()
        .map(|(sz, z, refs, far)| render_cell_flags(&device, &queue, sz, z, refs, 0x7FFF, far))
        .collect();
        GUARD_LEVEL.with(|l| l.set(GuardLevel::Off));
        out
    };
    let base = draw(GuardLevel::Off);
    for level in [GuardLevel::Unchecked, GuardLevel::MatrixByUniform] {
        let got = draw(level);
        for (i, ((bd, bc), (gd, gc))) in base.iter().zip(&got).enumerate() {
            assert!(bc.iter().any(|p| *p != [0; 4]), "case {i} drew nothing");
            assert_eq!(bc, gc, "{level:?} case {i}: colour");
            let (bd, gd): (Vec<u32>, Vec<u32>) = (
                bd.iter().map(|d| d.to_bits()).collect(),
                gd.iter().map(|d| d.to_bits()).collect(),
            );
            assert_eq!(bd, gd, "{level:?} case {i}: depth");
        }
    }
}
