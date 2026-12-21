use crate::render::texgen::noise::{fbm2, hash2, mix, mix3, smoothstep};
use crate::render::texgen::raster::{sd_segment, set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    // Rich dark smoked cedar / charred sauna wood (#26160C to #3C2415) so chrome ball & ice neon POP
    let cedar_dark = [0.149, 0.086, 0.047];
    let cedar_light = [0.235, 0.141, 0.082];
    let ember = [1.0, 0.30, 0.05];
    let ice = [0.361, 0.941, 1.0]; // #5CF0FF
    let frost = [0.76, 0.97, 1.0];
    let stone = [0.10, 0.09, 0.09];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;
        let plank_idx = (wy / 0.09).floor() as i32;
        let plank_f = (wy / 0.09).fract();
        let plank_jit = hash2(plank_idx, 7, seed);
        let groove = smoothstep(0.0, 0.048, plank_f) * smoothstep(0.0, 0.048, 1.0 - plank_f);

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;

            // Deep charred cedar wood grain streaks with crisp dark seams
            let n_macro = fbm2(nx * 5.0 + plank_jit * 13.0, wy * 2.5, seed, 2);
            let grain_y = wy * 48.0 + n_macro * 6.0;
            let g_streak = (grain_y.sin() * 0.5 + 0.5) * 0.65 + fbm2(nx * 20.0, wy * 6.0, seed ^ 0x99, 2) * 0.35;
            let mut rgb = mix3(cedar_dark, cedar_light, g_streak * 0.72 + plank_jit * 0.28);
            rgb = [
                rgb[0] * (0.28 + 0.72 * groove),
                rgb[1] * (0.28 + 0.72 * groove),
                rgb[2] * (0.28 + 0.72 * groove),
            ];
            let mut rough = 0.28 + (1.0 - g_streak) * 0.14;
            let mut met = 0.03;
            let mut cc = 0.80;
            let mut hv = 0.52 * groove + g_streak * 0.12;
            let mut em = [0.0; 3];

            // Deep obsidian shooter lane with sharp glowing electric ice-blue track
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, [0.05, 0.09, 0.14], 0.75);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = ice;
                    em = [ice[0] * 0.65, ice[1] * 0.65, ice[2] * 0.65];
                }
            }

            // Glowing molten kiuas stove hearth ring around stove bumpers (0.57, 0.59)
            let dx = nx - 0.57;
            let dy = wy - 1.18;
            let d_hearth = (dx * dx + dy * dy).sqrt();
            if d_hearth < 0.23 {
                let s_n = fbm2(nx * 24.0, wy * 24.0, seed ^ 0x4E47, 3);
                let crack = smoothstep(0.0, 0.095, (s_n - 0.48).abs());
                let rim = smoothstep(0.23, 0.19, d_hearth);
                let stone_c = mix3(ember, stone, crack);
                rgb = mix3(rgb, stone_c, rim * 0.95);
                hv = mix(hv, 0.42 + s_n * 0.35 * crack, rim);
                rough = mix(rough, 0.76, rim);
                cc = mix(cc, 0.08, rim);
                let em_glow = (1.0 - crack) * rim * 1.0;
                em = [em[0] + ember[0] * em_glow, em[1] + ember[1] * em_glow, em[2] + ember[2] * em_glow];
            }

            // Crisp electric ice-blue frost-rune outer border bands
            let edge_d = nx.min(0.88 - nx).max(0.0);
            if ny > 0.48 && ny < 0.93 && edge_d > 0.014 && edge_d < 0.052 {
                let pat = ((wy * 28.0).sin() * (nx * 40.0).cos()).abs();
                if pat > 0.52 {
                    rgb = mix3(rgb, frost, 0.85);
                    em = [em[0] + ice[0] * 0.75, em[1] + ice[1] * 0.75, em[2] + ice[2] * 0.75];
                }
            }

            // Razor-sharp electric ice-blue neon chevron lane guides converging toward flippers
            let chev_d1 = sd_segment(nx, wy, 0.22, 1.38, 0.45, 1.56);
            let chev_d2 = sd_segment(nx, wy, 0.68, 1.38, 0.45, 1.56);
            let line = (1.0 - smoothstep(0.004, 0.012, chev_d1.min(chev_d2))).max(0.0);
            if line > 0.0 {
                rgb = mix3(rgb, ice, line * 0.96);
                em = [em[0] + ice[0] * line * 0.95, em[1] + ice[1] * line * 0.95, em[2] + ice[2] * line * 0.95];
                rough = mix(rough, 0.14, line);
                met = mix(met, 0.12, line);
            }

            // High-contrast slingshot backplate ice neon stripe
            let sd_l = sd_segment(nx, wy, 0.205, 1.44, 0.27, 1.675);
            let sd_r = sd_segment(nx, wy, 0.695, 1.44, 0.63, 1.675);
            let sl = 1.0 - smoothstep(0.006, 0.018, sd_l.min(sd_r));
            if sl > 0.0 {
                rgb = mix3(rgb, frost, sl * 0.9);
                em = [em[0] + ice[0] * sl * 0.90, em[1] + ice[1] * sl * 0.90, em[2] + ice[2] * sl * 0.90];
            }

            // Crisp molten amber/gold center medallion at (0.45, 0.72)
            let md = ((nx - 0.45).powi(2) + (wy - 1.44).powi(2)).sqrt();
            if md > 0.098 && md < 0.114 {
                rgb = ember;
                em = [em[0] + 0.85, em[1] + 0.28, em[2] + 0.05];
            }

            let ao = (0.58 + 0.42 * groove).min(1.0);
            set_px(&mut ts, x, y, rgb, 1.0, [ao, rough, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 5.2);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let ice = [0.361, 0.941, 1.0];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            // Crystal-clear ice glass (0.12-0.15 center!) with razor-sharp neon border
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.042).clamp(0.0, 1.0);
            let edge_glow = 1.0 - smoothstep(0.0, 1.0, border);
            let hx = (u * 14.0).sin() * (v * 12.0 + u * 6.0).sin();
            let cryst = fbm2(u * 10.0, v * 10.0, table.art.seed ^ 0x1CE1, 2);
            let alpha = (0.12 + 0.04 * cryst + 0.72 * edge_glow).clamp(0.12, 0.90);
            let rgb = mix3([0.14, 0.46, 0.62], ice, edge_glow * 0.92 + cryst * 0.12);
            let em = [ice[0] * edge_glow * 1.0, ice[1] * edge_glow * 1.0, ice[2] * edge_glow * 1.0];
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.08 + cryst * 0.06, 0.05, 0.96], em);
            hbuf[y * UPPER_W + x] = 0.5 + hx * 0.06 + edge_glow * 0.18;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 3.0);
    ts
}
