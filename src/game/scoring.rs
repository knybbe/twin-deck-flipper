pub const MULT_LADDER: [u8; 6] = [1, 2, 3, 4, 6, 8];

#[derive(Clone, Debug)]
pub struct ScoringState {
    pub mult_step: usize,
    pub overdrive_timer: f32,
    pub overdrive_locked: bool,
    pub combo_count: u32,
    pub combo_timer: f32,
    pub combo_banner_timer: f32,
    pub targets_hit: u32,
    pub ramps_orbits: u32,
    pub upper_visits: u32,
    pub total_combos: u32,
    pub table_bonus_units: u32,
}

impl Default for ScoringState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScoringState {
    pub const COMBO_WINDOW_SECS: f32 = 4.0;
    pub const OVERDRIVE_SECS: f32 = 30.0;

    pub fn new() -> Self {
        Self {
            mult_step: 0,
            overdrive_timer: 0.0,
            overdrive_locked: false,
            combo_count: 0,
            combo_timer: 0.0,
            combo_banner_timer: 0.0,
            targets_hit: 0,
            ramps_orbits: 0,
            upper_visits: 0,
            total_combos: 0,
            table_bonus_units: 0,
        }
    }

    pub fn reset_for_ball(&mut self) {
        *self = Self::new();
    }

    pub fn table_mult(&self) -> u8 {
        MULT_LADDER[self.mult_step.min(MULT_LADDER.len() - 1)]
    }

    pub fn overdrive_active(&self) -> bool {
        self.overdrive_locked || self.overdrive_timer > 0.0
    }

    pub fn eff_mult(&self) -> u8 {
        let ov = if self.overdrive_active() { 3 } else { 1 };
        (self.table_mult() * ov).min(8)
    }

    pub fn advance_multiplier(&mut self) -> u8 {
        if self.mult_step + 1 < MULT_LADDER.len() {
            self.mult_step += 1;
        }
        self.table_mult()
    }

    pub fn register_major_shot(&mut self) -> Option<u64> {
        if self.combo_timer > 0.0 {
            self.combo_count += 1;
            self.combo_timer = Self::COMBO_WINDOW_SECS;
            if self.combo_count >= 2 {
                self.total_combos += 1;
                self.combo_banner_timer = 1.6;
                return Some(25_000 * self.combo_count as u64 * self.eff_mult() as u64);
            }
        } else {
            self.combo_count = 1;
            self.combo_timer = Self::COMBO_WINDOW_SECS;
        }
        None
    }

    pub fn award(&self, base: u64) -> u64 {
        base * self.eff_mult() as u64
    }

    pub fn tick(&mut self, dt: f32) {
        if self.combo_timer > 0.0 {
            self.combo_timer = (self.combo_timer - dt).max(0.0);
            if self.combo_timer == 0.0 {
                self.combo_count = 0;
            }
        }
        if self.combo_banner_timer > 0.0 {
            self.combo_banner_timer = (self.combo_banner_timer - dt).max(0.0);
        }
        if !self.overdrive_locked && self.overdrive_timer > 0.0 {
            self.overdrive_timer = (self.overdrive_timer - dt).max(0.0);
        }
    }
}
