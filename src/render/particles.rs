use crate::game::{FxEvent, FxKind, Rng};
use crate::physics::Deck;
use crate::render::camera::table_to_world;
use crate::tables::geom3::{to_table3, upper_z_for_table};
use crate::tables::{PropKind, TableDef};
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleGpu {
    pub pos_size: [f32; 4],
    pub color_alpha: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub color: [f32; 3],
    pub size: f32,
    pub age: f32,
    pub life: f32,
    pub grow: f32,
}

pub struct ParticleSystem {
    pub items: Vec<Particle>,
    rng: Rng,
    steam_acc: f32,
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new(0xFA77_1C1E)
    }
}

impl ParticleSystem {
    pub const MAX_PARTICLES: usize = 256;

    pub fn new(seed: u32) -> Self {
        Self {
            items: Vec::with_capacity(Self::MAX_PARTICLES),
            rng: Rng::new(seed),
            steam_acc: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn spawn_fx(&mut self, ev: &FxEvent, table: &TableDef) {
        let z0 = match ev.deck {
            Deck::Lower => 0.04,
            Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, ev.ny) + 0.04,
        };
        let base = table_to_world(Vec3::from_array(to_table3(ev.nx, ev.ny, z0)));
        let (count, spd, size, life, rise, grow) = match ev.kind {
            FxKind::SteamBurst => (20usize, 0.25, 0.025, 1.4, 0.18, 0.055),
            FxKind::GoldSparkle => (24, 0.55, 0.015, 0.65, 0.22, -0.012),
            FxKind::PlasmaFlash => (16, 0.50, 0.018, 0.50, 0.15, -0.015),
            FxKind::JackpotBurst => (28, 0.65, 0.020, 0.85, 0.25, -0.015),
            FxKind::BumperFlash | FxKind::SlingFlash | FxKind::SparkBurst => (12, 0.42, 0.014, 0.45, 0.12, -0.012),
            _ => return,
        };
        for _ in 0..count {
            if self.items.len() >= Self::MAX_PARTICLES {
                break;
            }
            let a = self.rng.f32_01() * core::f32::consts::TAU;
            let r = self.rng.f32_01() * spd;
            let vz = rise * (0.5 + self.rng.f32_01());
            self.items.push(Particle {
                pos: base,
                vel: Vec3::new(a.cos() * r, a.sin() * r, vz),
                color: [
                    ev.color[0] * (1.2 + ev.intensity * 0.4),
                    ev.color[1] * (1.2 + ev.intensity * 0.4),
                    ev.color[2] * (1.2 + ev.intensity * 0.4),
                ],
                size: size * (0.7 + 0.6 * self.rng.f32_01()),
                age: 0.0,
                life: life * (0.75 + 0.5 * self.rng.f32_01()),
                grow,
            });
        }
    }

    pub fn tick(&mut self, dt: f32, table: &TableDef) {
        // Ambient sauna steam wisps: 6/s per kiuas bumper
        self.steam_acc += dt * 6.0;
        if self.steam_acc >= 1.0 {
            self.steam_acc -= 1.0;
            for p in &table.props {
                if matches!(p.kind, PropKind::KiuasBumper | PropKind::KiuasBashToy) && self.items.len() < Self::MAX_PARTICLES {
                    let tp = to_table3(p.nx, p.ny, 0.085);
                    let pos = table_to_world(Vec3::from_array(tp));
                    self.items.push(Particle {
                        pos: pos + Vec3::new((self.rng.f32_01() - 0.5) * 0.04, (self.rng.f32_01() - 0.5) * 0.04, 0.0),
                        vel: Vec3::new((self.rng.f32_01() - 0.5) * 0.04, (self.rng.f32_01() - 0.5) * 0.04, 0.16),
                        color: [0.85, 0.94, 1.0],
                        size: 0.022,
                        age: 0.0,
                        life: 1.5,
                        grow: 0.04,
                    });
                }
            }
        }

        for pt in &mut self.items {
            pt.age += dt;
            pt.pos += pt.vel * dt;
            pt.vel *= (1.0 - 1.2 * dt).max(0.0);
        }
        self.items.retain(|pt| pt.age < pt.life);
    }

    pub fn pack_gpu(&self, out: &mut Vec<ParticleGpu>) {
        out.clear();
        for pt in &self.items {
            let u = (pt.age / pt.life).clamp(0.0, 1.0);
            let alpha = (u * core::f32::consts::PI).sin().max(0.0) * 0.65;
            let sz = (pt.size + pt.grow * u).max(0.004);
            out.push(ParticleGpu {
                pos_size: [pt.pos.x, pt.pos.y, pt.pos.z, sz],
                color_alpha: [pt.color[0], pt.color[1], pt.color[2], alpha],
            });
        }
    }
}
