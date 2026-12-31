//! Battle effects against the stage in a clean (depth-buffered) frame, by
//! retail's link order instead of per-pixel depth.
//!
//! Retail has no depth buffer. It links every primitive into one ordering
//! table at its corners' mean depth, so an effect that lies in the floor, or
//! reaches a little under it, paints over the floor whole: the floor panel's
//! mean is farther than the effect's. PSX mode draws that table. A clean frame
//! depth-tests per pixel, and cuts such an effect off along the floor.
//!
//! With the frame's effect draws staged ([`Renderer::set_stage_effect_draws`]),
//! a clean [`RenderTarget::Scene`] frame gains:
//!
//! 1. **a key pass** - the stage's own draws (the environment draws below the
//!    [`Renderer::set_occlusion_env_draws`] watermark) into one `Rgba32Float`
//!    target: the stage's visible surface at each pixel, as its depth, the view
//!    depth its primitive links at and its view depth;
//! 2. **effect pipelines** - the effect draws through twins of the opaque and
//!    blend pipelines whose fragments write their own depth. A fragment the
//!    stage would hide, of a primitive retail links in front of that stage
//!    primitive, takes a depth just in front of the stage's surface. It stays
//!    behind everything that stands in front of the stage there - a body, an
//!    effect nearer the eye - because only the stage gives way.
//!
//! PSX mode, and a frame with no effect draws staged, encode none of this: the
//! pipelines are the ones they always were.

use super::*;

/// The key target's format: depth, link depth, view depth.
const KEY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// What both passes share: the depth a primitive links at, its corners' mean
/// (or farthest, `DRAW_ORDER_FAR_CORNER`, in `tex_window.w`: free on a draw
/// with no effect clip, which neither the stage nor the effects carry), as the
/// normalised depth a point at that distance has.
const LINK_VERTEX_WGSL: &str = r#"
fn stage_link_depth(c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, own_w: f32) -> f32 {
    let m = u.mvp;
    var link = own_w;
    if (c0.w > 2.5) {
        let w0 = max((m * vec4<f32>(c0.xyz, 1.0)).w, 0.0);
        let w1 = max((m * vec4<f32>(c1, 1.0)).w, 0.0);
        let w2 = max((m * vec4<f32>(c2, 1.0)).w, 0.0);
        var sum = w0 + w1 + w2;
        var far = max(max(w0, w1), w2);
        var n = 3.0;
        if (c0.w > 3.5) {
            let w3 = max((m * vec4<f32>(c3, 1.0)).w, 0.0);
            sum = sum + w3;
            far = max(far, w3);
            n = 4.0;
        }
        link = select(sum / n, far, (u.tex_window.w & 1u) != 0u);
    }
    let ab = clip_depth_affine(m);
    return ab.x + ab.y / max(link, 1.0);
}
"#;

/// The key pass's word, from the clip-space point `p = (x, y, w)` and the
/// mesh-space point under the pixel and their screen derivatives. `p` is linear
/// in eye space, so the surface there is the plane `k . p = 1`; the eye is the
/// origin, so `k . p` is under `1` on its side of the surface and `k` points
/// away from it. `down` is the mesh's `+y` (raw PSX, down) as a clip-space
/// direction: a floor seen from above falls away from the eye along it. The
/// slope is the mesh's own, whose model turns about `Y` alone.
const KEY_WGSL: &str = r#"
fn stage_key(
    p: vec3<f32>, p_dx: vec3<f32>, p_dy: vec3<f32>,
    o_dx: vec3<f32>, o_dy: vec3<f32>, down: vec3<f32>,
    depth: f32, link: f32,
) -> vec4<f32> {
    let n = cross(p_dx, p_dy);
    let k = n / dot(n, p);
    let o = cross(o_dx, o_dy);
    if (dot(k, down) > 0.0 && abs(o.y) > STAGE_FLOOR_SLOPE * length(o)) {
        return vec4<f32>(depth, link, STAGE_FLOOR, STAGE_FLOOR);
    }
    return vec4<f32>(depth, link, k.xy);
}
"#;

/// The constants of the two sides' rule.
const STAGE_RULE_WGSL: &str = r#"
// A stage surface is a floor where it faces up to the eye within 45 degrees of
// level.
const STAGE_FLOOR_SLOPE: f32 = 0.7071;
// In place of a surface's plane: it is a floor.
const STAGE_FLOOR: f32 = 1.0e20;
"#;

