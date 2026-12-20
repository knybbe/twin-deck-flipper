use crate::render::texgen::TextureSet;
use crate::tables::TableDef;

#[inline]
pub fn set_px(ts: &mut TextureSet, x: usize, y: usize, rgb: [f32; 3], alpha: f32, orm: [f32; 4], em: [f32; 3]) {
    let idx = (y * ts.width + x) * 4;
    ts.albedo[idx] = (rgb[0].clamp(0.0, 1.0) * 255.0) as u8;
    ts.albedo[idx + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0) as u8;
    ts.albedo[idx + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0) as u8;
    ts.albedo[idx + 3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
    ts.orm[idx] = (orm[0].clamp(0.0, 1.0) * 255.0) as u8;
    ts.orm[idx + 1] = (orm[1].clamp(0.0, 1.0) * 255.0) as u8;
    ts.orm[idx + 2] = (orm[2].clamp(0.0, 1.0) * 255.0) as u8;
    ts.orm[idx + 3] = (orm[3].clamp(0.0, 1.0) * 255.0) as u8;
    ts.emissive[idx] = (em[0].clamp(0.0, 1.0) * 255.0) as u8;
    ts.emissive[idx + 1] = (em[1].clamp(0.0, 1.0) * 255.0) as u8;
    ts.emissive[idx + 2] = (em[2].clamp(0.0, 1.0) * 255.0) as u8;
    ts.emissive[idx + 3] = 255;
}

/// Stamps crisp recessed metal bezels around every Lower Deck insert so the playfield art
/// reads like genuine screen-printed commercial pinball wood/metal.
pub fn stamp_insert_bezels(ts: &mut TextureSet, hbuf: &mut [f32], table: &TableDef, is_upper: bool) {
    let w = ts.width;
    let h = ts.height;
    let deck = if is_upper { crate::physics::Deck::Upper } else { crate::physics::Deck::Lower };
    for ins in &table.art.inserts {
        if ins.deck != deck {
            continue;
        }
        let (u_c, v_c, rx, ry) = if is_upper {
            let ux = (ins.nx - 0.095) / (0.805 - 0.095);
            let vy = (ins.ny - 0.045) / (0.470 - 0.045);
            (ux, vy, ins.radius * 1.45 / 0.71, ins.radius * 1.45 / 0.425)
        } else {
            (ins.nx, ins.ny, ins.radius * 1.25, ins.radius * 0.625)
        };
        let x0 = ((u_c - rx * 1.35) * w as f32).floor().max(0.0) as usize;
        let x1 = ((u_c + rx * 1.35) * w as f32).ceil().min((w - 1) as f32) as usize;
        let y0 = ((v_c - ry * 1.35) * h as f32).floor().max(0.0) as usize;
        let y1 = ((v_c + ry * 1.35) * h as f32).ceil().min((h - 1) as f32) as usize;
        for y in y0..=y1 {
            let v = y as f32 / h as f32;
            let dy = (v - v_c) / ry;
            for x in x0..=x1 {
                let u = x as f32 / w as f32;
                let dx = (u - u_c) / rx;
                let d = (dx * dx + dy * dy).sqrt();
                if d > 0.78 && d < 1.05 {
                    let idx = (y * w + x) * 4;
                    // Dark painted bezel rim around insert cutout
                    ts.albedo[idx] = (ts.albedo[idx] as f32 * 0.25) as u8;
                    ts.albedo[idx + 1] = (ts.albedo[idx + 1] as f32 * 0.25) as u8;
                    ts.albedo[idx + 2] = (ts.albedo[idx + 2] as f32 * 0.28) as u8;
                    ts.orm[idx + 1] = 72; // glossy bezel edge
                    hbuf[y * w + x] -= 0.18;
                }
            }
        }
    }
}

/// Signed distance to segment (a, b) in normalized aspect-corrected coords (x in 0..1, y in 0..2).
#[inline]
pub fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-8)).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

/// Draws a sleek glowing neon shooter-lane divider strip & chevron guide on Lower Deck.
pub fn shooter_lane_mask(nx: f32, ny: f32) -> f32 {
    if nx > 0.892 && nx < 0.966 && ny > 0.12 && ny < 0.96 {
        1.0
    } else {
        0.0
    }
}
