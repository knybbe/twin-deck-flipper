use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Hole, PathStyle, Sensor, SensorKind, Shape,
    TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PropDef,
    PropKind,
};
use crate::tables::shell::{build_lower_shell, build_upper_shell, IdGen};
use crate::tables::{MajorShotRef, RulesId, TableDef, TableHandles, TableId};

pub const INSERT_TNT_BASE: u8 = 20; // 20..=23
pub const INSERT_SPIRAL_LIT: u8 = 24;
pub const INSERT_CRACK_BASE: u8 = 25; // 25..=28
pub const INSERT_VAULT_OPEN: u8 = 29;

pub fn build() -> TableDef {
    let mut ids = IdGen::new();

    let spiral_up_id = ids.path();
    let mine_ramp_id = ids.path();
    let dyn_drop_id = ids.path();
    let return_rail_id = ids.path();

    let paths = vec![
        TransitPath::new(
            spiral_up_id,
            vec![
                n_to_world(0.06, 0.48),
                n_to_world(0.06, 0.38),
                n_to_world(0.06, 0.28),
                n_to_world(0.06, 0.20),
                n_to_world(0.12, 0.12),
                n_to_world(0.20, 0.20),
            ],
            vec![0.07, 0.12, 0.18, 0.24, 0.22, 0.16],
            Deck::Upper,
            Vec2::new(0.6, 0.7),
            PathStyle::Helix {
                turns: 1.25,
                radius: 0.035,
            },
        ),
        TransitPath::new(
            mine_ramp_id,
            vec![
                n_to_world(0.66, 0.48),
                n_to_world(0.70, 0.40),
                n_to_world(0.74, 0.36),
                n_to_world(0.76, 0.33),
            ],
            vec![0.0, 0.11, 0.155, 0.16],
            Deck::Upper,
            Vec2::new(-0.7, 0.6),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            dyn_drop_id,
            vec![
                n_to_world(0.74, 0.10),
                n_to_world(0.84, 0.16),
                n_to_world(0.84, 0.48),
                n_to_world(0.80, 0.64),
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
                n_to_world(0.435, 0.462),
                n_to_world(0.28, 0.50),
                n_to_world(0.155, 0.725),
            ],
            vec![0.16, 0.10, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.9),
            PathStyle::Wireform { wires: 2 },
        ),
    ];

    let (mut lower, drain_id, pgate_id, l_orb, r_orb) =
        build_lower_shell(&mut ids, &[(0.620, 0.700)], SLING_KICK_SPEED);
    let (mut upper, udrain_id) = build_upper_shell(
        &mut ids,
        return_rail_id,
        Some(((0.28, 0.395, 0.080, 28.0, -25.0), (0.585, 0.435, 0.095, 30.0, -24.0))),
        Some((0.38, 0.49)),
    );

    // Dynamite standups x4 ("T", "N", "T", "!")
    let dyn_specs = [
        (0.13, 0.56, core::f32::consts::FRAC_PI_2, InsertShape::GlyphT),
        (0.13, 0.62, core::f32::consts::FRAC_PI_2, InsertShape::GlyphN),
        (0.77, 0.56, -core::f32::consts::FRAC_PI_2, InsertShape::GlyphT),
        (0.77, 0.62, -core::f32::consts::FRAC_PI_2, InsertShape::GlyphBang),
    ];
    let mut standups = Vec::new();
    for (i, &(nx, ny, _, _)) in dyn_specs.iter().enumerate() {
        let cid = ids.col();
        lower.colliders.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(nx, ny - 0.022),
                b: n_to_world(nx, ny + 0.022),
                thick: 0.008,
            },
            ColliderKind::Standup { tag: i as u8 },
        ));
        standups.push(cid);
    }

    // Spiral diverter gate at left orbit mouth
    let spiral_div_id = ids.sen();
    lower.sensors.push(Sensor::new(
        spiral_div_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.025, 0.48),
            b: n_to_world(0.095, 0.48),
            thick: 0.015,
        },
        SensorKind::Diverter {
            path: spiral_up_id,
            dir: Vec2::new(0.0, -1.0),
            open: false,
        },
    ));

    // Mine-Shaft narrow ramp mouth (0.63..0.69)
    let mine_sen = ids.sen();
    lower.sensors.push(Sensor::new(
        mine_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.63, 0.48),
            b: n_to_world(0.69, 0.48),
            thick: 0.014,
        },
        SensorKind::RampMouth {
            path: mine_ramp_id,
            alt_path: None,
            v_min: 2.4,
            dir: Vec2::new(0.0, -1.0),
            gate_open: true,
        },
    ));

    // Upper Mine-Shaft Deck: Bobbing Gold-Nugget bumpers x3
    let nugget_specs = [
        (0.42, 0.22, 1.1f32, 0.0f32),
        (0.53, 0.17, 1.3f32, 1.7f32),
        (0.60, 0.27, 1.7f32, 3.1f32),
    ];
    let mut bumpers = Vec::new();
    for &(nx, ny, period, phase) in &nugget_specs {
        let cid = ids.col();
        let base = n_to_world(nx, ny);
        upper.colliders.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Circle { c: base, r: 0.032 },
            ColliderKind::Bobbing {
                base,
                amp: 0.006,
                period,
                phase,
                r: 0.032,
            },
        ));
        bumpers.push(cid);
    }

    // Cart Lane sensor (left, upper)
    let cart_sen = ids.sen();
    upper.sensors.push(Sensor::new(
        cart_sen,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.14, 0.15),
            b: n_to_world(0.20, 0.15),
            thick: 0.014,
        },
        SensorKind::Rollover,
    ));

    // Vault Wheel Door (solid disc until VAULT CRACKED)
    let vault_door_id = ids.col();
    upper.colliders.push(Collider::new(
        vault_door_id,
        Deck::Upper,
        Shape::Circle {
            c: n_to_world(0.27, 0.12),
            r: 0.045,
        },
        ColliderKind::RotatingDoor {
            centre: n_to_world(0.27, 0.12),
            r: 0.045,
        },
    ));

    // Vault scoop behind door
    let vault_hole = ids.hole();
    upper.holes.push(
        Hole::new(
            vault_hole,
            Deck::Upper,
            n_to_world(0.27, 0.085),
            0.034,
            Vec2::new(0.6, 1.4),
        )
        .with_v_cap(2.6),
    );

    // Dynamite Shaft drop-hole
    let dyn_hole = ids.hole();
    upper.holes.push(
        Hole::new(
            dyn_hole,
            Deck::Upper,
            n_to_world(0.74, 0.10),
            0.030,
            Vec2::new(0.0, 1.0),
        )
        .with_route(dyn_drop_id),
    );

    let mut inserts = shared_inserts(hex_rgb(0xFFD34D), hex_rgb(0xFF7A3D));
    for (i, &(nx, ny, _, shape)) in dyn_specs.iter().enumerate() {
        let off = if nx < 0.5 { 0.04 } else { -0.04 };
        inserts.push(InsertDef {
            id: INSERT_TNT_BASE + i as u8,
            deck: Deck::Lower,
            nx: nx + off,
            ny,
            radius: 0.019,
            rot: 0.0,
            shape,
            color: hex_rgb(0xFFD34D),
        });
    }
    inserts.push(InsertDef {
        id: INSERT_SPIRAL_LIT,
        deck: Deck::Lower,
        nx: 0.06,
        ny: 0.525,
        radius: 0.022,
        rot: 0.0,
        shape: InsertShape::ArrowUp,
        color: hex_rgb(0xFFD34D),
    });
    for i in 0..4 {
        inserts.push(InsertDef {
            id: INSERT_CRACK_BASE + i as u8,
            deck: Deck::Lower,
            nx: 0.36 + i as f32 * 0.06,
            ny: 0.56,
            radius: 0.018,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: hex_rgb(0xFFD34D),
        });
    }
    inserts.push(InsertDef {
        id: INSERT_VAULT_OPEN,
        deck: Deck::Upper,
        nx: 0.27,
        ny: 0.175,
        radius: 0.024,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: hex_rgb(0xFFD34D),
    });

    let mut props = Vec::new();
    for (i, &(nx, ny, _, _)) in nugget_specs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::GoldNuggetBumper,
            deck: Deck::Upper,
            nx,
            ny,
            z_off: 0.0,
            rot: i as f32 * 0.9,
            scale: 1.0,
            insert_id: 0,
            collider_id: Some(bumpers[i]),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0xFFD34D),
                intensity: 1.9,
                radius: 0.30,
                height_offset: 0.075,
            }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::VaultWheelDoor,
        deck: Deck::Upper,
        nx: 0.27,
        ny: 0.12,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_VAULT_OPEN,
        collider_id: Some(vault_door_id),
        sensor_id: None,
        hole_id: Some(vault_hole),
        light: Some(LightSpec {
            color: hex_rgb(0xFFD34D),
            intensity: 2.2,
            radius: 0.35,
            height_offset: 0.08,
        }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::VaultScoopCup,
        deck: Deck::Upper,
        nx: 0.27,
        ny: 0.085,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(vault_hole),
        light: None,
        idx: 0,
    });
    for (i, &(nx, ny, rot, _)) in dyn_specs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::DynamiteStandup,
            deck: Deck::Lower,
            nx,
            ny,
            z_off: 0.0,
            rot,
            scale: 1.0,
            insert_id: INSERT_TNT_BASE + i as u8,
            collider_id: Some(standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    // Mine-shaft timber arches & hanging lanterns along right ramp
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let anx = 0.66 + t * 0.085;
        let any = 0.46 - t * 0.11;
        let az = 0.02 + t * 0.145;
        props.push(PropDef {
            kind: PropKind::MineCartArch,
            deck: Deck::Lower,
            nx: anx,
            ny: any,
            z_off: az,
            rot: 0.55,
            scale: 1.0,
            insert_id: 0,
            collider_id: None,
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(lnx, lny, lz)) in [(0.65, 0.44, 0.11), (0.73, 0.37, 0.21)].iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::MineLantern,
            deck: Deck::Lower,
            nx: lnx,
            ny: lny,
            z_off: lz,
            rot: 0.0,
            scale: 1.0,
            insert_id: 0,
            collider_id: None,
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec {
                color: hex_rgb(0xFFB347),
                intensity: 1.8,
                radius: 0.32,
                height_offset: 0.0,
            }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::MiniMineCart,
        deck: Deck::Upper,
        nx: 0.17,
        ny: 0.15,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: Some(cart_sen),
        hole_id: None,
        light: None,
        idx: 0,
    });

    TableDef {
        id: TableId::CanyonVault,
        name: "Canyon Vault",
        subtitle: "Emerald Felt & Gold Rush Brass",
        rules: RulesId::Canyon,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        art: ArtSpec {
            seed: 0xCA47_601D,
            palette: Palette {
                primary: hex_rgb(0x2E1810),
                secondary: hex_rgb(0x0D3324),
                accent: hex_rgb(0xFFD84A),
                glow: hex_rgb(0xFF9F2E),
                stone_or_dark: hex_rgb(0x1B0E09),
                upper_tint: [0.68, 0.44, 0.14, 0.13],
                rim_glow: hex_rgb(0xFFD84A),
                rail_metal: hex_rgb(0xEAC04B),
                rail_rough: 0.18,
            },
            inserts,
            gi_color_dark: [1.0, 0.86, 0.62],
            gi_color_light: [1.0, 0.94, 0.84],
            accent_hex: "#FFD84A",
            card_colors: ["#2E1810", "#0D3324", "#FFD84A"],
        },
        lower,
        upper,
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: spiral_div_id, side_tag: 1 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: cart_sen, side_tag: 1 },
            MajorShotRef { sensor: mine_sen, side_tag: 2 },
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
            bumpers,
            standups,
            rollovers: vec![cart_sen],
            ramp_sensors: vec![mine_sen],
            spinner_sensor: None,
            kickback_sensor: None,
            diverter_sensor: Some(spiral_div_id),
            primary_hole: Some(vault_hole),
            drop_hole: Some(dyn_hole),
            shield_collider: None,
            vault_door_collider: Some(vault_door_id),
            cart_lane_sensor: Some(cart_sen),
        },
    }
}
