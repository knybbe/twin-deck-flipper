use crate::tables::TableId;
use glam::Vec3;

pub const ENV_BASE_SIZE: usize = 64;
pub const ENV_MIPS: usize = 5; // 64, 32, 16, 8, 4
pub const ENV_HDR_SCALE: f32 = 16.0;

#[derive(Clone, Debug)]
pub struct EnvMapData {
    /// 5 mip levels, each with 6 faces (+X, -X, +Y, -Y, +Z, -Z) of RGBA8 encoded as sqrt(clamp(c,0,16)/16).
    pub mips: Vec<[Vec<u8>; 6]>,
    /// Precomputed SH9 irradiance coefficients (linear RGB, scaled by A_l / pi).
    pub sh9: [[f32; 4]; 9],
}

fn face_dir(face: usize, u: f32, v: f32) -> Vec3 {
    // u, v in [-1, 1], matches standard WebGPU/OpenGL cubemap face orientations
    let d = match face {
        0 => Vec3::new(1.0, -v, -u),  // +X
        1 => Vec3::new(-1.0, -v, u),  // -X
        2 => Vec3::new(u, 1.0, v),    // +Y
        3 => Vec3::new(u, -1.0, -v),  // -Y
        4 => Vec3::new(u, -v, 1.0),   // +Z
        _ => Vec3::new(-u, -v, -1.0), // -Z
    };
    d.normalize()
}

