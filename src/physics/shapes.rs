use crate::physics::{Deck, Vec2};

pub type ColliderId = u32;

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Segment { a: Vec2, b: Vec2, thick: f32 },
    Arc { c: Vec2, r: f32, a0: f32, a1: f32, thick: f32 },
    Circle { c: Vec2, r: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColliderKind {
    Wall,
    Rubber,
    Bumper,
    Sling { kick: f32, active_normal: Vec2 },
    DropTarget { group: u8, idx: u8 },
    Standup { tag: u8 },
    Gate,
    MovingShield { path: [Vec2; 2], period: f32, phase: f32, half_len: f32, thick: f32 },
    Bobbing { base: Vec2, amp: f32, period: f32, phase: f32, r: f32 },
    RotatingDoor { centre: Vec2, r: f32 },
}

#[derive(Clone, Debug)]
pub struct Collider {
    pub id: ColliderId,
    pub deck: Deck,
    pub shape: Shape,
    pub kind: ColliderKind,
    pub enabled: bool,
    /// If Some(dir), the collider allows passage when dot(ball.vel, dir) > 0.
    pub one_way: Option<Vec2>,
    pub surf_vel: Vec2,
    pub dynamic_offset: Vec2,
}

impl Collider {
    pub fn new(id: ColliderId, deck: Deck, shape: Shape, kind: ColliderKind) -> Self {
        Self {
            id,
            deck,
            shape,
            kind,
            enabled: true,
            one_way: None,
            surf_vel: Vec2::ZERO,
            dynamic_offset: Vec2::ZERO,
        }
    }

    pub fn with_one_way(mut self, allow_dir: Vec2) -> Self {
        self.one_way = Some(allow_dir.normalized());
        self
    }

    /// Bounding box (min, max) in physics world coordinates.
    pub fn aabb(&self, ball_r: f32) -> (Vec2, Vec2) {
        let pad = ball_r + 0.006;
        match self.shape {
            Shape::Segment { a, b, thick } => {
                let p = thick + pad;
                let mn = Vec2::new(a.x.min(b.x) - p, a.y.min(b.y) - p);
                let mx = Vec2::new(a.x.max(b.x) + p, a.y.max(b.y) + p);
                (mn, mx)
            }
            Shape::Arc { c, r, thick, .. } => {
                let p = r + thick + pad;
                (Vec2::new(c.x - p, c.y - p), Vec2::new(c.x + p, c.y + p))
            }
            Shape::Circle { c, r } => {
                let p = r + pad;
                (Vec2::new(c.x - p, c.y - p), Vec2::new(c.x + p, c.y + p))
            }
        }
    }

    pub fn is_dynamic(&self) -> bool {
        matches!(self.kind, ColliderKind::MovingShield { .. } | ColliderKind::Bobbing { .. })
    }

    pub fn update_dynamic(&mut self, sim_time: f32) {
        let tau = core::f32::consts::TAU;
        match self.kind {
            ColliderKind::MovingShield { path, period, phase, half_len, thick } => {
                let p = period.max(0.2);
                let arg = tau * (sim_time / p) + phase;
                let t = 0.5 + 0.5 * arg.sin();
                let dt = 0.5 * (tau / p) * arg.cos();
                let centre = path[0].lerp(path[1], t);
                let vel = (path[1] - path[0]) * dt;
                self.shape = Shape::Segment {
                    a: Vec2::new(centre.x - half_len, centre.y),
                    b: Vec2::new(centre.x + half_len, centre.y),
                    thick,
                };
                self.surf_vel = vel;
                self.dynamic_offset = centre - path[0].lerp(path[1], 0.5);
            }
            ColliderKind::Bobbing { base, amp, period, phase, r } => {
                let p = period.max(0.2);
                let arg = tau * (sim_time / p) + phase;
                let dy = amp * arg.sin();
                let vy = amp * (tau / p) * arg.cos();
                let c = Vec2::new(base.x, base.y + dy);
                self.shape = Shape::Circle { c, r };
                self.surf_vel = Vec2::new(0.0, vy);
                self.dynamic_offset = Vec2::new(0.0, dy);
            }
            _ => {}
        }
    }
}
