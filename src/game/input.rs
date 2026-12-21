#[derive(Clone, Copy, Debug, Default)]
pub struct InputFrame {
    pub left_flipper: bool,
    pub right_flipper: bool,
    pub left_just_pressed: bool,
    pub right_just_pressed: bool,
    pub nudge_left: bool,
    pub nudge_right: bool,
    pub nudge_up: bool,
    pub plunger_held: bool,
    /// Optional explicit plunger power [0, 1] from touch drag; if None, holding space/down ramps up.
    pub plunger_drag: Option<f32>,
    pub plunger_released: bool,
    pub launch_power: f32,
}
