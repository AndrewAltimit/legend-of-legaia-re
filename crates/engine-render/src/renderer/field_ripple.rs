//! The field ripple (`FUN_801D7EA0`, PROT 0897): retail redraws each of the
//! frame's first 224 display rows from its own copy, stretched across the
//! row's band `x_a .. x_c` (`u 0 .. 255` over `x_a .. x_b`, then `255 ..
//! 319` over `x_b .. x_c`), and clears the rest of the row near-black.
//!
//! Here the finished 3D half (bloom, the temporal resolve and the screen
//! layers under the text excepted: those draw after) lands in an offscreen
//! input, and one pass remaps it row by row onto the target the frame goes
//! on to. The rows come from the world (`World::field_ripple_rows`) through
//! [`Renderer::set_field_ripple`]; `None` draws the frame as it always was.
//! On the PSX native target a display pixel is a target pixel and the texel
//! column is the GPU's truncated `u`; on a larger clean frame the stage's
//! scale carries the same map, continuous along the row.
//!
//! In a widened view the row's two slopes run on past `x_a` and `x_c` to the
//! view's own edges, so the margins sway with the column and the ground a
//! row clears at 4:3 shows the picture that is there.

use super::*;

/// Rows the ripple redraws (the emitter's `4 .. 0xE4` loop).
pub const RIPPLE_ROWS: usize = 224;

pub(crate) const FIELD_RIPPLE_SHADER_SRC: &str = r#"
struct RippleU {
    // The stage rect on the target: x, y, the target pixels a display
    // column and a display row span.
    vp: vec4<f32>,
    // x = 1 on the PSX native target (the GPU's truncated texel column),
    // y = the display columns a widened view shows past each side.
    mode: vec4<f32>,
    rows: array<vec4<f32>, 224>,
};
@group(0) @binding(0) var<uniform> ru: RippleU;
@group(0) @binding(1) var t_src: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let here = vec2<i32>(i32(p.x), i32(p.y));
    let dx = (p.x - ru.vp.x) / ru.vp.z;
    let dy = (p.y - ru.vp.y) / ru.vp.w;
    let row = i32(floor(dy));
    let margin = ru.mode.y;
    if (row < 0 || row >= 224 || dx < -margin || dx >= 320.0 + margin) {
        return textureLoad(t_src, here, 0);
    }
    let r = ru.rows[row];
    var x = dx;
    if (ru.mode.x > 0.5) {
        x = floor(dx);
    }
    if (margin <= 0.0 && (x < r.x || x >= r.z)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    var u: f32;
    if (x < r.y) {
        u = (x - r.x) * 255.0 / max(r.y - r.x, 1.0);
    } else {
        u = 255.0 + (x - r.y) * 64.0 / max(r.z - r.y, 1.0);
    }
    if (ru.mode.x > 0.5) {
        // Whole numbers: an `f32` quotient that should land on a texel may
        // come out a hair under it, and the floor then takes its neighbour.
        let xi = i32(x);
        let ri = vec3<i32>(r.xyz);
        if (xi < ri.y) {
            u = f32((xi - ri.x) * 255 / max(ri.y - ri.x, 1)) + 0.5;
        } else {
            u = 255.5 + f32((xi - ri.y) * 64 / max(ri.z - ri.y, 1));
        }
    }
    let first = max(i32(ru.vp.x - margin * ru.vp.z), 0);
    let past = min(i32(ru.vp.x + (320.0 + margin) * ru.vp.z), i32(textureDimensions(t_src).x));
    let sx = clamp(i32(floor(ru.vp.x + u * ru.vp.z)), first, past - 1);
    return textureLoad(t_src, vec2<i32>(sx, here.y), 0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RippleUniforms {
    vp: [f32; 4],
    mode: [f32; 4],
    rows: [[f32; 4]; RIPPLE_ROWS],
}

/// The pass's GPU resources, built on the first frame it runs.
pub(crate) struct FieldRipplePass {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    ubuf: wgpu::Buffer,
    format: wgpu::TextureFormat,
    target: Option<((u32, u32), wgpu::TextureView, wgpu::BindGroup)>,
}

impl FieldRipplePass {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("field ripple shader"),
            source: wgpu::ShaderSource::Wgsl(FIELD_RIPPLE_SHADER_SRC.into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("field ripple bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("field ripple layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = super::pipes::create_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("field ripple pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            },
        );
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("field ripple uniforms"),
            size: std::mem::size_of::<RippleUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            bgl,
            ubuf,
            format,
            target: None,
        }
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        u: &RippleUniforms,
    ) -> wgpu::TextureView {
        if self.target.as_ref().is_none_or(|t| t.0 != size) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("field ripple input"),
                size: wgpu::Extent3d {
                    width: size.0.max(1),
                    height: size.1.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("field ripple bg"),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                ],
            });
            self.target = Some((size, view, bg));
        }
        queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(u));
        self.target
            .as_ref()
            .map(|t| t.1.clone())
            .expect("just built")
    }

    fn encode(&self, enc: &mut wgpu::CommandEncoder, out: &wgpu::TextureView) {
        let Some((_, _, bg)) = self.target.as_ref() else {
            return;
        };
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("field ripple pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: super::gpu_time::pass("field ripple pass"),
        });
        rp.set_pipeline(&self.pipeline);
        rp.set_bind_group(0, bg, &[]);
        rp.draw(0..3, 0..1);
    }
}