const FX_FRAGMENT_WGSL: &str = r#"
@group(3) @binding(0) var t_stage: texture_2d<f32>;
// The rect the scene draws in, in target pixels (x, y, w, h).
@group(3) @binding(1) var<uniform> stage_viewport: vec4<f32>;

struct FxOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// The depth an effect fragment tests at: its own, or just in front of the
// stage's surface where that surface hides it and
// - retail links the fragment's primitive in front of the surface's;
// - the surface is a floor, or the primitive reaches through it: a primitive
//   wholly behind a wall stays behind it, whatever the two means say.
// A sliver of its own depth keeps the lifted fragments in their own order.
fn fx_depth(in: VsOut) -> f32 {
    let own = in.clip_pos.z;
    let s = textureLoad(t_stage, vec2<i32>(in.clip_pos.xy), 0);
    if (s.x <= own || in.prim_color_flat.x < s.y) {
        return own;
    }
    if (s.z < STAGE_FLOOR) {
        let ab = clip_depth_affine(u.mvp);
        let at = (in.clip_pos.xy - stage_viewport.xy) / stage_viewport.zw;
        let ndc = vec2<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0);
        let k = vec3<f32>(s.zw, (s.x - ab.x) / ab.y - dot(s.zw, ndc));
        let side = k.x * in.quad_x + k.y * in.quad_y + k.z * in.quad_v;
        if (min(min(side.x, side.y), min(side.z, side.w)) > 1.001) {
            return own;
        }
    }
    return s.x * 1.000002 + own * 0.000244140625;
}

@fragment
fn fs_fx(in: VsOut, @builtin(front_facing) front_facing: bool) -> FxOut {
    return FxOut(fs_main(in, front_facing), fx_depth(in));
}

@fragment
fn fs_fx_blend_0(in: VsOut, @builtin(front_facing) front_facing: bool) -> FxOut {
    return FxOut(blend_pass_color(in, front_facing, 0u), fx_depth(in));
}

@fragment
fn fs_fx_blend_1(in: VsOut, @builtin(front_facing) front_facing: bool) -> FxOut {
    return FxOut(blend_pass_color(in, front_facing, 1u), fx_depth(in));
}

@fragment
fn fs_fx_blend_2(in: VsOut, @builtin(front_facing) front_facing: bool) -> FxOut {
    return FxOut(blend_pass_color(in, front_facing, 2u), fx_depth(in));
}

@fragment
fn fs_fx_blend_3(in: VsOut, @builtin(front_facing) front_facing: bool) -> FxOut {
    return FxOut(blend_pass_color(in, front_facing, 3u), fx_depth(in));
}
"#;

/// `src` with `from` replaced by `to`, which must occur exactly once.
fn rewrite(src: &str, from: &str, to: &str) -> String {
    assert_eq!(src.matches(from).count(), 1, "stage links: `{from}`");
    src.replacen(from, to, 1)
}

/// The last lines of both scene vertex entries.
const VERTEX_TAIL: &str = "    out.world_w = vec3<f32>(dot(u.model_r0, p4), dot(u.model_r1, p4), dot(u.model_r2, p4));\n    return out;\n";

/// `src` with `lines` run at the end of its vertex entry.
pub(super) fn with_vertex_tail(src: &str, lines: &str) -> String {
    let tail = VERTEX_TAIL.replace("    return out;\n", &format!("{lines}    return out;\n"));
    rewrite(src, VERTEX_TAIL, &tail)
}

/// What the effect shader's vertex entry adds: the link depth rides the flat
/// colour channel, which only the battle ground's diagnostic reads, and the
/// corners' clip points the PSX-mode quad record, which a clean frame leaves
/// empty (`quad_u.x < 0`, `prim_n` 0).
const FX_VERTEX_TAIL: &str = r#"    out.prim_color_flat = vec3<f32>(
        stage_link_depth(prim_c0, prim_c1, prim_c2, prim_c3, out.clip_pos.w),
    );
    let k0 = u.mvp * vec4<f32>(prim_c0.xyz, 1.0);
    let k1 = u.mvp * vec4<f32>(prim_c1, 1.0);
    let k2 = u.mvp * vec4<f32>(prim_c2, 1.0);
    let k3 = select(k2, u.mvp * vec4<f32>(prim_c3, 1.0), prim_c0.w > 3.5);
    out.quad_x = vec4<f32>(k0.x, k1.x, k2.x, k3.x);
    out.quad_y = vec4<f32>(k0.y, k1.y, k2.y, k3.y);
    out.quad_v = vec4<f32>(k0.w, k1.w, k2.w, k3.w);
