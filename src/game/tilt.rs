#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltLevel {
    Clear,
    Warning,
    Danger,
    Tilted,
}

#[derive(Clone, Debug)]
pub struct TiltState {
    pub bumps: u8,
    pub cooldown: f32,
    pub decay_timer: f32,
    pub banner_timer: f32,
    pub tilted: bool,
}

impl Default for TiltState {
    fn default() -> Self {
        Self::new()
    }
}

impl TiltState {
    pub const COOLDOWN_SECS: f32 = 0.35;
    pub const WINDOW_SECS: f32 = 3.0;

    pub fn new() -> Self {
        Self {
            bumps: 0,
            cooldown: 0.0,
            decay_timer: 0.0,
            banner_timer: 0.0,
            tilted: false,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn level(&self) -> TiltLevel {
        if self.tilted {
            TiltLevel::Tilted
        } else {
            match self.bumps {
                0 => TiltLevel::Clear,
                1 => TiltLevel::Warning,
                _ => TiltLevel::Danger,
            }
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if self.cooldown > 0.0 {
            self.cooldown = (self.cooldown - dt).max(0.0);
        }
        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
        }
        if !self.tilted && self.bumps > 0 {
            self.decay_timer -= dt;
            if self.decay_timer <= 0.0 {
                self.bumps = 0;
                self.decay_timer = 0.0;
            }
        }
    }

    /// Attempts a nudge. Returns Some(new_level) if accepted and counted, None if ignored (cooldown / tilted / in_plunger).
    pub fn try_nudge(&mut self, in_plunger: bool) -> Option<TiltLevel> {
        if self.tilted || in_plunger || self.cooldown > 0.0 {
            return None;
        }
        self.cooldown = Self::COOLDOWN_SECS;
        self.decay_timer = Self::WINDOW_SECS;
        self.bumps = (self.bumps + 1).min(3);
        if self.bumps >= 3 {
            self.tilted = true;
            self.banner_timer = 999.0;
        } else {
            self.banner_timer = 0.85;
        }
        Some(self.level())
    }
}
