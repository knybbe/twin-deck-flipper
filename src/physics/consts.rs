pub const DT_TICK: f32 = 1.0 / 60.0;
pub const SUBSTEPS: usize = 16;
pub const COLLISION_PASSES: usize = 3;
pub const DT: f32 = DT_TICK / SUBSTEPS as f32;

pub const TABLE_W: f32 = 1.0;
pub const TABLE_L: f32 = 2.0;

pub const BALL_R: f32 = 0.026;
pub const BALL_PASSAGE_MIN: f32 = 2.6 * BALL_R; // 0.0676 W (rounded spec gate: 0.068)
pub const GRAVITY_LOWER: f32 = 2.25;
pub const GRAVITY_UPPER: f32 = 2.50;
pub const GRAVITY_UPPER_STEEP: f32 = 2.85;
pub const V_MAX: f32 = 4.35;

pub const WALL_RESTITUTION: f32 = 0.48;
pub const WALL_FRICTION: f32 = 0.04;
pub const RUBBER_RESTITUTION: f32 = 0.80;
pub const FLIPPER_RESTITUTION: f32 = 0.60;
pub const FLIPPER_LIVE_CATCH_RESTITUTION: f32 = 0.25;
pub const FLIPPER_FRICTION: f32 = 0.16;
pub const BALL_BALL_RESTITUTION: f32 = 0.90;
pub const ROLLING_DRAG: f32 = 0.08;

pub const BUMPER_KICK_SPEED: f32 = 1.95;
pub const BUMPER_MIN_VN: f32 = 0.12;
pub const SLING_KICK_SPEED: f32 = 1.50;
pub const SLING_MIN_VN: f32 = 0.18;

pub const FLIPPER_OMEGA_UP: f32 = 26.0;
pub const FLIPPER_OMEGA_DOWN: f32 = 19.0;
pub const LOWER_FLIPPER_LEN: f32 = 0.128;
pub const LOWER_FLIPPER_R_BASE: f32 = 0.024;
pub const LOWER_FLIPPER_R_TIP: f32 = 0.012;
pub const LOWER_FLIPPER_REST: f32 = 0.538; // +30.8 deg
pub const LOWER_FLIPPER_UP: f32 = -0.419; // -24.0 deg

pub const CRADLE_SPEED: f32 = 0.085;
pub const CRADLE_DAMP: f32 = 6.0;
pub const RAMP_MIN_SPEED: f32 = 1.15;
pub const BALL_SAVE_SECS: f32 = 10.0;
pub const CONTAIN_INSET: f32 = BALL_R + 0.0025;

pub const PLUNGER_V_MIN: f32 = 3.15;
pub const PLUNGER_V_RANGE: f32 = 1.40;

pub const WATCHDOG_MIN_DISP: f32 = 0.04;
pub const WATCHDOG_TIMEOUT_SECS: f32 = 1.2;
pub const WATCHDOG_KICK_SPEED: f32 = 1.35;

pub const NUDGE_DV_X: f32 = 0.40;
pub const NUDGE_DV_Y: f32 = -0.11;
pub const NUDGE_UP_DV_Y: f32 = -0.38;

pub const HOLE_DEFAULT_V_CAP: f32 = 1.85;
pub const MIN_WALL_THICK: f32 = 0.004;
pub const CONTACT_EPS: f32 = 0.0002;
pub const MAX_BALLS: usize = 4;

pub const TRANSIT_MIN_SPEED: f32 = 1.25;
pub const TRANSIT_MAX_SPEED: f32 = 2.55;
pub const TRANSIT_DECEL: f32 = 0.45;
pub const SPINNER_BALL_KEEP: f32 = 0.96;

#[inline]
pub fn n_to_world(nx: f32, ny: f32) -> crate::physics::Vec2 {
    crate::physics::Vec2::new(nx, 2.0 * ny)
}

#[inline]
pub fn world_to_n(x: f32, y: f32) -> (f32, f32) {
    (x, 0.5 * y)
}

#[inline]
pub fn mirror_nx(nx: f32) -> f32 {
    0.90 - nx
}
