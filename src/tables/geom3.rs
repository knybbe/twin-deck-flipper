use crate::physics::Vec2;

pub const PITCH_DEG: f32 = 6.5;
pub const PITCH_RAD: f32 = PITCH_DEG * core::f32::consts::PI / 180.0;

pub const LOWER_DECK_Z: f32 = 0.0;
pub const UPPER_DECK_Z: f32 = 0.160;
pub const UPPER_DECK_THICK: f32 = 0.012;

pub const HARBOR_DECK_EXTRA_PITCH_DEG: f32 = 3.0;
pub const HARBOR_DECK_EXTRA_PITCH_RAD: f32 =
    HARBOR_DECK_EXTRA_PITCH_DEG * core::f32::consts::PI / 180.0;
pub const HARBOR_DECK_BACK_Z: f32 = 0.205;

/// Convert normalized playfield coords (nx, ny) + table-frame Z into 3D table coords [X, Y, Z].
/// X = nx, Y = 2*(1 - ny) (front = 0, back = 2), Z = height above lower deck.
#[inline]
pub fn to_table3(nx: f32, ny: f32, z: f32) -> [f32; 3] {
    [nx, 2.0 * (1.0 - ny), z]
}

/// Convert physics world coords (x, y) + Z into 3D table coords [X, Y, Z].
#[inline]
pub fn phys_to_table3(p: Vec2, z: f32) -> [f32; 3] {
    [p.x, 2.0 - p.y, z]
}

/// Inverse of phys_to_table3.
#[inline]
pub fn table3_to_physics(t: [f32; 3]) -> Vec2 {
    Vec2::new(t[0], 2.0 - t[1])
}

/// Upper deck surface Z at a given normalized ny coordinate.
#[inline]
pub fn upper_z_for_table(extra_pitch_deg: f32, ny: f32) -> f32 {
    if extra_pitch_deg <= 0.001 {
        UPPER_DECK_Z
    } else {
        let frac = ((0.47 - ny) / (0.47 - 0.045)).clamp(0.0, 1.0);
        UPPER_DECK_Z + frac * (HARBOR_DECK_BACK_Z - UPPER_DECK_Z)
    }
}

/// Cabinet outer rail sightline height at table-frame Y in [0, 2].
/// Front +0.10 rising linearly to +0.44 by Y = 0.90, then constant.
#[inline]
pub fn cabinet_wall_top(y_table: f32) -> f32 {
    if y_table <= 0.0 {
        0.10
    } else if y_table < 0.90 {
        0.10 + (y_table / 0.90) * 0.34
    } else {
        0.44
    }
}
