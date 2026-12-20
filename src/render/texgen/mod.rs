pub mod archipelago;
pub mod canyon;
pub mod foundry;
pub mod noise;
pub mod raster;
pub mod sauna;

use crate::tables::TableDef;

pub const LOWER_W: usize = 1024;
pub const LOWER_H: usize = 2048;
pub const UPPER_W: usize = 512;
pub const UPPER_H: usize = 512;
pub const PROPS_W: usize = 512;
pub const PROPS_H: usize = 512;
pub const CAB_W: usize = 256;
pub const CAB_H: usize = 256;

#[derive(Clone, Debug)]
pub struct TextureSet {
    pub width: usize,
    pub height: usize,
    /// Linear-ish sRGB RGBA8 albedo (alpha used for translucent upper deck).
    pub albedo: Vec<u8>,
    /// Tangent-space normal map RGBA8.
    pub normal: Vec<u8>,
    /// R=AO, G=Roughness, B=Metallic, A=Clearcoat.
    pub orm: Vec<u8>,
    /// Emissive RGBA8.
    pub emissive: Vec<u8>,
}

impl TextureSet {
    pub fn new(width: usize, height: usize) -> Self {
        let len = width * height * 4;
        Self {
            width,
            height,
            albedo: vec![255; len],
            normal: vec![128; len],
            orm: vec![255; len],
            emissive: vec![0; len],
        }
    }

