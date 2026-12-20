use crate::physics::{Deck, PathId, Shape, Vec2, HOLE_DEFAULT_V_CAP};

pub type SensorId = u32;
pub type HoleId = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SensorKind {
    Rollover,
    Drain,
    UpperDrain { return_path: PathId },
    PlungerGate,
    RampMouth {
        path: PathId,
        alt_path: Option<PathId>,
        v_min: f32,
        dir: Vec2,
        gate_open: bool,
    },
    Spinner {
        angle: f32,
        ang_vel: f32,
        half_turns_accum: f32,
        dir: Vec2,
    },
    Kickback {
        vel: Vec2,
        armed: bool,
    },
    Orbit {
        dir: Vec2,
        side_tag: u8,
    },
    Diverter {
        path: PathId,
        dir: Vec2,
        open: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Sensor {
    pub id: SensorId,
    pub deck: Deck,
    pub shape: Shape,
    pub kind: SensorKind,
}

impl Sensor {
    pub fn new(id: SensorId, deck: Deck, shape: Shape, kind: SensorKind) -> Self {
        Self { id, deck, shape, kind }
    }

    pub fn contains_ball(&self, pos: Vec2, ball_r: f32) -> bool {
        match self.shape {
            Shape::Segment { a, b, thick } => {
                let ab = b - a;
                let lsq = ab.len_sq();
                let t = if lsq > 1e-8 {
                    ((pos - a).dot(ab) / lsq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let q = a + ab * t;
                pos.dist_sq(q) <= (ball_r * 0.75 + thick).powi(2)
            }
            Shape::Circle { c, r } => pos.dist_sq(c) <= (r + ball_r * 0.35).powi(2),
            Shape::Arc { c, r, thick, .. } => {
                let d = pos.dist(c);
                (d - r).abs() <= thick + ball_r * 0.75
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hole {
    pub id: HoleId,
    pub deck: Deck,
    pub c: Vec2,
    pub r: f32,
    pub v_cap: f32,
    pub eject_vel: Vec2,
    pub route_path: Option<PathId>,
    pub cooldown: f32,
}

impl Hole {
    pub fn new(id: HoleId, deck: Deck, c: Vec2, r: f32, eject_vel: Vec2) -> Self {
        Self {
            id,
            deck,
            c,
            r,
            v_cap: HOLE_DEFAULT_V_CAP,
            eject_vel,
            route_path: None,
            cooldown: 0.0,
        }
    }

    pub fn with_v_cap(mut self, v_cap: f32) -> Self {
        self.v_cap = v_cap;
        self
    }

    pub fn with_route(mut self, path: PathId) -> Self {
        self.route_path = Some(path);
        self
    }
}
