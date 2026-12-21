use crate::render::texgen::noise::fbm2;
use crate::render::texgen::raster::stamp_insert_bezels;
use crate::render::texgen::{TextureSet, LOWER_H, LOWER_W, UPPER_H, UPPER_W};
use crate::tables::TableDef;

#[derive(Clone, Debug)]
pub struct ArtImage {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[inline]
fn srgb_u8_to_lin(v: u8) -> f32 {
    let x = v as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn lin_to_srgb_u8(x: f32) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Bilinearly sample an `ArtImage` at normalized `(u, v)` in `[0, 1]`.
#[inline]
fn sample_art_bilinear(img: &ArtImage, u: f32, v: f32) -> [f32; 3] {
    let w = img.w.max(1) as usize;
    let h = img.h.max(1) as usize;
    let fx = (u.clamp(0.0, 1.0) * (w - 1) as f32).clamp(0.0, (w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * (h - 1) as f32).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let px = |x: usize, y: usize| -> [f32; 3] {
        let idx = (y * w + x) * 4;
        [
            srgb_u8_to_lin(img.rgba[idx]),
            srgb_u8_to_lin(img.rgba[idx + 1]),
            srgb_u8_to_lin(img.rgba[idx + 2]),
        ]
    };
    let c00 = px(x0, y0);
    let c10 = px(x1, y0);
    let c01 = px(x0, y1);
    let c11 = px(x1, y1);

    let mut out = [0.0f32; 3];
    for ch in 0..3 {
        let top = c00[ch] + (c10[ch] - c00[ch]) * tx;
        let bot = c01[ch] + (c11[ch] - c01[ch]) * tx;
        out[ch] = top + (bot - top) * ty;
    }
    out
}

/// Ball-path wear heatmap (inlanes, flipper arcs, orbit entries) in `[0, 1]`.
#[inline]
fn wear_heatmap(nx: f32, ny: f32) -> f32 {
    let wy = ny * 2.0;
    let mut w = 0.0f32;
    // Left and right flipper sweep arcs
    for &(px, py) in &[(0.300f32, 1.810f32), (0.600, 1.810)] {
        let d = ((nx - px).powi(2) + (wy - py).powi(2)).sqrt();
        let ring = (1.0 - ((d - 0.11).abs() / 0.055)).clamp(0.0, 1.0);
        w = w.max(ring * 0.85);
    }
    // Inlane rolls
    for &(x0, x1) in &[(0.12f32, 0.28f32), (0.62, 0.78)] {
        if nx >= x0 && nx <= x1 && (0.72..=0.90).contains(&ny) {
            w = w.max(0.55);
        }
    }
    // Left / right orbit entries
    if (nx < 0.105 || (nx > 0.795 && nx < 0.885)) && ny > 0.15 && ny < 0.52 {
        w = w.max(0.45);
    }
    w
}

/// Composites the lower playfield PBR texture set (1024x2048) per §3.1:
/// - When `art` is Some, bilinearly samples the WebP RGBA, dims to `0.82 * linear`, stamps insert bezels.
/// - When `art` is None, generates a tasteful wood/metal grain procedural base (zero crude shapes).
/// - Emissive stays zero on art (inserts emit separately via 3D insert meshes + bezel rings).
/// - Normal carries clearcoat orange-peel + insert bevels + flipper-arc wear rings.
/// - Roughness = `0.08` clearcoat base + `0.10 * wear`.
pub fn composite_art(table: &TableDef, art: Option<&ArtImage>) -> TextureSet {
    let mut ts = TextureSet::new(LOWER_W, LOWER_H);
    let mut hbuf = vec![0.5f32; LOWER_W * LOWER_H];
    let seed = table.art.seed;
    let p_a = table.art.palette.primary;
    let p_b = table.art.palette.secondary;
    let accent = table.art.palette.accent;

    for y in 0..LOWER_H {
        let ny = y as f32 / LOWER_H as f32;
        let wy = ny * 2.0;
        for x in 0..LOWER_W {
            let nx = x as f32 / LOWER_W as f32;
            let idx = (y * LOWER_W + x) * 4;
            let wear = wear_heatmap(nx, ny);
            let peel = fbm2(nx * 28.0, wy * 28.0, seed ^ 0xCC0A, 2);

            let lin_rgb = if let Some(img) = art {
                let c = sample_art_bilinear(img, nx, ny);
                [c[0] * 0.82, c[1] * 0.82, c[2] * 0.82]
            } else {
                // Clean varnished plank / brushed plate fallback (zero crude circles/stripes)
                let grain = fbm2(nx * 8.0, wy * 34.0, seed ^ 0xFA11, 3);
                let sheen = fbm2(nx * 2.5, wy * 5.0, seed ^ 0xBEEF, 2);
                let vig = (1.0 - (((nx - 0.45) * 1.4).powi(2) + ((ny - 0.50) * 1.1).powi(2)) * 0.45).clamp(0.45, 1.0);
                let lane_t = if nx > 0.885 { 0.55 } else { 1.0 };
                let rim = if (nx - 0.45).abs() > 0.40 || ny < 0.05 || ny > 0.94 { 0.24 } else { 0.0 };
                let spec_band = sheen * sheen * 0.14;
                [
                    (p_a[0] + (p_b[0] - p_a[0]) * grain + accent[0] * rim + spec_band) * vig * lane_t,
                    (p_a[1] + (p_b[1] - p_a[1]) * grain + accent[1] * rim + spec_band) * vig * lane_t,
                    (p_a[2] + (p_b[2] - p_a[2]) * grain + accent[2] * rim + spec_band) * vig * lane_t,
                ]
            };

            ts.albedo[idx] = lin_to_srgb_u8(lin_rgb[0]);
            ts.albedo[idx + 1] = lin_to_srgb_u8(lin_rgb[1]);
            ts.albedo[idx + 2] = lin_to_srgb_u8(lin_rgb[2]);
            ts.albedo[idx + 3] = 255;

            let ao = (0.94 - wear * 0.08).clamp(0.75, 1.0);
            let rough = (0.08 + 0.10 * wear).clamp(0.06, 0.30);
            let met = 0.02;
            let clearcoat = 0.95;
            ts.orm[idx] = (ao * 255.0) as u8;
            ts.orm[idx + 1] = (rough * 255.0) as u8;
            ts.orm[idx + 2] = (met * 255.0) as u8;
            ts.orm[idx + 3] = (clearcoat * 255.0) as u8;

            // Art never self-emits (lit inserts render separately via bloom meshes)
            ts.emissive[idx] = 0;
            ts.emissive[idx + 1] = 0;
            ts.emissive[idx + 2] = 0;
            ts.emissive[idx + 3] = 255;

            hbuf[y * LOWER_W + x] = 0.5 + (peel - 0.5) * 0.05 - wear * 0.06;
        }
    }

    stamp_insert_bezels(&mut ts, &mut hbuf, table, false);
    ts.build_normals_from_height(&hbuf, 3.8);
    ts
}

/// Crystal-clear acrylic texture for custom-shaped upper mini-decks (no baked rectangular border).
pub fn upper_clear_acrylic(table: &TableDef) -> TextureSet {
    let mut ts = TextureSet::new(UPPER_W, UPPER_H);
    let mut hbuf = vec![0.5f32; UPPER_W * UPPER_H];
    let tint = table.art.palette.upper_tint;
    let seed = table.art.seed;

    for y in 0..UPPER_H {
        let v = y as f32 / UPPER_H as f32;
        for x in 0..UPPER_W {
            let u = x as f32 / UPPER_W as f32;
            let idx = (y * UPPER_W + x) * 4;
            let micro = fbm2(u * 14.0, v * 14.0, seed ^ 0xA641, 2);
            let alpha = (tint[3] + 0.025 * micro).clamp(0.06, 0.16);
            ts.albedo[idx] = lin_to_srgb_u8(tint[0]);
            ts.albedo[idx + 1] = lin_to_srgb_u8(tint[1]);
            ts.albedo[idx + 2] = lin_to_srgb_u8(tint[2]);
            ts.albedo[idx + 3] = (alpha * 255.0) as u8;
            ts.orm[idx] = 255;
            ts.orm[idx + 1] = 16; // ultra-glossy acrylic (rough ~0.06)
            ts.orm[idx + 2] = 10;
            ts.orm[idx + 3] = 250;
            ts.emissive[idx] = 0;
            ts.emissive[idx + 1] = 0;
            ts.emissive[idx + 2] = 0;
            ts.emissive[idx + 3] = 255;
            hbuf[y * UPPER_W + x] = 0.5 + (micro - 0.5) * 0.03;
        }
    }
    ts.build_normals_from_height(&hbuf, 2.0);
    ts
}