    pub fn build_normals_from_height(&mut self, height_buf: &[f32], strength: f32) {
        let w = self.width;
        let h = self.height;
        for y in 0..h {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            for x in 0..w {
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);
                let dx = (height_buf[y * w + xp] - height_buf[y * w + xm]) * strength;
                let dy = (height_buf[yp * w + x] - height_buf[ym * w + x]) * strength;
                let nx = -dx;
                let ny = dy; // UV v increases downward
                let nz = 1.0f32;
                let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
                let idx = (y * w + x) * 4;
                self.normal[idx] = ((nx * inv * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                self.normal[idx + 1] = ((ny * inv * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                self.normal[idx + 2] = ((nz * inv * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
                self.normal[idx + 3] = 255;
            }
        }
    }
}

pub struct TableTextures {
    pub lower: TextureSet,
    pub upper: TextureSet,
    pub props: TextureSet,
    pub cabinet: TextureSet,
}

pub fn generate_table_textures(table: &TableDef) -> TableTextures {
    let (lower, upper) = match table.id {
        crate::tables::TableId::SaunaFrost => (sauna::lower(table), sauna::upper(table)),
        crate::tables::TableId::OrbitalFoundry => (foundry::lower(table), foundry::upper(table)),
        crate::tables::TableId::ArchipelagoExpress => (archipelago::lower(table), archipelago::upper(table)),
        crate::tables::TableId::CanyonVault => (canyon::lower(table), canyon::upper(table)),
    };
    let props = generate_props_atlas(table.art.seed);
    let cabinet = generate_cabinet_tex(table.brass_cabinet, table.art.seed);
    TableTextures { lower, upper, props, cabinet }
}

/// 512x512 2x2 props atlas: TL=stone/birch, TR=hazard chevrons, BL=wood beam, BR=lighthouse stripes
fn generate_props_atlas(seed: u32) -> TextureSet {
    let mut ts = TextureSet::new(PROPS_W, PROPS_H);
    let mut hbuf = vec![0.5f32; PROPS_W * PROPS_H];
    for y in 0..PROPS_H {
        for x in 0..PROPS_W {
            let idx = (y * PROPS_W + x) * 4;
            let u = x as f32 / PROPS_W as f32;
            let v = y as f32 / PROPS_H as f32;
            let (col, ao, rough, met, cc, hv) = if u < 0.5 && v < 0.5 {
                // River stone / birch bark speckle
                let n = noise::fbm2(u * 26.0, v * 26.0, seed, 3);
                let g = 0.24 + n * 0.22;
                ([g * 1.05, g * 0.98, g * 0.92, 1.0], 0.8 + 0.2 * n, 0.82, 0.04, 0.0, n)
            } else if u >= 0.5 && v < 0.5 {
                // Amber-and-black hazard chevrons
                let s = ((u * 20.0 + v * 20.0).rem_euclid(2.0)) < 1.0;
                if s {
                    ([0.96, 0.68, 0.04, 1.0], 1.0, 0.34, 0.15, 0.3, 0.6)
                } else {
                    ([0.07, 0.08, 0.09, 1.0], 0.95, 0.44, 0.12, 0.1, 0.45)
                }
            } else if u < 0.5 && v >= 0.5 {
                // Warm timber beam grain
                let g = noise::fbm2(u * 6.0, v * 42.0, seed ^ 0x55AA, 3);
                ([0.36 + g * 0.20, 0.20 + g * 0.12, 0.10 + g * 0.06, 1.0], 0.9, 0.72, 0.02, 0.1, g)
            } else {
                // Red & cream stripes (lighthouse / awning)
                let band = (v * 16.0).rem_euclid(2.0) < 1.0;
                if band {
                    ([0.85, 0.20, 0.16, 1.0], 1.0, 0.28, 0.05, 0.6, 0.55)
                } else {
                    ([0.94, 0.90, 0.82, 1.0], 1.0, 0.28, 0.05, 0.6, 0.50)
                }
            };
            ts.albedo[idx] = (col[0] * 255.0) as u8;
            ts.albedo[idx + 1] = (col[1] * 255.0) as u8;
            ts.albedo[idx + 2] = (col[2] * 255.0) as u8;
            ts.albedo[idx + 3] = 255;
            ts.orm[idx] = (ao * 255.0) as u8;
            ts.orm[idx + 1] = (rough * 255.0) as u8;
            ts.orm[idx + 2] = (met * 255.0) as u8;
            ts.orm[idx + 3] = (cc * 255.0) as u8;
            hbuf[y * PROPS_W + x] = hv;
        }
    }
    ts.build_normals_from_height(&hbuf, 3.0);
    ts
}

fn generate_cabinet_tex(warm_maple: bool, seed: u32) -> TextureSet {
    let mut ts = TextureSet::new(CAB_W, CAB_H);
    let mut hbuf = vec![0.5f32; CAB_W * CAB_H];
    for y in 0..CAB_H {
        for x in 0..CAB_W {
            let u = x as f32 / CAB_W as f32;
            let v = y as f32 / CAB_H as f32;
            let g = noise::fbm2(u * 4.0, v * 32.0, seed ^ 0xCAB1, 3);
            let streak = (v * 90.0 + g * 8.0).sin() * 0.5 + 0.5;
            let idx = (y * CAB_W + x) * 4;
            let (r, gr, b) = if warm_maple {
                (0.28 + g * 0.14 + streak * 0.05, 0.15 + g * 0.08 + streak * 0.03, 0.07 + g * 0.04)
            } else {
                (0.11 + g * 0.07 + streak * 0.03, 0.08 + g * 0.05 + streak * 0.02, 0.07 + g * 0.05 + streak * 0.02)
            };
            ts.albedo[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            ts.albedo[idx + 1] = (gr.clamp(0.0, 1.0) * 255.0) as u8;
            ts.albedo[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            ts.albedo[idx + 3] = 255;
            ts.orm[idx] = 235;
            ts.orm[idx + 1] = (0.28 + (1.0 - streak) * 0.14).clamp(0.0, 1.0).mul_add(255.0, 0.0) as u8;
            ts.orm[idx + 2] = 24;
            ts.orm[idx + 3] = 150;
            hbuf[y * CAB_W + x] = g * 0.6 + streak * 0.4;
        }
    }
    ts.build_normals_from_height(&hbuf, 2.5);
    ts
}
