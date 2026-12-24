//! A host's own picture over the finished frame: the on-screen controls of a
//! touch device (`legaia-engine-touch`).
//!
//! It draws straight onto the presented image, in window pixels, after the
//! native target is magnified and the display filter has run, so the controls
//! stay sharp under the 320x240 PSX mode and no filter bends them. A capture
//! ([`Renderer::capture_rgba`]) does not include it. Nothing set, no pass.

use super::*;

/// One textured rectangle: `dst` in window pixels and `src` in image pixels,
/// each `x, y, w, h`; the tint's colour is added to the image, its alpha
/// multiplies it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowOverlayQuad {
    pub dst: [f32; 4],
    pub src: [f32; 4],
    pub tint: [f32; 4],
}

pub(super) struct WindowOverlayPass {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    image: (f32, f32),
    quads: Vec<WindowOverlayQuad>,
    instances: wgpu::Buffer,
}

/// The instance buffer's room: twice what the touch controls use.
const MAX_QUADS: usize = 32;
const INSTANCE_STRIDE: u64 = 48;

const SHADER: &str = r#"
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;
struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
};
@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) dst: vec4<f32>,
      @location(1) src: vec4<f32>, @location(2) tint: vec4<f32>) -> Out {
    let c = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    var o: Out;
    o.pos = vec4<f32>(dst.xy + c * dst.zw, 0.0, 1.0);
    o.uv = src.xy + c * src.zw;
    o.tint = tint;
    return o;
}
@fragment
fn fs(v: Out) -> @location(0) vec4<f32> {
    let t = textureSample(image, image_sampler, v.uv);
    return vec4<f32>(min(t.rgb + v.tint.rgb, vec3<f32>(1.0)), t.a * v.tint.a);
}
"#;

impl Renderer {
    /// Set the overlay's image (straight-alpha RGBA). Its quads start empty.
    pub fn set_window_overlay_image(&self, width: u32, height: u32, rgba: &[u8]) {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("window overlay image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            size,
        );
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("window overlay shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let pipeline = super::pipes::create_pipeline(
            &self.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("window overlay pipeline"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: INSTANCE_STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.view_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            },
        );
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("window overlay sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("window overlay"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("window overlay instances"),
            size: MAX_QUADS as u64 * INSTANCE_STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        *self.window_overlay.borrow_mut() = Some(WindowOverlayPass {
            pipeline,
            bind_group,
            image: (width as f32, height as f32),
            quads: Vec::new(),
            instances,
        });
    }

    /// Draw `quads` over every frame from now on; empty draws nothing.
    pub fn set_window_overlay_quads(&self, quads: Vec<WindowOverlayQuad>) {
        if let Some(o) = self.window_overlay.borrow_mut().as_mut() {
            o.quads = quads;
            o.quads.truncate(MAX_QUADS);
        }
    }

    pub(super) fn draw_window_overlay(&self, view: &wgpu::TextureView) {
        let overlay = self.window_overlay.borrow();
        let Some(o) = overlay.as_ref().filter(|o| !o.quads.is_empty()) else {
            return;
        };
        let (sw, sh) = (self.config.width as f32, self.config.height as f32);
        let data: Vec<[f32; 12]> = o
            .quads
            .iter()
            .map(|q| instance(q, (sw, sh), o.image))
            .collect();
        self.queue
            .write_buffer(&o.instances, 0, bytemuck::cast_slice(&data));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("window overlay pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: super::gpu_time::pass("window overlay pass"),
            });
            rp.set_pipeline(&o.pipeline);
            rp.set_bind_group(0, &o.bind_group, &[]);
            rp.set_vertex_buffer(0, o.instances.slice(..));
            rp.draw(0..4, 0..data.len() as u32);
        }
        self.submit(std::iter::once(enc.finish()));
    }
}

/// A quad as the shader takes it: the window rect in clip space (the height
/// negative, since clip Y points up), the image rect in UV, the tint.
fn instance(q: &WindowOverlayQuad, (sw, sh): (f32, f32), (iw, ih): (f32, f32)) -> [f32; 12] {
    let [x, y, w, h] = q.dst;
    let [u, v, uw, vh] = q.src;
    let [r, g, b, a] = q.tint;
    [
        x / sw * 2.0 - 1.0,
        1.0 - y / sh * 2.0,
        w / sw * 2.0,
        -h / sh * 2.0,
        u / iw,
        v / ih,
        uw / iw,
        vh / ih,
        r,
        g,
        b,
        a,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_rect_lands_on_its_clip_corners() {
        let q = WindowOverlayQuad {
            dst: [50.0, 25.0, 50.0, 25.0],
            src: [0.0, 8.0, 16.0, 8.0],
            tint: [0.0, 0.0, 0.0, 0.5],
        };
        let i = instance(&q, (100.0, 100.0), (16.0, 16.0));
        assert_eq!(i[..4], [0.0, 0.5, 1.0, -0.5]);
        assert_eq!(i[4..8], [0.0, 0.5, 1.0, 0.5]);
        assert_eq!(i[11], 0.5);
    }
}