"#;

/// The effect draws' shader: the scene shader whose opaque entry is an
/// ordinary function, under the entries that write a depth.
pub(crate) fn fx_source() -> String {
    let src = with_vertex_tail(
        &compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
        FX_VERTEX_TAIL,
    );
    let src = rewrite(
        &src,
        "@fragment\nfn fs_main(in: VsOut, @builtin(front_facing) host_facing: bool) -> @location(0) vec4<f32>",
        "fn fs_main(in: VsOut, host_facing: bool) -> vec4<f32>",
    );
    format!("{src}\n{LINK_VERTEX_WGSL}\n{STAGE_RULE_WGSL}\n{FX_FRAGMENT_WGSL}")
}

/// The key pass's shader: an SSAO pre-pass source (its discards are the
/// opaque entries' own) with the key in the G-buffer word's place, the link
/// depth on the flat varying `link`.
fn key_source(prepass: &str, link: &str) -> String {
    let src = with_vertex_tail(
        prepass,
        &format!(
            "    out.world_w = out.clip_pos.xyw;\n    out.{link}.x = stage_link_depth(prim_c0, prim_c1, prim_c2, prim_c3, out.clip_pos.w);\n"
        ),
    );
    let src = rewrite(
        &src,
        "    let g = ssao_gbuffer_word(in.clip_pos);\n",
        &format!(
            "    let g = stage_key(in.world_w, dpdx(in.world_w), dpdy(in.world_w), dpdx(in.world_pos), dpdy(in.world_pos), u.mvp[1].xyw, in.clip_pos.z, in.{link}.x);\n"
        ),
    );
    format!("{src}\n{LINK_VERTEX_WGSL}\n{STAGE_RULE_WGSL}\n{KEY_WGSL}")
}

pub(crate) fn key_vram_source() -> String {
    key_source(
        &ssao::over_the_picture(&ssao::prepass_vram_source()),
        "prim_color_flat",
    )
}

pub(crate) fn key_color_source() -> String {
    key_source(
        &ssao::over_the_picture(&ssao::prepass_color_source()),
        "corner_x",
    )
}

/// The effect shader's per-ABR blend entries.
const FX_BLEND_ENTRIES: [&str; 4] = [
    "fs_fx_blend_0",
    "fs_fx_blend_1",
    "fs_fx_blend_2",
    "fs_fx_blend_3",
];

/// The pipelines, built with the renderer's others.
pub(crate) struct StageLinkPipes {
    key_vram: Pipe,
    key_color: Pipe,
    pub(super) fx: Pipe,
    pub(super) fx_blend: [Pipe; 4],
    bgl: wgpu::BindGroupLayout,
    /// The scene's rect in target pixels.
    viewport_buf: wgpu::Buffer,
}

pub(super) struct StageKeyTarget {
    size: (u32, u32),
    view: wgpu::TextureView,
    pub(super) bg: wgpu::BindGroup,
}

