struct BlurParams {
    dir_texel: vec4<f32>, // xy = direction * texel_size
}

@group(0) @binding(0) var<uniform> params: BlurParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var src_samp: sampler;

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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let step_uv = params.dir_texel.xy;
    // Tight crisp arcade halo kernel (avoids broad hazy fog over the playfield!)
    var acc = textureSample(src_tex, src_samp, in.uv).rgb * 0.30;
    acc += textureSample(src_tex, src_samp, in.uv + step_uv * 0.95).rgb * 0.27;
    acc += textureSample(src_tex, src_samp, in.uv - step_uv * 0.95).rgb * 0.27;
    acc += textureSample(src_tex, src_samp, in.uv + step_uv * 2.10).rgb * 0.08;
    acc += textureSample(src_tex, src_samp, in.uv - step_uv * 2.10).rgb * 0.08;
    return vec4<f32>(acc, 1.0);
}
