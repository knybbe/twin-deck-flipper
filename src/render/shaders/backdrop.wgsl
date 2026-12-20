@group(0) @binding(0) var<uniform> frame: FrameUniforms;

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
    out.pos = vec4<f32>(x, y, 0.9999, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, y * 0.5 + 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let t = clamp(in.uv.y, 0.0, 1.0);
    var col = mix(frame.bg_bot_bloom.rgb, frame.bg_top_exp.rgb, t);
    // Subtle overhead studio radial sheen behind the cabinet
    let dx = (in.uv.x - 0.5) * 1.4;
    let dy = (in.uv.y - 0.56) * 1.2;
    let glow = exp(-(dx * dx + dy * dy) * 2.4);
    col += frame.fill_color_env.rgb * (glow * 0.08);
    return vec4<f32>(col, 1.0);
}
