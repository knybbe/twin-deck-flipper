use crate::render::camera::table_to_world;
use crate::tables::geom3::{to_table3, upper_z_for_table};
use crate::tables::TableDef;
use glam::Vec3;

pub const MAX_POINT_LIGHTS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PointLight {
    /// World-space XYZ position + falloff radius in W.
    pub pos_radius: [f32; 4],
    /// Linear RGB color + intensity in W.
    pub color_intensity: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct LightRig {
    pub lights: [PointLight; MAX_POINT_LIGHTS],
    pub count: usize,
    pub flashes: Vec<(Vec3, [f32; 3], f32, f32)>, // (world_pos, rgb, intensity, ttl)
}

impl LightRig {
    pub fn add_flash(&mut self, world_pos: Vec3, color: [f32; 3], intensity: f32, ttl: f32) {
        if self.flashes.len() < 8 {
            self.flashes.push((world_pos, color, intensity, ttl));
        }
    }

    pub fn tick(&mut self, dt: f32) {
        for f in &mut self.flashes {
            f.3 -= dt;
        }
        self.flashes.retain(|f| f.3 > 0.0);
    }

    pub fn build(&mut self, table: &TableDef, t: f32, overdrive: bool, hot_stones: bool, tilted: bool, gi_color: [f32; 3]) {
        self.lights = [PointLight::default(); MAX_POINT_LIGHTS];
        self.count = 0;
        let dim = if tilted { 0.25 } else { 1.0 };

        // Base table prop lights
        for p in &table.props {
            if self.count >= MAX_POINT_LIGHTS {
                break;
            }
            if let Some(ls) = p.light {
                let z_base = match p.deck {
                    crate::physics::Deck::Lower => 0.0,
                    crate::physics::Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, p.ny),
                };
                let tp = to_table3(p.nx, p.ny, z_base + p.z_off + ls.height_offset);
                let wp = table_to_world(Vec3::from_array(tp));
                let mut col = ls.color;
                let mut inten = ls.intensity * dim;
                let pulse = 0.85 + 0.15 * (t * 2.4 + p.idx as f32 * 1.1).sin();
                inten *= pulse;
                if hot_stones && matches!(p.kind, crate::tables::PropKind::KiuasBumper) {
                    inten *= 2.0;
                }
                if overdrive && matches!(p.kind, crate::tables::PropKind::ReactorCore) {
                    col = [1.0, 0.65, 0.05];
                    inten *= 2.2;
                }
                self.lights[self.count] = PointLight {
                    pos_radius: [wp.x, wp.y, wp.z, ls.radius],
                    color_intensity: [col[0], col[1], col[2], inten],
                };
                self.count += 1;
            }
        }

        // Dynamic impact flash lights
        for &(wp, col, inten, ttl) in &self.flashes {
            if self.count >= MAX_POINT_LIGHTS {
                break;
            }
            let fade = (ttl / 0.25).clamp(0.0, 1.0);
            self.lights[self.count] = PointLight {
                pos_radius: [wp.x, wp.y, wp.z + 0.06, 0.42],
                color_intensity: [col[0], col[1], col[2], inten * fade * dim],
            };
            self.count += 1;
        }

        // Focused GI accent lamps near the flippers and mid playfield (lower wash for punchy contrast!)
        for &(nx, ny, z, r, inten) in &[
            (0.24f32, 0.82f32, 0.15f32, 0.58f32, 0.68f32),
            (0.66, 0.82, 0.15, 0.58, 0.68),
            (0.45, 0.34, 0.30, 0.78, 0.62),
        ] {
            if self.count >= MAX_POINT_LIGHTS {
                break;
            }
            let wp = table_to_world(Vec3::from_array(to_table3(nx, ny, z)));
            let c = if overdrive { [1.0, 0.72, 0.25] } else { gi_color };
            self.lights[self.count] = PointLight {
                pos_radius: [wp.x, wp.y, wp.z, r],
                color_intensity: [c[0], c[1], c[2], inten * dim],
            };
            self.count += 1;
        }
    }
}
