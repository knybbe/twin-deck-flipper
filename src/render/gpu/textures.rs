use crate::render::envmap::{EnvMapData, ENV_BASE_SIZE, ENV_MIPS};
use crate::render::gpu::MaterialTextures;
use crate::render::texgen::TextureSet;

fn upload_rgba8(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    data: &[u8],
    label: &str,
) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    tex
}

pub fn upload_material(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bgl: &wgpu::BindGroupLayout,
    samp: &wgpu::Sampler,
    ts: &TextureSet,
) -> MaterialTextures {
    let w = ts.width as u32;
    let h = ts.height as u32;
    let t_a = upload_rgba8(device, queue, w, h, &ts.albedo, "mat_albedo");
    let t_n = upload_rgba8(device, queue, w, h, &ts.normal, "mat_normal");
    let t_o = upload_rgba8(device, queue, w, h, &ts.orm, "mat_orm");
    let t_e = upload_rgba8(device, queue, w, h, &ts.emissive, "mat_emissive");
    let va = t_a.create_view(&wgpu::TextureViewDescriptor::default());
    let vn = t_n.create_view(&wgpu::TextureViewDescriptor::default());
    let vo = t_o.create_view(&wgpu::TextureViewDescriptor::default());
    let ve = t_e.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mat_bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&va) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&vn) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&vo) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&ve) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(samp) },
        ],
    });
    MaterialTextures {
        bind_group,
        _textures: [t_a, t_n, t_o, t_e],
    }
}

pub fn upload_fallback_material(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bgl: &wgpu::BindGroupLayout,
    samp: &wgpu::Sampler,
) -> MaterialTextures {
    let ts = TextureSet {
        width: 1,
        height: 1,
        albedo: vec![255, 255, 255, 255],
        normal: vec![128, 128, 255, 255],
        orm: vec![255, 128, 0, 0],
        emissive: vec![0, 0, 0, 255],
    };
    upload_material(device, queue, bgl, samp, &ts)
}

pub fn upload_envmap(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    env: &EnvMapData,
) -> (wgpu::Texture, wgpu::TextureView) {
    let base = ENV_BASE_SIZE as u32;
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("env_cube"),
        size: wgpu::Extent3d {
            width: base,
            height: base,
            depth_or_array_layers: 6,
        },
        mip_level_count: ENV_MIPS as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip, faces) in env.mips.iter().enumerate() {
        let size = (ENV_BASE_SIZE >> mip) as u32;
        for (face, bytes) in faces.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: mip as u32,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: face as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * size),
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            );
        }
    }
    let view = tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    (tex, view)
}
