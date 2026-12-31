//! PCSX-Redux's blend of a colour that left a byte's range, for the
//! [`PsxTexelRule::PcsxRedux`] instrument alone.
//!
//! That emulator steps a Gouraud polygon's colour from the left edge of each
//! span by a truncated quotient, so at a sliver's end a channel can come out
//! below its corners' lowest value: `-1` where they fade to black. The console
//! keeps such a channel at zero. The emulator adds the negative number to the
//! background (`getTextureTransColShadeXDither`, `getTextureTransColShadeX`,
//! `getShadeTransColDither`), and reads a sum below zero as an overflow
//! (`r & 0x7fffff00`): over black the pixel gets the channel at full, over
//! anything else it can lose a step. Under a stack of additive rays that is a
//! coloured dot, and a scatter of pixels one step dark.
//!
//! Fixed-function blending cannot tell the two apart, since the answer turns
//! on the background. So a blended primitive whose corners differ in colour
//! ([`psx_blend::BlendListEntry::wraps`]) is drawn as always, then once more
//! from a copy of the frame as it stood ahead of it, on the pixels where a
//! channel left the range, with the emulator's own integers. A pass has to end
//! for each copy, and a summon's rays are hundreds of such primitives of which
//! a handful hold such a pixel, so an occlusion query per primitive finds
//! those first ([`Renderer::probe_wraps`]).

use super::*;

/// The entries, over a scene mesh shader that declares `wrap_texel` and
/// `wrap_dithered`.
const WRAP_FRAGMENT_WGSL: &str = r#"
// The frame ahead of the primitive.
@group(3) @binding(0) var t_under: texture_2d<f32>;

// One channel of the emulator's result: `b` the background's 5 bits, `c` the
// stepped colour byte, `t` the texel's 5 bits (`-1` for a fill, dithered
// always), `low` whether it is the packet's low channel, which the undithered
// walk truncates apart from the other two.
fn wrapped_channel(b: i32, c: i32, t: i32, d: i32, mode: u32, low: bool) -> i32 {
    if wrap_dithered {
        var m = c;
        if t >= 0 {
            m = (t * c) >> 4u;
        }
        var r = b * 8 + m;
        if mode == 0u {
            r = ((b * 8) >> 1u) + (m >> 1u);
        } else if mode == 2u {
            r = max(b * 8 - m, 0);
        } else if mode == 3u {
            r = b * 8 + (m >> 2u);
        }
        if r < 0 || r > 255 {
            return 31;
        }
        return min((r + d) >> 3u, 31);
    }
    // The green and blue channels keep their place in the word, five and ten
    // bits up, so their products truncate finer.
    let up = select(5u, 0u, low);
    var f = t << up;
    var back = b << up;
    if mode == 0u {
        f = (t >> 1u) << up;
        back = (b >> 1u) << up;
    } else if mode == 3u {
        f = f >> 2u;
    }
    let m = (f * c) >> 7u;
    var r = back + m;
    if mode == 2u {
        r = max(back - m, 0);
    }
    if r < 0 {
        return 31;
    }
    return min(r >> up, 31);
}

