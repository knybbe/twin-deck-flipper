@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var lin_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var x = -1.0;
    var y = -1.0;
    if (vid == 1u) {
        x = 3.0;
    } else if (vid == 2u) {
        y = 3.0;
    }
    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let scene_col = textureSample(scene_tex, lin_samp, in.uv).rgb;
    let bloom_col = textureSample(bloom_tex, lin_samp, in.uv).rgb;
    let hdr = (scene_col + bloom_col * frame.bg_bot_bloom.w) * frame.bg_top_exp.w;

    // ACES Filmic tonemapping
    var mapped = aces_filmic(hdr);

    // Subtle edge vignette to focus eye on cabinet
    let vc = in.uv - vec2<f32>(0.5);
    let vig = clamp(1.0 - dot(vc, vc) * 0.35, 0.72, 1.0);
    mapped = mapped * vig;

    // Encode sRGB manually only when swapchain surface format is non-sRGB
    if (frame.post_params.z > 0.5) {
        mapped = linear_to_srgb(mapped);
    }
    return vec4<f32>(mapped, 1.0);
}
