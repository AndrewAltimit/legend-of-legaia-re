//! Headless GPU smoke test for the screen-space overlay pass. Builds the
//! *real* `screen_overlay_shader_src` + vertex layout + `build_geometry`
//! output and renders to an offscreen target on whatever adapter is present,
//! reading pixels back. Skips (passes vacuously) when no GPU adapter is
//! available - CI machines without a render node just get the CPU-side
//! `screen_overlay::tests` + naga validation coverage.

use super::*;
use legaia_render_kernels::screen_prim::{
    BlendClass, FlatQuad, ScreenPrim, ScreenQuad, build_geometry,
};
use wgpu::util::DeviceExt;

pub(super) const TARGET: usize = 4; // 4x4 offscreen render target

/// The headless device+queue every GPU test shares; `None` when no adapter
/// exists.
///
/// One device for the whole test binary, handed out as clones, rather than
/// an instance per test: with the default parallel test runner, many
/// threads creating and dropping their own Vulkan instances crashed the
/// Vulkan loader itself (SIGSEGV inside `libvulkan.so.1` under
/// `vkSetDebugUtilsObjectNameEXT`, reached from `wgpu_hal`'s
/// `set_object_name` in `create_buffer`), whichever test happened to be
/// naming a buffer at the time. A single shared device sidesteps that race
/// and also keeps the GPU's memory to one context.
pub(super) fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    static GPU: std::sync::OnceLock<Option<(wgpu::Device, wgpu::Queue)>> =
        std::sync::OnceLock::new();
    GPU.get_or_init(open_headless_device).clone()
}

fn open_headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("screen overlay test device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_defaults(),
        memory_hints: wgpu::MemoryHints::default(),
        trace: wgpu::Trace::Off,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
    }))
    .ok()?;
    Some((device, queue))
}

/// Build the full test harness: opaque + per-mode blend pipelines, a small
/// VRAM texture (one red 15bpp texel at (5,5)) and its bind group.
pub(super) struct Harness {
    device: wgpu::Device,
    queue: wgpu::Queue,
    opaque: wgpu::RenderPipeline,
    semi_opaque: wgpu::RenderPipeline,
    blend: [wgpu::RenderPipeline; 4],
    vram_bg: wgpu::BindGroup,
    color_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    /// Colour-target extent. [`build_harness`] uses [`TARGET`] square; the
    /// battle-intro test needs the real 320x240 display so a whole captured
    /// frame fits.
    pub(super) target: (u32, u32),
}

pub(super) fn build_harness(device: wgpu::Device, queue: wgpu::Queue) -> Harness {
    build_harness_with(device, queue, wgpu::TextureFormat::Rgba8Unorm, 0x001F)
}

/// The whole-VRAM variant: a full 1024x512 `R16Uint` page seeded from a real
/// [`psx_tim::Vram`], and a caller-chosen colour target.
///
/// [`build_harness`]'s 64x64 stand-in cannot hold a captured frame - the
/// transition styles sample texture pages at VRAM x >= 320 - so a test that
/// draws a captured frame back through the overlay pipeline needs this one.
pub(super) fn build_harness_vram(
    device: wgpu::Device,
    queue: wgpu::Queue,
    vram: &psx_tim::Vram,
    target: (u32, u32),
) -> Harness {
    let mut h = build_harness_with(device, queue, wgpu::TextureFormat::Rgba8Unorm, 0x001F);
    h.rebuild_vram(vram);
    h.rebuild_color_target(target);
    h
}