fn wrapped(term: vec4<f32>, frag: vec2<f32>, mode: u32) -> vec4<f32> {
    let outside = prim_raw_outside();
    if !any(outside) || (wrap_texel.x < 0 && !wrap_dithered) {
        discard;
    }
    let under = textureLoad(t_under, vec2<i32>(frag), 0).rgb;
    // What the blend state makes of the channels in range.
    var out = under + term.rgb;
    if mode == 0u {
        out = under * WRAP_HALF + term.rgb;
    } else if mode == 2u {
        out = under - term.rgb;
    }
    let b = vec3<i32>(psx_bin5(under));
    let d = i32(psx_pcsx_dither_offset(frag));
    for (var i = 0; i < 3; i = i + 1) {
        if outside[i] {
            out[i] = f32(wrapped_channel(b[i], prim_raw[i], wrap_texel[i], d, mode, i == 0)) * (8.0 / 255.0);
        }
    }
    return vec4<f32>(clamp(out, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

@fragment
fn fs_wrap_0(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return wrapped(blend_pass_color(in, front_facing, 0u), in.clip_pos.xy, 0u);
}

@fragment
fn fs_wrap_1(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return wrapped(blend_pass_color(in, front_facing, 1u), in.clip_pos.xy, 1u);
}

@fragment
fn fs_wrap_2(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return wrapped(blend_pass_color(in, front_facing, 2u), in.clip_pos.xy, 2u);
}

@fragment
fn fs_wrap_3(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return wrapped(blend_pass_color(in, front_facing, 3u), in.clip_pos.xy, 3u);
}
"#;

const WRAP_ENTRIES: [&str; 4] = ["fs_wrap_0", "fs_wrap_1", "fs_wrap_2", "fs_wrap_3"];

/// The shader of one scene mesh path.
pub(crate) fn wrap_source(mesh_src: &str) -> String {
    format!(
        "{}\nconst WRAP_HALF: f32 = {:?};\n{WRAP_FRAGMENT_WGSL}",
        compose_scene_lit_shader(mesh_src),
        psx_blend::MODE0_PSX_BLEND_CONSTANT,
    )
}

/// The second draw's pipelines and the copy it reads, built by the first frame
/// that needs them.
pub(super) struct WrapPass {
    vram: [wgpu::RenderPipeline; 4],
    color: [wgpu::RenderPipeline; 4],
    size: (u32, u32),
    under: wgpu::Texture,
    pub(super) bg: wgpu::BindGroup,
    /// What the queries' draws write into, and the texel they read as the
    /// frame: neither matters.
    probe_view: wgpu::TextureView,
    probe_bg: wgpu::BindGroup,
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    counts: wgpu::Buffer,
}

/// Primitives one frame asks about, the most a query set holds. Those past it
/// draw their second time unasked.
const PROBE_MAX: u32 = 4096;

impl WrapPass {
    fn new(r: &Renderer, size: (u32, u32)) -> Self {
        static VRAM_ATTRS: [wgpu::VertexAttribute; 11] = construct::vram_vertex_attributes();
        static COLOR_ATTRS: [wgpu::VertexAttribute; 7] = construct::color_mesh_vertex_attributes();
        let device = &r.device;
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pcsx wrap bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pcsx wrap layout"),
            bind_group_layouts: &[
                Some(&r.scene_uniforms_bgl),
                Some(&r.vram_bgl),
                Some(&r.scene_lights_bgl),
                Some(&bgl),
            ],
            immediate_size: 0,
        });
        let pipelines = |src: &str, vertex: wgpu::VertexBufferLayout<'static>| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("pcsx wrap shader"),
                source: wgpu::ShaderSource::Wgsl(wrap_source(src).into()),
            });
            WRAP_ENTRIES.map(|entry| {
                pipes::create_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("pcsx wrap pipeline"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_main"),
                            buffers: &[Some(vertex.clone())],
                            compilation_options: Default::default(),
                        },
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(entry),
                            targets: &[Some(r.view_format.into())],
                            compilation_options: Default::default(),
                        }),
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: DEPTH_FORMAT,
                            depth_write_enabled: Some(false),
                            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                            stencil: wgpu::StencilState::default(),
                            bias: wgpu::DepthBiasState::default(),
                        }),
                        multisample: wgpu::MultisampleState::default(),
                        multiview_mask: None,
                        cache: None,
                    },
                )
            })
        };
        let texture = |label, size: (u32, u32), usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: r.view_format,
                usage,
                view_formats: &[],
            })
        };
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = |t: &wgpu::Texture| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pcsx wrap bg"),
                layout: &bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(t)),
                }],
            })
        };
        let under = texture(
            "pcsx wrap under",
            size,
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let probe = texture(
            "pcsx wrap probe target",
            size,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let blank = texture(
            "pcsx wrap probe frame",
            (1, 1),
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let counts_size = u64::from(PROBE_MAX) * 8;
        Self {
            vram: pipelines(
                VRAM_MESH_SHADER_SRC,
                construct::vram_vertex_layout(&VRAM_ATTRS),
            ),
            color: pipelines(
                COLOR_MESH_SHADER_SRC,
                construct::color_mesh_vertex_layout(&COLOR_ATTRS),
            ),
            size,
            bg: bind(&under),
            under,
            probe_view: view(&probe),
            probe_bg: bind(&blank),
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("pcsx wrap queries"),
                ty: wgpu::QueryType::Occlusion,
                count: PROBE_MAX,
            }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pcsx wrap resolve"),
                size: counts_size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            counts: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pcsx wrap counts"),
                size: counts_size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    pub(super) fn pipeline(&self, untextured: bool, mode: u8) -> &wgpu::RenderPipeline {
        let set = if untextured { &self.color } else { &self.vram };
        &set[usize::from(mode & 3)]
    }
}

impl Renderer {
    /// Whether the frame's blended primitives draw a second time (module docs).
    pub(super) fn pcsx_wraps(&self) -> bool {
        self.native.is_some() && self.look() == Look::Instrument
    }

    /// The pass's pieces at the size of the frame `view` holds: the native
    /// target's own, or a capture's texture of that size. `None` for one that
    /// cannot be copied from.
    pub(super) fn wrap_pass(
        &self,
        view: &wgpu::TextureView,
    ) -> Option<std::cell::Ref<'_, WrapPass>> {
        let frame = view.texture();
        if !frame.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return None;
        }
        let size = (frame.width(), frame.height());
        if self
            .pcsx_wrap
            .borrow()
            .as_ref()
            .is_none_or(|w| w.size != size)
        {
            *self.pcsx_wrap.borrow_mut() = Some(WrapPass::new(self, size));
        }
        std::cell::Ref::filter_map(self.pcsx_wrap.borrow(), Option::as_ref).ok()
    }

    /// Take the mark off every entry of the sorted list with no pixel for the
    /// second draw: each marked one drawn under an occlusion query against the
    /// frame's depth so far. `enc` holds that frame and no open pass; it is
    /// submitted, and the counts read back, before this returns. `open` sets
    /// what every entry shares, `bind` an entry's buffers and uniforms: asked
    /// for when the draw changes, as the frame's own loop does, since a summon
    /// asks about hundreds of one mesh's primitives.
    pub(super) fn probe_wraps(
        &self,
        enc: &mut wgpu::CommandEncoder,
        wrap: &WrapPass,
        list: &mut [psx_blend::BlendListEntry],
        open: impl Fn(&mut wgpu::RenderPass<'_>),
        bind: impl Fn(&mut wgpu::RenderPass<'_>, &psx_blend::BlendListEntry),
    ) {
        let marked: Vec<usize> = (0..list.len())
            .filter(|&i| list[i].wraps)
            .take(PROBE_MAX as usize)
            .collect();
        let count = marked.len() as u32;
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pcsx wrap probe"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &wrap.probe_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: Some(&wrap.queries),
                multiview_mask: None,
                timestamp_writes: None,
            });
            open(&mut rp);
            rp.set_bind_group(3, &wrap.probe_bg, &[]);
            let (mut bound_draw, mut bound_pipe) = (None, None);
            for (q, &i) in marked.iter().enumerate() {
                let e = &list[i];
                if bound_draw.replace((e.untextured, e.draw_index))
                    != Some((e.untextured, e.draw_index))
                {
                    bind(&mut rp, e);
                }
                if bound_pipe.replace((e.untextured, e.mode)) != Some((e.untextured, e.mode)) {
                    rp.set_pipeline(wrap.pipeline(e.untextured, e.mode));
                }
                rp.begin_occlusion_query(q as u32);
                rp.draw_indexed(e.first_index..e.first_index + e.count, 0, 0..1);
                rp.end_occlusion_query();
            }
        }
        let bytes = u64::from(count) * 8;
        enc.resolve_query_set(&wrap.queries, 0..count, &wrap.resolve, 0);
        enc.copy_buffer_to_buffer(&wrap.resolve, 0, &wrap.counts, 0, bytes);
        let next = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder (after the wrap probe)"),
            });
        self.queue.submit([std::mem::replace(enc, next).finish()]);
        let slice = wrap.counts.slice(..bytes);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if self
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .is_err()
        {
            return;
        }
        if let Ok(view) = slice.get_mapped_range() {
            for (n, &i) in view.as_chunks::<8>().0.iter().zip(&marked) {
                list[i].wraps = u64::from_le_bytes(*n) != 0;
            }
        }
        wrap.counts.unmap();
    }

    /// The frame pass opened again where it was ended.
    pub(super) fn resume_scene_pass(
        &self,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
    ) -> wgpu::RenderPass<'static> {
        let store = wgpu::StoreOp::Store;
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("legaia frame pass (resumed)"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: None,
        })
        .forget_lifetime()
    }

    /// Copy the frame `view` holds as it stands, between two passes.
    pub(super) fn copy_under(
        &self,
        enc: &mut wgpu::CommandEncoder,
        wrap: &WrapPass,
        view: &wgpu::TextureView,
    ) {
        enc.copy_texture_to_texture(
            view.texture().as_image_copy(),
            wrap.under.as_image_copy(),
            wgpu::Extent3d {
                width: wrap.size.0,
                height: wrap.size.1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Flag the mesh's blended triangles whose corners differ in colour, where
    /// the instrument draws them. `tail` is the index list the triangles'
    /// `first_index` runs in.
    pub(super) fn mark_wrapping_prims(
        &self,
        prims: &mut [psx_blend::SemiPrim],
        tail: &[u32],
        colors: &[[u8; 3]],
    ) {
        if colors.is_empty() || self.psx_texel_rule.get() != PsxTexelRule::PcsxRedux {
            return;
        }
        for p in prims {
            let at = p.first_index as usize;
            let c = |k: usize| colors[tail[at + k] as usize];
            p.wraps = c(0) != c(1) || c(0) != c(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sources_validate() {
        use wgpu::naga;
        for src in [VRAM_MESH_SHADER_SRC, COLOR_MESH_SHADER_SRC] {
            let s = wrap_source(src);
            let module = naga::front::wgsl::parse_str(&s)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{e:?}"));
        }
    }
}
