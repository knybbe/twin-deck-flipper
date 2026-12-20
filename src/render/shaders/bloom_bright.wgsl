@group(0) @binding(0) var<uniform> frame: FrameUniforms;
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
    let col = textureSample(src_tex, src_samp, in.uv).rgb;
    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    let th = frame.post_params.x;
    let knee = 0.25;
    let contrib = clamp((luma - th + knee) / max(2.0 * knee, 1e-4), 0.0, 1.0);
    let soft = max(luma - th, 0.0) + contrib * contrib * knee * 0.5;
    let out_col = col * (soft / max(luma, 1e-4));
    return vec4<f32>(min(out_col, vec3<f32>(6.0)), 1.0);
}