impl Renderer {
    /// The field ripple's band extents this frame, `(x_a, x_b, x_c)` for each
    /// of the first 224 display rows (`World::field_ripple_rows`), or `None`
    /// to draw the frame unwarped. See the module docs.
    pub fn set_field_ripple(&self, rows: Option<&[[i16; 3]]>) {
        *self.field_ripple_rows.borrow_mut() = rows.map(<[_]>::to_vec);
    }

    /// The offscreen input the scene half lands in while the ripple is up,
    /// staging the pass. `None` otherwise.
    pub(super) fn field_ripple_scene_target(&self) -> Option<wgpu::TextureView> {
        let rows = self.field_ripple_rows.borrow();
        let rows = rows.as_ref()?;
        let size = self.target_size();
        let (x, y, w, h) = self
            .stage_viewport
            .get()
            .or_else(|| self.drawn_scene_viewport())
            .unwrap_or((0, 0, size.0, size.1));
        // A widened scene rect's columns past the stage.
        let margin = self.drawn_scene_viewport().map_or(0.0, |(_, _, sw, _)| {
            (sw as f32 - w as f32).max(0.0) / 2.0 * 320.0 / w as f32
        });
        let mut u = RippleUniforms {
            vp: [x as f32, y as f32, w as f32 / 320.0, h as f32 / 240.0],
            mode: [
                if self.native.is_some() && self.psx_mode.get() {
                    1.0
                } else {
                    0.0
                },
                margin,
                0.0,
                0.0,
            ],
            rows: [[0.0; 4]; RIPPLE_ROWS],
        };
        for (d, r) in u.rows.iter_mut().zip(rows.iter()) {
            *d = [f32::from(r[0]), f32::from(r[1]), f32::from(r[2]), 0.0];
        }
        let mut slot = self.field_ripple_pass.borrow_mut();
        let pass = slot.get_or_insert_with(|| FieldRipplePass::new(&self.device, self.view_format));
        Some(pass.prepare(&self.device, &self.queue, size, &u))
    }

    /// Encode the ripple from the staged input onto `out`.
    pub(super) fn encode_field_ripple(
        &self,
        enc: &mut wgpu::CommandEncoder,
        out: &wgpu::TextureView,
    ) {
        if let Some(pass) = self.field_ripple_pass.borrow().as_ref() {
            pass.encode(enc, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_ripple_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(FIELD_RIPPLE_SHADER_SRC)
            .unwrap_or_else(|e| panic!("field ripple shader failed to parse: {e:?}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("field ripple shader failed to validate: {e:?}"));
    }

    #[test]
    fn uniform_block_matches_the_wgsl_struct() {
        assert_eq!(
            std::mem::size_of::<RippleUniforms>(),
            16 * (2 + RIPPLE_ROWS)
        );
    }
}
