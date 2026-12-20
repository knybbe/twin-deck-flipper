use crate::render::texgen::noise::{fbm2, hash2, mix3, smoothstep};
use crate::render::texgen::raster::{sd_segment, set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    let strata: [[f32; 3]; 6] = [
        [0.62, 0.28, 0.14], // rust
        [0.76, 0.40, 0.22], // terracotta
        [0.84, 0.58, 0.34], // ochre
        [0.52, 0.22, 0.12], // sienna
        [0.88, 0.74, 0.54], // dust
        [0.68, 0.36, 0.18], // canyon red
    ];
    let felt_a = [0.09, 0.36, 0.26];
    let felt_b = [0.14, 0.48, 0.34];
    let brass = [0.78, 0.56, 0.18];
    let gold = [1.0, 0.82, 0.26];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            // Warped terracotta canyon strata bands
            let warp = fbm2(nx * 4.5, wy * 3.0, seed, 3) * 0.28;
            let band_pos = ((wy + warp) * 7.5).rem_euclid(6.0);
            let bi = band_pos.floor() as usize % 6;
            let bi2 = (bi + 1) % 6;
            let bf = smoothstep(0.35, 0.65, band_pos.fract());
            let crack_n = fbm2(nx * 22.0, wy * 22.0, seed ^ 0xCA47, 2);
            let mut rgb = mix3(strata[bi], strata[bi2], bf);
            rgb = [
                rgb[0] * (0.82 + 0.25 * crack_n),
                rgb[1] * (0.82 + 0.25 * crack_n),
                rgb[2] * (0.82 + 0.25 * crack_n),
            ];
            let mut rough = 0.68;
            let mut met = 0.02;
            let mut cc = 0.10;
            let mut hv = 0.46 + crack_n * 0.24;
            let mut em = [0.0; 3];

            // Inset emerald billiard felt panels framed in riveted brass
            let fd = ((nx - 0.45).powi(2) * 1.6 + (wy - 1.38).powi(2)).sqrt();
            if fd < 0.27 {
                let fibre = hash2(x as i32, y as i32, seed ^ 0xFE17);
                rgb = mix3(felt_a, felt_b, fibre * 0.55 + crack_n * 0.45);
                rough = 0.94;
                met = 0.0;
                cc = 0.0;
                hv = 0.44 + fibre * 0.08;
                if fd > 0.246 {
                    // Beveled brass inlay ring
                    rgb = brass;
                    rough = 0.26;
                    met = 0.94;
                    hv = 0.66;
                }
            }

            // Winding mine-cart track art along left orbit and curving down center-left
            let rail_l = sd_segment(nx, wy, 0.052, 0.96, 0.052, 1.36)
                .min(sd_segment(nx, wy, 0.052, 1.36, 0.22, 1.56));
            let rail_r = sd_segment(nx, wy, 0.072, 0.96, 0.072, 1.36)
                .min(sd_segment(nx, wy, 0.072, 1.36, 0.24, 1.56));
            if rail_l < 0.004 || rail_r < 0.004 {
                rgb = [0.68, 0.70, 0.74];
                met = 0.90;
                rough = 0.30;
                hv += 0.14;
            } else if rail_l < 0.028 && ((wy * 38.0).fract() < 0.28) {
                rgb = [0.34, 0.20, 0.09];
                rough = 0.75;
                hv += 0.04;
            }

            // Gold-sparkle flecks across the canyon strata (density ~1 per 0.02 W^2)
            let spark = hash2(x as i32 / 3, y as i32 / 3, seed ^ 0x601D);
            if spark > 0.9965 {
                rgb = gold;
                met = 1.0;
                rough = 0.14;
                em = [gold[0] * 0.85, gold[1] * 0.72, gold[2] * 0.20];
            }

            // Shooter lane dark timber track with brass strip
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, [0.22, 0.13, 0.07], 0.65);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = gold;
                    met = 0.95;
                    rough = 0.22;
                }
            }

            set_px(&mut ts, x, y, rgb, 1.0, [0.92, rough, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 4.2);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let gold = [1.0, 0.82, 0.26];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.05).clamp(0.0, 1.0);
            let edge = 1.0 - smoothstep(0.0, 1.0, border);
            let vd = ((u - 0.25).powi(2) + (v - 0.18).powi(2)).sqrt();
            let ring = if (vd - 0.11).abs() < 0.015 { 1.0 } else { 0.0 };
            let beam = if (v - 0.45).abs() < 0.02 || (u - 0.85).abs() < 0.02 { 0.6 } else { 0.0 };
            let glow = (edge * 0.85 + ring * 0.9).min(1.0);
            let rgb = mix3([0.38, 0.24, 0.10], gold, glow);
            let alpha = (0.30 + 0.25 * beam + 0.40 * glow).clamp(0.24, 0.86);
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.20, 0.18, 0.80], [gold[0] * glow * 0.55, gold[1] * glow * 0.55, gold[2] * glow * 0.30]);
            hbuf[y * UPPER_W + x] = 0.5 + glow * 0.15 + beam * 0.08;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 3.0);
    ts
}
