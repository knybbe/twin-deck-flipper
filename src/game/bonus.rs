#[derive(Clone, Debug)]
pub struct BonusLine {
    pub label: String,
    pub count: u32,
    pub each: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Default)]
pub struct BonusTally {
    pub lines: Vec<BonusLine>,
    pub multiplier: u8,
    pub subtotal: u64,
    pub grand_total: u64,
    pub tilted: bool,
    pub revealed_lines: usize,
    pub timer: f32,
    pub finished: bool,
}

impl BonusTally {
    pub const LINE_SECS: f32 = 0.35;

    #[allow(clippy::too_many_arguments)]
    pub fn build(
        targets: u32,
        ramps: u32,
        upper_visits: u32,
        combos: u32,
        table_label: &str,
        table_units: u32,
        table_unit_val: u64,
        multiplier: u8,
        tilted: bool,
    ) -> Self {
        if tilted {
            return Self {
                lines: Vec::new(),
                multiplier,
                subtotal: 0,
                grand_total: 0,
                tilted: true,
                revealed_lines: 0,
                timer: 1.1,
                finished: false,
            };
        }
        let lines = vec![
            BonusLine {
                label: "Targets".to_string(),
                count: targets,
                each: 1_000,
                total: targets as u64 * 1_000,
            },
            BonusLine {
                label: "Ramps & Orbits".to_string(),
                count: ramps,
                each: 5_000,
                total: ramps as u64 * 5_000,
            },
            BonusLine {
                label: "Upper Deck Visits".to_string(),
                count: upper_visits,
                each: 10_000,
                total: upper_visits as u64 * 10_000,
            },
            BonusLine {
                label: "Combos".to_string(),
                count: combos,
                each: 7_500,
                total: combos as u64 * 7_500,
            },
            BonusLine {
                label: table_label.to_string(),
                count: table_units,
                each: table_unit_val,
                total: table_units as u64 * table_unit_val,
            },
        ];
        let subtotal: u64 = lines.iter().map(|l| l.total).sum();
        let grand_total = subtotal * multiplier as u64;
        Self {
            lines,
            multiplier,
            subtotal,
            grand_total,
            tilted: false,
            revealed_lines: 0,
            timer: Self::LINE_SECS,
            finished: false,
        }
    }

    pub fn skip(&mut self) {
        self.revealed_lines = self.lines.len();
        self.finished = true;
    }

    /// Returns true if a new line just revealed (for SFX tick).
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.finished {
            return false;
        }
        self.timer -= dt;
        if self.timer <= 0.0 {
            if self.tilted {
                self.finished = true;
                return false;
            }
            if self.revealed_lines < self.lines.len() {
                self.revealed_lines += 1;
                self.timer = Self::LINE_SECS;
                return true;
            }
            self.finished = true;
        }
        false
    }
}
