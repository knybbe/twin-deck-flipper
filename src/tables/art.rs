use crate::physics::Deck;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub glow: [f32; 3],
    pub stone_or_dark: [f32; 3],
    pub upper_tint: [f32; 4], // rgb + alpha
    pub rim_glow: [f32; 3],
    pub rail_metal: [f32; 3],
    pub rail_rough: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostStyle {
    FrostedAcrylic,
    HexChrome,
    Brass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertShape {
    Circle,
    ArrowUp,
    ArrowDown,
    Diamond,
    Shield,
    Chevron,
    Leaf,
    Star,
    Ring,
    GlyphT,
    GlyphN,
    GlyphBang,
}

#[derive(Clone, Copy, Debug)]
pub struct InsertDef {
    pub id: u8, // 1..=64
    pub deck: Deck,
    pub nx: f32,
    pub ny: f32,
    pub radius: f32,
    pub rot: f32,
    pub shape: InsertShape,
    pub color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct LightSpec {
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
    pub height_offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    // Sauna & Frost
    KiuasBumper,
    KiuasBashToy,
    BirchDropTarget,
    IcicleStandup,
    IceHoleCup,
    IceBathSaucer,
    LeafRollover,
    NeonTubeLeft,
    NeonTubeRight,
    // Orbital Foundry
    PlasmaTurbine,
    CoilKicker,
    ReactorCore,
    ArmorShield,
    HazardStandup,
    VentHoleCup,
    OverdriveScoop,
    // Archipelago Express
    LighthouseTarget,
    BuoyBumper,
    ChimeBumper,
    BellTowerScoop,
    IslandGate,
    CaptiveBallToy,
    KickbackPost,
    // Canyon Vault
    GoldNuggetBumper,
    VaultWheelDoor,
    DynamiteDropTarget,
    AssayStandup,
    MineCartArch,
    MineLantern,
    VariTargetToy,
    VaultScoopCup,
    MinecartKickout,
    VaultVukPocket,
    // Shared spinner blade
    SpinnerBlade,
    // Shared mounting screw plastic plate indicator
    PlasticDeckTrim,
    // Distinct beveled upper bonus standup target (v0.4.1)
    BonusStandup,
}

#[derive(Clone, Copy, Debug)]
pub struct PropDef {
    pub kind: PropKind,
    pub deck: Deck,
    pub nx: f32,
    pub ny: f32,
    pub z_off: f32,
    pub rot: f32,
    pub scale: f32,
    pub insert_id: u8,
    pub collider_id: Option<u32>,
    pub sensor_id: Option<u32>,
    pub hole_id: Option<u32>,
    pub light: Option<LightSpec>,
    pub idx: u8,
}

#[derive(Clone, Debug)]
pub struct ArtSpec {
    pub seed: u32,
    pub palette: Palette,
    pub inserts: Vec<InsertDef>,
    pub gi_color_dark: [f32; 3],
    pub gi_color_light: [f32; 3],
    pub accent_hex: &'static str,
    pub card_colors: [&'static str; 3],
}

pub fn hex_rgb(hex: u32) -> [f32; 3] {
    let r = ((hex >> 16) & 0xff) as f32 / 255.0;
    let g = ((hex >> 8) & 0xff) as f32 / 255.0;
    let b = (hex & 0xff) as f32 / 255.0;
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}

/// Shared insert IDs present on every table (1..=19).
pub const INSERT_SHOOT_AGAIN: u8 = 1;
pub const INSERT_MULT_2X: u8 = 2;
pub const INSERT_MULT_3X: u8 = 3;
pub const INSERT_MULT_4X: u8 = 4;
pub const INSERT_MULT_6X: u8 = 5;
pub const INSERT_MULT_8X: u8 = 6;
pub const INSERT_LOCK_1: u8 = 7;
pub const INSERT_LOCK_2: u8 = 8;
pub const INSERT_LOCK_3: u8 = 9;
pub const INSERT_JACKPOT_L: u8 = 10;
pub const INSERT_JACKPOT_R: u8 = 11;
pub const INSERT_SUPER_JACKPOT: u8 = 12;
pub const INSERT_EXTRA_BALL: u8 = 13;
/// Guiding arrow inserts in front of major shots (14..=19).
pub const INSERT_ARROW_L_ORBIT: u8 = 14;
pub const INSERT_ARROW_R_ORBIT: u8 = 15;
pub const INSERT_ARROW_RAMP_1: u8 = 16;
pub const INSERT_ARROW_RAMP_2: u8 = 17;
pub const INSERT_ARROW_SCOOP: u8 = 18;
pub const INSERT_ARROW_HERO: u8 = 19;

pub fn shared_inserts(accent: [f32; 3], warm: [f32; 3]) -> Vec<InsertDef> {
    vec![
        InsertDef {
            id: INSERT_SHOOT_AGAIN,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.855,
            radius: 0.028,
            rot: 0.0,
            shape: InsertShape::Shield,
            color: warm,
        },
        InsertDef {
            id: INSERT_MULT_2X,
            deck: Deck::Lower,
            nx: 0.33,
            ny: 0.812,
            radius: 0.021,
            rot: -0.25,
            shape: InsertShape::Shield,
            color: [1.0, 0.78, 0.25],
        },
        InsertDef {
            id: INSERT_MULT_3X,
            deck: Deck::Lower,
            nx: 0.39,
            ny: 0.794,
            radius: 0.021,
            rot: -0.12,
            shape: InsertShape::Shield,
            color: [1.0, 0.56, 0.18],
        },
        InsertDef {
            id: INSERT_MULT_4X,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.786,
            radius: 0.023,
            rot: 0.0,
            shape: InsertShape::Shield,
            color: accent,
        },
        InsertDef {
            id: INSERT_MULT_6X,
            deck: Deck::Lower,
            nx: 0.51,
            ny: 0.794,
            radius: 0.021,
            rot: 0.12,
            shape: InsertShape::Shield,
            color: [0.35, 0.92, 1.0],
        },
        InsertDef {
            id: INSERT_MULT_8X,
            deck: Deck::Lower,
            nx: 0.57,
            ny: 0.812,
            radius: 0.021,
            rot: 0.25,
            shape: InsertShape::Shield,
            color: [1.0, 0.92, 0.45],
        },
        InsertDef {
            id: INSERT_LOCK_1,
            deck: Deck::Lower,
            nx: 0.40,
            ny: 0.735,
            radius: 0.019,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: accent,
        },
        InsertDef {
            id: INSERT_LOCK_2,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.725,
            radius: 0.019,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: accent,
        },
        InsertDef {
            id: INSERT_LOCK_3,
            deck: Deck::Lower,
            nx: 0.50,
            ny: 0.735,
            radius: 0.019,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: warm,
        },
        InsertDef {
            id: INSERT_EXTRA_BALL,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.680,
            radius: 0.022,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: [1.0, 0.25, 0.22],
        },
    ]
}
