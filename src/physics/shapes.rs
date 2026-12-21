use crate::physics::{Deck, Vec2, BALL_R};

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
    DropTarget { group: u8, idx: u8, sink: f32 },
    Standup { tag: u8 },
    Gate,
    MovingShield { path: [Vec2; 2], period: f32, phase: f32, half_len: f32, thick: f32 },
    Bobbing { base: Vec2, amp: f32, period: f32, phase: f32, r: f32 },
    RotatingDoor { centre: Vec2, r: f32 },
    CaptiveBall { rest: Vec2, axis: Vec2, travel: f32 },
    VariTarget { axis: Vec2, travel: f32 },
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
    /// For CaptiveBall / VariTarget: current displacement along `axis` in [0, travel].
    pub kin_disp: f32,
    /// For CaptiveBall: current 1D velocity along `axis`.
    pub kin_vel: f32,
    /// Base shape cached for VariTarget displacement.
    pub base_shape: Shape,
    /// For VariTarget: quantised detent (0..=4).
    pub vari_detent: u8,
    /// For CaptiveBall: prevents double-triggering travel end event before return.
    pub kin_latched: bool,
    /// For DropTarget: target enabled state drives sink animation (0 = up, 1 = sunk).
    pub target_down: bool,
    /// Defers popping a DropTarget back up while a ball sits over it.
    pub pending_up: bool,
    /// For Bumper / RotatingDoor: brief visual flash / spin timer in seconds.
    pub flash_timer: f32,
    /// For RotatingDoor: cumulative spin angle (radians).
    pub door_spin: f32,
    /// For one-way wire Gate: dynamic hinge swing angle (radians, 0 = rest).
    pub gate_angle: f32,
    /// For one-way wire Gate: angular velocity (rad/s).
    pub gate_omega: f32,
    /// For one-way wire Gate: debounce timer between GatePass events.
    pub gate_cooldown: f32,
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
            kin_disp: 0.0,
            kin_vel: 0.0,
            base_shape: shape,
            vari_detent: 0,
            kin_latched: false,
            target_down: false,
            pending_up: false,
            flash_timer: 0.0,
            door_spin: 0.0,
            gate_angle: 0.0,
            gate_omega: 0.0,
            gate_cooldown: 0.0,
        }
    }

    pub fn with_one_way(mut self, allow_dir: Vec2) -> Self {
        self.one_way = Some(allow_dir.normalized());
        self
    }

    /// Bounding box (min, max) in physics world coordinates.
    pub fn aabb(&self, pad: f32) -> (Vec2, Vec2) {
        let extra = pad + 0.006;
        match self.shape {
            Shape::Segment { a, b, thick } => {
                let p = thick + extra;
                let mn = Vec2::new(a.x.min(b.x) - p, a.y.min(b.y) - p);
                let mx = Vec2::new(a.x.max(b.x) + p, a.y.max(b.y) + p);
                (mn, mx)
            }
            Shape::Arc { c, r, thick, .. } => {
                let p = r + thick + extra;
                (Vec2::new(c.x - p, c.y - p), Vec2::new(c.x + p, c.y + p))
            }
            Shape::Circle { c, r } => {
                let p = r + extra;
                (Vec2::new(c.x - p, c.y - p), Vec2::new(c.x + p, c.y + p))
            }
        }
    }

    pub fn is_dynamic(&self) -> bool {
        matches!(
            self.kind,
            ColliderKind::MovingShield { .. }
                | ColliderKind::Bobbing { .. }
                | ColliderKind::CaptiveBall { .. }
                | ColliderKind::VariTarget { .. }
        )
    }

    pub fn is_solid_for_tunnel_check(&self) -> bool {
        self.enabled
            && self.one_way.is_none()
            && !matches!(
                self.kind,
                ColliderKind::Gate | ColliderKind::CaptiveBall { .. } | ColliderKind::VariTarget { .. }
            )
    }

    /// Advances dynamic collider kinematics. Returns `Some(event_pos)` when a CaptiveBall reaches its travel target.
    pub fn update_dynamic(&mut self, sim_time: f32, dt: f32) -> Option<Vec2> {
        let tau = core::f32::consts::TAU;
        if self.flash_timer > 0.0 {
            self.flash_timer = (self.flash_timer - dt).max(0.0);
        }
        if let ColliderKind::DropTarget { sink, .. } = &mut self.kind {
            let goal = if self.target_down { 1.0 } else { 0.0 };
            let step = dt / 0.080; // 0 -> 1 over 80 ms
            if *sink < goal {
                *sink = (*sink + step).min(goal);
            } else if *sink > goal {
                *sink = (*sink - step).max(goal);
            }
        }
        match self.kind {
            ColliderKind::MovingShield { path, period, phase, half_len, thick } => {
                let p = period.max(0.2);
                let arg = tau * (sim_time / p) + phase;
                let t = 0.5 + 0.5 * arg.sin();
                let dt_arg = 0.5 * (tau / p) * arg.cos();
                let centre = path[0].lerp(path[1], t);
                let vel = (path[1] - path[0]) * dt_arg;
                // Subtle 9 deg tilt prevents any ball from perching dead-flat on top of the moving shield
                let tilt = half_len * 0.16;
                self.shape = Shape::Segment {
                    a: Vec2::new(centre.x - half_len, centre.y - tilt),
                    b: Vec2::new(centre.x + half_len, centre.y + tilt),
                    thick,
                };
                self.surf_vel = vel;
                self.dynamic_offset = centre - path[0].lerp(path[1], 0.5);
                None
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
                None
            }
            ColliderKind::CaptiveBall { rest, axis, travel } => {
                let ax = axis.normalized_or(Vec2::new(0.0, -1.0));
                let mut reached = None;
                // Gravity/spring return slope keeps ball gently returning toward rest
                if self.kin_disp > 0.0 || self.kin_vel != 0.0 {
                    // Gentle lane return acceleration (back toward rest) + friction
                    self.kin_vel -= 1.55 * dt;
                    self.kin_vel *= (1.0 - 0.85 * dt).max(0.0);
                    self.kin_disp += self.kin_vel * dt;
                    if self.kin_disp >= travel {
                        self.kin_disp = travel;
                        if !self.kin_latched {
                            self.kin_latched = true;
                            reached = Some(rest + ax * travel);
                        }
                        if self.kin_vel > 0.0 {
                            self.kin_vel *= -0.65;
                        }
                    } else if self.kin_disp <= 0.0 {
                        self.kin_disp = 0.0;
                        self.kin_vel = 0.0;
                        self.kin_latched = false;
                    }
                }
                let c = rest + ax * self.kin_disp;
                self.shape = Shape::Circle { c, r: BALL_R };
                self.surf_vel = ax * self.kin_vel;
                self.dynamic_offset = ax * self.kin_disp;
                reached
            }
            ColliderKind::VariTarget { axis, .. } => {
                let ax = axis.normalized_or(Vec2::new(0.0, -1.0));
                let off = ax * self.kin_disp;
                if let Shape::Segment { a, b, thick } = self.base_shape {
                    self.shape = Shape::Segment { a: a + off, b: b + off, thick };
                }
                self.dynamic_offset = off;
                self.surf_vel = Vec2::ZERO;
                None
            }
            _ => None,
        }
    }

    /// Tick non-dynamic visual animation timers (drop-target sink, flash, door spin, wire gate swing).
    pub fn tick_visual(&mut self, dt: f32) {
        if self.flash_timer > 0.0 {
            self.flash_timer = (self.flash_timer - dt).max(0.0);
        }
        if self.gate_cooldown > 0.0 {
            self.gate_cooldown = (self.gate_cooldown - dt).max(0.0);
        }
        if matches!(self.kind, ColliderKind::Gate)
            && (self.gate_angle.abs() > 1e-4 || self.gate_omega.abs() > 1e-4)
        {
            // Spring-damped return to rest wire bar (0.0)
            let k = 85.0f32;
            let damp = 10.5f32;
            let acc = -k * self.gate_angle - damp * self.gate_omega;
            self.gate_omega += acc * dt;
            self.gate_angle += self.gate_omega * dt;
            if self.gate_angle < 0.0 {
                self.gate_angle = 0.0;
                if self.gate_omega < -0.5 {
                    self.gate_omega = -self.gate_omega * 0.22;
                } else {
                    self.gate_omega = 0.0;
                }
            } else if self.gate_angle > 1.40 {
                self.gate_angle = 1.40;
                self.gate_omega = 0.0;
            }
        }
        if let ColliderKind::DropTarget { sink, .. } = &mut self.kind {
            let goal = if self.target_down { 1.0 } else { 0.0 };
            let step = dt / 0.080;
            if *sink < goal {
                *sink = (*sink + step).min(goal);
            } else if *sink > goal {
                *sink = (*sink - step).max(goal);
            }
        }
        if let ColliderKind::RotatingDoor { .. } = self.kind {
            if self.flash_timer > 0.0 {
                self.door_spin += dt * 10.0 * (self.flash_timer / 0.6).min(1.0);
            }
        }
    }
}
