use crate::physics::{PathId, Vec2};

pub type BallId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deck {
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallMode {
    Free { deck: Deck },
    Transit { path: PathId, s: f32, speed: f32, to: Deck },
    Captured { hole: u32, t: f32 },
    InPlunger,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpawnPoint {
    Plunger,
    Pos { deck: Deck, pos: Vec2, vel: Vec2 },
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub id: BallId,
    pub pos: Vec2,
    pub vel: Vec2,
    pub prev_pos: Vec2,
    pub mode: BallMode,
    pub passed_plunger_gate: bool,
    pub last_sensor: Option<u32>,
    pub watchdog_anchor: Vec2,
    pub watchdog_timer: f32,
    pub cradled: bool,
    pub cradle_counted: bool,
}

impl Ball {
    pub fn new(id: BallId, pos: Vec2, vel: Vec2, mode: BallMode) -> Self {
        Self {
            id,
            pos,
            vel,
            prev_pos: pos,
            mode,
            passed_plunger_gate: false,
            last_sensor: None,
            watchdog_anchor: pos,
            watchdog_timer: 0.0,
            cradled: false,
            cradle_counted: false,
        }
    }

    #[inline]
    pub fn deck(&self) -> Option<Deck> {
        match self.mode {
            BallMode::Free { deck } => Some(deck),
            BallMode::InPlunger => Some(Deck::Lower),
            BallMode::Transit { .. } | BallMode::Captured { .. } => None,
        }
    }
}
