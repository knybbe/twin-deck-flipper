use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Flipper, Hole, PathStyle, Sensor, SensorKind,
    Shape, Side, TransitPath, Vec2, BALL_R, GRAVITY_UPPER_STEEP, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PostStyle,
    PropDef, PropKind, INSERT_ARROW_HERO, INSERT_ARROW_L_ORBIT, INSERT_ARROW_RAMP_1,
    INSERT_ARROW_R_ORBIT, INSERT_ARROW_SCOOP,
};
use crate::tables::shell::{
    build_cabinet, left_orbit, mini_deck_walls, post, ramp_mouth, right_orbit, seal_island, seg,
    wire_gate, IdGen,
};
use crate::tables::{MajorShotRef, RulesId, ShotDef, ShotTarget, TableDef, TableHandles, TableId};

pub const INSERT_ABCD_BASE: u8 = 20; // 20..=23
pub const INSERT_BELL_TOWER: u8 = 24;
pub const INSERT_BEACON: u8 = 25;
pub const INSERT_CAPTIVE: u8 = 26;
pub const INSERT_HARBOR_RAMP: u8 = 27;
pub const INSERT_COMPASS_BASE: u8 = 30; // 30..=33
pub const INSERT_HARBOR_BONUS_BASE: u8 = 34; // 34..=36
pub const INSERT_ISLAND_GATE_BASE: u8 = 37; // 37..=41

pub const FOOTPRINT: [(f32, f32); 9] = [
    (0.10, 0.36),
    (0.10, 0.215),
    (0.18, 0.12),
    (0.45, 0.11),
    (0.72, 0.12),
    (0.80, 0.20),
    (0.80, 0.30),
    (0.62, 0.335),
    (0.42, 0.375),
];

