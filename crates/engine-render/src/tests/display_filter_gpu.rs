//! The display filter's WGSL on a real device: the pipeline builds, and at
//! a whole-step scale sharp-bilinear is the nearest-neighbour magnify the
//! unfiltered native present draws, byte for byte.

use super::screen_overlay_gpu::headless_device;
use crate::renderer::display_filter::{DisplayFilter, DisplayFilterPass, FilterUniforms};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn texture(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
    let padded = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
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
    let data = buf.slice(..).get_mapped_range().expect("mapped");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h as usize {
        let s = row * padded as usize;
        out.extend_from_slice(&data[s..s + (w * 4) as usize]);
    }
    out
}

#[test]
fn sharp_bilinear_at_a_whole_step_is_the_nearest_magnify() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let (sw, sh, k) = (16u32, 12u32, 3u32);
    let src = texture(&device, sw, sh);
    let px: Vec<u8> = (0..sw * sh * 4)
        .map(|i| ((i * 97 + (i / 4) * 31) % 251) as u8 | if i % 4 == 3 { 255 } else { 0 })
        .collect();
    queue.write_texture(
        src.as_image_copy(),
        &px,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(sw * 4),
            rows_per_image: Some(sh),
        },
        wgpu::Extent3d {
            width: sw,
            height: sh,
            depth_or_array_layers: 1,
        },
    );
    let (ow, oh) = (sw * k, sh * k);
    let dst = texture(&device, ow, oh);
    let pass = DisplayFilterPass::new(&device, FORMAT);
    let src_view = src.create_view(&Default::default());
    let dst_view = dst.create_view(&Default::default());
    let u = FilterUniforms::for_frame(
        DisplayFilter::SharpBilinear,
        (sw, sh),
        (ow as f32, oh as f32),
        false,
    );
    pass.draw_for_test(&device, &queue, &src_view, &dst_view, &u);
    let got = read(&device, &queue, &dst, ow, oh);
    for y in 0..oh {
        for x in 0..ow {
            let o = ((y * ow + x) * 4) as usize;
            let i = (((y / k) * sw + x / k) * 4) as usize;
            assert_eq!(
                &got[o..o + 3],
                &px[i..i + 3],
                "window pixel ({x}, {y}) is not stage pixel ({}, {})",
                x / k,
                y / k
            );
        }
    }
    // Every other filter builds and draws a lit picture.
    for f in [
        DisplayFilter::Scanlines,
        DisplayFilter::Crt,
        DisplayFilter::Lcd,
    ] {
        let u = FilterUniforms::for_frame(f, (sw, sh), (ow as f32, oh as f32), true);
        pass.draw_for_test(&device, &queue, &src_view, &dst_view, &u);
        let got = read(&device, &queue, &dst, ow, oh);
        let lit = got
            .chunks(4)
            .filter(|p| p[..3].iter().any(|&c| c > 8))
            .count();
        assert!(lit * 2 > (ow * oh) as usize, "{f:?}: {lit} lit pixels");
    }
}
