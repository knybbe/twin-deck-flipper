#[derive(Clone, Debug)]
pub struct PlayerProgress {
    // Shared lock progress
    pub locks: u8,
    pub lock_lit: bool,
    pub extra_ball_lit: bool,
    pub extra_ball_awarded_this_ball: bool,
    pub extra_ball_pending: bool,
    pub extra_ball_once_game: bool,
    pub first_playfield_contact: bool,
    pub plunge_elapsed: f32,
    pub skill_shot_done: bool,

    // Sauna & Frost
    pub birch_down: [bool; 3],
    pub birch_reset_timer: f32,
    pub steam_gate_open: bool,
    pub sauna_heat: u32,
    pub kiuas_hits: u32,
    pub kiuas_2x_lit: bool,
    pub hot_stones_timer: f32,
    pub leaf_lit: [bool; 3],
    pub icicles_hit: [bool; 3],
    pub ice_bath_hurry: f32,
    pub sauna_upper_bonus: [bool; 3],
    pub frost_bonus_hit: [bool; 3],
    pub aurora_count: u32,

    // Orbital Foundry
    pub plasma_level: u8,
    pub ramp_l_hits: u32,
    pub ramp_charge: u32,
    pub core_hits: u32,
    pub cap_hit: [bool; 4],
    pub overdrive_lit: bool,
    pub kickback_lit: bool,
    pub last_ramp_r_timer: f32,
    pub conduit_lit: [bool; 2],
    pub overdrives_earned: u32,
    pub spinner_ticks: u32,
    pub coolant_lanes_lit: [bool; 3],
    pub plasma_bonus_hit: [bool; 3],
    pub bonus_x_hit: [bool; 3],

    // Archipelago Express
    pub lighthouse_down: [bool; 5],
    pub lighthouse_reset_timer: f32,
    pub lighthouse_completions: u32,
    pub island_idx: u8, // 0..6: Captive x2, Bell Tower, 5-bank, Tide x2, R orbit x3, Harbor Ramp
    pub island_sub_hits: u8,
    pub abcd_lit: [bool; 4],
    pub tide_hit: [bool; 2],
    pub islands_lit_count_bonus: u32,
    pub ferry_lift_timer: f32,
    pub harbor_ramps: u32,
    pub compass_lit: [bool; 4],
    pub harbor_bonus_hit: [bool; 3],
    pub island_bonus_chain: u8,

    // Canyon Vault
    pub dynamite_down: [bool; 3],
    pub dynamite_reset_timer: f32,
    pub door_armed: bool,
    pub door_hits: u8,
    pub vault_open: bool,
    pub vault_cracks: u8,
    pub cracks_this_ball: u32,
    pub cracks_total_game: u32,
    pub spiral_nugget_val: u32,
    pub minecart_hurry: f32,
    pub vari_best_detent: u8,
    pub prospector_lit: [bool; 3],
    pub gold_vein_hit: [bool; 4],
    pub assay_bonus_hit: [bool; 3],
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
            first_playfield_contact: false,
            plunge_elapsed: 0.0,
            skill_shot_done: false,

            birch_down: [false; 3],
            birch_reset_timer: 0.0,
            steam_gate_open: true,
            sauna_heat: 0,
            kiuas_hits: 0,
            kiuas_2x_lit: false,
            hot_stones_timer: 0.0,
            leaf_lit: [false; 3],
            icicles_hit: [false; 3],
            ice_bath_hurry: 0.0,
            sauna_upper_bonus: [false; 3],
            frost_bonus_hit: [false; 3],
            aurora_count: 0,

            plasma_level: 1,
            ramp_l_hits: 0,
            ramp_charge: 0,
            core_hits: 0,
            cap_hit: [false; 4],
            overdrive_lit: false,
            kickback_lit: true,
            last_ramp_r_timer: 0.0,
            conduit_lit: [false; 2],
            overdrives_earned: 0,
            spinner_ticks: 0,
            coolant_lanes_lit: [false; 3],
            plasma_bonus_hit: [false; 3],
            bonus_x_hit: [false; 3],

            lighthouse_down: [false; 5],
            lighthouse_reset_timer: 0.0,
            lighthouse_completions: 0,
            island_idx: 0,
            island_sub_hits: 0,
            abcd_lit: [false; 4],
            tide_hit: [false; 2],
            islands_lit_count_bonus: 0,
            ferry_lift_timer: 0.0,
            harbor_ramps: 0,
            compass_lit: [false; 4],
            harbor_bonus_hit: [false; 3],
            island_bonus_chain: 0,

            dynamite_down: [false; 3],
            dynamite_reset_timer: 0.0,
            door_armed: false,
            door_hits: 0,
            vault_open: false,
            vault_cracks: 0,
            cracks_this_ball: 0,
            cracks_total_game: 0,
            spiral_nugget_val: 1,
            minecart_hurry: 0.0,
            vari_best_detent: 0,
            prospector_lit: [false; 3],
            gold_vein_hit: [false; 4],
            assay_bonus_hit: [false; 3],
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
