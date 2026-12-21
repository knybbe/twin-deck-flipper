#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxKind {
    FlipperUp,
    FlipperDown,
    BumperPop,
    SlingKick,
    TargetHit,
    BankComplete,
    ChimeLow,
    ChimeMid,
    ChimeHigh,
    SpinnerTick,
    RampWhoosh,
    RampReject,
    LockChime,
    MultiballFanfare,
    Jackpot,
    SuperJackpot,
    ExtraBall,
    BallSaved,
    Drain,
    NudgeThump,
    TiltWarn,
    TiltBuzz,
    PlungerPull,
    PlungerRelease,
    BonusTick,
    Kickback,
    BellToll,
    VaultCrack,
    VaultOpen,
    Rollover,
    GateClink,
    BonusPing,
}

#[derive(Clone, Copy, Debug)]
pub struct SfxEvent {
    pub kind: SfxKind,
    /// Stereo pan in [-1, 1], computed from nx.
    pub pan: f32,
    /// Relative gain in [0, 1.5].
    pub gain: f32,
}

impl SfxEvent {
    pub fn at_nx(kind: SfxKind, nx: f32, gain: f32) -> Self {
        Self {
            kind,
            pan: ((nx - 0.5) * 1.6).clamp(-1.0, 1.0),
            gain,
        }
    }

    pub fn center(kind: SfxKind) -> Self {
        Self {
            kind,
            pan: 0.0,
            gain: 1.0,
        }
    }
}
