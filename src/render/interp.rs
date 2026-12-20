use crate::physics::{BallId, BallMode, Deck, World, BALL_R, DT_TICK};
use crate::tables::geom3::{phys_to_table3, upper_z_for_table};
use crate::tables::TableDef;
use glam::{Quat, Vec3};

#[derive(Clone, Debug)]
pub struct BallPose {
    pub id: BallId,
    pub pos_table: Vec3,
    pub rot: Quat,
}

#[derive(Clone, Debug, Default)]
pub struct InterpState {
    pub prev_balls: Vec<(BallId, Vec3)>,
    pub cur_balls: Vec<(BallId, Vec3)>,
    pub ball_rots: Vec<(BallId, Quat)>,
    pub prev_flippers: Vec<(u32, f32)>,
    pub cur_flippers: Vec<(u32, f32)>,
}

impl InterpState {
    pub fn snapshot(&mut self, world: &World, table: &TableDef) {
        self.prev_balls = self.cur_balls.clone();
        self.cur_balls.clear();
        for b in &world.balls {
            let tp = match b.mode {
                BallMode::Free { deck } => {
                    let z = match deck {
                        Deck::Lower => BALL_R,
                        Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, b.pos.y * 0.5) + BALL_R,
                    };
                    Vec3::from_array(phys_to_table3(b.pos, z))
                }
                BallMode::InPlunger => Vec3::from_array(phys_to_table3(b.pos, BALL_R)),
                BallMode::Captured { hole, .. } => {
                    let h = world.holes.iter().find(|x| x.id == hole);
                    let (pos, z) = match h {
                        Some(hl) => {
                            let dz = match hl.deck {
                                Deck::Lower => -0.012,
                                Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, hl.c.y * 0.5) - 0.012,
                            };
                            (hl.c, dz + BALL_R)
                        }
                        None => (b.pos, BALL_R),
                    };
                    Vec3::from_array(phys_to_table3(pos, z))
                }
                BallMode::Transit { path, s, .. } => {
                    if let Some(tp) = world.path_by_id(path) {
                        let (p2, h) = tp.sample_3d_pos(s);
                        Vec3::from_array(phys_to_table3(p2, h + BALL_R))
                    } else {
                        Vec3::from_array(phys_to_table3(b.pos, BALL_R))
                    }
                }
            };
            self.cur_balls.push((b.id, tp));

            // Integrate rolling spin quaternion about z_hat x v_hat
            let v3 = Vec3::new(b.vel.x, -b.vel.y, 0.0);
            let spd = v3.length();
            if spd > 0.01 {
                let axis = Vec3::Z.cross(v3 / spd).normalize_or_zero();
                let d_ang = (spd / BALL_R) * DT_TICK;
                let dq = Quat::from_axis_angle(axis, d_ang);
                if let Some((_, q)) = self.ball_rots.iter_mut().find(|(id, _)| *id == b.id) {
                    *q = (dq * *q).normalize();
                } else {
                    self.ball_rots.push((b.id, dq));
                }
            } else if !self.ball_rots.iter().any(|(id, _)| *id == b.id) {
                self.ball_rots.push((b.id, Quat::IDENTITY));
            }
        }
        self.ball_rots.retain(|(id, _)| self.cur_balls.iter().any(|(cid, _)| cid == id));

        self.prev_flippers = self.cur_flippers.clone();
        self.cur_flippers.clear();
        for fl in &world.flippers {
            self.cur_flippers.push((fl.id, fl.angle));
        }
    }

    pub fn balls_at(&self, alpha: f32) -> Vec<BallPose> {
        let a = alpha.clamp(0.0, 1.0);
        self.cur_balls
            .iter()
            .map(|&(id, cur)| {
                let prev = self
                    .prev_balls
                    .iter()
                    .find(|(pid, _)| *pid == id)
                    .map_or(cur, |(_, p)| *p);
                let pos = if prev.distance_squared(cur) > 0.25 {
                    cur
                } else {
                    prev.lerp(cur, a)
                };
                let rot = self
                    .ball_rots
                    .iter()
                    .find(|(rid, _)| *rid == id)
                    .map_or(Quat::IDENTITY, |(_, q)| *q);
                BallPose { id, pos_table: pos, rot }
            })
            .collect()
    }

    pub fn flipper_angle(&self, id: u32, alpha: f32, fallback: f32) -> f32 {
        let a = alpha.clamp(0.0, 1.0);
        let cur = self
            .cur_flippers
            .iter()
            .find(|(fid, _)| *fid == id)
            .map_or(fallback, |(_, ang)| *ang);
        let prev = self
            .prev_flippers
            .iter()
            .find(|(fid, _)| *fid == id)
            .map_or(cur, |(_, ang)| *ang);
        prev + (cur - prev) * a
    }
}
