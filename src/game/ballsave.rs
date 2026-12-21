#[derive(Clone, Debug, Default)]
pub struct BallSave {
    pub remaining: f32,
    pub pending_relaunch: f32,
}

impl BallSave {
    pub const LAUNCH_SECS: f32 = crate::physics::BALL_SAVE_SECS;
    pub const MULTIBALL_SECS: f32 = 10.0;
    pub const BLINK_SECS: f32 = 2.5;

    pub fn reset(&mut self) {
        self.remaining = 0.0;
        self.pending_relaunch = 0.0;
    }

    pub fn arm(&mut self, secs: f32) {
        self.remaining = self.remaining.max(secs);
    }

    pub fn cancel(&mut self) {
        self.remaining = 0.0;
        self.pending_relaunch = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.remaining > 0.0
    }

    pub fn is_blinking(&self) -> bool {
        self.remaining > 0.0 && self.remaining <= Self::BLINK_SECS
    }

    pub fn tick(&mut self, dt: f32) -> bool {
        if self.remaining > 0.0 {
            self.remaining = (self.remaining - dt).max(0.0);
        }
        if self.pending_relaunch > 0.0 {
            self.pending_relaunch -= dt;
            if self.pending_relaunch <= 0.0 {
                self.pending_relaunch = 0.0;
                return true;
            }
        }
        false
    }

    pub fn try_save(&mut self) -> bool {
        if self.remaining > 0.0 {
            self.pending_relaunch = 0.8;
            true
        } else {
            false
        }
    }
}
