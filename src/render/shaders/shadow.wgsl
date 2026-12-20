@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(1) @binding(0) var<uniform> obj: ObjectUniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
}

@vertex
fn vs_main(in: VsIn) -> @builtin(position) vec4<f32> {
    let wp = obj.model * vec4<f32>(in.pos, 1.0);
    return frame.light_view_proj * wp;
}
