use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Hole, PathStyle, Sensor, SensorKind, Shape,
    TransitPath, Vec2, GRAVITY_UPPER_STEEP,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PropDef,
    PropKind,
};
use crate::tables::shell::{build_lower_shell, build_upper_shell, seg, IdGen};
use crate::tables::{MajorShotRef, RulesId, TableDef, TableHandles, TableId, HARBOR_DECK_EXTRA_PITCH_DEG};

pub const INSERT_ISLAND_BASE: u8 = 20; // 20..=24
pub const INSERT_KICKBACK: u8 = 25;
pub const INSERT_FERRY_LIFT: u8 = 26;
pub const INSERT_BELL_JACKPOT: u8 = 27;

pub fn build() -> TableDef {
    let mut ids = IdGen::new();

    let harbor_ramp_id = ids.path();
    let ferry_lift_id = ids.path();
    let harbor_drop_id = ids.path();
    let return_rail_id = ids.path();

    let paths = vec![
        TransitPath::new(
            harbor_ramp_id,
            vec![
                n_to_world(0.235, 0.48),
                n_to_world(0.22, 0.40),
                n_to_world(0.17, 0.35),
                n_to_world(0.14, 0.33),
            ],
            vec![0.0, 0.10, 0.16, 0.175],
            Deck::Upper,
            Vec2::new(0.7, 0.6),
            PathStyle::Wireform { wires: 4 },
        ),
        TransitPath::new(
            ferry_lift_id,
            vec![
                n_to_world(0.20, 0.072),
                n_to_world(0.20, 0.072),
                n_to_world(0.24, 0.075),
                n_to_world(0.30, 0.085),
            ],
            vec![0.0, 0.22, 0.22, 0.205],
            Deck::Upper,
            Vec2::new(0.3, 0.8),
            PathStyle::Lift,
        )
        .with_fixed_duration(0.35),
        TransitPath::new(
            harbor_drop_id,
            vec![
                n_to_world(0.15, 0.12),
                n_to_world(0.06, 0.16),
                n_to_world(0.06, 0.48),
                n_to_world(0.10, 0.64),
                n_to_world(0.155, 0.725),
            ],
            vec![0.195, 0.10, 0.09, 0.08, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
        TransitPath::new(
            return_rail_id,
            vec![
                n_to_world(0.45, 0.462),
                n_to_world(0.30, 0.50),
                n_to_world(0.155, 0.725),
            ],
            vec![0.16, 0.10, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
    ];

    // Extra kick 2.0 W/s on classic slingshots
    let (mut lower, drain_id, pgate_id, l_orb, r_orb) =
        build_lower_shell(&mut ids, &[(0.185, 0.285)], 2.0);
    let (mut upper, udrain_id) = build_upper_shell(&mut ids, return_rail_id, None, None);

    // Lighthouse drop targets x4 (0.055 W, facing down)
    let lh_xs = [0.36, 0.42, 0.48, 0.54];
    let mut drop_targets = Vec::new();
    for (i, &nx) in lh_xs.iter().enumerate() {
        let cid = ids.col();
        lower.colliders.push(seg(
            &mut ids,
            Deck::Lower,
            (nx - 0.025, 0.615),
            (nx + 0.025, 0.615),
            0.008,
            ColliderKind::DropTarget {
                group: 0,
                idx: i as u8,
            },
        ));
        lower.colliders.last_mut().unwrap().id = cid;
        drop_targets.push(cid);
    }

    // Buoy pop bumpers x2 (r 0.040, spaced >= 3.7 * BALL_R apart)
    let buoy_coords = [(0.60, 0.530), (0.74, 0.585)];
    let mut bumpers = Vec::new();
    for &(nx, ny) in &buoy_coords {
        let cid = ids.col();
        lower.colliders.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(nx, ny),
                r: 0.040,
            },
            ColliderKind::Bumper,
        ));
        bumpers.push(cid);
    }

    // Right kickback in right outlane (0.825, 0.86)
    let kb_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        kb_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.795, 0.85),
            b: n_to_world(0.855, 0.85),
            thick: 0.014,
        },
        SensorKind::Kickback {
            vel: Vec2::new(0.0, -5.5),
            armed: true,
        },
    ));

    // Harbor Ramp mouth (steep: v_min 2.6)
    let harbor_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        harbor_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.19, 0.48),
            b: n_to_world(0.28, 0.48),
            thick: 0.014,
        },
        SensorKind::RampMouth {
            path: harbor_ramp_id,
            alt_path: None,
            v_min: 2.6,
            dir: Vec2::new(0.0, -1.0),
            gate_open: true,
        },
    ));

    // Ferry Lift diverter in top lane (aligned with continuous orbit arch!)
    let lift_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        lift_sen,
        Deck::Lower,
        Shape::Circle {
            c: n_to_world(0.20, 0.072),
            r: 0.028,
        },
        SensorKind::Diverter {
            path: ferry_lift_id,
            dir: Vec2::new(-1.0, 0.0),
            open: false,
        },
    ));

    // Upper Harbor Deck: Island rollover gates x5
    let islands = [
        (0.21, 0.23),
        (0.32, 0.175),
        (0.45, 0.155),
        (0.58, 0.175),
        (0.69, 0.23),
    ];
    let mut rollovers = Vec::new();
    for &(nx, ny) in &islands {
        let sid = ids.sen();
        upper.sensors.push(Sensor::new(
            sid,
            Deck::Upper,
            Shape::Circle {
                c: n_to_world(nx, ny),
                r: 0.020,
            },
            SensorKind::Rollover,
        ));
        rollovers.push(sid);
    }

    // Bell Tower scoop
    let bell_hole = ids.hole();
    upper.holes.push(
        Hole::new(
            bell_hole,
            Deck::Upper,
            n_to_world(0.45, 0.085),
            0.034,
            Vec2::new(0.0, 1.8),
        )
        .with_v_cap(2.8),
    );

    // Harbor Channel drop-hole
    let drop_hole = ids.hole();
    upper.holes.push(
        Hole::new(
            drop_hole,
            Deck::Upper,
            n_to_world(0.15, 0.12),
            0.030,
            Vec2::new(0.0, 1.0),
        )
        .with_route(harbor_drop_id),
    );

    let mut inserts = shared_inserts(hex_rgb(0xC9A227), hex_rgb(0xFFE082));
    for (i, &(nx, ny)) in islands.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_ISLAND_BASE + i as u8,
            deck: Deck::Upper,
            nx,
            ny,
            radius: 0.022,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: hex_rgb(0xFFE082),
        });
    }
    inserts.push(InsertDef {
        id: INSERT_KICKBACK,
        deck: Deck::Lower,
        nx: 0.825,
        ny: 0.815,
        radius: 0.018,
        rot: 0.0,
        shape: InsertShape::ArrowUp,
        color: hex_rgb(0xFF453A),
    });
    inserts.push(InsertDef {
        id: INSERT_FERRY_LIFT,
        deck: Deck::Lower,
        nx: 0.235,
        ny: 0.56,
        radius: 0.024,
        rot: 0.0,
        shape: InsertShape::Diamond,
        color: hex_rgb(0xFFE082),
    });
    inserts.push(InsertDef {
        id: INSERT_BELL_JACKPOT,
        deck: Deck::Upper,
        nx: 0.45,
        ny: 0.085,
        radius: 0.044,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: hex_rgb(0xFFD54F),
    });

    let mut props = Vec::new();
    for (i, &nx) in lh_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::LighthouseTarget,
            deck: Deck::Lower,
            nx,
            ny: 0.615,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_FERRY_LIFT,
            collider_id: Some(drop_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(nx, ny)) in buoy_coords.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::BuoyBumper,
            deck: Deck::Lower,
            nx,
            ny,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: Some(bumpers[i]),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0xFFC46B),
                intensity: 2.0,
                radius: 0.36,
                height_offset: 0.085,
            }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::BellTowerScoop,
        deck: Deck::Upper,
        nx: 0.45,
        ny: 0.085,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_BELL_JACKPOT,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(bell_hole),
        light: Some(LightSpec {
            color: hex_rgb(0xFFD54F),
            intensity: 2.4,
            radius: 0.42,
            height_offset: 0.12,
        }),
        idx: 0,
    });
    for (i, &(nx, ny)) in islands.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::IslandGate,
            deck: Deck::Upper,
            nx,
            ny,
            z_off: 0.0,
            rot: (i as f32 - 2.0) * 0.25,
            scale: 1.0,
            insert_id: INSERT_ISLAND_BASE + i as u8,
            collider_id: None,
            sensor_id: Some(rollovers[i]),
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::FerryLiftCage,
        deck: Deck::Lower,
        nx: 0.20,
        ny: 0.072,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_FERRY_LIFT,
        collider_id: None,
        sensor_id: Some(lift_sen),
        hole_id: None,
        light: Some(LightSpec {
            color: hex_rgb(0xFFE082),
            intensity: 1.5,
            radius: 0.30,
            height_offset: 0.15,
        }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::KickbackPost,
        deck: Deck::Lower,
        nx: 0.825,
        ny: 0.86,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_KICKBACK,
        collider_id: None,
        sensor_id: Some(kb_sen),
        hole_id: None,
        light: None,
        idx: 0,
    });

    TableDef {
        id: TableId::ArchipelagoExpress,
        name: "Archipelago Express",
        subtitle: "1970s Varnished Maple & Brass",
        rules: RulesId::Archipelago,
        brass_cabinet: true,
        upper_gravity: GRAVITY_UPPER_STEEP,
        upper_extra_pitch_deg: HARBOR_DECK_EXTRA_PITCH_DEG,
        art: ArtSpec {
            seed: 0xA9C4_1974,
            palette: Palette {
                primary: hex_rgb(0x3B1E10),
                secondary: hex_rgb(0xFFF3D6),
                accent: hex_rgb(0xE8382C),
                glow: hex_rgb(0xFFE082),
                stone_or_dark: hex_rgb(0x112438),
                upper_tint: [0.92, 0.72, 0.30, 0.13],
                rim_glow: hex_rgb(0xE8C354),
                rail_metal: hex_rgb(0xF0CA5A),
                rail_rough: 0.16,
            },
            inserts,
            gi_color_dark: [1.0, 0.88, 0.68],
            gi_color_light: [1.0, 0.96, 0.88],
            accent_hex: "#E8C354",
            card_colors: ["#3B1E10", "#112438", "#E8382C"],
        },
        lower,
        upper,
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: harbor_sen, side_tag: 1 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
            MajorShotRef { sensor: lift_sen, side_tag: 1 },
        ],
        handles: TableHandles {
            drain_sensor: drain_id,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: pgate_id,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: return_rail_id,
            drop_targets,
            bumpers,
            standups: Vec::new(),
            rollovers,
            ramp_sensors: vec![harbor_sen],
            spinner_sensor: None,
            kickback_sensor: Some(kb_sen),
            diverter_sensor: Some(lift_sen),
            primary_hole: Some(bell_hole),
            drop_hole: Some(drop_hole),
            shield_collider: None,
            vault_door_collider: None,
            cart_lane_sensor: None,
        },
    }
}