impl Harness {
    /// Replace the bound VRAM texture with the full 1024x512 software page.
    fn rebuild_vram(&mut self, vram: &psx_tim::Vram) {
        let (w, h) = (psx_tim::VRAM_WIDTH as u32, psx_tim::VRAM_HEIGHT as u32);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test full vram"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            vram.as_bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 2),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bgl = self.opaque.get_bind_group_layout(0);
        self.vram_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("test full vram bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
    }

    /// Resize the colour + depth attachments.
    fn rebuild_color_target(&mut self, (w, h): (u32, u32)) {
        self.color_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test color target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test depth"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        self.target = (w, h);
    }
}

/// [`build_harness`] with the colour-attachment format and the VRAM texel at
/// (5,5) chosen by the caller - the colour-space tests render the same texel
/// to a UNORM and an sRGB target to show the two disagree.
pub(super) fn build_harness_with(
    device: wgpu::Device,
    queue: wgpu::Queue,
    color_format: wgpu::TextureFormat,
    texel: u16,
) -> Harness {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("test screen overlay shader"),
        source: wgpu::ShaderSource::Wgsl(screen_overlay_shader_src().into()),
    });
    let vram_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("test vram bgl"),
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
        label: Some("test overlay layout"),
        bind_group_layouts: &[Some(&vram_bgl)],
        immediate_size: 0,
    });
    let attrs = crate::renderer::overlay_attributes();
    let vlayout = wgpu::VertexBufferLayout {
        array_stride: crate::renderer::OVERLAY_VERTEX_STRIDE,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attrs,
    };
    let depth = wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth32Float,
        depth_write_enabled: Some(false),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    };
    let mk = |entry: &str, blend: Option<wgpu::BlendState>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test overlay pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(vlayout.clone())],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(depth.clone()),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let opaque = mk("fs_opaque", Some(wgpu::BlendState::ALPHA_BLENDING));
    let semi_opaque = mk("fs_semi_opaque", Some(wgpu::BlendState::ALPHA_BLENDING));
    let blend: [wgpu::RenderPipeline; 4] = std::array::from_fn(|m| {
        let entry = crate::psx_blend::blend_entry(m as u8);
        mk(entry, Some(crate::psx_blend::blend_state(m as u8)))
    });

    // 64x64 R16Uint VRAM with a red 15bpp texel (0x001F) at (5,5).
    let vram = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test vram"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R16Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut words = vec![0u16; 64 * 64];
    words[5 * 64 + 5] = texel;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &vram,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&words),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(64 * 2),
            rows_per_image: Some(64),
        },
        wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
    );
    let vram_view = vram.create_view(&wgpu::TextureViewDescriptor::default());
    let vram_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("test vram bg"),
        layout: &vram_bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&vram_view),
        }],
    });

    let color_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test color target"),
        size: wgpu::Extent3d {
            width: TARGET as u32,
            height: TARGET as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: color_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test depth"),
        size: wgpu::Extent3d {
            width: TARGET as u32,
            height: TARGET as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
    Harness {
        device,
        queue,
        opaque,
        semi_opaque,
        blend,
        vram_bg,
        color_tex,
        depth_view,
        target: (TARGET as u32, TARGET as u32),
    }
}

/// Render one primitive list over a clear colour and read back the centre
/// pixel as RGBA8.
pub(super) fn render_center_pixel(h: &Harness, prims: &[ScreenPrim], clear: [f64; 4]) -> [u8; 4] {
    let frame = render_frame_rgba(h, prims, clear);
    let off = (2 * TARGET + 2) * 4; // centre pixel (2,2)
    [frame[off], frame[off + 1], frame[off + 2], frame[off + 3]]
}

/// Render one primitive list over a clear colour and read the whole
/// `TARGET x TARGET` frame back as tightly-packed RGBA8 - the same shape
/// [`crate::CaptureImage`] carries, so `vram_capture` can be driven with a
/// frame the real pipeline drew.
pub(super) fn render_frame_rgba(h: &Harness, prims: &[ScreenPrim], clear: [f64; 4]) -> Vec<u8> {
    render_frame_with(h, prims, clear, None)
}

/// [`render_frame_rgba`], with each quad's packet staged under a PSX-mode rule
/// as `Renderer::stage_screen_overlay_split` stages it on the native target.
fn render_frame_with(
    h: &Harness,
    prims: &[ScreenPrim],
    clear: [f64; 4],
    rule: Option<legaia_render_kernels::screen_prim::PsxScreenRule>,
) -> Vec<u8> {
    use legaia_render_kernels::screen_prim::{PsxScreenRule, psx_rule_flags, quad_packet};
    let (tw, th) = h.target;
    // The geometry space is the PSX display, not the attachment - the same
    // rule `Renderer::stage_screen_overlay` follows. The square harness is
    // deliberately authored in its own size, so pass the target for it and
    // the PSX display for a display-sized one.
    let mut geo = build_geometry(prims, tw, th);
    let mut packets = Vec::new();
    if let Some(rule) = rule {
        packets.extend(geo.vertices.chunks(4).map(|q| quad_packet(q, tw, th)));
        let dx = if rule == PsxScreenRule::PcsxRedux {
            -(1.0 - 2.0 / 256.0)
        } else {
            1.0
        };
        for v in &mut geo.vertices {
            v.flags |= psx_rule_flags(rule, false);
            v.pos[0] += dx / tw as f32;
            v.pos[1] -= 1.0 / th as f32;
        }
    }
    render_geometry(h, &geo, &packets, clear)
}

/// Draw one built overlay with its quads' packets and read the frame back.
fn render_geometry(
    h: &Harness,
    geo: &legaia_render_kernels::screen_prim::OverlayGeometry,
    packets: &[legaia_render_kernels::screen_prim::QuadPacket],
    clear: [f64; 4],
) -> Vec<u8> {
    let (tw, th) = h.target;
    // Empty geometry -> clear only (an empty buffer slice is invalid).
    let buffers = (!geo.is_empty()).then(|| {
        let vbuf = h
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("test overlay vbuf"),
                contents: &crate::renderer::overlay_vertices(&geo.vertices, packets),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let ibuf = h
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("test overlay ibuf"),
                contents: bytemuck::cast_slice(&geo.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        (vbuf, ibuf)
    });
    let color_view = h
        .color_tex
        .create_view(&wgpu::TextureViewDescriptor::default());
    let mut enc = h
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test encoder"),
        });
    {
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: clear[0],
                        g: clear[1],
                        b: clear[2],
                        a: clear[3],
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &h.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        });
        let c = crate::psx_blend::MODE0_BLEND_CONSTANT;
        rp.set_blend_constant(wgpu::Color {
            r: c,
            g: c,
            b: c,
            a: c,
        });
        rp.set_bind_group(0, &h.vram_bg, &[]);
        if let Some((vbuf, ibuf)) = &buffers {
            rp.set_vertex_buffer(0, vbuf.slice(..));
            rp.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
            // The renderer's `draw_runs`: a semi run draws its STP-clear
            // texels solid, then blends the rest.
            for run in &geo.runs {
                let range = run.index_start..run.index_start + run.index_count;
                match run.class {
                    BlendClass::Opaque => rp.set_pipeline(&h.opaque),
                    BlendClass::Semi(m) => {
                        rp.set_pipeline(&h.semi_opaque);
                        rp.draw_indexed(range.clone(), 0, 0..1);
                        rp.set_pipeline(&h.blend[(m & 3) as usize]);
                    }
                }
                rp.draw_indexed(range, 0, 0..1);
            }
        }
    }
    // Read back the whole target (bytes_per_row must be 256-aligned).
    let padded = (tw * 4).div_ceil(256) * 256;
    let buf = h.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test readback"),
        size: (padded * th) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &h.color_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(th),
            },
        },
        wgpu::Extent3d {
            width: tw,
            height: th,
            depth_or_array_layers: 1,
        },
    );
    h.queue.submit(std::iter::once(enc.finish()));
    let (tx, rx) = std::sync::mpsc::channel();
    buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    h.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    rx.recv().unwrap().unwrap();
    let data = buf.slice(..).get_mapped_range().expect("mapped readback");
    // Drop the row padding so the result is a tight RGBA8 frame.
    let mut frame = Vec::with_capacity((tw * th * 4) as usize);
    for row in 0..th as usize {
        let start = row * padded as usize;
        frame.extend_from_slice(&data[start..start + (tw * 4) as usize]);
    }
    drop(data);
    buf.unmap();
    frame
}

