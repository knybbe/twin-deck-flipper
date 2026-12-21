pub mod archipelago;
pub mod canyon;
pub mod foundry;
pub mod sauna;

use crate::game::{FxEvent, SfxEvent};
use crate::physics::PhysCmd;

#[derive(Default)]
pub struct RuleOut {
    pub score: u64,
    pub callout: Option<(String, u8, f32)>,
    pub cmds: Vec<PhysCmd>,
    pub sfx: Vec<SfxEvent>,
    pub fx: Vec<FxEvent>,
    pub start_multiball: Option<u8>,
    pub advance_mult: bool,
    pub reset_lock_on_end: bool,
}
