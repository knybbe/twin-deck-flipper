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
    let uv = in.uv;
    let accent = frame.accent_pad.rgb;
    let fill = frame.fill_color_env.rgb;

    // Moody arcade-room darkness kept dark in BOTH light and dark HUD themes (§3.2)
    var col = mix(frame.bg_bot_bloom.rgb, frame.bg_top_exp.rgb, clamp(uv.y, 0.0, 1.0));

    // Faint neighbouring-cabinet bokeh glow orbs tinted by table accent palette
    let d1 = length((uv - vec2<f32>(0.10, 0.62)) * vec2<f32>(1.6, 1.0));
    let d2 = length((uv - vec2<f32>(0.91, 0.58)) * vec2<f32>(1.6, 1.0));
    let d3 = length((uv - vec2<f32>(0.18, 0.30)) * vec2<f32>(2.2, 1.4));
    let d4 = length((uv - vec2<f32>(0.83, 0.28)) * vec2<f32>(2.2, 1.4));
    let b1 = exp(-d1 * d1 * 18.0) * 0.14;
    let b2 = exp(-d2 * d2 * 18.0) * 0.12;
    let b3 = exp(-d3 * d3 * 24.0) * 0.08;
    let b4 = exp(-d4 * d4 * 24.0) * 0.07;
    col += accent * (b1 + b4) + fill * (b2 + b3);

    // Subtle glossy arcade floor reflection band along the lower third
    let floor_mask = smoothstep(0.32, 0.0, uv.y);
    let stripe = exp(-pow((uv.x - 0.5) * 2.1, 2.0));
    col += accent * (floor_mask * stripe * 0.055);
    col += vec3<f32>(0.012, 0.014, 0.022) * floor_mask;

    // Crisp outer vignette keeping focus locked onto the lit cabinet
    let vdx = (uv.x - 0.5) * 1.45;
    let vdy = (uv.y - 0.5) * 1.35;
    let vig = clamp(1.0 - (vdx * vdx + vdy * vdy) * 0.52, 0.22, 1.0);
    col *= vig;

    return vec4<f32>(col, 1.0);
}