/// A packet quad reads its texels off the GPU's integer rule: rows of one-line
/// strips at one texel a pixel, from every start column, read texel `u + x` on
/// both rules, where a float varying lands a hair under some of them.
#[test]
fn a_packet_strip_reads_every_texel_in_turn_on_gpu() {
    use legaia_render_kernels::screen_prim::PsxScreenRule;
    let Some((device, queue)) = headless_device() else {
        return;
    };
    // A 15bpp page at (512, 0) whose texel is its own column, opaque.
    let mut vram = psx_tim::Vram::new();
    let row: Vec<u8> = (0..256u16)
        .flat_map(|u| (0x8000 | u).to_le_bytes())
        .collect();
    vram.write_block(512, 0, 256, 240, &row.repeat(240));
    let h = build_harness_vram(device, queue, &vram, (320, 240));
    let strips: Vec<ScreenPrim> = (0..240i16)
        .map(|y| {
            let u = y as u8;
            ScreenPrim::Textured(ScreenQuad {
                xy: [(0, y), (255 - y, y), (0, y + 1), (255 - y, y + 1)],
                uv: [(u, y as u8), (255, y as u8), (u, y as u8), (255, y as u8)],
                clut: 0,
                tpage: 0x108,
                color: 0x80_8080,
                gouraud: None,
                semi_transparent: false,
                ot_index: 8,
                depth: None,
            })
        })
        .collect();
    for rule in [PsxScreenRule::Gpu, PsxScreenRule::PcsxRedux] {
        let f = render_frame_with(&h, &strips, [0.0; 4], Some(rule));
        for y in 0..240usize {
            for x in 0..255 - y {
                let at = (y * 320 + x) * 4;
                let t = (x + y) as u16;
                let got = u16::from(f[at] >> 3) | (u16::from(f[at + 1] >> 3) << 5);
                assert_eq!(got, t, "{rule:?} row {y} column {x}");
            }
        }
    }
}