/// Evaluate synthetic pinball gallery HDR environment lighting in world space (Z-up!).
fn eval_env(dir: Vec3, table: TableId, is_dark: bool) -> Vec3 {
    let z = dir.z;
    let y = dir.y;
    let x = dir.x;

    let (accent, warm_bounce) = match table {
        TableId::SaunaFrost => (Vec3::new(0.40, 0.90, 1.0), Vec3::new(0.55, 0.30, 0.16)),
        TableId::OrbitalFoundry => (Vec3::new(0.05, 0.90, 1.0), Vec3::new(0.32, 0.36, 0.42)),
        TableId::ArchipelagoExpress => (Vec3::new(1.0, 0.80, 0.38), Vec3::new(0.55, 0.38, 0.22)),
        TableId::CanyonVault => (Vec3::new(1.0, 0.82, 0.28), Vec3::new(0.45, 0.25, 0.15)),
    };

    let mut col = if is_dark {
        if z >= 0.0 {
            // Moody arcade ceiling gradient
            Vec3::new(0.035, 0.045, 0.085).lerp(Vec3::new(0.09, 0.11, 0.17), z.powf(0.6))
        } else {
            // Reflected playfield bounce from below
            warm_bounce * (0.28 + 0.35 * (-z))
        }
    } else if z >= 0.0 {
        // Bright daylight gallery room
        Vec3::new(0.62, 0.68, 0.78).lerp(Vec3::new(1.15, 1.22, 1.32), z.powf(0.55))
    } else {
        warm_bounce * 0.45 + Vec3::splat(0.18)
    };

    // High-contrast overhead pinball studio softboxes (create gleaming streaks on chrome balls & rails!)
    let softbox = |cx: f32, cy: f32, sx: f32, sy: f32, intensity: f32, tint: Vec3| -> Vec3 {
        if z <= 0.12 {
            return Vec3::ZERO;
        }
        let px = x / z;
        let py = y / z;
        let dx = ((px - cx) / sx).abs();
        let dy = ((py - cy) / sy).abs();
        let box_mask = (1.0 - smoothstep(0.68, 1.0, dx)) * (1.0 - smoothstep(0.68, 1.0, dy));
        tint * (intensity * box_mask)
    };

    let boost = if is_dark { 0.55 } else { 0.45 };
    // Two long parallel ceiling strip lights above the cabinet (crisp highlights without blowing out siderails!)
    col += softbox(-0.55, 0.15, 0.16, 1.25, 8.0 * boost, Vec3::new(1.0, 0.96, 0.90));
    col += softbox(0.55, 0.15, 0.16, 1.25, 7.2 * boost, Vec3::new(0.90, 0.96, 1.0));
    // Crisp central key softbox for vivid pinball ball specular dot
    col += softbox(-0.18, -0.32, 0.24, 0.24, 10.5 * boost, Vec3::new(1.0, 0.98, 0.92));
    // Accent neon rim tubes on the sides
    col += softbox(-1.35, 0.3, 0.18, 1.6, 4.2, accent);
    col += softbox(1.35, 0.3, 0.18, 1.6, 3.8, accent);
    // Warm backglass glow reflected near +Y horizon
    let back_glow = ((y - 0.55).max(0.0) * (1.0 - (z - 0.25).abs().min(1.0))).powf(2.0);
    col += accent * (back_glow * if is_dark { 3.2 } else { 1.2 });

    // Subtle side wall light windows in light mode
    if !is_dark && x.abs() > 0.65 && z > -0.1 && z < 0.45 {
        let win = (1.0 - smoothstep(0.45, 0.95, y.abs())).max(0.0);
        col += Vec3::new(2.2, 2.3, 2.5) * win;
    }

    col.max(Vec3::ZERO)
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn encode_hdr_rgba8(c: Vec3) -> [u8; 4] {
    let enc = |v: f32| -> u8 {
        let norm = (v.max(0.0) / ENV_HDR_SCALE).min(1.0).sqrt();
        (norm * 255.0 + 0.5).clamp(0.0, 255.0) as u8
    };
    [enc(c.x), enc(c.y), enc(c.z), 255]
}

fn tangent_basis(n: Vec3) -> (Vec3, Vec3) {
    let up = if n.z.abs() < 0.999 { Vec3::Z } else { Vec3::X };
    let t = up.cross(n).normalize();
    let b = n.cross(t);
    (t, b)
}

impl EnvMapData {
    pub fn generate(table: TableId, is_dark: bool) -> Self {
        let mut mips = Vec::with_capacity(ENV_MIPS);

        // Compute base mip (64x64 per face) and also accumulate SH9 irradiance
        let mut sh = [Vec3::ZERO; 9];
        let mut weight_sum = 0.0f32;
        let base_size = ENV_BASE_SIZE;
        let mut base_hdr: [Vec<Vec3>; 6] = core::array::from_fn(|_| vec![Vec3::ZERO; base_size * base_size]);
        let mut base_rgba: [Vec<u8>; 6] = core::array::from_fn(|_| vec![0u8; base_size * base_size * 4]);

        for face in 0..6 {
            for y in 0..base_size {
                let v = (y as f32 + 0.5) / base_size as f32 * 2.0 - 1.0;
                for x in 0..base_size {
                    let u = (x as f32 + 0.5) / base_size as f32 * 2.0 - 1.0;
                    let d = face_dir(face, u, v);
                    let c = eval_env(d, table, is_dark);
                    let idx = y * base_size + x;
                    base_hdr[face][idx] = c;
                    let p = encode_hdr_rgba8(c);
                    base_rgba[face][idx * 4..idx * 4 + 4].copy_from_slice(&p);

                    // Solid angle Jacobian weight for cubemap texel
                    let tmp = 1.0 + u * u + v * v;
                    let w = 4.0 / (tmp.sqrt() * tmp);
                    weight_sum += w;
                    let cw = c * w;
                    // Real spherical harmonics basis (Ramamoorthi & Hanrahan)
                    sh[0] += cw * 0.282095;
                    sh[1] += cw * (0.488603 * d.y);
                    sh[2] += cw * (0.488603 * d.z);
                    sh[3] += cw * (0.488603 * d.x);
                    sh[4] += cw * (1.092548 * d.x * d.y);
                    sh[5] += cw * (1.092548 * d.y * d.z);
                    sh[6] += cw * (0.315392 * (3.0 * d.z * d.z - 1.0));
                    sh[7] += cw * (1.092548 * d.x * d.z);
                    sh[8] += cw * (0.546274 * (d.x * d.x - d.y * d.y));
                }
            }
        }
        mips.push(base_rgba);

        let inv_sum = 4.0 * core::f32::consts::PI / weight_sum.max(1e-4);
        // Bake cosine-lobe irradiance factors so shader just dots basis * sh9
        let a0 = 0.886227 * inv_sum; // pi * 0.282095
        let a1 = 1.023328 * inv_sum; // (2pi/3) * 0.488603
        let a2 = 0.858086 * inv_sum; // (pi/4) * 1.092548
        let a2z = 0.247708 * inv_sum;
        let a2x = 0.429043 * inv_sum;
        let sh9 = [
            [sh[0].x * a0, sh[0].y * a0, sh[0].z * a0, 0.0],
            [sh[1].x * a1, sh[1].y * a1, sh[1].z * a1, 0.0],
            [sh[2].x * a1, sh[2].y * a1, sh[2].z * a1, 0.0],
            [sh[3].x * a1, sh[3].y * a1, sh[3].z * a1, 0.0],
            [sh[4].x * a2, sh[4].y * a2, sh[4].z * a2, 0.0],
            [sh[5].x * a2, sh[5].y * a2, sh[5].z * a2, 0.0],
            [sh[6].x * a2z, sh[6].y * a2z, sh[6].z * a2z, 0.0],
            [sh[7].x * a2, sh[7].y * a2, sh[7].z * a2, 0.0],
            [sh[8].x * a2x, sh[8].y * a2x, sh[8].z * a2x, 0.0],
        ];

        // Prefilter roughness mips 1..ENV_MIPS via compact GGX importance sampling (20 taps/texel)
        for mip in 1..ENV_MIPS {
            let size = base_size >> mip;
            let roughness = mip as f32 / (ENV_MIPS - 1) as f32;
            let a = (roughness * roughness).max(0.02);
            let a2 = a * a;
            let mut faces: [Vec<u8>; 6] = core::array::from_fn(|_| vec![0u8; size * size * 4]);
            let samples = 20usize;

            for (face, face_buf) in faces.iter_mut().enumerate() {
                for y in 0..size {
                    let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                    for x in 0..size {
                        let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                        let n = face_dir(face, u, v);
                        let (t, b) = tangent_basis(n);
                        let mut acc = Vec3::ZERO;
                        let mut wsum = 0.0f32;
                        for s in 0..samples {
                            let xi1 = (s as f32 + 0.5) / samples as f32;
                            let xi2 = radical_inverse_vdc(s as u32);
                            let phi = core::f32::consts::TAU * xi2;
                            let cos_t = ((1.0 - xi1) / (1.0 + (a2 - 1.0) * xi1)).sqrt();
                            let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
                            let h = (t * (phi.cos() * sin_t) + b * (phi.sin() * sin_t) + n * cos_t).normalize();
                            let l = (h * (2.0 * n.dot(h)) - n).normalize();
                            let ndl = n.dot(l);
                            if ndl > 0.0 {
                                acc += eval_env(l, table, is_dark) * ndl;
                                wsum += ndl;
                            }
                        }
                        let col = if wsum > 1e-4 { acc / wsum } else { Vec3::ZERO };
                        let p = encode_hdr_rgba8(col);
                        let idx = (y * size + x) * 4;
                        face_buf[idx..idx + 4].copy_from_slice(&p);
                    }
                }
            }
            mips.push(faces);
        }

        Self { mips, sh9 }
    }
}

fn radical_inverse_vdc(mut bits: u32) -> f32 {
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);
    bits as f32 * 2.328_306_4e-10
}