pub(super) fn build(
    device: &wgpu::Device,
    view_format: wgpu::TextureFormat,
    groups: [&wgpu::BindGroupLayout; 3],
    pipes: &mut Pipes,
) -> StageLinkPipes {
    static VRAM_ATTRS: [wgpu::VertexAttribute; 11] = construct::vram_vertex_attributes();
    static COLOR_ATTRS: [wgpu::VertexAttribute; 7] = construct::color_mesh_vertex_attributes();
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("stage key bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let viewport_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("stage key viewport"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = |label, last: Option<&wgpu::BindGroupLayout>| {
        let mut l: Vec<Option<&wgpu::BindGroupLayout>> = groups.iter().map(|g| Some(*g)).collect();
        l.extend(last.map(Some));
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &l,
            immediate_size: 0,
        })
    };
    let key_layout = layout("stage key layout", None);
    let fx_layout = layout("stage effect layout", Some(&bgl));
    struct Desc {
        label: &'static str,
        entry: &'static str,
        target: wgpu::ColorTargetState,
        writes: bool,
        compare: wgpu::CompareFunction,
    }
    let declare = |pipes: &mut Pipes,
                   module: &Module,
                   layout: &wgpu::PipelineLayout,
                   vertex: wgpu::VertexBufferLayout<'static>,
                   d: Desc| {
        let (layout, module) = (layout.clone(), module.clone());
        pipes.defer(d.label, move |device, cache| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(d.label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(vertex)],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(d.entry),
                    targets: &[Some(d.target)],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(d.writes),
                    depth_compare: Some(d.compare),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache,
            })
        })
    };
    let target = |format, blend| wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    };
    let vram_vertex = || construct::vram_vertex_layout(&VRAM_ATTRS);
    let key = |label| Desc {
        label,
        entry: "fs_ssao_prepass",
        target: target(KEY_FORMAT, None),
        writes: true,
        compare: wgpu::CompareFunction::Greater,
    };
    // PSX mode encodes none of these passes ([`StageGate`]).
    let clean = |src| look_source(src, Look::Clean);
    let key_vram_module = pipes.module("stage key shader (vram mesh)", clean(key_vram_source()));
    let key_color_module =
        pipes.module("stage key shader (colour mesh)", clean(key_color_source()));
    let fx_module = pipes.module("stage effect shader", clean(fx_source()));
    let key_vram = declare(
        pipes,
        &key_vram_module,
        &key_layout,
        vram_vertex(),
        key("stage key pipeline (vram mesh)"),
    );
    let key_color = declare(
        pipes,
        &key_color_module,
        &key_layout,
        construct::color_mesh_vertex_layout(&COLOR_ATTRS),
        key("stage key pipeline (colour mesh)"),
    );
    let fx = declare(
        pipes,
        &fx_module,
        &fx_layout,
        vram_vertex(),
        Desc {
            label: "stage effect pipeline",
            entry: "fs_fx",
            target: target(view_format, None),
            writes: true,
            compare: wgpu::CompareFunction::Greater,
        },
    );
    let fx_blend = std::array::from_fn(|m| {
        declare(
            pipes,
            &fx_module,
            &fx_layout,
            vram_vertex(),
            Desc {
                label: "stage effect blend pipeline",
                entry: FX_BLEND_ENTRIES[m],
                target: target(view_format, Some(psx_blend::blend_state(m as u8))),
                writes: false,
                compare: wgpu::CompareFunction::GreaterEqual,
            },
        )
    });
    StageLinkPipes {
        key_vram,
        key_color,
        fx,
        fx_blend,
        bgl,
        viewport_buf,
    }
}

/// What decides whether a frame runs the key pass.
#[derive(Clone, Copy)]
struct StageGate {
    psx_mode: bool,
    /// The environment draws below the watermark, textured and colour.
    stage: (usize, usize),
    draws: (usize, usize),
}

impl StageGate {
    fn first_effect(self, from: usize) -> Option<usize> {
        let (t, c) = self.stage;
        (!self.psx_mode && from < self.draws.0 && t <= from && c <= self.draws.1 && t + c > 0)
            .then_some(from)
    }
}

impl Renderer {
    /// Stage the next scenes' battle effect draws: `Scene::draws[from..]`, in
    /// front of nothing but the environment draws below the
    /// [`Self::set_occlusion_env_draws`] watermark and the bodies between.
    /// `None` (the default) depth-tests them as every other draw. Read in a
    /// clean frame only; PSX mode draws the ordering table itself.
    pub fn set_stage_effect_draws(&self, from: Option<usize>) {
        self.stage_fx_from.set(from);
    }

    /// What [`Self::set_stage_effect_draws`] staged.
    pub fn stage_effect_draws(&self) -> Option<usize> {
        self.stage_fx_from.get()
    }

    /// The first effect draw of a frame that takes the key pass: effects
    /// staged and drawn, a stage under them, PSX mode off.
    pub(super) fn stage_fx_start(&self, scene: &Scene<'_>) -> Option<usize> {
        StageGate {
            psx_mode: self.psx_mode.get(),
            stage: self.occl_env_counts.get(),
            draws: (scene.draws.len(), scene.color_draws.len()),
        }
        .first_effect(self.stage_fx_from.get()?)
    }

    /// Bind the stage's keys for the effect pipelines.
    pub(super) fn bind_stage_keys(&self, rp: &mut wgpu::RenderPass<'_>) {
        if let Some(t) = self.stage_key_target.borrow().as_ref() {
            rp.set_bind_group(3, &t.bg, &[]);
        }
    }

