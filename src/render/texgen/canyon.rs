use crate::render::texgen::noise::{fbm2, hash2, mix3, smoothstep};
use crate::render::texgen::raster::{sd_segment, set_px, shooter_lane_mask, stamp_insert_bezels};
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

pub fn lower(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;

    // Deep dark emerald velvet felt (#0D3324) + dark terracotta canyon slate (#2E1810) + vivid gold & TNT red
    let strata: [[f32; 3]; 6] = [
        [0.180, 0.094, 0.063], // #2E1810 dark terracotta slate
        [0.235, 0.114, 0.068], // deep rust
        [0.155, 0.078, 0.048], // deep umber
        [0.265, 0.132, 0.072], // warm canyon sienna
        [0.130, 0.065, 0.042], // shadow shale
        [0.210, 0.102, 0.058], // dark ochre slate
    ];
    let felt_a = [0.051, 0.200, 0.141]; // #0D3324 deep emerald velvet
    let felt_b = [0.078, 0.265, 0.188];
    let brass = [0.92, 0.72, 0.24];
    let gold = [1.0, 0.85, 0.28];
    let tnt_red = [0.92, 0.16, 0.12];

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;

        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            // Deep dark terracotta canyon strata bands
            let warp = fbm2(nx * 4.5, wy * 3.0, seed, 3) * 0.28;
            let band_pos = ((wy + warp) * 7.5).rem_euclid(6.0);
            let bi = band_pos.floor() as usize % 6;
            let bi2 = (bi + 1) % 6;
            let bf = smoothstep(0.35, 0.65, band_pos.fract());
            let crack_n = fbm2(nx * 22.0, wy * 22.0, seed ^ 0xCA47, 2);
            let mut rgb = mix3(strata[bi], strata[bi2], bf);
            rgb = [
                rgb[0] * (0.72 + 0.36 * crack_n),
                rgb[1] * (0.72 + 0.36 * crack_n),
                rgb[2] * (0.72 + 0.36 * crack_n),
            ];
            let mut rough = 0.60;
            let mut met = 0.04;
            let mut cc = 0.22;
            let mut hv = 0.46 + crack_n * 0.24;
            let mut em = [0.0; 3];

            // Deep emerald velvet felt center panel framed in gleaming riveted brass
            let fd = ((nx - 0.45).powi(2) * 1.6 + (wy - 1.38).powi(2)).sqrt();
            if fd < 0.275 {
                let fibre = hash2(x as i32, y as i32, seed ^ 0xFE17);
                rgb = mix3(felt_a, felt_b, fibre * 0.50 + crack_n * 0.50);
                rough = 0.88;
                met = 0.0;
                cc = 0.0;
                hv = 0.44 + fibre * 0.08;
                if fd > 0.246 {
                    // Gleaming beveled gold-brass inlay ring
                    rgb = brass;
                    rough = 0.16;
                    met = 0.98;
                    hv = 0.72;
                    em = [gold[0] * 0.25, gold[1] * 0.18, 0.03];
                }
            }

            // Crisp vivid red-gold T-N-T accent stripes near left & right standups
            if ((nx > 0.115 && nx < 0.145) || (nx > 0.755 && nx < 0.785)) && ny > 0.53 && ny < 0.65 {
                let stripe = ((wy * 34.0).fract()) < 0.55;
                rgb = if stripe { tnt_red } else { gold };
                rough = 0.24;
                em = if stripe {
                    [tnt_red[0] * 0.65, tnt_red[1] * 0.12, 0.05]
                } else {
                    [gold[0] * 0.55, gold[1] * 0.44, 0.05]
                };
            }

            // Gleaming steel mine-cart track art along left orbit
            let rail_l = sd_segment(nx, wy, 0.052, 0.96, 0.052, 1.36)
                .min(sd_segment(nx, wy, 0.052, 1.36, 0.22, 1.56));
            let rail_r = sd_segment(nx, wy, 0.072, 0.96, 0.072, 1.36)
                .min(sd_segment(nx, wy, 0.072, 1.36, 0.24, 1.56));
            if rail_l < 0.004 || rail_r < 0.004 {
                rgb = [0.76, 0.78, 0.84];
                met = 0.94;
                rough = 0.20;
                hv += 0.16;
            } else if rail_l < 0.028 && ((wy * 38.0).fract() < 0.28) {
                rgb = [0.22, 0.12, 0.05];
                rough = 0.75;
                hv += 0.04;
            }

            // Sparkling gold flecks across the dark canyon slate
            let spark = hash2(x as i32 / 3, y as i32 / 3, seed ^ 0x601D);
            if spark > 0.9960 {
                rgb = gold;
                met = 1.0;
                rough = 0.12;
                em = [gold[0] * 0.98, gold[1] * 0.82, gold[2] * 0.22];
            }

            // Deep timber shooter lane with gleaming gold-brass runner strip
            if shooter_lane_mask(nx, ny) > 0.5 {
                rgb = mix3(rgb, [0.09, 0.05, 0.03], 0.82);
                if (nx - 0.93).abs() < 0.008 {
                    rgb = gold;
                    met = 0.96;
                    rough = 0.16;
                    em = [gold[0] * 0.52, gold[1] * 0.42, 0.06];
                }
            }

            set_px(&mut ts, x, y, rgb, 1.0, [0.90, rough, met, cc], em);
            hbuf[y * LOWER_W + x] = hv;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 4.8);
    ts
}

pub fn upper(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let gold = [1.0, 0.84, 0.28];

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let border = (u.min(1.0 - u).min(v).min(1.0 - v) / 0.042).clamp(0.0, 1.0);
            let edge = 1.0 - smoothstep(0.0, 1.0, border);
            let vd = ((u - 0.25).powi(2) + (v - 0.18).powi(2)).sqrt();
            let ring = if (vd - 0.11).abs() < 0.013 { 1.0 } else { 0.0 };
            let beam = if (v - 0.45).abs() < 0.014 || (u - 0.85).abs() < 0.014 { 0.25 } else { 0.0 };
            let glow = (edge * 0.92 + ring * 0.92).min(1.0);
            let rgb = mix3([0.28, 0.18, 0.06], gold, glow);
            // Crystal-clear glass center (0.12-0.14) with bold sparkling gold rim
            let alpha = (0.12 + 0.08 * beam + 0.72 * glow).clamp(0.12, 0.90);
            set_px(&mut ts, x, y, rgb, alpha, [1.0, 0.10, 0.22, 0.92], [gold[0] * glow * 0.75, gold[1] * glow * 0.65, gold[2] * glow * 0.25]);
            hbuf[y * UPPER_W + x] = 0.5 + glow * 0.18 + beam * 0.05;
        }
    }
    stamp_insert_bezels(&mut ts, &mut hbuf, table, true);
    ts.build_normals_from_height(&hbuf, 3.0);
    ts
}
