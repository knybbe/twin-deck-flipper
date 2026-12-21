use crate::physics::{BallId, BallMode, Deck, World, BALL_R, DT_TICK};
use crate::tables::geom3::{phys_to_table3, upper_z_for_table};
use crate::tables::TableDef;
use glam::{Quat, Vec3};

/// Visual chrome ball radius (~18% larger than physics radius for crisp mobile readability).
pub const VISUAL_BALL_R: f32 = BALL_R * 1.18;

#[derive(Clone, Debug)]
pub struct BallPose {
    pub id: BallId,
    pub pos_table: Vec3,
    pub deck_z: f32,
    pub speed: f32,
    pub rot: Quat,
}

#[derive(Clone, Debug, Default)]
pub struct InterpState {
    pub prev_balls: Vec<(BallId, Vec3)>,
    pub cur_balls: Vec<(BallId, Vec3)>,
    pub cur_meta: Vec<(BallId, f32, f32)>, // (id, deck_z, speed)
    pub trails: Vec<(BallId, Vec<Vec3>)>,
    pub ball_rots: Vec<(BallId, Quat)>,
    pub prev_flippers: Vec<(u32, f32)>,
    pub cur_flippers: Vec<(u32, f32)>,
}

impl InterpState {
    pub fn snapshot(&mut self, world: &World, table: &TableDef) {
        self.prev_balls = self.cur_balls.clone();
        self.cur_balls.clear();
        self.cur_meta.clear();
        for b in &world.balls {
            let (tp, deck_z) = match b.mode {
                BallMode::Free { deck } => {
                    let dz = match deck {
                        Deck::Lower => 0.0,
                        Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, b.pos.y * 0.5),
                    };
                    (Vec3::from_array(phys_to_table3(b.pos, dz + VISUAL_BALL_R)), dz)
                }
                BallMode::InPlunger => (Vec3::from_array(phys_to_table3(b.pos, VISUAL_BALL_R)), 0.0),
                BallMode::Captured { hole, .. } => {
                    let h = world.holes.iter().find(|x| x.id == hole);
                    let (pos, dz) = match h {
                        Some(hl) => {
                            let dz = match hl.deck {
                                Deck::Lower => -0.012,
                                Deck::Upper => upper_z_for_table(table.upper_extra_pitch_deg, hl.c.y * 0.5) - 0.012,
                            };
                            (hl.c, dz)
                        }
                        None => (b.pos, -0.012),
                    };
                    (Vec3::from_array(phys_to_table3(pos, dz + VISUAL_BALL_R)), dz)
                }
                BallMode::Transit { path, s, .. } => {
                    if let Some(tp) = world.path_by_id(path) {
                        let (p2, h) = tp.sample_3d_pos(s);
                        (Vec3::from_array(phys_to_table3(p2, h + VISUAL_BALL_R)), h)
                    } else {
                        (Vec3::from_array(phys_to_table3(b.pos, VISUAL_BALL_R)), 0.0)
                    }
                }
            };
            let spd = b.vel.len();
            self.cur_balls.push((b.id, tp));
            self.cur_meta.push((b.id, deck_z, spd));

            // Compact motion trail ring (6 recent positions) for fast-moving balls
            if let Some((_, hist)) = self.trails.iter_mut().find(|(id, _)| *id == b.id) {
                if hist.last().is_none_or(|p| p.distance_squared(tp) > 0.25) {
                    hist.clear();
                }
                hist.push(tp);
                if hist.len() > 7 {
                    hist.remove(0);
                }
            } else {
                self.trails.push((b.id, vec![tp]));
            }

            // Integrate rolling spin quaternion about z_hat x v_hat
            let v3 = Vec3::new(b.vel.x, -b.vel.y, 0.0);
            if spd > 0.01 {
                let axis = Vec3::Z.cross(v3 / spd).normalize_or_zero();
                let d_ang = (spd / VISUAL_BALL_R) * DT_TICK;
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
        self.trails.retain(|(id, _)| self.cur_balls.iter().any(|(cid, _)| cid == id));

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
                let (deck_z, speed) = self
                    .cur_meta
                    .iter()
                    .find(|(mid, _, _)| *mid == id)
                    .map_or((0.0, 0.0), |(_, dz, sp)| (*dz, *sp));
                let rot = self
                    .ball_rots
                    .iter()
                    .find(|(rid, _)| *rid == id)
                    .map_or(Quat::IDENTITY, |(_, q)| *q);
                BallPose { id, pos_table: pos, deck_z, speed, rot }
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
