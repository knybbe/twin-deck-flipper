struct PointLight {
    pos_radius: vec4<f32>,
    color_intensity: vec4<f32>,
}

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    key_dir_inten: vec4<f32>,
    key_color_amb: vec4<f32>,
    fill_color_env: vec4<f32>,
    bg_top_exp: vec4<f32>,
    bg_bot_bloom: vec4<f32>,
    post_params: vec4<f32>,
    accent_pad: vec4<f32>,
    light_count_pad: vec4<u32>,
    sh9: array<vec4<f32>, 9>,
    lights: array<PointLight, 16>,
}

struct ObjectUniforms {
    model: mat4x4<f32>,
    normal_mat: mat4x4<f32>,
    base_color: vec4<f32>,
    pbr_params: vec4<f32>,
    emissive_clip: vec4<f32>,
    flags: vec4<f32>,
}

const PI: f32 = 3.14159265359;
const ENV_HDR_SCALE: f32 = 16.0;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped * 12.92;
    let hi = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, clamped <= vec3<f32>(0.0031308));
}

fn eval_sh9(n: vec3<f32>, sh: array<vec4<f32>, 9>) -> vec3<f32> {
    var col = sh[0].xyz * 0.282095;
    col += sh[1].xyz * (0.488603 * n.y);
    col += sh[2].xyz * (0.488603 * n.z);
    col += sh[3].xyz * (0.488603 * n.x);
    col += sh[4].xyz * (1.092548 * n.x * n.y);
    col += sh[5].xyz * (1.092548 * n.y * n.z);
    col += sh[6].xyz * (0.315392 * (3.0 * n.z * n.z - 1.0));
    col += sh[7].xyz * (1.092548 * n.x * n.z);
    col += sh[8].xyz * (0.546274 * (n.x * n.x - n.y * n.y));
    return max(col, vec3<f32>(0.0));
}

fn env_brdf_approx(f0: vec3<f32>, roughness: f32, ndv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + vec3<f32>(ab.y);
}

fn d_ggx(ndh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn g_smith_ggx(ndv: f32, ndl: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) * 0.125;
    let gv = ndv / max(ndv * (1.0 - k) + k, 1e-5);
    let gl = ndl / max(ndl * (1.0 - k) + k, 1e-5);
    return gv * gl;
}

fn fresnel_schlick(cos_t: f32, f0: vec3<f32>) -> vec3<f32> {
    let p = pow(clamp(1.0 - cos_t, 0.0, 1.0), 5.0);
    return f0 + (vec3<f32>(1.0) - f0) * p;
}

fn eval_pbr_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    metallic: f32,
    clearcoat: f32,
) -> vec3<f32> {
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 0.001);
    let h = normalize(v + l);
    let ndh = max(dot(n, h), 0.0);
    let hdv = max(dot(h, v), 0.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let r = clamp(roughness, 0.04, 1.0);
    let a = r * r;

    let d = d_ggx(ndh, a);
    let g = g_smith_ggx(ndv, ndl, r);
    let f = fresnel_schlick(hdv, f0);
    let spec = (d * g * f) / max(4.0 * ndv * ndl, 1e-4);

    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    var col = (kd * albedo / PI + spec) * radiance * ndl;

    // Optional clearcoat specular lobe (varnished maple & acrylic)
    if (clearcoat > 0.01) {
        let cc_r = 0.09;
        let cc_d = d_ggx(ndh, cc_r * cc_r);
        let cc_g = g_smith_ggx(ndv, ndl, cc_r);
        let cc_f = fresnel_schlick(hdv, vec3<f32>(0.04)).x;
        let cc_s = (cc_d * cc_g * cc_f) / max(4.0 * ndv * ndl, 1e-4);
        col += vec3<f32>(cc_s * clearcoat) * radiance * ndl;
    }
    return col;
}
