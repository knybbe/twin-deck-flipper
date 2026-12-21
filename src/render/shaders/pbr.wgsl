@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;
@group(0) @binding(3) var env_cube: texture_cube<f32>;
@group(0) @binding(4) var env_samp: sampler;

@group(1) @binding(0) var<uniform> obj: ObjectUniforms;

@group(2) @binding(0) var tex_albedo: texture_2d<f32>;
@group(2) @binding(1) var tex_normal: texture_2d<f32>;
@group(2) @binding(2) var tex_orm: texture_2d<f32>;
@group(2) @binding(3) var tex_emissive: texture_2d<f32>;
@group(2) @binding(4) var tex_samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
}

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_n: vec3<f32>,
    @location(2) world_t: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) table_z: f32,
    @location(5) shadow_pos: vec4<f32>,
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let wp = obj.model * vec4<f32>(in.pos, 1.0);
    out.clip_pos = frame.view_proj * wp;
    out.world_pos = wp.xyz;
    out.world_n = normalize((obj.normal_mat * vec4<f32>(in.normal, 0.0)).xyz);
    out.world_t = normalize((obj.model * vec4<f32>(in.tangent.xyz, 0.0)).xyz);
    out.uv = in.uv;
    out.table_z = in.pos.z;
    out.shadow_pos = frame.light_view_proj * wp;
    return out;
}