    /// Encode the stage's key pass ahead of the main pass, whose depth target
    /// it borrows and which clears it again.
    pub(super) fn encode_stage_keys(
        &self,
        enc: &mut wgpu::CommandEncoder,
        scene: &Scene<'_>,
        viewport: Option<(u32, u32, u32, u32)>,
        fx_from: usize,
    ) {
        let (w, h) = self.target_size();
        let mut slot = self.stage_key_target.borrow_mut();
        if slot.as_ref().is_none_or(|t| t.size != (w, h)) {
            let view = self
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("stage keys"),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: KEY_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("stage key bg"),
                layout: &self.stage_links.bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.stage_links.viewport_buf.as_entire_binding(),
                    },
                ],
            });
            *slot = Some(StageKeyTarget {
                size: (w, h),
                view,
                bg,
            });
        }
        let Some(t) = slot.as_ref() else { return };
        let (vx, vy, vw, vh) = viewport.unwrap_or((0, 0, w, h));
        self.queue.write_buffer(
            &self.stage_links.viewport_buf,
            0,
            bytemuck::cast_slice(&[vx as f32, vy as f32, vw as f32, vh as f32]),
        );
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stage key pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: super::gpu_time::pass("stage key pass"),
        });
        if let Some((x, y, w, h)) = viewport {
            rp.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
        }
        // Only the effects' own pixels read a key: the stage draws there.
        let fx = scene.draws[fx_from..]
            .iter()
            .filter(|d| d.mesh.index_count > 0)
            .map(|d| (d.mesh.bounds, d.mvp));
        match fx_screen_rect(fx, (vx, vy, vw, vh)) {
            FxRect::Whole => {}
            FxRect::Rect(x, y, w, h) => rp.set_scissor_rect(x, y, w, h),
            FxRect::Nothing => return,
        }
        let (stage_t, stage_c) = self.occl_env_counts.get();
        let bg_borrow = self.scene_uniforms_bg.borrow();
        let bg: &wgpu::BindGroup = &bg_borrow;
        let stride = self.uniform_offset_alignment;
        rp.set_bind_group(1, &scene.vram.bind_group, &[]);
        rp.set_bind_group(2, &self.scene_lights_bg, &[]);
        if stage_t > 0 {
            rp.set_pipeline(&self.stage_links.key_vram);
        }
        for (i, draw) in scene.draws[..stage_t].iter().enumerate() {
            rp.set_bind_group(0, bg, &[(i as u32) * stride]);
            rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
            rp.set_index_buffer(draw.mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
        }
        if stage_c > 0 {
            rp.set_pipeline(&self.stage_links.key_color);
        }
        let color_base = scene.draws.len() as u32 + scene.overlay_lines.is_some() as u32;
        for (i, draw) in scene.color_draws[..stage_c].iter().enumerate() {
            rp.set_bind_group(0, bg, &[(color_base + i as u32) * stride]);
            rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
            rp.set_index_buffer(draw.mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
        }
    }
}

/// Where a frame's effect draws can put a fragment, for the key pass's
/// scissor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FxRect {
    /// Somewhere a projected box cannot bound (a corner at or behind the eye).
    Whole,
    /// Inside this rect of target pixels `(x, y, w, h)`.
    Rect(u32, u32, u32, u32),
    /// Nowhere in the viewport.
    Nothing,
}

/// Pixels of margin past an effect's projected box: the CPU's projection and
/// the GPU's need not round alike, and a fragment's pixel is the one its
/// centre falls in.
const FX_RECT_MARGIN: f32 = 2.0;

