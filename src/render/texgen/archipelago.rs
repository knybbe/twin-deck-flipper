use crate::render::texgen::noise::{fbm2, hash2, mix, mix3, smoothstep};
use crate::render::texgen::raster::{set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    let maple_d = [0.58, 0.36, 0.18];
    let maple_l = [0.80, 0.56, 0.30];
    let cream = [0.95, 0.90, 0.80];
    let crimson = [0.76, 0.18, 0.14];
    let sea_deep = [0.12, 0.36, 0.48];
    let sea_light = [0.22, 0.52, 0.65];
    let island = [0.26, 0.54, 0.30];
    let brass = [0.82, 0.65, 0.18];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            let board = (nx / 0.12).floor() as i32;
            let bj = hash2(board, 3, seed);
            let grain = fbm2(nx * 36.0 + bj * 7.0, wy * 3.5, seed, 2);
            let mut rgb = mix3(maple_d, maple_l, grain * 0.7 + bj * 0.3);
            let mut rough = 0.18;
            let mut met = 0.02;
            let cc = 0.92; // classic high-gloss varnished 1970s EM maple
            let mut hv = 0.50 + grain * 0.08;
            let mut em = [0.0; 3];

            // Cream painted side panels with crimson double pinstripes
            let border = nx > 0.08 && nx < 0.82 && ny > 0.50 && ny < 0.90;
            let mid_panel = ((nx - 0.45).powi(2) * 1.4 + (wy - 1.38).powi(2)).sqrt();
            if border && mid_panel < 0.33 && mid_panel > 0.25 {
                rgb = mix3(rgb, cream, 0.92);
                if (mid_panel - 0.258).abs() < 0.005 || (mid_panel - 0.320).abs() < 0.005 {
                    rgb = crimson;
                }
            }

            // Archipelago illustrated nautical map in center field
            if mid_panel < 0.25 {
                let elev = fbm2(nx * 9.0, wy * 9.0, seed ^ 0x151A, 4);
                if elev < 0.52 {
                    rgb = mix3(sea_deep, sea_light, elev / 0.52);
                } else if elev < 0.56 {
                    rgb = cream; // sandy coastline
                } else {
                    rgb = mix3(island, [0.40, 0.65, 0.32], (elev - 0.56) * 3.0);
                }
                hv = 0.48 + elev * 0.12;
                // Crimson outer chart bezel
                if mid_panel > 0.236 {
                    rgb = crimson;
                }
            }

            // 16-point brass & crimson Compass Rose under Lighthouse bank (0.45, 0.69)
            let cdx = nx - 0.45;
            let cdy = wy - 1.38;
            let cr = (cdx * cdx + cdy * cdy).sqrt();
            let cang = cdy.atan2(cdx);
            let star16 = (cang * 8.0).cos().abs();
            let star8 = (cang * 4.0).cos().abs();
            if cr < 0.145 && cr > 0.015 {
                let tip = if star8 > 0.85 {
                    0.14
                } else if star16 > 0.80 {
                    0.105
                } else {
                    0.045
                };
                if cr < tip {
                    rgb = if (cang * 8.0).sin() > 0.0 { crimson } else { cream };
                    met = 0.15;
                    em = [rgb[0] * 0.12, rgb[1] * 0.12, rgb[2] * 0.10];
                } else if (cr - 0.09).abs() < 0.005 {
                    rgb = brass;
                    met = 0.85;
                    rough = 0.24;
                }
            }

            // Nautical cream/crimson chevron lanes into flippers
            let d_fl = ((nx - 0.45).abs() + (wy - 1.66).abs() * 0.6).abs();
            if ny > 0.74 && ny < 0.85 && (d_fl - 0.14).abs() < 0.010 {
                rgb = crimson;
                em = [0.18, 0.04, 0.02];
            }

            // Rope-patterned border trim along left & right edges
            if (nx > 0.025 && nx < 0.045) || (nx > 0.855 && nx < 0.875) {
                let rope = ((wy * 40.0 + nx * 80.0).sin() * 0.5 + 0.5) * 0.7;
                rgb = mix3(rgb, brass, rope);
                hv += rope * 0.08;
            }

            // Shooter lane cream pinstripe
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, sea_deep, 0.55);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = cream;
                }
            }

            // Classic subtle EM wear speckle near flipper zone
            let wear = if ny > 0.75 { 0.06 } else { 0.0 };
            let ao = mix(0.95, 0.85, wear * hash2(x as i32, y as i32, seed ^ 0x77));
            set_px(&mut ts, x, y, rgb, 1.0, [ao, rough + wear, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 3.2);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let brass = [0.85, 0.65, 0.22];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.05).clamp(0.0, 1.0);
            let edge = 1.0 - smoothstep(0.0, 1.0, border);
            let chart_grid = ((u * 8.0).fract() < 0.025 || (v * 8.0).fract() < 0.025) as u8 as f32;
            let alpha = (0.24 + 0.16 * chart_grid + 0.42 * edge).clamp(0.22, 0.85);
            let rgb = mix3([0.78, 0.56, 0.22], [0.96, 0.88, 0.62], chart_grid * 0.5 + edge * 0.7);
            let em = [brass[0] * edge * 0.45, brass[1] * edge * 0.45, brass[2] * edge * 0.45];
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.16, 0.15, 0.90], em);
            hbuf[y * UPPER_W + x] = 0.5 + edge * 0.12 + chart_grid * 0.04;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 2.5);
    ts
}
