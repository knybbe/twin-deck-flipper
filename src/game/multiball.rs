#[derive(Clone, Debug, Default)]
pub struct MultiballState {
    pub active: bool,
    pub target_balls: u8,
    pub pending_spawns: u8,
    pub spawn_timer: f32,
    pub jackpots_scored: u32,
    pub super_lit: bool,
    pub left_ramp_jp: bool,
    pub right_ramp_jp: bool,
}

impl MultiballState {
    pub fn start(&mut self, total_balls: u8, current_balls: usize) {
        self.active = true;
        self.target_balls = total_balls.clamp(2, 4);
        let needed = (self.target_balls as usize).saturating_sub(current_balls);
        self.pending_spawns = needed as u8;
        self.spawn_timer = 0.25;
        self.jackpots_scored = 0;
        self.super_lit = false;
        self.left_ramp_jp = false;
        self.right_ramp_jp = false;
    }

    /// Returns true when another ball should be auto-launched.
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.pending_spawns == 0 {
            return false;
        }
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.pending_spawns -= 1;
            self.spawn_timer = 0.50;
            return true;
        }
        false
    }

    pub fn end(&mut self) {
        *self = Self::default();
    }
}
