use crate::game::Rng;

#[derive(Clone, Debug)]
pub struct PlungerState {
    pub power: f32,
    pub charging: bool,
    /// Starting segment [0..=10] of the 2-segment skill-shot band on the 12-segment bar.
    pub skill_band_start: u8,
    pub skill_shot_armed: bool,
    pub last_launch_power: f32,
}

impl Default for PlungerState {
    fn default() -> Self {
        Self::new()
    }
}

impl PlungerState {
    pub fn new() -> Self {
        Self {
            power: 0.0,
            charging: false,
            skill_band_start: 7,
            skill_shot_armed: false,
            last_launch_power: 0.0,
        }
    }

    pub fn roll_skill_band(&mut self, rng: &mut Rng) {
        // Place the 2-segment band strictly in segments 6..=10 (enough power to exit plunger lane)
        self.skill_band_start = 6 + rng.range_u32(5) as u8;
        self.skill_shot_armed = false;
    }

    pub fn segments_lit(&self) -> u8 {
        if self.power <= 0.01 {
            0
        } else {
            ((self.power * 12.0).ceil() as u8).clamp(1, 12)
        }
    }

    pub fn power_in_skill_band(&self, power: f32) -> bool {
        let seg = ((power * 12.0).ceil() as i32 - 1).clamp(0, 11) as u8;
        seg >= self.skill_band_start && seg < self.skill_band_start + 2
    }

    pub fn release(&mut self, explicit_power: Option<f32>) -> f32 {
        let p = explicit_power.unwrap_or(self.power).clamp(0.0, 1.0);
        self.last_launch_power = p;
        self.skill_shot_armed = self.power_in_skill_band(p);
        self.power = 0.0;
        self.charging = false;
        p
    }
}