/// A window 1080 lines high draws a stage pixel 4.5 pixels wide, so a corner
/// on an odd row stands on a pixel centre. The pixel there reads the quad's own
/// first row, never the one packed above it in the page: a fog sheet drew that
/// row as a bright line along its edge.
#[test]
fn a_quads_edge_reads_its_own_texels_at_a_fractional_scale_on_gpu() {
    use legaia_render_kernels::screen_prim::{PACKET_TEXEL_BOX, PACKET_TEXEL_CLAMP, texel_bounds};
    let Some((device, queue)) = headless_device() else {
        return;
    };
    // A 15bpp page at (512, 0): white, with a dark cell at (32..64, 32..64).
    let mut vram = psx_tim::Vram::new();
    vram.write_block(512, 0, 256, 240, &[0xFF; 256 * 240 * 2]);
    let dark: Vec<u8> = std::iter::repeat_n(0x8421u16.to_le_bytes(), 32 * 32)
        .flatten()
        .collect();
    vram.write_block(512 + 32, 32, 32, 32, &dark);
    let (sw, sh) = (320u32, 240u32);
    let h = build_harness_vram(device, queue, &vram, (1440, 1080));
    // Every pairing of corner parities, upright and mirrored.
    let prims: Vec<ScreenPrim> = (0..8i16)
        .map(|k| {
            let (x, y) = (5 + 38 * k + (k & 1), 11 + 50 * (k / 2) + ((k / 2) & 1));
            let (u0, u1) = if k & 1 == 0 { (32, 64) } else { (64, 32) };
            let (v0, v1) = if k & 4 == 0 { (32, 64) } else { (64, 32) };
            ScreenPrim::Textured(ScreenQuad {
                xy: [(x, y), (x + 33, y), (x, y + 41), (x + 33, y + 41)],
                uv: [(u0, v0), (u1, v0), (u0, v1), (u1, v1)],
                clut: 0,
                tpage: 0x108,
                color: 0x80_8080,
                gouraud: None,
                semi_transparent: false,
                ot_index: 8,
                depth: None,
            })
        })
        .collect();
    let bright = |f: &[u8]| f.as_chunks::<4>().0.iter().filter(|p| p[0] > 64).count();
    let mut geo = build_geometry(&prims, sw, sh);
    let bounds = |geo: &legaia_render_kernels::screen_prim::OverlayGeometry, n| {
        geo.vertices
            .chunks(4)
            .map(|q| texel_bounds(q, n))
            .collect::<Vec<_>>()
    };
    let (clamped, boxed) = (
        bounds(&geo, PACKET_TEXEL_CLAMP),
        bounds(&geo, PACKET_TEXEL_BOX),
    );
    let clear = [0.0, 0.0, 0.0, 1.0];
    assert_eq!(bright(&render_geometry(&h, &geo, &clamped, clear)), 0);
    // The rounding step a box-filtered frame puts on its texels.
    for v in &mut geo.vertices {
        v.uv = v.uv.map(|t| t - 1.0 / 256.0);
    }
    assert!(
        bright(&render_geometry(&h, &geo, &[], clear)) > 0,
        "the scene holds no corner on a pixel centre"
    );
    assert_eq!(bright(&render_geometry(&h, &geo, &clamped, clear)), 0);
    assert_eq!(bright(&render_geometry(&h, &geo, &boxed, clear)), 0);
}

