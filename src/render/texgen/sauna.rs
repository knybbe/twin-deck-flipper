use crate::render::texgen::noise::{fbm2, hash2, mix, mix3, smoothstep};
use crate::render::texgen::raster::{sd_segment, set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    let cedar_dark = [0.32, 0.18, 0.08];
    let cedar_light = [0.64, 0.38, 0.18];
    let ember = [1.0, 0.42, 0.12];
    let ice = [0.35, 0.88, 1.0];
    let frost = [0.85, 0.96, 1.0];
    let stone = [0.22, 0.21, 0.20];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;
        let plank_idx = (wy / 0.09).floor() as i32;
        let plank_f = (wy / 0.09).fract();
        let plank_jit = hash2(plank_idx, 7, seed);
        let groove = smoothstep(0.0, 0.045, plank_f) * smoothstep(0.0, 0.045, 1.0 - plank_f);

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;

            // Cedar wood grain streaks with occasional knots
            let n_macro = fbm2(nx * 5.0 + plank_jit * 13.0, wy * 2.5, seed, 2);
            let grain_y = wy * 48.0 + n_macro * 6.0;
            let g_streak = (grain_y.sin() * 0.5 + 0.5) * 0.65 + fbm2(nx * 20.0, wy * 6.0, seed ^ 0x99, 2) * 0.35;
            let mut rgb = mix3(cedar_dark, cedar_light, g_streak * 0.72 + plank_jit * 0.28);
            rgb = [
                rgb[0] * (0.45 + 0.55 * groove),
                rgb[1] * (0.45 + 0.55 * groove),
                rgb[2] * (0.45 + 0.55 * groove),
            ];
            let mut rough = 0.31 + (1.0 - g_streak) * 0.14;
            let mut met = 0.02;
            let mut cc = 0.72;
            let mut hv = 0.52 * groove + g_streak * 0.12;
            let mut em = [0.0; 3];

            // Darken shooter lane slightly with icy runner track
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, [0.16, 0.20, 0.24], 0.55);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = mix3(rgb, ice, 0.45);
                    em = [ice[0] * 0.28, ice[1] * 0.28, ice[2] * 0.28];
                }
            }

            // Kiuas stone hearth ring around stove bumpers (0.57, 0.59)
            let dx = nx - 0.57;
            let dy = wy - 1.18;
            let d_hearth = (dx * dx + dy * dy).sqrt();
            if d_hearth < 0.22 {
                let s_n = fbm2(nx * 24.0, wy * 24.0, seed ^ 0x4E47, 3);
                let crack = smoothstep(0.0, 0.08, (s_n - 0.48).abs());
                let rim = smoothstep(0.22, 0.19, d_hearth);
                let stone_c = mix3(ember, stone, crack);
                rgb = mix3(rgb, stone_c, rim * 0.92);
                hv = mix(hv, 0.42 + s_n * 0.35 * crack, rim);
                rough = mix(rough, 0.78, rim);
                cc = mix(cc, 0.08, rim);
                let em_glow = (1.0 - crack) * rim * 0.85;
                em = [em[0] + ember[0] * em_glow, em[1] + ember[1] * em_glow, em[2] + ember[2] * em_glow];
            }

            // Frost-rune decorative outer border bands
            let edge_d = nx.min(0.88 - nx).max(0.0);
            if ny > 0.48 && ny < 0.93 && edge_d > 0.015 && edge_d < 0.055 {
                let pat = ((wy * 28.0).sin() * (nx * 40.0).cos()).abs();
                if pat > 0.48 {
                    rgb = mix3(rgb, frost, 0.65);
                    em = [em[0] + ice[0] * 0.22, em[1] + ice[1] * 0.22, em[2] + ice[2] * 0.22];
                }
            }

            // Painted ice-blue neon chevron lane guides converging toward flippers
            let chev_d1 = sd_segment(nx, wy, 0.22, 1.38, 0.45, 1.56);
            let chev_d2 = sd_segment(nx, wy, 0.68, 1.38, 0.45, 1.56);
            let line = (1.0 - smoothstep(0.004, 0.011, chev_d1.min(chev_d2))).max(0.0);
            if line > 0.0 {
                rgb = mix3(rgb, ice, line * 0.85);
                em = [em[0] + ice[0] * line * 0.42, em[1] + ice[1] * line * 0.42, em[2] + ice[2] * line * 0.42];
                rough = mix(rough, 0.20, line);
                met = mix(met, 0.12, line);
            }

            // Subtle slingshot backplate ice neon stripe
            let sd_l = sd_segment(nx, wy, 0.205, 1.48, 0.27, 1.73);
            let sd_r = sd_segment(nx, wy, 0.695, 1.48, 0.63, 1.73);
            let sl = 1.0 - smoothstep(0.008, 0.022, sd_l.min(sd_r));
            if sl > 0.0 {
                rgb = mix3(rgb, frost, sl * 0.7);
                em = [em[0] + ice[0] * sl * 0.55, em[1] + ice[1] * sl * 0.55, em[2] + ice[2] * sl * 0.55];
            }

            // Warm Nordic sunburst center medallion at (0.45, 0.72)
            let md = ((nx - 0.45).powi(2) + (wy - 1.44).powi(2)).sqrt();
            if md > 0.095 && md < 0.118 {
                rgb = mix3(rgb, [0.95, 0.75, 0.45], 0.8);
                em = [em[0] + 0.18, em[1] + 0.09, em[2] + 0.02];
            }

            let ao = (0.68 + 0.32 * groove).min(1.0);
            set_px(&mut ts, x, y, rgb, 1.0, [ao, rough, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 4.5);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let ice = [0.68, 0.94, 1.0];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            // Hexagonal frost crystal texture
            let hx = (u * 14.0).sin() * (v * 12.0 + u * 6.0).sin();
            let cryst = fbm2(u * 12.0, v * 12.0, table.art.seed ^ 0x1CE1, 3);
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.055).clamp(0.0, 1.0);
            let edge_glow = 1.0 - smoothstep(0.0, 1.0, border);
            let hearth_window = smoothstep(0.16, 0.34, ((u - 0.50).powi(2) + (v - 0.65).powi(2)).sqrt());
            let alpha = (0.28 + 0.28 * cryst * hearth_window + 0.35 * edge_glow).clamp(0.20, 0.85);
            let rgb = mix3([0.48, 0.86, 0.98], [0.92, 0.98, 1.0], cryst * 0.6 + edge_glow * 0.5);
            let em = [ice[0] * edge_glow * 0.85, ice[1] * edge_glow * 0.85, ice[2] * edge_glow * 0.85];
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.14 + cryst * 0.18, 0.05, 0.92], em);
            hbuf[y * UPPER_W + x] = 0.5 + hx * 0.12 + cryst * 0.15;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 3.5);
    ts
}
