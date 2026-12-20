use crate::physics::{Deck, Side, Vec2, FLIPPER_OMEGA_DOWN, FLIPPER_OMEGA_UP};

pub type FlipperId = u32;

#[derive(Clone, Debug)]
pub struct Flipper {
    pub id: FlipperId,
    pub deck: Deck,
    pub side: Side,
    pub pivot: Vec2,
    pub len: f32,
    pub r_base: f32,
    pub r_tip: f32,
    pub rest: f32,
    pub up: f32,
    pub angle: f32,
    pub prev_angle: f32,
    pub omega: f32,
    pub target_up: bool,
    pub locked: bool,
}

impl Flipper {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: FlipperId,
        deck: Deck,
        side: Side,
        pivot: Vec2,
        len: f32,
        r_base: f32,
        r_tip: f32,
        rest: f32,
        up: f32,
    ) -> Self {
        Self {
            id,
            deck,
            side,
            pivot,
            len,
            r_base,
            r_tip,
            rest,
            up,
            angle: rest,
            prev_angle: rest,
            omega: 0.0,
            target_up: false,
            locked: false,
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.prev_angle = self.angle;
        let goal = if self.target_up && !self.locked {
            self.up
        } else {
            self.rest
        };
        let diff = goal - self.angle;
        if diff.abs() <= 1e-6 {
            self.angle = goal;
            self.omega = 0.0;
            return;
        }
        let going_up = (self.up - self.rest) * diff > 0.0;
        let max_rate = if going_up {
            FLIPPER_OMEGA_UP
        } else {
            FLIPPER_OMEGA_DOWN
        };
        let max_step = max_rate * dt;
        let step = diff.clamp(-max_step, max_step);
        self.angle += step;
        self.omega = step / dt;
    }

    #[inline]
    pub fn tip(&self) -> Vec2 {
        self.pivot + Vec2::from_angle(self.angle) * self.len
    }

    #[inline]
    pub fn radius_at(&self, t: f32) -> f32 {
        self.r_base + (self.r_tip - self.r_base) * t.clamp(0.0, 1.0)
    }

    #[inline]
    pub fn surface_vel(&self, contact: Vec2, omega: f32) -> Vec2 {
        (contact - self.pivot).perp_left() * omega
    }
}