pub fn build() -> TableDef {
    let mut ids = IdGen::new();
    let deg = core::f32::consts::PI / 180.0;

    let harbor_ramp_id = ids.path();
    let harbor_return_id = ids.path();
    let left_wire_return_id = ids.path();

    let paths = vec![
        TransitPath::new(
            harbor_ramp_id,
            vec![
                n_to_world(0.71, 0.42),
                n_to_world(0.76, 0.24),
                n_to_world(0.70, 0.12),
                n_to_world(0.62, 0.125),
            ],
            vec![0.0, 0.11, 0.175, 0.16],
            Deck::Upper,
            Vec2::new(-0.52, 0.08),
            PathStyle::Wireform { wires: 3 },
        ),
        TransitPath::new(
            harbor_return_id,
            vec![
                n_to_world(0.42, 0.36),
                n_to_world(0.20, 0.46),
                n_to_world(0.155, 0.725),
            ],
            vec![0.16, 0.10, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::Wireform { wires: 2 },
        ),
        // EM-style controlled feed from left orbit to left inlane (§2.3)
        TransitPath::new(
            left_wire_return_id,
            vec![
                n_to_world(0.06, 0.38),
                n_to_world(0.05, 0.55),
                n_to_world(0.16, 0.74),
            ],
            vec![0.04, 0.06, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::Wireform { wires: 2 },
        ),
    ];

    let cab = build_cabinet(&mut ids, SLING_KICK_SPEED);
    let mut lower_cols = cab.colliders;
    let mut lower_sens = cab.sensors;
    let lower_holes = Vec::new();
    let lower_fls = cab.flippers;

    // Right orbit shares Harbor Deck right edge at 0.80 (starts at 0.195 where bevel closes cleanly!)
    let l_orb = left_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.215, true);
    let r_orb = right_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.200);
    // Brass one-way wire gates on the down-left slope above Harbor Deck peak (zero V-wedge, zero flat shelf!)
    let r_arch_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.280, 0.022), (0.280, 0.110), Vec2::new(-1.0, 0.0));

    // 4 upper-arch Compass Bonus Rollovers (N-E-S-W) strictly above Harbor Deck (v0.4.1)
    // Flush star rollovers keep the top arch wide open and pinch-free across the peaked Harbor back wall
    let compass_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.450, 0.004), (0.450, 0.092), Vec2::new(-1.0, 0.0));
    let compass_xs = [0.3025f32, 0.3875, 0.4725, 0.5575];
    let mut bonus_rollovers = Vec::new();
    for &cx in &compass_xs {
        let sid = ids.sen();
        lower_sens.push(Sensor::new(
            sid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(cx, 0.056),
                r: 0.024,
            },
            SensorKind::Rollover,
        ));
        bonus_rollovers.push(sid);
    }

    // Left orbit -> wire return diverter at (0.06, 0.38) for down-moving balls
    let left_div_id = ids.sen();
    lower_sens.push(Sensor::new(
        left_div_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.024, 0.38),
            b: n_to_world(0.101, 0.38),
            thick: 0.014,
        },
        SensorKind::Diverter {
            path: left_wire_return_id,
            dir: Vec2::new(0.0, 1.0),
            open: true,
        },
    ));

    // Right orbit Express spinner at (0.840, 0.400)
    let spinner_id = ids.sen();
    lower_sens.push(Sensor::new(
        spinner_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.802, 0.400),
            b: n_to_world(0.878, 0.400),
            thick: 0.010,
        },
        SensorKind::Spinner {
            angle: 0.0,
            ang_vel: 0.0,
            half_turns_accum: 0.0,
            dir: Vec2::new(0.0, -1.0),
        },
    ));

    // Mini-deck walls (Harbor Deck): peak lower back edge steeper (ny=0.092) so calmer 6.5 deg balls roll off cleanly!
    let (md_lower, mut upper_cols) = mini_deck_walls(&mut ids, &FOOTPRINT, &[2, 3], &[]);
    lower_cols.extend(md_lower);
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.18, 0.12), (0.45, 0.092), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.45, 0.092), (0.72, 0.12), 0.0045, ColliderKind::Wall));

    // Harbor Ramp sealed chute at l (0.66, 0.42), r (0.76, 0.42), deep enough to join Harbor Deck edge (zero rear pocket!)
    let harbor_chute = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.66, 0.42),
        (0.76, 0.42),
        0.095,
        harbor_ramp_id,
        None,
        true,
    );
    let harbor_sen = harbor_chute.sensor_id;

    // 5-bank Lighthouse drop targets slightly chevron-angled so balls falling from behind never perch on top
    let lh_xs = [0.40, 0.45, 0.50, 0.55, 0.60];
    let lh_ys = [0.506, 0.498, 0.492, 0.498, 0.506];
    let mut drop_targets = Vec::new();
    for (i, (&nx, &ny)) in lh_xs.iter().zip(lh_ys.iter()).enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(nx - 0.021, ny + 0.002),
                b: n_to_world(nx + 0.021, ny - 0.002),
                thick: 0.006,
            },
            ColliderKind::DropTarget {
                group: 0,
                idx: i as u8,
                sink: 0.0,
            },
        ));
        drop_targets.push(cid);
    }

    // Beacon rollover behind 5-bank drops at (0.50, 0.440)
    let beacon_sen = ids.sen();
    lower_sens.push(Sensor::new(
        beacon_sen,
        Deck::Lower,
        Shape::Circle {
            c: n_to_world(0.50, 0.440),
            r: 0.020,
        },
        SensorKind::Rollover,
    ));

    // Captive Ball lane: x = 0.218..0.294 (clear 0.068 W), ny = 0.44..0.58; ball rests (0.256, 0.550)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.218, 0.44), (0.218, 0.58), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.294, 0.44), (0.294, 0.58), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.218, 0.44), (0.294, 0.44), 0.004, ColliderKind::Rubber));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.218, 0.44), (0.256, 0.422), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.256, 0.422), (0.294, 0.44), 0.004, ColliderKind::Wall));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.218, 0.58), 0.005, ColliderKind::Rubber));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.294, 0.58), 0.005, ColliderKind::Rubber));
    let captive_id = ids.col();
    let cap_rest = n_to_world(0.256, 0.550);
    lower_cols.push(Collider::new(
        captive_id,
        Deck::Lower,
        Shape::Circle { c: cap_rest, r: BALL_R },
        ColliderKind::CaptiveBall {
            rest: cap_rest,
            axis: Vec2::new(0.0, -1.0),
            travel: 0.132, // hits rubber backstop cleanly at ny=0.455
        },
    ));

    // Tide standups x2 facing left, backed by sealed island against right outer wall
    seal_island(&mut ids, &mut lower_cols, &[(0.860, 0.525), (0.885, 0.525), (0.885, 0.625), (0.860, 0.625)]);
    let mut standups = Vec::new();
    for (i, &ty) in [0.55, 0.60].iter().enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(0.855, ty - 0.020),
                b: n_to_world(0.855, ty + 0.020),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: i as u8 },
        ));
        standups.push(cid);
    }

    // Left-side balanced rubber rebound shoulder matching right-side Tide island (0.860, 0.525..0.625)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.020, 0.560), (0.060, 0.620), 0.0045, ColliderKind::Rubber));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.060, 0.620), (0.030, 0.665), 0.0045, ColliderKind::Rubber));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.060, 0.620), 0.005, ColliderKind::Rubber));

    // Left outlane single-use kickback (classic pinball left-drain balance)
    let kb_sen = ids.sen();
    lower_sens.push(Sensor::new(
        kb_sen,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.038, 0.88),
            b: n_to_world(0.108, 0.88),
            thick: 0.014,
        },
        SensorKind::Kickback {
            vel: Vec2::new(0.12, -3.65),
            armed: true,
        },
    ));

    // Upper Deck: Harbor Deck hardware
    let mut upper_fls = Vec::new();
    let mut upper_sens = Vec::new();
    let mut upper_holes = Vec::new();

    // Staggered deck flippers, len 0.090, tip gap 0.073 W
    upper_fls.push(Flipper::new(
        ids.fl(),
        Deck::Upper,
        Side::Left,
        n_to_world(0.300, 0.335),
        0.090,
        0.018,
        0.010,
        28.0 * deg,
        -22.0 * deg,
    ));
    upper_fls.push(Flipper::new(
        ids.fl(),
        Deck::Upper,
        Side::Right,
        n_to_world(0.530, 0.305),
        0.090,
        0.018,
        0.010,
        152.0 * deg,
        202.0 * deg,
    ));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.10, 0.28), (0.282, 0.326), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.80, 0.22), (0.548, 0.296), 0.004, ColliderKind::Wall));

    // Deck upper drain between UL tip and UR tip -> harbor_return
    let udrain_id = ids.sen();
    upper_sens.push(Sensor::new(
        udrain_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.380, 0.356),
            b: n_to_world(0.452, 0.326),
            thick: 0.014,
        },
        SensorKind::UpperDrain { return_path: harbor_return_id },
    ));

    // A-B-C-D rollover lanes (upper)
    let abcd_xs = [0.33, 0.40, 0.47, 0.54];
    let mut rollovers = Vec::new();
    for &lx in &abcd_xs {
        let sid = ids.sen();
        upper_sens.push(Sensor::new(
            sid,
            Deck::Upper,
            Shape::Circle {
                c: n_to_world(lx, 0.155),
                r: 0.018,
            },
            SensorKind::Rollover,
        ));
        rollovers.push(sid);
    }

    // Chime pop bumpers x2 (upper) at (0.330, 0.245) and (0.520, 0.245)
    let chime_coords = [(0.330, 0.245), (0.520, 0.245)];
    let mut upper_bumpers = Vec::new();
    for &(cx, cy) in &chime_coords {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Circle { c: n_to_world(cx, cy), r: 0.042 },
            ColliderKind::Bumper,
        ));
        upper_bumpers.push(cid);
    }

    // Bell Tower saucer (upper hole) at (0.700, 0.200)
    let bell_hole = ids.hole();
    upper_holes.push(
        Hole::new(
            bell_hole,
            Deck::Upper,
            n_to_world(0.700, 0.200),
            0.030,
            Vec2::new(-0.82, 0.68),
        )
        .with_v_cap(2.1),
    );

    // Brass one-way wire gate at Harbor Ramp exit onto Harbor Deck (v0.4.1)
    let harbor_exit_gate = wire_gate(&mut ids, &mut upper_cols, Deck::Upper, (0.606, 0.115), (0.606, 0.176), Vec2::new(-1.0, 0.0));

    // 3 Harbor Bonus Standup Targets along upper-left Harbor Deck wall (v0.4.1)
    let harbor_bonus_specs: [((f32, f32), (f32, f32)); 3] = [
        ((0.145, 0.172), (0.168, 0.142)),
        ((0.196, 0.130), (0.232, 0.128)),
        ((0.244, 0.128), (0.280, 0.126)),
    ];
    let mut bonus_upper_targets = Vec::new();
    for (i, &(a, b)) in harbor_bonus_specs.iter().enumerate() {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Segment {
                a: n_to_world(a.0, a.1),
                b: n_to_world(b.0, b.1),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: 40 + i as u8 },
        ));
        bonus_upper_targets.push(cid);
    }

    // Lighthouse Beacon standup (upper) facing right at (0.115, 0.220)
    let lh_beacon_id = ids.col();
    upper_cols.push(Collider::new(
        lh_beacon_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.115, 0.198),
            b: n_to_world(0.115, 0.242),
            thick: 0.006,
        },
        ColliderKind::Standup { tag: 20 },
    ));
    let upper_standups = vec![lh_beacon_id];

    let gates = vec![cab.shooter_gate_id, r_arch_gate, compass_gate, harbor_exit_gate];

    let red = hex_rgb(0xE8382C);
    let gold = hex_rgb(0xFFE082);
    let mut inserts = shared_inserts(hex_rgb(0xC9A227), gold);
    inserts.extend([
        InsertDef { id: INSERT_ARROW_L_ORBIT, deck: Deck::Lower, nx: 0.072, ny: 0.56, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_R_ORBIT, deck: Deck::Lower, nx: 0.835, ny: 0.52, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_RAMP_1, deck: Deck::Lower, nx: 0.71, ny: 0.48, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: red },
        InsertDef { id: INSERT_ARROW_SCOOP, deck: Deck::Upper, nx: 0.65, ny: 0.225, radius: 0.020, rot: -0.7, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_HERO, deck: Deck::Lower, nx: 0.256, ny: 0.61, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: red },
        InsertDef { id: INSERT_BELL_TOWER, deck: Deck::Upper, nx: 0.70, ny: 0.20, radius: 0.042, rot: 0.0, shape: InsertShape::Ring, color: gold },
        InsertDef { id: INSERT_BEACON, deck: Deck::Lower, nx: 0.50, ny: 0.44, radius: 0.022, rot: 0.0, shape: InsertShape::Star, color: gold },
        InsertDef { id: INSERT_CAPTIVE, deck: Deck::Lower, nx: 0.256, ny: 0.50, radius: 0.020, rot: 0.0, shape: InsertShape::Diamond, color: gold },
        InsertDef { id: INSERT_HARBOR_RAMP, deck: Deck::Lower, nx: 0.71, ny: 0.53, radius: 0.022, rot: 0.0, shape: InsertShape::Chevron, color: gold },
    ]);
    for (i, &lx) in abcd_xs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_ABCD_BASE + i as u8,
            deck: Deck::Upper,
            nx: lx,
            ny: 0.155,
            radius: 0.019,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: gold,
        });
    }
    let sea_col = hex_rgb(0x4EE8C8);
    for (i, &cx) in compass_xs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_COMPASS_BASE + i as u8,
            deck: Deck::Lower,
            nx: cx,
            ny: 0.054,
            radius: 0.017,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: sea_col,
        });
    }
    for (i, &(a, b)) in harbor_bonus_specs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_HARBOR_BONUS_BASE + i as u8,
            deck: Deck::Upper,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1) + 0.018,
            radius: 0.013,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: red,
        });
    }
    for (i, &gx) in [0.370f32, 0.435, 0.500, 0.565, 0.630].iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_ISLAND_GATE_BASE + i as u8,
            deck: Deck::Lower,
            nx: gx,
            ny: 0.555,
            radius: 0.016,
            rot: 0.0,
            shape: InsertShape::Shield,
            color: gold,
        });
    }

    let mut props = Vec::new();
    for (i, &nx) in lh_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::LighthouseTarget,
            deck: Deck::Lower,
            nx,
            ny: 0.500,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.90,
            insert_id: INSERT_BEACON,
            collider_id: Some(drop_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(cx, cy)) in chime_coords.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::ChimeBumper,
            deck: Deck::Upper,
            nx: cx,
            ny: cy,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.95,
            insert_id: 0,
            collider_id: Some(upper_bumpers[i]),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec { color: gold, intensity: 1.9, radius: 0.34, height_offset: 0.08 }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::BellTowerScoop,
        deck: Deck::Upper,
        nx: 0.700,
        ny: 0.200,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_BELL_TOWER,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(bell_hole),
        light: Some(LightSpec { color: gold, intensity: 2.5, radius: 0.42, height_offset: 0.12 }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::CaptiveBallToy,
        deck: Deck::Lower,
        nx: 0.256,
        ny: 0.550,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_CAPTIVE,
        collider_id: Some(captive_id),
        sensor_id: None,
        hole_id: None,
        light: None,
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::KickbackPost,
        deck: Deck::Lower,
        nx: 0.072,
        ny: 0.900,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: Some(kb_sen),
        hole_id: None,
        light: None,
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::SpinnerBlade,
        deck: Deck::Lower,
        nx: 0.840,
        ny: 0.400,
        z_off: 0.026,
        rot: 0.0,
        scale: 0.72,
        insert_id: 0,
        collider_id: None,
        sensor_id: Some(spinner_id),
        hole_id: None,
        light: None,
        idx: 0,
    });
    for (i, &ty) in [0.55, 0.60].iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::HazardStandup,
            deck: Deck::Lower,
            nx: 0.855,
            ny: ty,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_2,
            scale: 0.85,
            insert_id: 0,
            collider_id: Some(standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::HazardStandup,
        deck: Deck::Upper,
        nx: 0.115,
        ny: 0.220,
        z_off: 0.0,
        rot: core::f32::consts::FRAC_PI_2,
        scale: 0.90,
        insert_id: 0,
        collider_id: Some(lh_beacon_id),
        sensor_id: None,
        hole_id: None,
        light: Some(LightSpec { color: red, intensity: 1.6, radius: 0.28, height_offset: 0.05 }),
        idx: 2,
    });
    for (i, &lx) in abcd_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::IslandGate,
            deck: Deck::Upper,
            nx: lx,
            ny: 0.155,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_ABCD_BASE + i as u8,
            collider_id: None,
            sensor_id: Some(rollovers[i]),
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &cx) in compass_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::IslandGate,
            deck: Deck::Lower,
            nx: cx,
            ny: 0.054,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.90,
            insert_id: INSERT_COMPASS_BASE + i as u8,
            collider_id: None,
            sensor_id: Some(bonus_rollovers[i]),
            hole_id: None,
            light: None,
            idx: 4 + i as u8,
        });
    }
    for (i, &(a, b)) in harbor_bonus_specs.iter().enumerate() {
        let rot = (-(b.1 - a.1) * 2.0).atan2(b.0 - a.0);
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Upper,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1),
            z_off: 0.0,
            rot,
            scale: 0.80,
            insert_id: INSERT_HARBOR_BONUS_BASE + i as u8,
            collider_id: Some(bonus_upper_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }

    let shots = vec![
        ShotDef { name: "left_orbit", kind: ShotTarget::Sensor(l_orb) },
        ShotDef { name: "right_orbit", kind: ShotTarget::Sensor(r_orb) },
        ShotDef { name: "harbor_ramp", kind: ShotTarget::Sensor(harbor_sen) },
        ShotDef { name: "lighthouse_drops", kind: ShotTarget::AnyCollider(drop_targets.clone()) },
        ShotDef { name: "beacon_rollover", kind: ShotTarget::Sensor(beacon_sen) },
        ShotDef { name: "captive_ball", kind: ShotTarget::Collider(captive_id) },
        ShotDef { name: "tide_standups", kind: ShotTarget::AnyCollider(standups.clone()) },
        ShotDef { name: "harbor_entry", kind: ShotTarget::UpperDeckEntry },
        ShotDef { name: "deck_flippers", kind: ShotTarget::UpperFlipperHit },
        ShotDef { name: "bell_tower", kind: ShotTarget::Hole(bell_hole) },
        ShotDef { name: "lh_beacon", kind: ShotTarget::Collider(lh_beacon_id) },
        ShotDef { name: "abcd_lanes", kind: ShotTarget::AnySensor(rollovers.clone()) },
        ShotDef { name: "chime_pops", kind: ShotTarget::AnyCollider(upper_bumpers.clone()) },
        ShotDef { name: "slingshots", kind: ShotTarget::AnyCollider(cab.sling_ids.clone()) },
        ShotDef { name: "compass_lanes", kind: ShotTarget::AnySensor(bonus_rollovers.clone()) },
        ShotDef { name: "harbor_bonus_targets", kind: ShotTarget::AnyCollider(bonus_upper_targets.clone()) },
    ];

    TableDef {
        id: TableId::ArchipelagoExpress,
        name: "Archipelago Express",
        subtitle: "1970s Varnished Maple & Brass",
        rules: RulesId::Archipelago,
        brass_cabinet: true,
        upper_gravity: GRAVITY_UPPER_STEEP,
        upper_extra_pitch_deg: 0.0,
        upper_post_style: PostStyle::Brass,
        footprint: FOOTPRINT.to_vec(),
        under_lanes: Vec::new(),
        chutes: vec![harbor_chute],
        shots,
        art: ArtSpec {
            seed: 0xA9C4_1974,
            palette: Palette {
                primary: hex_rgb(0x3B1E10),
                secondary: hex_rgb(0xFFF3D6),
                accent: red,
                glow: gold,
                stone_or_dark: hex_rgb(0x112438),
                upper_tint: [0.92, 0.72, 0.30, 0.08],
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
        lower: crate::tables::DeckDef {
            deck: Deck::Lower,
            colliders: lower_cols,
            flippers: lower_fls,
            sensors: lower_sens,
            holes: lower_holes,
        },
        upper: crate::tables::DeckDef {
            deck: Deck::Upper,
            colliders: upper_cols,
            flippers: upper_fls,
            sensors: upper_sens,
            holes: upper_holes,
        },
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: harbor_sen, side_tag: 1 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
        ],
        handles: TableHandles {
            drain_sensor: cab.drain_sensor,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: cab.plunger_gate_sensor,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: harbor_return_id,
            drop_targets,
            bumpers: Vec::new(),
            upper_bumpers,
            standups,
            upper_standups,
            slings: cab.sling_ids,
            rollovers: rollovers.clone(),
            ramp_sensors: vec![harbor_sen],
            spinner_sensor: Some(spinner_id),
            orbit_spinner_sensor: Some(spinner_id),
            kickback_sensor: Some(kb_sen),
            diverter_sensor: Some(left_div_id),
            primary_hole: Some(bell_hole),
            lower_hole: None,
            drop_hole: None,
            vuk_hole: None,
            shield_collider: None,
            core_collider: None,
            kiuas_toy_collider: None,
            vault_door_collider: None,
            captive_collider: Some(captive_id),
            vari_collider: None,
            cart_lane_sensor: None,
            beacon_sensor: Some(beacon_sen),
            bonus_standups: Vec::new(),
            bonus_rollovers,
            bonus_upper_targets,
            bonus_upper_lane: None,
            gates,
            skill_rollover_sensor: Some(rollovers[1]),
        },
    }
}
