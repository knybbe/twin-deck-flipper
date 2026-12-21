use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Hole, PathStyle, Sensor, SensorKind, Shape,
    TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PropDef,
    PropKind,
};
use crate::tables::shell::{build_lower_shell, build_upper_shell, seg, IdGen};
use crate::tables::{MajorShotRef, RulesId, TableDef, TableHandles, TableId};

pub const INSERT_CONDUIT_L: u8 = 20;
pub const INSERT_CONDUIT_R: u8 = 21;
pub const INSERT_OVERDRIVE: u8 = 22;
pub const INSERT_CORE_RING: u8 = 23;
pub const INSERT_HAZARD_L: u8 = 24;
pub const INSERT_HAZARD_R: u8 = 25;

pub fn build() -> TableDef {
    let mut ids = IdGen::new();

    let left_ramp_id = ids.path();
    let right_ramp_id = ids.path();
    let vent_path_id = ids.path();
    let return_rail_id = ids.path();

    // Crossing X-ramps: at (0.45, 0.23) left is h=0.345, right is h=0.235 (0.110 W separation)
    let paths = vec![
        TransitPath::new(
            left_ramp_id,
            vec![
                n_to_world(0.205, 0.48),
                n_to_world(0.13, 0.43),
                n_to_world(0.115, 0.34),
                n_to_world(0.28, 0.28),
                n_to_world(0.45, 0.23),
                n_to_world(0.58, 0.18),
                n_to_world(0.66, 0.13),
                n_to_world(0.70, 0.09),
            ],
            vec![0.0, 0.10, 0.225, 0.31, 0.345, 0.30, 0.23, 0.16],
            Deck::Upper,
            Vec2::new(-0.5, 0.9),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            right_ramp_id,
            vec![
                n_to_world(0.695, 0.48),
                n_to_world(0.77, 0.43),
                n_to_world(0.785, 0.34),
                n_to_world(0.62, 0.28),
                n_to_world(0.45, 0.23),
                n_to_world(0.32, 0.18),
                n_to_world(0.24, 0.13),
                n_to_world(0.20, 0.09),
            ],
            vec![0.0, 0.10, 0.225, 0.235, 0.235, 0.235, 0.21, 0.16],
            Deck::Upper,
            Vec2::new(0.5, 0.9),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            vent_path_id,
            vec![
                n_to_world(0.74, 0.17),
                n_to_world(0.84, 0.20),
                n_to_world(0.84, 0.42),
                n_to_world(0.80, 0.62),
                n_to_world(0.745, 0.725),
            ],
            vec![0.16, 0.10, 0.09, 0.08, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
        TransitPath::new(
            return_rail_id,
            vec![
                n_to_world(0.45, 0.462),
                n_to_world(0.60, 0.50),
                n_to_world(0.745, 0.725),
            ],
            vec![0.16, 0.10, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
    ];

    let (mut lower, drain_id, pgate_id, l_orb, r_orb) =
        build_lower_shell(&mut ids, &[(0.155, 0.255), (0.645, 0.745)], SLING_KICK_SPEED);
    let (mut upper, udrain_id) = build_upper_shell(&mut ids, return_rail_id, None, None);

    // Centre lane posts + Plasma Turbine spinner (wide 0.15 lane so coil kicker clears cleanly)
    lower.colliders.push(seg(&mut ids, Deck::Lower, (0.375, 0.52), (0.375, 0.585), 0.006, ColliderKind::Rubber));
    lower.colliders.push(seg(&mut ids, Deck::Lower, (0.525, 0.52), (0.525, 0.585), 0.006, ColliderKind::Rubber));
    lower.colliders.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: n_to_world(0.375, 0.52), r: 0.008 }, ColliderKind::Rubber));
    lower.colliders.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: n_to_world(0.525, 0.52), r: 0.008 }, ColliderKind::Rubber));
    lower.colliders.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: n_to_world(0.375, 0.585), r: 0.008 }, ColliderKind::Rubber));
    lower.colliders.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: n_to_world(0.525, 0.585), r: 0.008 }, ColliderKind::Rubber));

    let spinner_id = ids.sen();
    lower.sensors.push(Sensor::new(
        spinner_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.382, 0.550),
            b: n_to_world(0.518, 0.550),
            thick: 0.010,
        },
        SensorKind::Spinner {
            angle: 0.0,
            ang_vel: 0.0,
            half_turns_accum: 0.0,
            dir: Vec2::new(0.0, -1.0),
        },
    ));

    // Coil kicker behind spinner lane (r 0.026 so gap to posts >= 2.6 * BALL_R!)
    let coil_id = ids.col();
    lower.colliders.push(Collider::new(
        coil_id,
        Deck::Lower,
        Shape::Circle {
            c: n_to_world(0.45, 0.502),
            r: 0.026,
        },
        ColliderKind::Bumper,
    ));

    // Left & right cross-ramp mouths
    let l_ramp_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        l_ramp_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.16, 0.48),
            b: n_to_world(0.25, 0.48),
            thick: 0.014,
        },
        SensorKind::RampMouth {
            path: left_ramp_id,
            alt_path: None,
            v_min: 2.3,
            dir: Vec2::new(0.0, -1.0),
            gate_open: true,
        },
    ));
    let r_ramp_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        r_ramp_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.65, 0.48),
            b: n_to_world(0.74, 0.48),
            thick: 0.014,
        },
        SensorKind::RampMouth {
            path: right_ramp_id,
            alt_path: None,
            v_min: 2.3,
            dir: Vec2::new(0.0, -1.0),
            gate_open: true,
        },
    ));

    // Hazard standups x2
    let haz_l = ids.col();
    lower.colliders.push(Collider::new(
        haz_l,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.14, 0.57),
            b: n_to_world(0.14, 0.63),
            thick: 0.008,
        },
        ColliderKind::Standup { tag: 0 },
    ));
    let haz_r = ids.col();
    lower.colliders.push(Collider::new(
        haz_r,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.76, 0.57),
            b: n_to_world(0.76, 0.63),
            thick: 0.008,
        },
        ColliderKind::Standup { tag: 1 },
    ));

    // Upper Deck: Reactor Core target
    let core_col = ids.col();
    upper.colliders.push(Collider::new(
        core_col,
        Deck::Upper,
        Shape::Circle {
            c: n_to_world(0.45, 0.135),
            r: 0.040,
        },
        ColliderKind::Bumper,
    ));

    // Armor shield (moving horizontally at ny 0.205, nx 0.33..0.57)
    let shield_id = ids.col();
    upper.colliders.push(Collider::new(
        shield_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.40, 0.205),
            b: n_to_world(0.50, 0.205),
            thick: 0.008,
        },
        ColliderKind::MovingShield {
            path: [n_to_world(0.33, 0.205), n_to_world(0.57, 0.205)],
            period: 2.4,
            phase: 0.0,
            half_len: 0.050,
            thick: 0.008,
        },
    ));

    // Plasma conduit rollovers
    let cond_l = ids.sen();
    upper.sensors.push(Sensor::new(
        cond_l,
        Deck::Upper,
        Shape::Circle {
            c: n_to_world(0.17, 0.26),
            r: 0.018,
        },
        SensorKind::Rollover,
    ));
    let cond_r = ids.sen();
    upper.sensors.push(Sensor::new(
        cond_r,
        Deck::Upper,
        Shape::Circle {
            c: n_to_world(0.73, 0.26),
            r: 0.018,
        },
        SensorKind::Rollover,
    ));

    // Vent drop-hole
    let vent_hole = ids.hole();
    upper.holes.push(
        Hole::new(
            vent_hole,
            Deck::Upper,
            n_to_world(0.74, 0.17),
            0.030,
            Vec2::new(0.0, 1.0),
        )
        .with_route(vent_path_id),
    );

    let mut inserts = shared_inserts(hex_rgb(0x00E5FF), hex_rgb(0xFFB000));
    inserts.push(InsertDef {
        id: INSERT_CONDUIT_L,
        deck: Deck::Upper,
        nx: 0.17,
        ny: 0.26,
        radius: 0.022,
        rot: 0.0,
        shape: InsertShape::Diamond,
        color: hex_rgb(0x00E5FF),
    });
    inserts.push(InsertDef {
        id: INSERT_CONDUIT_R,
        deck: Deck::Upper,
        nx: 0.73,
        ny: 0.26,
        radius: 0.022,
        rot: 0.0,
        shape: InsertShape::Diamond,
        color: hex_rgb(0x00E5FF),
    });
    inserts.push(InsertDef {
        id: INSERT_OVERDRIVE,
        deck: Deck::Lower,
        nx: 0.45,
        ny: 0.615,
        radius: 0.030,
        rot: 0.0,
        shape: InsertShape::Chevron,
        color: hex_rgb(0xFFB000),
    });
    inserts.push(InsertDef {
        id: INSERT_CORE_RING,
        deck: Deck::Upper,
        nx: 0.45,
        ny: 0.135,
        radius: 0.056,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: hex_rgb(0x00E5FF),
    });
    inserts.push(InsertDef {
        id: INSERT_HAZARD_L,
        deck: Deck::Lower,
        nx: 0.17,
        ny: 0.60,
        radius: 0.018,
        rot: 0.0,
        shape: InsertShape::Circle,
        color: hex_rgb(0xFFB000),
    });
    inserts.push(InsertDef {
        id: INSERT_HAZARD_R,
        deck: Deck::Lower,
        nx: 0.73,
        ny: 0.60,
        radius: 0.018,
        rot: 0.0,
        shape: InsertShape::Circle,
        color: hex_rgb(0xFFB000),
    });

    let props = vec![
        PropDef {
            kind: PropKind::PlasmaTurbine,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.545,
            z_off: 0.026,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: None,
            sensor_id: Some(spinner_id),
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0x00E5FF),
                intensity: 1.8,
                radius: 0.34,
                height_offset: 0.06,
            }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::CoilKicker,
            deck: Deck::Lower,
            nx: 0.45,
            ny: 0.495,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: Some(coil_id),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0xFFB000),
                intensity: 1.4,
                radius: 0.25,
                height_offset: 0.06,
            }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::ReactorCore,
            deck: Deck::Upper,
            nx: 0.45,
            ny: 0.135,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_CORE_RING,
            collider_id: Some(core_col),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0x00E5FF),
                intensity: 3.5,
                radius: 0.55,
                height_offset: 0.09,
            }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::ArmorShield,
            deck: Deck::Upper,
            nx: 0.45,
            ny: 0.205,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: Some(shield_id),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 0,
        },
        PropDef {
            kind: PropKind::HazardStandup,
            deck: Deck::Lower,
            nx: 0.14,
            ny: 0.60,
            z_off: 0.0,
            rot: core::f32::consts::FRAC_PI_2,
            scale: 1.0,
            insert_id: INSERT_HAZARD_L,
            collider_id: Some(haz_l),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 0,
        },
        PropDef {
            kind: PropKind::HazardStandup,
            deck: Deck::Lower,
            nx: 0.76,
            ny: 0.60,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_2,
            scale: 1.0,
            insert_id: INSERT_HAZARD_R,
            collider_id: Some(haz_r),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 1,
        },
        PropDef {
            kind: PropKind::VentHoleCup,
            deck: Deck::Upper,
            nx: 0.74,
            ny: 0.17,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: None,
            sensor_id: None,
            hole_id: Some(vent_hole),
            light: Some(LightSpec {
                color: hex_rgb(0xFFB000),
                intensity: 1.4,
                radius: 0.25,
                height_offset: 0.05,
            }),
            idx: 0,
        },
    ];

    TableDef {
        id: TableId::OrbitalFoundry,
        name: "Orbital Foundry",
        subtitle: "Brushed Steel & Plasma Core",
        rules: RulesId::Foundry,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        art: ArtSpec {
            seed: 0x0B17_F00D,
            palette: Palette {
                primary: hex_rgb(0x121720),
                secondary: hex_rgb(0x1E2633),
                accent: hex_rgb(0x00F0FF),
                glow: hex_rgb(0xFFB800),
                stone_or_dark: hex_rgb(0x080A0F),
                upper_tint: [0.08, 0.24, 0.34, 0.14],
                rim_glow: hex_rgb(0x00F0FF),
                rail_metal: [0.88, 0.93, 0.99],
                rail_rough: 0.14,
            },
            inserts,
            gi_color_dark: [0.72, 0.90, 1.0],
            gi_color_light: [0.95, 0.97, 1.0],
            accent_hex: "#00F0FF",
            card_colors: ["#121720", "#00F0FF", "#FFB800"],
        },
        lower,
        upper,
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: l_ramp_sen, side_tag: 1 },
            MajorShotRef { sensor: r_ramp_sen, side_tag: 2 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
        ],
        handles: TableHandles {
            drain_sensor: drain_id,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: pgate_id,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: return_rail_id,
            drop_targets: Vec::new(),
            bumpers: vec![coil_id, core_col],
            standups: vec![haz_l, haz_r],
            rollovers: vec![cond_l, cond_r],
            ramp_sensors: vec![l_ramp_sen, r_ramp_sen],
            spinner_sensor: Some(spinner_id),
            kickback_sensor: None,
            diverter_sensor: None,
            primary_hole: Some(vent_hole),
            drop_hole: Some(vent_hole),
            shield_collider: Some(shield_id),
            vault_door_collider: None,
            cart_lane_sensor: None,
        },
    }
}
