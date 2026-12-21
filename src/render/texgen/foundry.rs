use crate::render::texgen::noise::{fbm2, hash2, mix, mix3, smoothstep};
use crate::render::texgen::raster::{sd_segment, set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    // Deep obsidian gunmetal steel (#121720 to #1E2633) so chrome ball, amber & cyan POP
    let steel_dark = [0.071, 0.090, 0.125];
    let steel_light = [0.118, 0.149, 0.200];
    let amber = [1.0, 0.722, 0.0]; // #FFB800
    let plasma = [0.0, 0.941, 1.0]; // #00F0FF
    let hazard_blk = [0.025, 0.030, 0.042];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;
        let py_i = (wy / 0.24).floor() as i32;
        let py_f = (wy / 0.24).fract();

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            let px_i = (nx / 0.30).floor() as i32;
            let px_f = (nx / 0.30).fract();

            // Dark brushed gunmetal steel alternating +/- 35 deg per panel
            let dir_sign = if (px_i + py_i) % 2 == 0 { 1.0 } else { -1.0 };
            let bu = nx * 0.82 - wy * 0.57 * dir_sign;
            let bv = nx * 0.57 * dir_sign + wy * 0.82;
            let streak = fbm2(bu * 6.0, bv * 110.0, seed ^ (px_i as u32 * 31 + py_i as u32 * 17), 2);
            let tint = hash2(px_i, py_i, seed);
            let mut rgb = mix3(steel_dark, steel_light, streak * 0.62 + tint * 0.28);

            // Crisp dark panel beveled seam groove
            let seam = smoothstep(0.0, 0.028, px_f.min(1.0 - px_f)) * smoothstep(0.0, 0.034, py_f.min(1.0 - py_f));
            rgb = [rgb[0] * (0.28 + 0.72 * seam), rgb[1] * (0.28 + 0.72 * seam), rgb[2] * (0.28 + 0.72 * seam)];

            let mut rough = 0.28 + (1.0 - streak) * 0.14;
            let mut met = 0.72;
            let mut cc = 0.35;
            let mut hv = 0.52 * seam + streak * 0.08;
            let mut em = [0.0; 3];

            // Crisp metallic corner hex bolts
            let bx = (px_f - 0.08).abs().min((px_f - 0.92).abs());
            let by = (py_f - 0.10).abs().min((py_f - 0.90).abs());
            if bx < 0.026 && by < 0.032 {
                rgb = mix3(rgb, [0.68, 0.74, 0.84], 0.88);
                hv += 0.20;
                rough = 0.16;
                met = 0.95;
            }

            // High-contrast vivid amber-gold hazard chevrons
            let in_haz_l = nx > 0.035 && nx < 0.112 && ny > 0.60 && ny < 0.86;
            let in_haz_r = nx > 0.788 && nx < 0.865 && ny > 0.60 && ny < 0.86;
            let in_haz_ramp = ny > 0.475 && ny < 0.515 && ((nx > 0.15 && nx < 0.27) || (nx > 0.63 && nx < 0.75));
            if in_haz_l || in_haz_r || in_haz_ramp {
                let stripe = ((nx * 24.0 + wy * 16.0).rem_euclid(2.0)) < 1.0;
                rgb = if stripe { amber } else { hazard_blk };
                met = 0.12;
                rough = 0.30;
                cc = 0.60;
                if stripe {
                    em = [amber[0] * 0.55, amber[1] * 0.48, 0.0];
                }
            }

            // Electric cyan plasma conduits branching crisply from spinner lane
            let c1 = sd_segment(nx, wy, 0.45, 1.10, 0.205, 0.98);
            let c2 = sd_segment(nx, wy, 0.45, 1.10, 0.695, 0.98);
            let c3 = sd_segment(nx, wy, 0.45, 1.10, 0.45, 1.50);
            let c4 = sd_segment(nx, wy, 0.45, 1.32, 0.24, 1.54);
            let c5 = sd_segment(nx, wy, 0.45, 1.32, 0.66, 1.54);
            let cd = c1.min(c2).min(c3).min(c4).min(c5);
            let cond = 1.0 - smoothstep(0.005, 0.015, cd);
            if cond > 0.0 {
                rgb = mix3(rgb, plasma, cond * 0.98);
                em = [plasma[0] * cond, plasma[1] * cond, plasma[2] * cond];
                met = mix(met, 0.08, cond);
                rough = mix(rough, 0.12, cond);
                hv -= cond * 0.14;
            }

            // Crisp glowing amber-gold turbine concentric rings around (0.45, 0.66)
            let td = ((nx - 0.45).powi(2) + (wy - 1.32).powi(2)).sqrt();
            if (td - 0.09).abs() < 0.007 || (td - 0.13).abs() < 0.005 {
                rgb = amber;
                em = [em[0] + amber[0] * 0.65, em[1] + amber[1] * 0.55, 0.0];
            }

            // Shooter lane deep obsidian track with electric amber rail
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, hazard_blk, 0.72);
                if (nx - 0.93).abs() < 0.007 {
                    rgb = amber;
                    em = [amber[0] * 0.65, amber[1] * 0.50, 0.0];
                }
            }

            let ao = 0.55 + 0.45 * seam;
            set_px(&mut ts, x, y, rgb, 1.0, [ao, rough, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 5.5);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let plasma = [0.0, 0.941, 1.0];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.042).clamp(0.0, 1.0);
            let edge = 1.0 - smoothstep(0.0, 1.0, border);
            let grid_x = ((u * 12.0).fract() - 0.5).abs();
            let grid_y = ((v * 12.0).fract() - 0.5).abs();
            let trace = if grid_x < 0.018 || grid_y < 0.018 { 1.0 } else { 0.0 };
            let core_d = ((u - 0.50).powi(2) + (v - 0.21).powi(2)).sqrt();
            let ring = if (core_d - 0.14).abs() < 0.012 || (core_d - 0.22).abs() < 0.008 { 1.0 } else { 0.0 };
            let g = (trace * 0.12 + ring * 0.92 + edge * 0.95).min(1.0);
            let rgb = mix3([0.06, 0.16, 0.24], plasma, g);
            // Crystal-clear center (0.12-0.15) with bright glowing rim and core ring
            let alpha = (0.12 + 0.03 * trace + 0.55 * ring + 0.72 * edge).clamp(0.12, 0.90);
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.09, 0.15, 0.95], [plasma[0] * g, plasma[1] * g, plasma[2] * g]);
            hbuf[y * UPPER_W + x] = 0.5 + g * 0.18;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 3.0);
    ts
}