fn sample_shadow_pcf(shadow_pos: vec4<f32>, bias: f32) -> f32 {
    let ndc = shadow_pos.xyz / max(shadow_pos.w, 1e-4);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let in_b = f32(uv.x >= 0.005 && uv.x <= 0.995 && uv.y >= 0.005 && uv.y <= 0.995 && ndc.z >= 0.0 && ndc.z <= 1.0);
    let cuv = clamp(uv, vec2<f32>(0.002), vec2<f32>(0.998));
    let cz = clamp(ndc.z - bias, 0.0, 1.0);
    let texel = 1.0 / 1024.0;

    // Unconditional 3x3 PCF (WebGPU uniform control flow + GLSL ES 3.00 safe)
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let off = vec2<f32>(f32(x), f32(y)) * texel;
            sum += textureSampleCompare(shadow_map, shadow_samp, cuv + off, cz);
        }
    }
    let pcf = sum / 9.0;
    return mix(1.0, pcf, in_b);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (in.table_z < obj.emissive_clip.w) {
        discard;
    }
    // Unlit soft contact shadow disc directly beneath each chrome ball
    if (obj.flags.w < -0.5) {
        let d = length(in.uv - vec2<f32>(0.5)) * 2.0;
        let soft = pow(clamp(1.0 - d, 0.0, 1.0), 2.1);
        return vec4<f32>(0.0, 0.0, 0.0, obj.base_color.a * soft);
    }

    let tex_mode = obj.flags.x;
    let use_tex = tex_mode > 0.5;

    let a_smp = textureSample(tex_albedo, tex_samp, in.uv);
    let n_smp = textureSample(tex_normal, tex_samp, in.uv).xyz * 2.0 - vec3<f32>(1.0);
    let orm_smp = textureSample(tex_orm, tex_samp, in.uv);
    let e_smp = textureSample(tex_emissive, tex_samp, in.uv).rgb;

    var albedo = obj.base_color.rgb;
    var alpha = obj.base_color.a;
    var ao = 1.0;
    var roughness = obj.pbr_params.x;
    var metallic = obj.pbr_params.y;
    var clearcoat = obj.pbr_params.z;
    var emissive = obj.emissive_clip.rgb;

    if (use_tex) {
        albedo = albedo * srgb_to_linear(a_smp.rgb);
        if (tex_mode > 1.5 && tex_mode < 2.5) {
            // Crystal-clear acrylic Upper Deck plate (0.12-0.16 center alpha, bold glowing edges)
            alpha = clamp(a_smp.a, 0.11, 0.90);
        }
        ao = orm_smp.r;
        roughness = orm_smp.g;
        metallic = orm_smp.b;
        clearcoat = max(clearcoat, orm_smp.a);
        emissive = emissive + srgb_to_linear(e_smp) * (1.85 * frame.post_params.w);
    }

    // Safe tangent-space normal construction
    var n = normalize(in.world_n);
    if (use_tex) {
        let t_raw = in.world_t - n * dot(in.world_t, n);
        let t_len = length(t_raw);
        if (t_len > 1e-4) {
            let t = t_raw / t_len;
            let b = normalize(cross(n, t));
            n = normalize(t * n_smp.x + b * n_smp.y + n * max(n_smp.z, 0.15));
        }
    }

    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let ndv = max(dot(n, v), 0.001);

    // Directional shadow-mapped key light
    let key_l = normalize(frame.key_dir_inten.xyz);
    let key_rad = frame.key_color_amb.rgb * frame.key_dir_inten.w;
    let bias = max(frame.post_params.y * (1.0 - max(dot(n, key_l), 0.0)), 0.0008);
    let shadow = sample_shadow_pcf(in.shadow_pos, bias);
    var color = eval_pbr_light(n, v, key_l, key_rad, albedo, roughness, metallic, clearcoat) * shadow;

    // Soft cool/warm sky fill light (no shadow)
    let fill_l = normalize(vec3<f32>(0.55, 0.65, 0.52));
    color += eval_pbr_light(n, v, fill_l, frame.fill_color_env.rgb * 0.55, albedo, roughness, metallic, 0.0);

    // Dynamic point lights (up to 16 from uniform buffer)
    let l_count = min(frame.light_count_pad.x, 16u);
    for (var i = 0u; i < 16u; i = i + 1u) {
        if (i >= l_count) {
            break;
        }
        let pl = frame.lights[i];
        let to_l = pl.pos_radius.xyz - in.world_pos;
        let dist_sq = dot(to_l, to_l);
        let rad = max(pl.pos_radius.w, 0.05);
        let rad_sq = rad * rad;
        if (dist_sq < rad_sq) {
            let dist = sqrt(max(dist_sq, 1e-5));
            let l_dir = to_l / dist;
            let norm_d = dist_sq / rad_sq;
            let win = clamp(1.0 - norm_d * norm_d, 0.0, 1.0);
            let atten = (win * win) / (dist_sq + 0.035);
            let l_rad = pl.color_intensity.rgb * (pl.color_intensity.w * atten * 0.14);
            color += eval_pbr_light(n, v, l_dir, l_rad, albedo, roughness, metallic, clearcoat);
        }
    }

    // IBL: SH9 diffuse irradiance + GGX-prefiltered HDR environment cubemap reflection
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let kd_ibl = (vec3<f32>(1.0) - env_brdf_approx(f0, roughness, ndv)) * (1.0 - metallic);
    let irrad = eval_sh9(n, frame.sh9);
    let diffuse_ibl = kd_ibl * albedo * irrad * frame.key_color_amb.w * ao * 0.22;

    let r_vec = reflect(-v, n);
    let mip = clamp(roughness, 0.0, 1.0) * 4.0;
    let env_enc = textureSampleLevel(env_cube, env_samp, r_vec, mip).rgb;
    let env_hdr = env_enc * env_enc * ENV_HDR_SCALE;
    let spec_ibl = env_hdr * env_brdf_approx(f0, roughness, ndv) * frame.fill_color_env.w * ao * (0.45 + 0.55 * frame.post_params.w);

    color += diffuse_ibl + spec_ibl + emissive;

    // Fresnel glass rim glow for translucent acrylic upper deck & ramps
    let fresnel_glass = obj.flags.y;
    if (fresnel_glass > 0.01) {
        let rim = pow(clamp(1.0 - ndv, 0.0, 1.0), 3.4) * fresnel_glass;
        color += obj.base_color.rgb * rim * 0.45;
        alpha = clamp(alpha + rim * 0.30, 0.03, 0.85);
    }

    return vec4<f32>(max(color, vec3<f32>(0.0)), alpha);
}