/// The rect of `viewport` (target pixels) that holds every fragment of
/// `draws` (each mesh's model-space box and clip matrix): the box's corners
/// through the matrix. A clean
/// frame's vertex stage places a corner at `mvp * position` in x and y (what
/// it changes past that, the depth, moves no pixel; the PSX-mode corner
/// rules never run on a frame with a key pass), so the projected corners of
/// the box bound the draw's pixels. An effect fragment reads the key at its
/// own pixel alone (`fx_depth`), so keys drawn inside the rect are every key
/// the frame reads.
fn fx_screen_rect(
    draws: impl Iterator<Item = (([f32; 3], [f32; 3]), Mat4)>,
    viewport: (u32, u32, u32, u32),
) -> FxRect {
    let (vx, vy, vw, vh) = viewport;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for ((lo, hi), mvp) in draws {
        if lo[0] > hi[0] {
            continue;
        }
        for k in 0..8 {
            let c = glam::Vec4::new(
                if k & 1 == 0 { lo[0] } else { hi[0] },
                if k & 2 == 0 { lo[1] } else { hi[1] },
                if k & 4 == 0 { lo[2] } else { hi[2] },
                1.0,
            );
            let p = mvp * c;
            if !p.is_finite() || p.w <= 1.0e-3 {
                return FxRect::Whole;
            }
            let (nx, ny) = (p.x / p.w, p.y / p.w);
            let px = vx as f32 + (nx * 0.5 + 0.5) * vw as f32;
            let py = vy as f32 + (0.5 - ny * 0.5) * vh as f32;
            x0 = x0.min(px);
            y0 = y0.min(py);
            x1 = x1.max(px);
            y1 = y1.max(py);
        }
    }
    let clamp_x = |v: f32| v.clamp(vx as f32, (vx + vw) as f32);
    let clamp_y = |v: f32| v.clamp(vy as f32, (vy + vh) as f32);
    let (x0, x1) = (
        clamp_x((x0 - FX_RECT_MARGIN).floor()),
        clamp_x((x1 + FX_RECT_MARGIN).ceil()),
    );
    let (y0, y1) = (
        clamp_y((y0 - FX_RECT_MARGIN).floor()),
        clamp_y((y1 + FX_RECT_MARGIN).ceil()),
    );
    if x1 <= x0 || y1 <= y0 {
        return FxRect::Nothing;
    }
    FxRect::Rect(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate(label: &str, src: &str) {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{label} failed to parse: {}", e.emit_to_string(src)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{label} failed to validate: {e:?}"));
    }

    /// The three rewritten sources build, as written, with the Android build's
    /// affine emulation, which rewrites the same entries, and under its
    /// GPU-driver guard.
    /// The key pass's scissor holds every corner an effect projects to, with
    /// its margin, and gives up on a box that reaches behind the eye.
    #[test]
    fn the_key_scissor_bounds_the_effects_on_screen() {
        // x and y pass through, w = 1 + z: a box at z = 0 sits at its own NDC.
        let mvp = Mat4::from_cols_array(&[
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, //
            0.0, 0.0, 0.0, 1.0,
        ]);
        let vp = (10, 20, 200, 100);
        let one = |lo, hi| std::iter::once(((lo, hi), mvp));
        // NDC x -0.5..0.5, y -0.5..0.5: pixels 60..160 by 45..95, margin 2.
        assert_eq!(
            fx_screen_rect(one([-0.5, -0.5, 0.0], [0.5, 0.5, 0.0]), vp),
            FxRect::Rect(58, 43, 104, 54)
        );
        // Past the right edge: clamped to the viewport.
        assert_eq!(
            fx_screen_rect(one([0.5, -0.5, 0.0], [3.0, 0.5, 0.0]), vp),
            FxRect::Rect(158, 43, 52, 54)
        );
        // Wholly off it.
        assert_eq!(
            fx_screen_rect(one([2.0, 2.0, 0.0], [3.0, 3.0, 0.0]), vp),
            FxRect::Nothing
        );
        assert_eq!(fx_screen_rect(std::iter::empty(), vp), FxRect::Nothing);
        // A corner at or behind the eye (w <= 0).
        assert_eq!(
            fx_screen_rect(one([-0.5, -0.5, -1.0], [0.5, 0.5, 0.0]), vp),
            FxRect::Whole
        );
    }

    #[test]
    fn the_stage_link_shaders_validate() {
        for (label, src) in [
            ("stage effects", fx_source()),
            ("stage keys (vram)", key_vram_source()),
            ("stage keys (colour)", key_color_source()),
        ] {
            validate(
                label,
                &crate::shaders::with_affine_emulation(src.clone(), 1),
            );
            validate(label, &src);
        }
    }

    /// PSX mode draws the ordering table itself, so no frame of it runs the
    /// pass, and neither does a frame with no stage or no effect.
    #[test]
    fn the_gate_is_closed_under_psx_mode_and_without_effects_or_a_stage() {
        let open = StageGate {
            psx_mode: false,
            stage: (1, 1),
            draws: (9, 2),
        };
        assert_eq!(open.first_effect(5), Some(5));
        for shut in [
            StageGate {
                psx_mode: true,
                ..open
            },
            StageGate {
                stage: (0, 0),
                ..open
            },
            StageGate {
                stage: (usize::MAX, usize::MAX),
                ..open
            },
        ] {
            assert_eq!(shut.first_effect(5), None);
        }
        // No effect mesh.
        assert_eq!(open.first_effect(9), None);
    }
}
