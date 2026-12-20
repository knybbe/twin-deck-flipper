#[derive(Clone, Debug)]
pub struct PlayerProgress {
    // Shared lock progress
    pub locks: u8,
    pub lock_lit: bool,
    pub extra_ball_lit: bool,
    pub extra_ball_awarded_this_ball: bool,
    pub extra_ball_pending: bool,
    pub extra_ball_once_game: bool,

    // Sauna & Frost
    pub birch_down: [bool; 3],
    pub birch_reset_timer: f32,
    pub steam_gate_open: bool,
    pub sauna_heat: u32,
    pub hot_stones_timer: f32,
    pub leaf_lit: [bool; 3],

    // Orbital Foundry
    pub plasma_level: u8,
    pub ramp_charge: u32,
    pub core_hits: u32,
    pub conduit_lit: [bool; 2],
    pub overdrives_earned: u32,
    pub spinner_ticks: u32,

    // Archipelago Express
    pub lighthouse_down: [bool; 4],
    pub lighthouse_reset_timer: f32,
    pub lighthouse_completions: u32,
    pub kickback_lit: bool,
    pub ferry_lift_timer: f32,
    pub islands_lit: [bool; 5],
    pub island_completions: u32,
    pub harbor_ramps: u32,
    pub islands_lit_count_bonus: u32,

    // Canyon Vault
    pub tnt_hit: [bool; 4],
    pub spiral_gate_open: bool,
    pub vault_cracks: u8,
    pub vault_open: bool,
    pub last_cross_side: u8,
    pub cross_timer: f32,
    pub cracks_this_ball: u32,
    pub cracks_total_game: u32,
    pub cart_anim: f32,
}

impl Default for PlayerProgress {
    fn default() -> Self {
        Self {
            locks: 0,
            lock_lit: false,
            extra_ball_lit: false,
            extra_ball_awarded_this_ball: false,
            extra_ball_pending: false,
            extra_ball_once_game: false,

            birch_down: [false; 3],
            birch_reset_timer: 0.0,
            steam_gate_open: false,
            sauna_heat: 0,
            hot_stones_timer: 0.0,
            leaf_lit: [false; 3],

            plasma_level: 1,
            ramp_charge: 0,
            core_hits: 0,
            conduit_lit: [false; 2],
            overdrives_earned: 0,
            spinner_ticks: 0,

            lighthouse_down: [false; 4],
            lighthouse_reset_timer: 0.0,
            lighthouse_completions: 0,
            kickback_lit: true,
            ferry_lift_timer: 0.0,
            islands_lit: [false; 5],
            island_completions: 0,
            harbor_ramps: 0,
            islands_lit_count_bonus: 0,

            tnt_hit: [false; 4],
            spiral_gate_open: false,
            vault_cracks: 0,
            vault_open: false,
            last_cross_side: 0,
            cross_timer: 0.0,
            cracks_this_ball: 0,
            cracks_total_game: 0,
            cart_anim: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub index: usize,
    pub name: String,
    pub color_hex: &'static str,
    pub score: u64,
    pub ball: u8,
    pub progress: PlayerProgress,
}

impl PlayerState {
    pub const COLORS: [&'static str; 4] = ["#6FE7FF", "#FFB000", "#FF6B6B", "#7CFF9B"];

    pub fn new(index: usize) -> Self {
        Self {
            index,
            name: format!("P{}", index + 1),
            color_hex: Self::COLORS[index % 4],
            score: 0,
            ball: 1,
            progress: PlayerProgress::default(),
        }
    }
}
