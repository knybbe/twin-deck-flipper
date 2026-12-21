pub mod archipelago_express;
pub mod art;
pub mod canyon_vault;
pub mod geom3;
pub mod orbital_foundry;
pub mod sauna_frost;
pub mod shell;

pub use art::{ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PostStyle, PropDef, PropKind};
pub use geom3::{
    table3_to_physics, to_table3, HARBOR_DECK_BACK_Z, HARBOR_DECK_EXTRA_PITCH_DEG,
    HARBOR_DECK_EXTRA_PITCH_RAD, LOWER_DECK_Z, PITCH_RAD, UPPER_DECK_THICK, UPPER_DECK_Z,
};

use crate::physics::{
    n_to_world, Collider, Deck, Flipper, Hole, PathId, Sensor, SensorId, TransitPath, Vec2, World,
    GRAVITY_UPPER,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableId {
    SaunaFrost,
    OrbitalFoundry,
    ArchipelagoExpress,
    CanyonVault,
}

impl TableId {
    pub const ALL: [TableId; 4] = [
        TableId::SaunaFrost,
        TableId::OrbitalFoundry,
        TableId::ArchipelagoExpress,
        TableId::CanyonVault,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            TableId::SaunaFrost => "sauna-frost",
            TableId::OrbitalFoundry => "orbital-foundry",
            TableId::ArchipelagoExpress => "archipelago-express",
            TableId::CanyonVault => "canyon-vault",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s {
            "sauna-frost" | "sauna" => Some(TableId::SaunaFrost),
            "orbital-foundry" | "foundry" => Some(TableId::OrbitalFoundry),
            "archipelago-express" | "archipelago" => Some(TableId::ArchipelagoExpress),
            "canyon-vault" | "canyon" => Some(TableId::CanyonVault),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            TableId::SaunaFrost => 0,
            TableId::OrbitalFoundry => 1,
            TableId::ArchipelagoExpress => 2,
            TableId::CanyonVault => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesId {
    Sauna,
    Foundry,
    Archipelago,
    Canyon,
}

#[derive(Clone, Debug)]
pub struct DeckDef {
    pub deck: Deck,
    pub colliders: Vec<Collider>,
    pub flippers: Vec<Flipper>,
    pub sensors: Vec<Sensor>,
    pub holes: Vec<Hole>,
}

#[derive(Clone, Copy, Debug)]
pub struct MajorShotRef {
    pub sensor: SensorId,
    /// 0 = neutral, 1 = Left, 2 = Right
    pub side_tag: u8,
}

#[derive(Clone, Debug)]
pub struct ShotDef {
    pub name: &'static str,
    pub kind: ShotTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShotTarget {
    Sensor(SensorId),
    AnySensor(Vec<SensorId>),
    Collider(u32),
    AnyCollider(Vec<u32>),
    Hole(u32),
    UpperFlipperHit,
    UpperDeckEntry,
}

#[derive(Clone, Debug)]
pub struct ChuteMeta {
    pub l: (f32, f32),
    pub r: (f32, f32),
    pub depth_ny: f32,
    pub left_wall_id: u32,
    pub right_wall_id: u32,
    pub backstop_id: u32,
    pub sensor_id: SensorId,
}

#[derive(Clone, Debug)]
pub struct TableHandles {
    pub drain_sensor: SensorId,
    pub upper_drain_sensor: SensorId,
    pub plunger_gate_sensor: SensorId,
    pub left_orbit_sensor: SensorId,
    pub right_orbit_sensor: SensorId,
    pub centre_return_path: PathId,
    pub drop_targets: Vec<u32>,
    pub bumpers: Vec<u32>,
    pub upper_bumpers: Vec<u32>,
    pub standups: Vec<u32>,
    pub upper_standups: Vec<u32>,
    pub slings: Vec<u32>,
    pub rollovers: Vec<SensorId>,
    pub ramp_sensors: Vec<SensorId>,
    pub spinner_sensor: Option<SensorId>,
    pub orbit_spinner_sensor: Option<SensorId>,
    pub kickback_sensor: Option<SensorId>,
    pub diverter_sensor: Option<SensorId>,
    pub primary_hole: Option<u32>,
    pub lower_hole: Option<u32>,
    pub drop_hole: Option<u32>,
    pub vuk_hole: Option<u32>,
    pub shield_collider: Option<u32>,
    pub core_collider: Option<u32>,
    pub kiuas_toy_collider: Option<u32>,
    pub vault_door_collider: Option<u32>,
    pub captive_collider: Option<u32>,
    pub vari_collider: Option<u32>,
    pub cart_lane_sensor: Option<SensorId>,
    pub beacon_sensor: Option<SensorId>,
    /// Upper bonus standup targets on lower playfield (Sauna arch/ramp, Foundry Bonus X, Canyon Assay).
    pub bonus_standups: Vec<u32>,
    /// Upper-arch bonus rollover lanes (Foundry Coolant, Archipelago Compass, Canyon Prospector).
    pub bonus_rollovers: Vec<SensorId>,
    /// Upper-deck bonus standup targets (Sauna Frost, Foundry Plasma, Archipelago Harbor, Canyon Gold-Vein).
    pub bonus_upper_targets: Vec<u32>,
    /// Upper-deck Aurora bonus lane/saucer sensor (Sauna & Frost).
    pub bonus_upper_lane: Option<SensorId>,
    /// All physical one-way wire gate collider IDs on both decks.
    pub gates: Vec<u32>,
    pub skill_rollover_sensor: Option<SensorId>,
}

#[derive(Clone, Debug)]
pub struct TableDef {
    pub id: TableId,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub rules: RulesId,
    pub brass_cabinet: bool,
    pub upper_gravity: f32,
    pub upper_extra_pitch_deg: f32,
    pub upper_post_style: PostStyle,
    /// Normalized `(nx, ny)` polygon footprint of this table's mini-deck.
    pub footprint: Vec<(f32, f32)>,
    /// Under-lane corridors `[min_nx_ny, max_nx_ny]` beneath the mini-deck.
    pub under_lanes: Vec<((f32, f32), (f32, f32))>,
    /// Sealed ramp mouth chutes metadata (for static verification).
    pub chutes: Vec<ChuteMeta>,
    /// Exhaustive list of interactive shots/toys for bot reachability verification.
    pub shots: Vec<ShotDef>,
    pub art: ArtSpec,
    pub lower: DeckDef,
    pub upper: DeckDef,
    pub paths: Vec<TransitPath>,
    pub props: Vec<PropDef>,
    pub major_shots: Vec<MajorShotRef>,
    pub handles: TableHandles,
}

impl TableDef {
    pub fn build_world(&self) -> World {
        let mut w = World::new();
        w.gravity_upper = self.upper_gravity;
        w.colliders.extend(self.lower.colliders.iter().cloned());
        w.colliders.extend(self.upper.colliders.iter().cloned());
        w.flippers.extend(self.lower.flippers.iter().cloned());
        w.flippers.extend(self.upper.flippers.iter().cloned());
        w.sensors.extend(self.lower.sensors.iter().cloned());
        w.sensors.extend(self.upper.sensors.iter().cloned());
        w.holes.extend(self.lower.holes.iter().cloned());
        w.holes.extend(self.upper.holes.iter().cloned());
        w.paths.extend(self.paths.iter().cloned());
        w.footprint = self.footprint.iter().map(|&(nx, ny)| n_to_world(nx, ny)).collect();
        w.under_lanes = self
            .under_lanes
            .iter()
            .map(|&(mn, mx)| [n_to_world(mn.0, mn.1), n_to_world(mx.0, mx.1)])
            .collect();
        w.finalize();
        w
    }

    /// Shoelace area of `footprint` divided by playfield area (`0.865 * 1.0`).
    pub fn footprint_area_fraction(&self) -> f32 {
        let n = self.footprint.len();
        if n < 3 {
            return 0.0;
        }
        let mut s = 0.0f32;
        for i in 0..n {
            let a = self.footprint[i];
            let b = self.footprint[(i + 1) % n];
            s += a.0 * b.1 - b.0 * a.1;
        }
        (0.5 * s.abs()) / 0.865
    }

    pub fn upper_z_at(&self, _ny: f32) -> f32 {
        UPPER_DECK_Z
    }

    pub fn is_major_shot(&self, sensor: SensorId) -> Option<u8> {
        self.major_shots
            .iter()
            .find(|m| m.sensor == sensor)
            .map(|m| m.side_tag)
    }

    pub fn default_upper_gravity() -> f32 {
        GRAVITY_UPPER
    }

    pub fn sensor_pos(&self, sid: SensorId) -> Option<Vec2> {
        self.lower
            .sensors
            .iter()
            .chain(self.upper.sensors.iter())
            .find(|s| s.id == sid)
            .map(|s| match s.shape {
                crate::physics::Shape::Segment { a, b, .. } => a.lerp(b, 0.5),
                crate::physics::Shape::Circle { c, .. } | crate::physics::Shape::Arc { c, .. } => c,
            })
    }
}

pub fn build_table(id: TableId) -> TableDef {
    match id {
        TableId::SaunaFrost => sauna_frost::build(),
        TableId::OrbitalFoundry => orbital_foundry::build(),
        TableId::ArchipelagoExpress => archipelago_express::build(),
        TableId::CanyonVault => canyon_vault::build(),
    }
}
