use crate::physics::Deck;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxKind {
    SparkBurst,
    SteamBurst,
    GoldSparkle,
    PlasmaFlash,
    BumperFlash,
    SlingFlash,
    JackpotBurst,
    NudgeLeft,
    NudgeRight,
    NudgeUp,
    TiltDim,
    BannerFlash,
}

#[derive(Clone, Copy, Debug)]
pub struct FxEvent {
    pub kind: FxKind,
    pub nx: f32,
    pub ny: f32,
    pub deck: Deck,
    pub color: [f32; 3],
    pub intensity: f32,
    pub id: u32,
}
