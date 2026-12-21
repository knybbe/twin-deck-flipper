use crate::render::texgen::noise::{fbm2, hash2, mix, mix3, smoothstep};
use crate::render::texgen::raster::{set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    // Deep varnished mahogany (#3B1E10) & rich midnight navy sea (#112438) with crisp cream-gold & crimson
    let maple_d = [0.165, 0.082, 0.042];
    let maple_l = [0.265, 0.138, 0.072];
    let cream = [1.0, 0.953, 0.839]; // #FFF3D6
    let crimson = [0.910, 0.220, 0.173]; // #E8382C
    let sea_deep = [0.067, 0.141, 0.220]; // #112438
    let sea_light = [0.105, 0.228, 0.352];
    let island = [0.09, 0.28, 0.16];
    let brass = [0.94, 0.78, 0.30];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            let board = (nx / 0.12).floor() as i32;
            let plank_f = (nx / 0.12).fract();
            let seam = smoothstep(0.0, 0.03, plank_f.min(1.0 - plank_f));
            let bj = hash2(board, 3, seed);
            let grain = fbm2(nx * 36.0 + bj * 7.0, wy * 3.5, seed, 2);
            let mut rgb = mix3(maple_d, maple_l, grain * 0.7 + bj * 0.3);
            rgb = [rgb[0] * (0.42 + 0.58 * seam), rgb[1] * (0.42 + 0.58 * seam), rgb[2] * (0.42 + 0.58 * seam)];
            let mut rough = 0.20;
            let mut met = 0.03;
            let cc = 0.95; // deep high-gloss varnished mahogany
            let mut hv = 0.50 * seam + grain * 0.08;
            let mut em = [0.0; 3];

            // Crisp thin cream-gold & crimson nautical border pinstripes (NO giant pale slab!)
            let border = nx > 0.08 && nx < 0.82 && ny > 0.50 && ny < 0.90;
            let mid_panel = ((nx - 0.45).powi(2) * 1.4 + (wy - 1.38).powi(2)).sqrt();
            if border && mid_panel < 0.33 && mid_panel > 0.25 {
                if (mid_panel - 0.258).abs() < 0.006 || (mid_panel - 0.320).abs() < 0.006 {
                    rgb = crimson;
                    em = [crimson[0] * 0.55, crimson[1] * 0.30, crimson[2] * 0.22];
                } else if (mid_panel - 0.289).abs() < 0.004 {
                    rgb = cream;
                    em = [cream[0] * 0.28, cream[1] * 0.24, cream[2] * 0.14];
                }
            }

            // Deep midnight navy nautical chart in center field
            if mid_panel < 0.25 {
                let elev = fbm2(nx * 9.0, wy * 9.0, seed ^ 0x151A, 4);
                if elev < 0.53 {
                    rgb = mix3(sea_deep, sea_light, elev / 0.53);
                } else if elev < 0.56 {
                    rgb = brass; // crisp gold coastline contour!
                } else {
                    rgb = mix3(island, [0.14, 0.38, 0.20], (elev - 0.56) * 3.0);
                }
                hv = 0.48 + elev * 0.12;
                // Crimson & gold double chart bezel
                if mid_panel > 0.236 {
                    rgb = crimson;
                    em = [crimson[0] * 0.55, crimson[1] * 0.20, crimson[2] * 0.12];
                }
            }

            // High-contrast 16-point crimson & cream-gold Compass Rose under Lighthouse bank (0.45, 0.69)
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
                    let is_crim = (cang * 8.0).sin() > 0.0;
                    rgb = if is_crim { crimson } else { cream };
                    met = 0.18;
                    em = if is_crim {
                        [crimson[0] * 0.50, crimson[1] * 0.15, crimson[2] * 0.10]
                    } else {
                        [cream[0] * 0.32, cream[1] * 0.26, cream[2] * 0.14]
                    };
                } else if (cr - 0.09).abs() < 0.006 {
                    rgb = brass;
                    met = 0.92;
                    rough = 0.18;
                    em = [brass[0] * 0.25, brass[1] * 0.20, 0.04];
                }
            }

            // Bold crimson & gold chevron lanes leading toward flippers
            let d_fl = ((nx - 0.45).abs() + (wy - 1.66).abs() * 0.6).abs();
            if ny > 0.74 && ny < 0.85 && (d_fl - 0.14).abs() < 0.010 {
                rgb = crimson;
                em = [0.65, 0.14, 0.08];
            }

            // Gleaming gold-brass rope-patterned border trim
            if (nx > 0.025 && nx < 0.045) || (nx > 0.855 && nx < 0.875) {
                let rope = ((wy * 40.0 + nx * 80.0).sin() * 0.5 + 0.5) * 0.85;
                rgb = mix3(rgb, brass, rope);
                met = mix(met, 0.92, rope);
                rough = mix(rough, 0.18, rope);
                hv += rope * 0.10;
            }

            // Deep midnight navy shooter lane with gleaming cream-gold track
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, sea_deep, 0.82);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = cream;
                    em = [cream[0] * 0.45, cream[1] * 0.38, cream[2] * 0.18];
                }
            }

            let wear = if ny > 0.75 { 0.04 } else { 0.0 };
            let ao = mix(0.68 + 0.32 * seam, 0.82, wear * hash2(x as i32, y as i32, seed ^ 0x77));
            set_px(&mut ts, x, y, rgb, 1.0, [ao, rough + wear, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 4.0);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let brass = [0.95, 0.78, 0.30];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.042).clamp(0.0, 1.0);
            let edge = 1.0 - smoothstep(0.0, 1.0, border);
            let chart_grid = ((u * 8.0).fract() < 0.018 || (v * 8.0).fract() < 0.018) as u8 as f32;
            // Crystal-clear tinted acrylic center (0.12-0.14) with bold gold-brass rim
            let alpha = (0.12 + 0.04 * chart_grid + 0.72 * edge).clamp(0.12, 0.90);
            let rgb = mix3([0.52, 0.38, 0.14], [1.0, 0.90, 0.56], chart_grid * 0.25 + edge * 0.90);
            let em = [brass[0] * edge * 0.75, brass[1] * edge * 0.65, brass[2] * edge * 0.35];
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.09, 0.18, 0.95], em);
            hbuf[y * UPPER_W + x] = 0.5 + edge * 0.16 + chart_grid * 0.03;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 2.5);
    ts
}
