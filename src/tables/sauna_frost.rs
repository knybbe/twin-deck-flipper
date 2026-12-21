use crate::physics::{
    mirror_nx, n_to_world, Collider, ColliderKind, Deck, Hole, PathStyle, Sensor, SensorKind,
    Shape, TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PropDef,
    PropKind,
};
use crate::tables::shell::{build_lower_shell, build_upper_shell, seg, IdGen};
use crate::tables::{MajorShotRef, RulesId, TableDef, TableHandles, TableId};

pub const INSERT_LEAF_1: u8 = 20;
pub const INSERT_LEAF_2: u8 = 21;
pub const INSERT_LEAF_3: u8 = 22;
pub const INSERT_STEAM_LIT: u8 = 23;
pub const INSERT_HOT_STONES: u8 = 24;
pub const INSERT_ICE_LOCK: u8 = 25;

pub fn build() -> TableDef {
    let mut ids = IdGen::new();

    // Transit paths
    let steam_lit_id = ids.path();
    let steam_short_id = ids.path();
    let snow_chute_id = ids.path();
    let return_rail_id = ids.path();

    let paths = vec![
        TransitPath::new(
            steam_lit_id,
            vec![
                n_to_world(0.215, 0.48),
                n_to_world(0.20, 0.42),
                n_to_world(0.16, 0.37),
                n_to_world(0.14, 0.33),
            ],
            vec![0.0, 0.08, 0.145, 0.16],
            Deck::Upper,
            Vec2::new(0.7, 0.6),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            steam_short_id,
            vec![
                n_to_world(0.215, 0.48),
                n_to_world(0.18, 0.43),
                n_to_world(0.07, 0.50),
                n_to_world(0.10, 0.62),
                n_to_world(0.155, 0.725),
            ],
            vec![0.0, 0.09, 0.10, 0.08, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
        TransitPath::new(
            snow_chute_id,
            vec![
                n_to_world(0.18, 0.16),
                n_to_world(0.10, 0.20),
                n_to_world(0.08, 0.46),
                n_to_world(0.40, 0.50),
                n_to_world(0.57, 0.515),
            ],
            vec![0.16, 0.10, 0.10, 0.09, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 1.0),
            PathStyle::Wireform { wires: 3 },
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

    let (mut lower, drain_id, pgate_id, l_orb, r_orb) =
        build_lower_shell(&mut ids, &[(0.165, 0.265)], SLING_KICK_SPEED);
    let (mut upper, udrain_id) = build_upper_shell(&mut ids, return_rail_id, None, None);

    // Lower deck elements: Stove pop bumpers x3 (r 0.045, >= 3.4 * BALL_R gaps)
    let bumper_coords = [(0.48, 0.555), (0.66, 0.555), (0.57, 0.640)];
    let mut bumpers = Vec::new();
    for &(nx, ny) in &bumper_coords {
        let cid = ids.col();
        lower.colliders.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(nx, ny),
                r: 0.045,
            },
            ColliderKind::Bumper,
        ));
        bumpers.push(cid);
    }

    // Birch drop targets x3 (0.05 W, facing down-left)
    let drop_specs = [
        ((0.728, 0.642), (0.762, 0.678), (0.745, 0.66)),
        ((0.698, 0.672), (0.732, 0.708), (0.715, 0.69)),
        ((0.668, 0.702), (0.702, 0.738), (0.685, 0.72)),
    ];
    let mut drop_targets = Vec::new();
    for (idx, &(a, b, _)) in drop_specs.iter().enumerate() {
        let cid = ids.col();
        lower.colliders.push(seg(
            &mut ids,
            Deck::Lower,
            a,
            b,
            0.008,
            ColliderKind::DropTarget {
                group: 0,
                idx: idx as u8,
            },
        ));
        lower.colliders.last_mut().unwrap().id = cid;
        drop_targets.push(cid);
    }

    // Steam Ramp mouth sensor
    let steam_sensor = ids.sen();
    lower.sensors.push(Sensor::new(
        steam_sensor,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.17, 0.48),
            b: n_to_world(0.26, 0.48),
            thick: 0.014,
        },
        SensorKind::RampMouth {
            path: steam_lit_id,
            alt_path: Some(steam_short_id),
            v_min: 2.2,
            dir: Vec2::new(0.0, -1.0),
            gate_open: false,
        },
    ));

    // Upper deck: Birch-leaf rollover lanes x3 + divider posts (3.1 * BALL_R clearance above top posts!)
    for &px in &[0.27, 0.39, 0.51, 0.63] {
        upper.colliders.push(seg(
            &mut ids,
            Deck::Upper,
            (px, 0.092),
            (px, 0.145),
            0.006,
            ColliderKind::Rubber,
        ));
        upper.colliders.push(Collider::new(
            ids.col(),
            Deck::Upper,
            Shape::Circle {
                c: n_to_world(px, 0.092),
                r: 0.008,
            },
            ColliderKind::Rubber,
        ));
        upper.colliders.push(Collider::new(
            ids.col(),
            Deck::Upper,
            Shape::Circle {
                c: n_to_world(px, 0.145),
                r: 0.008,
            },
            ColliderKind::Rubber,
        ));
    }
    let mut rollovers = Vec::new();
    for &lx in &[0.33, 0.45, 0.57] {
        let sid = ids.sen();
        upper.sensors.push(Sensor::new(
            sid,
            Deck::Upper,
            Shape::Circle {
                c: n_to_world(lx, 0.118),
                r: 0.018,
            },
            SensorKind::Rollover,
        ));
        rollovers.push(sid);
    }

    // Ice Hole lock
    let ice_hole_id = ids.hole();
    upper.holes.push(
        Hole::new(
            ice_hole_id,
            Deck::Upper,
            n_to_world(0.70, 0.13),
            0.032,
            Vec2::new(-1.2, 1.4),
        )
        .with_v_cap(2.5),
    );

    // Snow Chute drop-hole (Upper -> Lower)
    let snow_hole_id = ids.hole();
    upper.holes.push(
        Hole::new(
            snow_hole_id,
            Deck::Upper,
            n_to_world(0.18, 0.16),
            0.030,
            Vec2::new(0.0, 1.0),
        )
        .with_route(snow_chute_id),
    );

    // Frost mini-slings lifted cleanly above upper inlanes (>= 4.5 * BALL_R clearance!)
    for mir in [false, true] {
        let mx = |x: f32| if mir { mirror_nx(x) } else { x };
        let fa = n_to_world(mx(0.175), 0.240);
        let fb = n_to_world(mx(0.235), 0.295);
        let e = (fb - fa).normalized();
        let n_c = e.perp_left();
        let to_c = (n_to_world(0.45, 0.25) - fa.lerp(fb, 0.5)).normalized();
        let active_n = if n_c.dot(to_c) > 0.0 { n_c } else { -n_c };
        upper.colliders.push(Collider::new(
            ids.col(),
            Deck::Upper,
            Shape::Segment {
                a: fa,
                b: fb,
                thick: 0.007,
            },
            ColliderKind::Sling {
                kick: 1.5,
                active_normal: active_n,
            },
        ));
    }

    // Extra deck bumper posts for lively action
    let mut inserts = shared_inserts(hex_rgb(0x5CF0FF), hex_rgb(0xFF5A1F));
    for (i, &lx) in [0.33, 0.45, 0.57].iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_LEAF_1 + i as u8,
            deck: Deck::Upper,
            nx: lx,
            ny: 0.118,
            radius: 0.020,
            rot: 0.0,
            shape: InsertShape::Leaf,
            color: hex_rgb(0x5CF0FF),
        });
    }
    inserts.push(InsertDef {
        id: INSERT_STEAM_LIT,
        deck: Deck::Lower,
        nx: 0.215,
        ny: 0.59,
        radius: 0.024,
        rot: 0.0,
        shape: InsertShape::Chevron,
        color: hex_rgb(0x6FE7FF),
    });
    inserts.push(InsertDef {
        id: INSERT_HOT_STONES,
        deck: Deck::Lower,
        nx: 0.57,
        ny: 0.59,
        radius: 0.036,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: hex_rgb(0xFF7A3D),
    });
    inserts.push(InsertDef {
        id: INSERT_ICE_LOCK,
        deck: Deck::Upper,
        nx: 0.70,
        ny: 0.13,
        radius: 0.044,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: hex_rgb(0x6FE7FF),
    });

    // Props
    let mut props = Vec::new();
    for (i, &(nx, ny)) in bumper_coords.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::KiuasBumper,
            deck: Deck::Lower,
            nx,
            ny,
            z_off: 0.0,
            rot: i as f32 * 1.1,
            scale: 1.0,
            insert_id: INSERT_HOT_STONES,
            collider_id: Some(bumpers[i]),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0xFF7A3D),
                intensity: 2.2,
                radius: 0.36,
                height_offset: 0.09,
            }),
            idx: i as u8,
        });
    }
    for (i, &(_, _, (nx, ny))) in drop_specs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::BirchDropTarget,
            deck: Deck::Lower,
            nx,
            ny,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_4,
            scale: 1.0,
            insert_id: INSERT_STEAM_LIT,
            collider_id: Some(drop_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::IceHoleCup,
        deck: Deck::Upper,
        nx: 0.70,
        ny: 0.13,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_ICE_LOCK,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(ice_hole_id),
        light: Some(LightSpec {
            color: hex_rgb(0x6FE7FF),
            intensity: 1.6,
            radius: 0.32,
            height_offset: 0.06,
        }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::IceHoleCup,
        deck: Deck::Upper,
        nx: 0.18,
        ny: 0.16,
        z_off: 0.0,
        rot: 0.0,
        scale: 0.92,
        insert_id: 0,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(snow_hole_id),
        light: None,
        idx: 1,
    });
    for (i, &lx) in [0.33, 0.45, 0.57].iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::LeafRollover,
            deck: Deck::Upper,
            nx: lx,
            ny: 0.118,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_LEAF_1 + i as u8,
            collider_id: None,
            sensor_id: Some(rollovers[i]),
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::NeonTubeLeft,
        deck: Deck::Lower,
        nx: 0.02,
        ny: 0.25,
        z_off: 0.075,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: None,
        hole_id: None,
        light: Some(LightSpec {
            color: hex_rgb(0x6FE7FF),
            intensity: 1.8,
            radius: 0.55,
            height_offset: 0.02,
        }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::NeonTubeRight,
        deck: Deck::Lower,
        nx: 0.88,
        ny: 0.25,
        z_off: 0.075,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: None,
        hole_id: None,
        light: Some(LightSpec {
            color: hex_rgb(0x6FE7FF),
            intensity: 1.8,
            radius: 0.55,
            height_offset: 0.02,
        }),
        idx: 1,
    });

    TableDef {
        id: TableId::SaunaFrost,
        name: "Sauna & Frost",
        subtitle: "Nordic Cedar & Ice Neon",
        rules: RulesId::Sauna,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        art: ArtSpec {
            seed: 0x5A0A_F057,
            palette: Palette {
                primary: hex_rgb(0x26160C),
                secondary: hex_rgb(0x3C2415),
                accent: hex_rgb(0x5CF0FF),
                glow: hex_rgb(0xFF5A1F),
                stone_or_dark: hex_rgb(0x181513),
                upper_tint: [0.36, 0.90, 1.0, 0.14],
                rim_glow: hex_rgb(0x5CF0FF),
                rail_metal: [0.92, 0.96, 1.0],
                rail_rough: 0.12,
            },
            inserts,
            gi_color_dark: [0.68, 0.90, 1.0],
            gi_color_light: [1.0, 0.94, 0.86],
            accent_hex: "#5CF0FF",
            card_colors: ["#26160C", "#5CF0FF", "#FF5A1F"],
        },
        lower,
        upper,
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: steam_sensor, side_tag: 1 },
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
            drop_targets,
            bumpers,
            standups: Vec::new(),
            rollovers,
            ramp_sensors: vec![steam_sensor],
            spinner_sensor: None,
            kickback_sensor: None,
            diverter_sensor: None,
            primary_hole: Some(ice_hole_id),
            drop_hole: Some(snow_hole_id),
            shield_collider: None,
            vault_door_collider: None,
            cart_lane_sensor: None,
        },
    }
}
