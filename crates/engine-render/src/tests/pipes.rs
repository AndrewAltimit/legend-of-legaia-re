//! Deferred render pipelines: a pipeline declared to [`Pipes`] is built by
//! its first use, or by the warm-up thread, never at declaration.

use super::screen_overlay_gpu::headless_device;
use crate::renderer::pipes::{Pipe, Pipes};

fn declare(pipes: &mut Pipes, device: &wgpu::Device) -> Pipe {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pipes test shader"),
        source: wgpu::ShaderSource::Wgsl(
            "@vertex fn vs_main() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0); }
             @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }"
                .into(),
        ),
    });
    pipes.defer("pipes test pipeline", move |device, cache| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pipes test pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache,
        })
    })
}

fn finish(pipes: Pipes, warm: bool) -> crate::renderer::pipes::PipeKeeper {
    let info = wgpu::AdapterInfo::new(wgpu::DeviceType::Other, wgpu::Backend::Noop);
    let format = wgpu::TextureFormat::Bgra8Unorm;
    pipes.finish(&info, format, "test adapter", warm, false)
}

#[test]
fn a_lazy_pipeline_is_built_by_its_first_use_only() {
    let Some((device, _)) = headless_device() else {
        return;
    };
    let mut pipes = Pipes::new(
        &device,
        &wgpu::AdapterInfo::new(wgpu::DeviceType::Other, wgpu::Backend::Noop),
    );
    let a = declare(&mut pipes, &device);
    let b = declare(&mut pipes, &device);
    let _keeper = finish(pipes, false);
    assert!(!a.is_built() && !b.is_built());
    let _: &wgpu::RenderPipeline = &a;
    assert!(a.is_built());
    assert!(
        !b.is_built(),
        "no warm-up: an unused pipeline stays unbuilt"
    );
}

#[test]
fn the_warm_up_builds_every_declared_pipeline() {
    let Some((device, _)) = headless_device() else {
        return;
    };
    let mut pipes = Pipes::new(
        &device,
        &wgpu::AdapterInfo::new(wgpu::DeviceType::Other, wgpu::Backend::Noop),
    );
    let all: Vec<Pipe> = (0..3).map(|_| declare(&mut pipes, &device)).collect();
    let _keeper = finish(pipes, true);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !all.iter().all(Pipe::is_built) {
        assert!(std::time::Instant::now() < deadline, "warm-up stalled");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
