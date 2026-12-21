use crate::physics::{BallId, ColliderId, Deck, FlipperId, HoleId, PathId, SensorId, SpawnPoint, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub enum PhysCmd {
    FlipperTarget { side: Side, up: bool },
    LockFlippers(bool),
    Nudge(Side),
    NudgeUp,
    PlungerRelease(f32),
    SetGate { sensor: SensorId, open: bool },
    SetTarget { collider: ColliderId, up: bool },
    SetDoor { collider: ColliderId, open: bool },
    SetKickback { sensor: SensorId, armed: bool },
    SetDiverter { sensor: SensorId, open: bool },
    SetShieldPeriod { collider: ColliderId, period: f32 },
    Eject { hole: HoleId, vel: Vec2 },
    Route { hole: HoleId, path: PathId },
    SpawnBall { at: SpawnPoint },
    ReleaseCaptured { hole: HoleId },
}

#[derive(Clone, Copy, Debug)]
pub enum PhysEvent {
    Hit { collider: ColliderId, ball: BallId, speed: f32, pos: Vec2, deck: Deck },
    FlipperHit { flipper: FlipperId, ball: BallId, speed: f32, pos: Vec2, deck: Deck },
    SensorEnter { sensor: SensorId, ball: BallId, pos: Vec2, deck: Deck },
    Spin { spinner: SensorId, ticks: u32, pos: Vec2, deck: Deck },
    Captured { hole: HoleId, ball: BallId, pos: Vec2, deck: Deck },
    DeckChange { ball: BallId, from: Deck, to: Deck, via: PathId, pos: Vec2 },
    TransitStart { ball: BallId, path: PathId, pos: Vec2, deck: Deck },
    RampReject { sensor: SensorId, ball: BallId, pos: Vec2, deck: Deck },
    KickbackFired { sensor: SensorId, ball: BallId, pos: Vec2, deck: Deck },
    Drained { ball: BallId, pos: Vec2 },
    UpperDrained { ball: BallId, pos: Vec2 },
    PlungerLaunch { ball: BallId, power: f32, pos: Vec2 },
    GatePass { collider: ColliderId, ball: BallId, pos: Vec2, deck: Deck },
}