#[test]
fn screen_overlay_pipeline_draws_on_gpu() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping screen_overlay_pipeline_draws_on_gpu");
        return;
    };
    let h = build_harness(device, queue);

    // 1) Opaque flat red quad covering the whole target.
    let flat = ScreenPrim::Flat(FlatQuad {
        xy: [
            (0, 0),
            (TARGET as i16, 0),
            (0, TARGET as i16),
            (TARGET as i16, TARGET as i16),
        ],
        color: [255, 0, 0, 255],
        gouraud: None,
        semi_transparent: false,
        abr_mode: 0,
        ot_index: 10,
        depth: None,
    });
    let px = render_center_pixel(&h, &[flat], [0.0, 0.0, 0.0, 1.0]);
    assert!(
        px[0] > 200 && px[1] < 40 && px[2] < 40,
        "opaque flat red: {px:?}"
    );

    // 2) Textured quad sampling the red 15bpp VRAM texel (uv (5,5), 15bpp
    //    depth => tpage bit; neutral 0x808080 modulation passes it through).
    let textured = ScreenPrim::Textured(ScreenQuad {
        xy: [
            (0, 0),
            (TARGET as i16, 0),
            (0, TARGET as i16),
            (TARGET as i16, TARGET as i16),
        ],
        uv: [(5, 5); 4],
        clut: 0,
        tpage: 2 << 7, // depth = 2 (15bpp)
        color: 0x0080_8080,
        gouraud: None,
        semi_transparent: false,
        ot_index: 10,
        depth: None,
    });
    let px = render_center_pixel(&h, &[textured], [0.0, 0.0, 0.0, 1.0]);
    assert!(
        px[0] > 200 && px[1] < 40 && px[2] < 40,
        "textured 15bpp red decode: {px:?}"
    );

    // 3) Additive (ABR mode 1) flat quad over a grey clear brightens red.
    let add = ScreenPrim::Flat(FlatQuad {
        xy: [
            (0, 0),
            (TARGET as i16, 0),
            (0, TARGET as i16),
            (TARGET as i16, TARGET as i16),
        ],
        color: [128, 0, 0, 255],
        gouraud: None,
        semi_transparent: true,
        abr_mode: 1,
        ot_index: 10,
        depth: None,
    });
    let bg = render_center_pixel(&h, &[], [0.25, 0.25, 0.25, 1.0]);
    let blended = render_center_pixel(&h, &[add], [0.25, 0.25, 0.25, 1.0]);
    assert!(
        blended[0] > bg[0] + 40,
        "additive blend should brighten red: bg={bg:?} blended={blended:?}"
    );
}

#[test]
fn a_semi_textured_quad_blends_only_its_stp_texels_on_gpu() {
    // PSX semi-transparency is per texel: inside an ABE prim an STP-clear
    // texel draws opaque and only an STP-set one blends. The fishing HUD's
    // stray `m` glyph under the LINE plate is what showed the single-pass
    // overlay blending every texel.
    let quad = ScreenPrim::Textured(ScreenQuad {
        xy: [
            (0, 0),
            (TARGET as i16, 0),
            (0, TARGET as i16),
            (TARGET as i16, TARGET as i16),
        ],
        uv: [(5, 5); 4],
        clut: 0,
        tpage: (2 << 7) | (1 << 5), // 15bpp, ABR 1 (additive)
        color: 0x0080_8080,
        gouraud: None,
        semi_transparent: true,
        ot_index: 10,
        depth: None,
    });
    let blue = [0.0, 0.0, 1.0, 1.0];
    for (texel, blends) in [(0x001Fu16, false), (0x801F, true)] {
        let Some((device, queue)) = headless_device() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let h = build_harness_with(device, queue, wgpu::TextureFormat::Rgba8Unorm, texel);
        let px = render_center_pixel(&h, std::slice::from_ref(&quad), blue);
        assert!(px[0] > 200, "red texel drawn ({texel:#06x}): {px:?}");
        if blends {
            assert!(px[2] > 200, "STP-set texel adds over the blue: {px:?}");
        } else {
            assert!(px[2] < 40, "STP-clear texel draws opaque: {px:?}");
        }
    }
}
